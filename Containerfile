# syntax=docker/dockerfile:1

FROM rust:1.95-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/discord-mcp-rs /usr/local/bin/discord-mcp-rs
USER nobody
# The image serves streamable-http on all interfaces. It is unauthenticated
# unless MCP_BEARER_TOKEN is set; provide one for any non-loopback deployment.
ENV MCP_TRANSPORT=streamable-http
ENV MCP_BIND=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["discord-mcp-rs"]
