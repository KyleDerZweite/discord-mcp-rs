# Architecture

## Core decisions

- **REST-only Discord client (`twilight-http`):** No Gateway WebSocket connection is opened. This keeps `stdio` cold starts near-instant and relies on Twilight's built-in rate limiter.
- **Dual MCP transport (`rmcp`):**
  - `stdio` for local IDE/agent integrations; `tracing` writes exclusively to `stderr`.
  - `streamable-http` mounted at `/mcp` via `axum`, with optional Bearer token middleware.
- **No hardcoded guardrails:** Access control is delegated entirely to where the bot is invited and what Discord permissions its role holds.
- **Human-readable mappers:** Bitmask permissions and 24-bit integer colors are translated at the tool boundary so models never have to do bit arithmetic.
- **Self-update:** `discord-mcp-rs update` queries GitHub Releases, verifies the archive against `checksums.txt` (SHA-256), and atomically swaps the running binary.
