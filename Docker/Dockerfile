FROM rust:1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --locked --release

FROM debian:bookworm-slim
WORKDIR /app
RUN mkdir data && chown 1000:1000 data
COPY --from=build /build/target/release/web-counter /usr/local/bin/web-counter
USER 1000:1000
EXPOSE 8080
ENTRYPOINT ["web-counter"]
