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

#[derive(Clone)]
struct AppState {
    db: Pool<Sqlite>,
}

#[tokio::main]
async fn main() {
    let options = SqliteConnectOptions::from_str("sqlite://runlytics.db")
        .unwrap()
        .create_if_missing(true);

    let db = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .expect("Failed to connect to DB");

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

    let app = Router::new()
        .route("/expenses", get(list_expenses).post(add_expense))
        .route("/expenses/{id}", delete(delete_expense))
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

async fn delete_expense(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, String)> {
    sqlx::query("DELETE FROM expenses WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

fn internal_error<E: std::fmt::Display>(err: E) -> (StatusCode, String) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("Database error: {}", err),
    )
}