# discord-mcp-rs

Discord administration over MCP. The bot's permissions define its reach.
Agent behavior lives in the [Discord skill](.agents/skills/discord-admin/SKILL.md).
In stdio mode stdout carries JSON-RPC exclusively. Snowflakes cross JSON as
strings to preserve precision. Tool schemas depend on rmcp and schemars
compatibility. See [architecture](docs/internals/01_architecture.md).
