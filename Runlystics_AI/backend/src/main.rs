use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Pool, Sqlite};
use std::str::FromStr;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
struct Expense {
    id: i64,
    name: String,
    amount: f64,
    category: String,
    created_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NewExpense {
    name: String,
    amount: f64,
    category: String,
}

#[derive(Debug, Deserialize)]
struct CategorizeRequest {
    name: String,
}

#[derive(Debug, Serialize)]
struct CategorizeResponse {
    category: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct SpendingSummaryResponse {
    top_category: String,
    summary: String,
    tip: String,
}

#[derive(Clone)]
struct AppState {
    db: Pool<Sqlite>,
}

#[tokio::main]
async fn main() {
    // Connect to SQLite database
    let db_path = std::env::current_dir()
    .unwrap()
    .join("runlytics.db");

println!("Using DB file at: {:?}", db_path);

let db_url = format!(
    "sqlite://{}",
    db_path.to_string_lossy().replace("\\", "/")
);

let options = SqliteConnectOptions::from_str(&db_url)
    .unwrap()
    .create_if_missing(true);

let db = SqlitePoolOptions::new()
    .connect_with(options)
    .await
    .expect("Failed to connect to DB");

    // Create expenses table if needed
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS expenses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            amount REAL NOT NULL,
            category TEXT NOT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(&db)
    .await
    .expect("Failed to create table");

    let state = AppState { db };

    // Axum routes
    let app = Router::new()
    .route("/expenses", get(list_expenses).post(add_expense))
    .route("/expenses/:id", delete(delete_expense))
    .route("/categorize", post(categorize_expense))
    .route("/ai-summary", get(ai_spending_summary))
    .layer(CorsLayer::permissive())
    .fallback_service(
        ServeDir::new("../frontend")
            .not_found_service(ServeFile::new("../frontend/index.html")),
    )
    .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("Failed to bind to port");

    println!("Runlytics running on http://127.0.0.1:3000");

    axum::serve(listener, app).await.unwrap();
}

// GET /expenses
async fn list_expenses(
    State(state): State<AppState>,
) -> Result<Json<Vec<Expense>>, (StatusCode, String)> {
    let rows = sqlx::query_as::<_, Expense>(
        "SELECT id, name, amount, category, created_at
         FROM expenses
         ORDER BY id DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal_error)?;

    Ok(Json(rows))
}

// POST /expenses
async fn add_expense(
    State(state): State<AppState>,
    Json(payload): Json<NewExpense>,
) -> Result<(StatusCode, Json<Expense>), (StatusCode, String)> {
    let result = sqlx::query(
        "INSERT INTO expenses (name, amount, category, created_at)
         VALUES (?, ?, ?, datetime('now'))",
    )
    .bind(&payload.name)
    .bind(payload.amount)
    .bind(&payload.category)
    .execute(&state.db)
    .await
    .map_err(internal_error)?;

    let id = result.last_insert_rowid();

    let saved_expense = sqlx::query_as::<_, Expense>(
        "SELECT id, name, amount, category, created_at
         FROM expenses
         WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&state.db)
    .await
    .map_err(internal_error)?;

    Ok((StatusCode::CREATED, Json(saved_expense)))
}

// DELETE /expenses/{id}
async fn delete_expense(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    println!("Deleting id: {}", id);

    let result = sqlx::query("DELETE FROM expenses WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            format!("No expense found with id {}", id),
        ));
    }

    Ok(Json(serde_json::json!({
        "success": true
    })))
}
// POST /categorize
async fn categorize_expense(
    Json(payload): Json<CategorizeRequest>,
) -> Result<Json<CategorizeResponse>, (StatusCode, String)> {
    let api_key = std::env::var("OPENAI_API_KEY").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing OPENAI_API_KEY environment variable".to_string(),
        )
    })?;

    // Rule-based shortcut for obvious categories
    let lower_name = payload.name.trim().to_lowercase();

    if ["rent", "internet", "electric", "electricity", "water bill", "gas bill", "phone bill"]
        .iter()
        .any(|term| lower_name.contains(term))
    {
        return Ok(Json(CategorizeResponse {
            category: "Bills".to_string(),
        }));
    }

    if ["starbucks", "chipotle", "mcdonalds", "restaurant", "coffee", "lunch", "dinner"]
        .iter()
        .any(|term| lower_name.contains(term))
    {
        return Ok(Json(CategorizeResponse {
            category: "Food".to_string(),
        }));
    }

    if ["shell", "chevron", "uber", "lyft", "fuel", "gas"]
        .iter()
        .any(|term| lower_name.contains(term))
    {
        return Ok(Json(CategorizeResponse {
            category: "Transportation".to_string(),
        }));
    }

    if ["netflix", "spotify", "hulu", "movie", "game"]
        .iter()
        .any(|term| lower_name.contains(term))
    {
        return Ok(Json(CategorizeResponse {
            category: "Leisure".to_string(),
        }));
    }

    let client = reqwest::Client::new();

    let request_body = serde_json::json!({
        "model": "gpt-4o-mini",
        "input": [
            {
                "role": "system",
                "content": "You categorize expense names for a budgeting app. Return only one category from this exact list: Food, Bills, Transportation, Leisure, Savings."
            },
            {
                "role": "user",
                "content": format!("Expense name: {}", payload.name)
            }
        ]
    });

    let response = client
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(api_key)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("OpenAI request error: {}", e),
            )
        })?;

    let status = response.status();
    let body_text = response.text().await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed reading OpenAI response: {}", e),
        )
    })?;

    if !status.is_success() {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("OpenAI API error: {}", body_text),
        ));
    }

    let json: serde_json::Value = serde_json::from_str(&body_text).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("OpenAI JSON parse error: {}", e),
        )
    })?;

    let raw_category = json["output_text"]
        .as_str()
        .unwrap_or("Leisure")
        .trim()
        .to_lowercase();

    let final_category = match raw_category.as_str() {
        "food" => "Food".to_string(),
        "bills" => "Bills".to_string(),
        "transportation" => "Transportation".to_string(),
        "leisure" => "Leisure".to_string(),
        "savings" => "Savings".to_string(),

        // common variations
        "rent" => "Bills".to_string(),
        "housing" => "Bills".to_string(),
        "utilities" => "Bills".to_string(),
        "internet" => "Bills".to_string(),
        "electricity" => "Bills".to_string(),
        "gas" => "Transportation".to_string(),
        "fuel" => "Transportation".to_string(),

        _ => "Leisure".to_string(),
    };

    Ok(Json(CategorizeResponse {
        category: final_category,
    }))
}

