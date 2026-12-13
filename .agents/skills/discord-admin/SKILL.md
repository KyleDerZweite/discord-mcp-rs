---
name: discord-admin
description: Soft operational guidelines for AI agents administering Discord servers through discord-mcp-rs.
---

# Discord Admin Skill

`discord-mcp-rs` intentionally has no hardcoded server-side guardrails. Follow these behavioral guidelines whenever operating on a live Discord server:

1. **Inspect before mutating.** Call `list_guilds` (if `guild_id` is unknown) and `get_server_blueprint` before creating, moving, or editing channels and roles.
2. **Confirm destructive actions.** Never call `delete_channel`, `delete_role`, or bulk `delete_message` unless the user explicitly asked for that deletion. When in doubt, summarize the exact IDs and names and ask first.
3. **Leave an audit trail.** Pass a concise, descriptive `reason` on mutating calls so server owners can trace agent actions in Discord's Audit Log.
4. **Respect role hierarchy.** If Discord returns code `50013` (Missing Permissions), check whether the bot's highest role sits above the target role or member before retrying.
5. **Batch structural moves.** Prefer `move_channels` over repeated `edit_channel` calls when reorganizing multiple channels or categories.
