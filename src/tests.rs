use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
    response::Response,
};
use serde_json::Value;
use tower::ServiceExt;

async fn fixture() -> Counter {
    Counter::new(Connection::open_in_memory().await.unwrap())
        .await
        .unwrap()
}

async fn get(router: &Router, path: &str) -> Response {
    router
        .clone()
        .oneshot(
            Request::get(format!("/web-counter/{path}"))
                .header("origin", "https://example.org")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn body(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), 100_000).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

async fn submit(router: &Router, id: i64, url: &str, answer: &str) -> Response {
    router
        .clone()
        .oneshot(
            Request::post(format!("/web-counter/ping?url={url}&riddleId={id}"))
                .header("content-type", "application/json")
                .body(Body::from(answer.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn public_endpoints() {
    let router = app(fixture().await);
    for path in ["about", "about.html"] {
        assert!(
            body(get(&router, path).await)
                .await
                .contains("<h1>Web Counter</h1>")
        );
    }
    let response = get(&router, "riddle/prime-numbers").await;
    assert_eq!(response.headers()["cache-control"], "max-age=3600");
    assert_eq!(response.headers()["access-control-allow-origin"], "*");
    let list: Vec<i64> = serde_json::from_str(&body(response).await).unwrap();
    assert_eq!(list.len(), 1000);
    assert_eq!(list[0], 104743);
}

#[tokio::test]
async fn only_one_concurrent_answer_increments_existing_count() {
    let counter = fixture().await;
    counter
        .db
        .call(|conn| {
            conn.execute(
                "INSERT INTO url_entry VALUES ('https://example.org', 7)",
                [],
            )
        })
        .await
        .unwrap();
    let router = app(counter.clone());
    let response = get(&router, "riddle/generate").await;
    let riddle: Value = serde_json::from_str(&body(response).await).unwrap();
    assert_eq!(riddle["stepCount"], 2);
    assert_eq!(riddle["primeLimit"], 1000);
    assert_eq!(riddle["productLimit"], 1_000_000_000);
    riddle["createdAt"]
        .as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .unwrap();
    let id = riddle["id"].as_i64().unwrap();
    let product = riddle["product"].as_i64().unwrap();
    let primes = &counter.primes;
    let (a, b) = (0..1000)
        .flat_map(|i| (i..1000).map(move |j| (i, j)))
        .find(|&(i, j)| primes[i] * primes[j] % 1_000_000_000 == product)
        .unwrap();
    let answer = format!("[{a},{b}]");
    let url = "https%3A%2F%2Fexample.org";
    assert_eq!(submit(&router, id, "%20", &answer).await.status(), 400);
    let wrong = if a == 0 && b == 0 { "[0,1]" } else { "[0,0]" };
    for invalid in [wrong, "[]", "[-1,0]", "[1000,0]", "[1,2,3]"] {
        assert_eq!(submit(&router, id, url, invalid).await.status(), 400);
    }
    let (one, two) = tokio::join!(
        submit(&router, id, url, &answer),
        submit(&router, id, url, &answer)
    );
    let (ok, rejected) = if one.status() == 200 {
        (one, two)
    } else {
        (two, one)
    };
    assert_eq!(ok.status(), 200);
    assert_eq!(body(ok).await, "ok");
    assert_eq!(rejected.status(), 400);
    let count: i64 = counter
        .db
        .call(|conn| {
            conn.query_row(
                "SELECT count FROM url_entry WHERE url = 'https://example.org'",
                [],
                |row| row.get(0),
            )
        })
        .await
        .unwrap();
    assert_eq!(count, 8);
}

#[tokio::test]
async fn invalid_answer_lengths_and_types_return_bad_request() {
    let router = app(fixture().await);
    let long = format!("[{}0]", "0,".repeat(100_000));
    for answer in ["[0]", &long, "[0,null]", "[0,1.5]", "[0,1,2,null]"] {
        let response = submit(&router, 1, "example", answer).await;
        assert_eq!(response.status(), 400);
        assert_eq!(body(response).await, "Riddle answer is incorrect");
    }
}

#[tokio::test]
async fn expired_riddle_is_rejected_before_cleanup() {
    let counter = fixture().await;
    let product = counter.product(&[0, 1]).unwrap();
    counter
        .db
        .call(move |conn| {
            conn.execute(
                "INSERT INTO riddle_entry VALUES (1, 0, 1000, ?1, 1000000000, 2)",
                [product],
            )
        })
        .await
        .unwrap();
    let router = app(counter.clone());
    assert_eq!(submit(&router, 1, "example", "[0,1]").await.status(), 400);
    assert_eq!(counter.cleanup().await.unwrap(), 1);
}

#[tokio::test]
async fn failed_count_write_allows_retry() {
    let counter = fixture().await;
    let product = counter.product(&[0, 1]).unwrap();
    counter
        .db
        .call(move |conn| {
            conn.execute(
                "INSERT INTO riddle_entry VALUES (1, ?1, 1000, ?2, 1000000000, 2)",
                [Utc::now().timestamp_millis(), product],
            )?;
            conn.execute_batch(
                "CREATE TRIGGER fail_write BEFORE INSERT ON url_entry
                            BEGIN SELECT RAISE(ABORT, 'write failed'); END;",
            )
        })
        .await
        .unwrap();
    let router = app(counter.clone());
    assert_eq!(submit(&router, 1, "example", "[0,1]").await.status(), 500);
    counter
        .db
        .call(|conn| conn.execute_batch("DROP TRIGGER fail_write"))
        .await
        .unwrap();
    assert_eq!(submit(&router, 1, "example", "[0,1]").await.status(), 200);
}
