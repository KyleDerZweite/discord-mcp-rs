# Discord Bot Setup

`discord-mcp-rs` uses a dedicated Discord bot as its trust boundary: any server you invite the bot to is immediately accessible to your agent.

## 1. Create the application and bot

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and click **New Application**.
2. Give it a name (e.g. `Admin Agent`) and create the application.
3. Open **Bot** in the left sidebar.
4. Click **Reset Token** (or **View Token**), copy the token, and store it as `DISCORD_TOKEN`.
   - Never commit this token to Git.

## 2. Enable required intents

Still on the **Bot** page, scroll to **Privileged Gateway Intents** and enable:

- **Server Members Intent** — required for `list_members`.
- **Message Content Intent** — required for `read_messages` to return message text.

Click **Save Changes**.

*(Tip: You can also turn **Public Bot** off if you only want yourself to be able to invite this bot.)*

## 3. Invite the bot to your server

1. Open **OAuth2 → URL Generator** in the left sidebar.
2. Under **Scopes**, check `bot`.
3. Under **Bot Permissions**, check **Administrator** (recommended for a dedicated admin bot), or select only the granular permissions you want to grant (`Manage Channels`, `Manage Roles`, `View Audit Log`, `Read Messages/View Channels`, `Send Messages`, `Manage Messages`, `Read Message History`, `Create Public Threads`, `Create Private Threads`, `Manage Threads`).
4. Copy the **Generated URL** at the bottom, open it in your browser, and authorize the bot on your target Discord server.

## 4. Check role hierarchy

Discord enforces a strict role hierarchy: a bot cannot edit or assign roles that sit **at or above** its own highest role (doing so returns Discord error `50013`).

1. In Discord, open **Server Settings → Roles**.
2. Drag the bot's role above any roles you want the agent to manage.

## 5. Optional: Copy your default Server ID (`DISCORD_DEFAULT_GUILD_ID`)

Setting `DISCORD_DEFAULT_GUILD_ID` lets your agent omit `guild_id` on single-server workflows:

1. In Discord, open **User Settings → Advanced** and enable **Developer Mode** (see [Discord's ID guide](https://support.discord.com/hc/en-us/articles/206346498-Where-can-I-find-my-User-Server-Message-ID)).
2. Right-click your server icon and click **Copy Server ID**.
3. Set `DISCORD_DEFAULT_GUILD_ID=<copied-id>` in your MCP client config or `.env`.
