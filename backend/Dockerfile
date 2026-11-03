# Backend KARSA SDM — Rust (Axum + SeaORM/sqlx)
FROM rust:1-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src
COPY tests ./tests
RUN cargo build --release && cp target/release/karsa-sdm-backend /app/server

FROM debian:bookworm-slim
WORKDIR /app
RUN mkdir -p /data
COPY --from=builder /app/server /app/server
# Backend mendukung MySQL (utama, teruji) & SQLite (opsi) — pilihan dari
# skema DATABASE_URL. Di docker-compose, api diberi URL mysql:// ke layanan
# mysql. Nilai ENV di bawah hanya bawaan bila dijalankan tanpa compose.
ENV DATABASE_URL=sqlite:///data/karsa.db \
    PORT=8080 \
    JWT_SECRET=ganti-secret-ini-di-produksi
EXPOSE 8080
CMD ["/app/server"]