// GET /ai-summary
async fn ai_spending_summary(
    State(state): State<AppState>,
) -> Result<Json<SpendingSummaryResponse>, (StatusCode, String)> {
    let api_key = std::env::var("OPENAI_API_KEY").map_err(|_| {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Missing OPENAI_API_KEY environment variable".to_string(),
    )
})?;

    let rows = sqlx::query_as::<_, Expense>(
        "SELECT id, name, amount, category, created_at
         FROM expenses
         ORDER BY id DESC
         LIMIT 50",
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal_error)?;

    if rows.is_empty() {
        return Ok(Json(SpendingSummaryResponse {
            top_category: "None".to_string(),
            summary: "No expenses available yet.".to_string(),
            tip: "Add a few expenses to generate an AI summary.".to_string(),
        }));
    }

    let simplified_rows: Vec<serde_json::Value> = rows
        .iter()
        .map(|e| {
            serde_json::json!({
                "name": e.name,
                "amount": e.amount,
                "category": e.category,
                "created_at": e.created_at
            })
        })
        .collect();

    let client = reqwest::Client::new();

    let request_body = serde_json::json!({
        "model": "gpt-4o-mini",
        "input": [
            {
                "role": "system",
                "content": "You are a budgeting assistant. Analyze the user's expenses and return a short, practical financial summary."
            },
            {
                "role": "user",
                "content": format!(
                    "Analyze these expenses and return JSON with exactly these keys: top_category, summary, tip.\n\nExpenses:\n{}",
                    serde_json::to_string(&simplified_rows).unwrap()
                )
            }
        ],
        "text": {
            "format": {
                "type": "json_schema",
                "name": "spending_summary",
                "strict": true,
                "schema": {
                    "type": "object",
                    "properties": {
                        "top_category": { "type": "string" },
                        "summary": { "type": "string" },
                        "tip": { "type": "string" }
                    },
                    "required": ["top_category", "summary", "tip"],
                    "additionalProperties": false
                }
            }
        }
    });

    let response = client
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(api_key)
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("OpenAI request error: {}", e),
            )
        })?;

    let status = response.status();
    let body_text = response.text().await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed reading OpenAI response: {}", e),
        )
    })?;

    println!("AI summary status: {}", status);
    println!("AI summary raw body: {}", body_text);

    if !status.is_success() {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("OpenAI API error: {}", body_text),
        ));
    }

    let json: serde_json::Value = serde_json::from_str(&body_text).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("OpenAI JSON parse error: {}", e),
        )
    })?;

    // Try SDK-style helper field first
    let mut structured_text = json["output_text"].as_str().map(|s| s.to_string());

    // Fallback: extract text from output array
    if structured_text.is_none() {
        if let Some(output_items) = json["output"].as_array() {
            for item in output_items {
                if let Some(content_items) = item["content"].as_array() {
                    for content in content_items {
                        if let Some(text) = content["text"].as_str() {
                            structured_text = Some(text.to_string());
                            break;
                        }
                    }
                }
                if structured_text.is_some() {
                    break;
                }
            }
        }
    }

    let structured_text = structured_text.ok_or((
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("Could not find model text in response: {}", json),
    ))?;

    println!("Structured text: {}", structured_text);

    let parsed: SpendingSummaryResponse =
        serde_json::from_str(&structured_text).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to parse structured JSON: {}", e),
            )
        })?;

    Ok(Json(parsed))
}

fn internal_error<E: std::fmt::Display>(err: E) -> (StatusCode, String) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("Database error: {}", err),
    )
}