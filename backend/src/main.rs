use axum::{
    extract::State,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{Pool, Sqlite};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
struct Expense {
    id: Option<i64>,
    name: String,
    amount: f64,
    category: Option<String>,
    created_at: Option<String>,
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
        category TEXT,
        created_at TEXT
    )",
)
.execute(&db)
.await
.expect("Failed to create table");

    let state = AppState { db };

    let app = Router::new()
    .route("/expenses", get(list_expenses).post(add_expense))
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

async fn root() -> &'static str {
    "Runlytics is running"
}

async fn list_expenses(
    State(state): State<AppState>,
) -> Json<Vec<Expense>> {
    let rows = sqlx::query_as::<_, Expense>(
    "SELECT id, name, amount, category, created_at FROM expenses"
)
.fetch_all(&state.db)
.await
.unwrap();

    Json(rows)
}

async fn add_expense(
    State(state): State<AppState>,
    Json(payload): Json<Expense>,
) -> Json<Expense> {
    sqlx::query(
    "INSERT INTO expenses (name, amount, category, created_at)
     VALUES (?, ?, ?, datetime('now'))"
)
.bind(&payload.name)
.bind(payload.amount)
.bind(&payload.category)
.execute(&state.db)
.await
.unwrap();

    Json(payload)
}