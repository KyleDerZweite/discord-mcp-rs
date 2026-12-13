# Glossary

- **Guild:** A Discord server.
- **Snowflake:** Discord's 64-bit unsigned integer ID, always serialized as a JSON `String` in `discord-mcp-rs` to prevent JavaScript/JSON precision loss.
- **Blueprint:** The compact, sorted tree of categories, channels, and roles returned by `get_server_blueprint`.
- **Trust boundary:** The Discord bot's server membership and Discord role permissions. `discord-mcp-rs` does not duplicate this boundary with hardcoded allowlists.
- **Soft guardrail:** Behavioral guidance for AI agents (such as confirming deletes), stored in `.agents/skills/discord-admin/SKILL.md` rather than in Rust code.
