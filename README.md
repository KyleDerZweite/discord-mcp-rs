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
  <a href="https://kylehub.dev">Kyle Studios</a> ·
  <a href="https://discord.gg/hAU3UdtyWr">Discord</a>
</p>

<p align="center">
  <img src="./.github/readme/hero.webp" width="100%" alt="discord-mcp-rs banner" />
</p>

`discord-mcp-rs` exposes 21 curated, token-efficient Discord administration tools over the Model Context Protocol (`rmcp`). Instead of wrapping 100+ raw REST endpoints, it gives AI agents structured discovery (`get_server_blueprint`), human-readable permissions, `#RRGGBB` colors, and string Snowflakes with zero precision loss.

The bot itself is the trust boundary: invite it to a server and your agent has immediate access without restarts or allowlist config. Soft behavioral guidelines (such as confirming destructive deletes) live in the reusable [agent skill](./.agents/skills/discord-admin/SKILL.md), not hardcoded in Rust.

## What you get

- **Dual MCP transport.** Run locally over `stdio` (logs strictly on `stderr`) or remotely over `streamable-http` with optional Bearer token auth.
- **Fast REST-only core.** Built on `twilight-http` + `twilight-model` for instant `stdio` cold starts and built-in Discord rate-limit handling.
- **One-call server discovery.** `get_server_blueprint` returns categories, channels, and roles as a compact sorted tree.
- **Agent-friendly types.** Snowflakes are always strings, permissions use case-insensitive names (`VIEW_CHANNEL`, `MANAGE_CHANNELS`), and colors use `#RRGGBB`.
- **Actionable errors & audit logs.** Optional `reason` on mutating tools and clear Discord error hints (e.g. role hierarchy on `50013`).
- **Self-updating binary.** Run `discord-mcp-rs update` to upgrade from GitHub Releases with SHA-256 verification.

## Quickstart

### 1. Create & invite your Discord bot

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) → **New Application** → **Bot** → copy your **Bot Token** (`DISCORD_TOKEN`).
2. Under **Bot → Privileged Gateway Intents**, enable **Server Members Intent** (for `list_members`) and **Message Content Intent** (for `read_messages`), then save.
3. Under **OAuth2 → URL Generator**, select scope `bot` and permission **Administrator**, open the generated URL, and invite the bot to your server.
4. In Discord (**Server Settings → Roles**), drag the bot's role above any roles it should manage. Optionally enable **Developer Mode** ([Discord ID guide](https://support.discord.com/hc/en-us/articles/206346498-Where-can-I-find-my-User-Server-Message-ID)) and right-click your server → **Copy Server ID** for `DISCORD_DEFAULT_GUILD_ID`.

Full walkthrough: [Discord Bot Setup](./docs/operations/01_discord_bot_setup.md).

### 2. Install

Download a prebuilt binary from [GitHub Releases](https://github.com/KyleDerZweite/discord-mcp-rs/releases), or build from source:

```bash
cargo install --git https://github.com/KyleDerZweite/discord-mcp-rs
```

### 3. Configure (`stdio` — local agents & IDEs)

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

### 4. Configure (`streamable-http` — remote / server)

```bash
DISCORD_TOKEN="your-bot-token" \
MCP_TRANSPORT=streamable-http \
MCP_BIND=0.0.0.0:8080 \
MCP_BEARER_TOKEN="your-secret-token" \
discord-mcp-rs
```

Connect your MCP client to `http://<host>:8080/mcp` with header `Authorization: Bearer your-secret-token`.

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

MIT — see [LICENSE](./LICENSE).
