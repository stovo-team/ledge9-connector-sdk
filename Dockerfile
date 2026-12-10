FROM rust:1.89-trixie AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/ledge9-connector /usr/local/bin/ledge9-connector
ENTRYPOINT ["ledge9-connector"]
