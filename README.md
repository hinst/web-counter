# Web Counter

A Rust service that counts page visits after a client solves a short prime-number riddle.
It uses Axum, Tokio, and bundled SQLite.

## Run locally

With stable Rust and a C compiler installed, run these commands from the repository root.

```sh
cargo test --locked
cargo run --locked --release
```

Open [the about page](http://localhost:8080/web-counter/about).
The server listens on all interfaces. Set `SERVER_PORT` to change the default port of 8080.
On Windows, `run.bat` starts the release build on port 8081.

The service creates `data/web-counter.db` if needed. To upgrade from the Java version,
stop the old server, back up the database, and start this service in the same directory.
It reuses the existing tables and adds an index on riddle creation time.

## HTTP API

All paths below start with `/web-counter`.

| Request | Response |
| --- | --- |
| GET `/about` or `/about.html` | HTML about page |
| GET `/riddle/prime-numbers` | Array of 1,000 primes, cacheable for one hour |
| GET `/riddle/generate` | JSON with `id`, `createdAt`, `product`, `stepCount`, `primeLimit`, and `productLimit` |
| POST `/ping?url=...&riddleId=...` | Plain text `ok` after incrementing the URL's count |

For a ping, URL-encode the page URL and pass the generated ID as `riddleId`.
Send a JSON array of two zero-based prime indexes with `Content-Type: application/json`.
The two primes may be identical. Their product modulo `productLimit` must equal `product`.

A riddle expires after two minutes. Cleanup runs every minute. A blank URL or an incorrect,
expired, or previously used answer returns HTTP 400. A successful ping consumes the riddle
and updates the count in one transaction.

## Docker

```sh
docker build -f Docker/Dockerfile -t web-counter .
docker run --rm -p 8080:8080 -v web-counter-data:/app/data web-counter
```

For an existing database, mount its directory at `/app/data` with write access for UID 1000.
`Scripts/deploy.mjs` builds for Linux ARM64 and pushes to the configured Orange Pi registry.
