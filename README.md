<p align="center">
  <a href="https://kylehub.dev">
    <img src="./assets/icon.png" width="80" height="80" alt="discord-mcp-rs icon" />
  </a>
</p>

<h1 align="center">discord-mcp-rs</h1>

<p align="center">Lean, token-efficient Discord MCP server in Rust for AI agents with their own admin bot.</p>

<p align="center">
  <a href="#quickstart"><strong>Quickstart</strong></a> ·
  <a href="./docs/README.md">Docs</a> ·
  <a href="https://kylehub.dev">Kyle Hub</a> ·
  <a href="https://discord.gg/hAU3UdtyWr">Discord</a>
</p>

<p align="center">
  <img src="./.github/readme/hero.webp" width="100%" alt="discord-mcp-rs banner" />
</p>

**discord-mcp-rs** is an open-source (MIT) REST-only Rust MCP server (`rmcp`,
`twilight-http`, Rust 1.89+) that gives AI agents with their own admin bot 21
curated Discord administration tools over `stdio` or `streamable-http`. The bot
itself is the trust boundary; soft agent guidelines live in the
[discord-admin skill](./.agents/skills/discord-admin/SKILL.md).

## What you get

- **Dual MCP transport.** Run locally over `stdio` (logs strictly on `stderr`) or remotely over `streamable-http` with optional Bearer token auth.
- **Fast REST-only core.** Built on `twilight-http` + `twilight-model` for instant `stdio` cold starts and built-in Discord rate-limit handling.
- **One-call server discovery.** `get_server_blueprint` returns categories, channels, and roles as a compact sorted tree.
- **Agent-friendly types.** Snowflakes are always strings, permissions use case-insensitive names (`VIEW_CHANNEL`, `MANAGE_CHANNELS`), and colors use `#RRGGBB`.
- **Actionable errors & audit logs.** Optional `reason` on mutating tools and clear Discord error hints (e.g. role hierarchy on `50013`).
- **Self-updating binary.** Run `discord-mcp-rs update` to upgrade from GitHub Releases with SHA-256 verification.

## Quickstart

### 1. Create a Discord bot

Create a bot in the [Discord Developer Portal](https://discord.com/developers/applications), enable **Server Members** and **Message Content** intents, and invite it to your server. See [Discord Bot Setup](./docs/operations/01_discord_bot_setup.md) for the full walkthrough.

### 2. Install

Download a prebuilt binary from [GitHub Releases](https://github.com/KyleDerZweite/discord-mcp-rs/releases), or build from source:

```bash
cargo install --locked --git https://github.com/KyleDerZweite/discord-mcp-rs
```

### 3. Configure (`stdio`, local agents & IDEs)

```json
{
  "mcpServers": {
    "discord": {
      "command": "discord-mcp-rs",
      "env": {
        "DISCORD_TOKEN": "your-bot-token",
        "DISCORD_DEFAULT_GUILD_ID": "123456789012345678"
      }
    }
  }
}
```

### 4. Configure (`streamable-http`, remote / server)

```bash
DISCORD_TOKEN="your-bot-token" \
MCP_TRANSPORT=streamable-http \
MCP_BIND=0.0.0.0:8080 \
MCP_BEARER_TOKEN="your-secret-token" \
discord-mcp-rs
```

Connect your MCP client to `http://<host>:8080/mcp` with header `Authorization: Bearer your-secret-token`.

Without `MCP_BEARER_TOKEN` the endpoint is unauthenticated. Keep `MCP_BIND` on `127.0.0.1` for local use, or set a strong bearer token before binding to `0.0.0.0`; the server logs a warning when it starts exposed without one.

### 5. Update

```bash
discord-mcp-rs update          # download, verify SHA-256, and replace binary
discord-mcp-rs update --check  # check for a newer release without installing
```

## Tools

- **Discovery:** `list_guilds`, `get_server_blueprint`, `list_channels`, `get_channel`, `list_roles`, `list_members`, `read_messages`, `get_audit_log`
- **Channels & Categories:** `create_channel`, `edit_channel`, `move_channels`, `set_channel_permissions`, `delete_channel`
- **Roles & Members:** `create_role`, `edit_role`, `delete_role`, `manage_member_roles`
- **Messaging & Threads:** `send_message`, `edit_message`, `delete_message`, `create_thread`

## Documentation

- [Docs index](./docs/README.md)
- [Glossary](./docs/internals/00_glossary.md)
- [Architecture](./docs/internals/01_architecture.md)
- [Development & Checks](./docs/operations/00_development.md)
- [Discord Bot Setup](./docs/operations/01_discord_bot_setup.md)
- [Discord Admin Agent Skill](./.agents/skills/discord-admin/SKILL.md)

## Contributing

Issues and focused pull requests are welcome. See [CONTRIBUTING.md](./CONTRIBUTING.md) for scope and verification requirements, or join us on [Discord](https://discord.gg/hAU3UdtyWr).

## License

MIT. See [LICENSE](./LICENSE).
