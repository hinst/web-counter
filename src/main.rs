use std::{env, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{Query, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{Html, IntoResponse},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio_rusqlite::Connection;
use tower_http::cors::CorsLayer;

const PRIME_LIMIT: usize = 1000;
const STEPS: usize = 2;
const PRODUCT_LIMIT: i64 = 1_000_000_000;
const LIFETIME_MS: i64 = 120_000;

#[derive(Clone)]
struct Counter {
    db: Connection,
    primes: Arc<Vec<i64>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Riddle {
    id: i64,
    created_at: DateTime<Utc>,
    product: i64,
    step_count: usize,
    prime_limit: usize,
    product_limit: i64,
}

impl Counter {
    async fn new(db: Connection) -> tokio_rusqlite::Result<Self> {
        let mut primes: Vec<i64> = serde_json::from_str(include_str!("primeNumbers.json"))
            .expect("invalid embedded prime list");
        assert!(primes.len() >= PRIME_LIMIT);
        primes.truncate(PRIME_LIMIT);
        db.call(|conn| {
            conn.execute_batch(include_str!("schema.sql"))?;
            Ok(())
        })
        .await?;
        Ok(Self {
            db,
            primes: Arc::new(primes),
        })
    }

    fn product(&self, indexes: &[usize; STEPS]) -> Option<i64> {
        indexes
            .iter()
            .try_fold(1, |acc, &i| Some(acc * self.primes.get(i)? % PRODUCT_LIMIT))
    }

    async fn cleanup(&self) -> tokio_rusqlite::Result<usize> {
        self.db
            .call(|conn| {
                conn.execute(
                    "DELETE FROM riddle_entry WHERE created_at < ?1",
                    [Utc::now().timestamp_millis() - LIFETIME_MS],
                )
            })
            .await
    }
}

type ApiError = (StatusCode, &'static str);

fn database_error(error: tokio_rusqlite::Error) -> ApiError {
    eprintln!("Database error: {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
}

async fn generate(State(counter): State<Counter>) -> Result<Json<Riddle>, ApiError> {
    let indexes: [usize; STEPS] = std::array::from_fn(|_| rand::random_range(0..PRIME_LIMIT));
    let product = counter.product(&indexes).unwrap();
    let riddle = counter.db.call(move |conn| {
        let created_at = Utc::now();
        for _ in 0..10 {
            let id = rand::random_range(0..(1_i64 << 51));
            let inserted = conn.execute(
                "INSERT INTO riddle_entry (id, created_at, product, step_count, prime_limit, product_limit)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(id) DO NOTHING",
                (id, created_at.timestamp_millis(), product, STEPS, PRIME_LIMIT, PRODUCT_LIMIT),
            )?;
            if inserted == 1 {
                return Ok(Some(Riddle { id, created_at, product, step_count: STEPS,
                    prime_limit: PRIME_LIMIT, product_limit: PRODUCT_LIMIT }));
            }
        }
        Ok(None)
    }).await.map_err(database_error)?;
    riddle.map(Json).ok_or((
        StatusCode::INTERNAL_SERVER_ERROR,
        "Cannot allocate riddle ID",
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ping {
    url: String,
    riddle_id: i64,
}

async fn ping(
    State(counter): State<Counter>,
    Query(Ping { url, riddle_id }): Query<Ping>,
    answer: Result<Json<[usize; STEPS]>, JsonRejection>,
) -> Result<&'static str, ApiError> {
    let incorrect = (StatusCode::BAD_REQUEST, "Riddle answer is incorrect");
    let Json(indexes) = answer.map_err(|error| match error {
        JsonRejection::JsonDataError(_) | JsonRejection::JsonSyntaxError(_) => incorrect,
        _ => (error.status(), "Cannot read JSON body"),
    })?;
    if url.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "URL is required"));
    }
    let product = counter.product(&indexes).ok_or(incorrect)?;
    let counted = counter
        .db
        .call(move |conn| {
            let tx = conn.transaction()?;
            let deleted = tx.execute(
                "DELETE FROM riddle_entry WHERE id = ?1 AND product = ?2 AND step_count = ?3
                 AND created_at >= ?4",
                (
                    riddle_id,
                    product,
                    STEPS,
                    Utc::now().timestamp_millis() - LIFETIME_MS,
                ),
            )?;
            if deleted == 0 {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO url_entry (url, count) VALUES (?1, 1)
                 ON CONFLICT(url) DO UPDATE SET count = count + 1",
                [&url],
            )?;
            tx.commit()?;
            eprintln!("Pinged URL: {url:?}");
            Ok(true)
        })
        .await
        .map_err(database_error)?;
    counted.then_some("ok").ok_or(incorrect)
}

async fn about() -> Html<&'static str> {
    Html(include_str!("about.html"))
}

async fn primes(State(counter): State<Counter>) -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "max-age=3600")],
        Json((*counter.primes).clone()),
    )
}

fn app(counter: Counter) -> Router {
    let routes = Router::new()
        .route("/about", get(about))
        .route("/about.html", get(about))
        .route("/riddle/prime-numbers", get(primes))
        .route("/riddle/generate", get(generate))
        .route("/ping", post(ping));
    Router::new()
        .nest("/web-counter", routes)
        .layer(CorsLayer::permissive())
        .with_state(counter)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = env::var("SERVER_PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse()?;
    std::fs::create_dir_all("data")?;
    let counter = Counter::new(Connection::open("data/web-counter.db").await?).await?;
    let router = app(counter.clone());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if let Err(error) = counter.cleanup().await {
                eprintln!("Riddle cleanup failed: {error}");
            }
        }
    });
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
