# Development & Operations

## Prerequisites

- Rust 1.89+ (`rustup`)
- Optional: `just` (`justfile` wraps the standard Cargo commands)

## Local checks

```bash
just check-changed   # fmt check, clippy, and tests
just check-all       # full CI gate (check-changed + release build)
```

## Running locally

Copy `.env.example` to `.env`, set `DISCORD_TOKEN`, and run:

```bash
# stdio (default)
DISCORD_TOKEN=... cargo run

# streamable-http
DISCORD_TOKEN=... MCP_TRANSPORT=streamable-http MCP_BIND=127.0.0.1:8080 cargo run
```

## Releasing

Tag a commit with `vX.Y.Z` and push the tag (or trigger `.github/workflows/release.yml` manually). GitHub Actions builds cross-platform binaries, generates `checksums.txt`, and publishes the GitHub Release.
