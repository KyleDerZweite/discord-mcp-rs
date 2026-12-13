# discord-mcp-rs

Lean, token-efficient Discord MCP server in Rust for AI agents with their own admin bot.

## Product essence & non-negotiables

- **Bot as trust boundary:** Never add hardcoded `ALLOWED_GUILD_IDS`, `READ_ONLY`, or forced `confirm` flags in Rust. Soft agent behavior lives in `.agents/skills/discord-admin/SKILL.md`.
- **Token efficiency:** Return compact, structured JSON. Prefer curated tools over raw Discord REST mirrors.
- **Strict `stdio` hygiene:** Every log line goes to `stderr`. Never write anything except MCP JSON-RPC to `stdout`.
- **Safe Rust:** No `.unwrap()` in production paths. Format Discord API errors with status, code, and actionable hints.
- **String Snowflakes:** Always accept and emit Discord IDs as `String` to avoid 64-bit JSON precision loss.

*A note from the maintainer:* Keep it small, fast, and boring. If a rule fights the task, say so loudly.

## Terminology

See [docs/internals/00_glossary.md](./docs/internals/00_glossary.md).

## Ways to hurt yourself

- **Writing to `stdout` in `stdio` mode:** Any `println!` or default `tracing` writer corrupts the MCP JSON-RPC stream.
- **Breaking `schemars` 1.0 compatibility:** `rmcp` 3.13 uses `schemars` 1.0; keep parameter structs deriving `schemars::JsonSchema` cleanly.
- **Adding hard guardrails:** Do not reintroduce allowlists or confirmation flags into the server binary.

## Verifying

Run before pushing:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Or via `just check`.

## Read first

| Area | Doc |
| --- | --- |
| Domain vocabulary | [docs/internals/00_glossary.md](./docs/internals/00_glossary.md) |
| Boundaries & decisions | [docs/internals/01_architecture.md](./docs/internals/01_architecture.md) |
| Local dev & checks | [docs/operations/00_development.md](./docs/operations/00_development.md) |
| Agent behavior rules | [.agents/skills/discord-admin/SKILL.md](./.agents/skills/discord-admin/SKILL.md) |
