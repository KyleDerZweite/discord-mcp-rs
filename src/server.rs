use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Implementation, ServerCapabilities,
    ServerConfig as McpServerConfig,
};
use rmcp::{ErrorData as McpError, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use twilight_http::Client as DiscordClient;
use twilight_http::request::AuditLogReason;
use twilight_model::channel::message::embed::{Embed, EmbedField, EmbedFooter};
use twilight_model::channel::permission_overwrite::PermissionOverwriteType as ChannelOverwriteType;
use twilight_model::channel::{Channel, ChannelType};
use twilight_model::guild::Role;
use twilight_model::http::channel_position::Position;
use twilight_model::http::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType};
use twilight_model::id::Id;
use twilight_model::id::marker::{
    ChannelMarker, GuildMarker, MessageMarker, RoleMarker, UserMarker,
};

use crate::blueprint::{build_server_blueprint, channel_type_name};
use crate::error::{AppError, format_discord_error};
use crate::mappers::color::{format_hex_color, parse_hex_color};
use crate::mappers::permissions::{format_permissions, parse_permissions};
use crate::mappers::snowflake::{format_id, parse_id};

#[derive(Clone)]
pub struct DiscordMcpServer {
    discord: Arc<DiscordClient>,
    default_guild_id: Option<Id<GuildMarker>>,
    #[expect(dead_code, reason = "accessed by rmcp #[tool_handler] macro")]
    tool_router: ToolRouter<Self>,
}

impl DiscordMcpServer {
    pub fn new(discord: Arc<DiscordClient>, default_guild_id: Option<Id<GuildMarker>>) -> Self {
        Self {
            discord,
            default_guild_id,
            tool_router: Self::tool_router(),
        }
    }

    fn resolve_guild_id(&self, raw: Option<&str>) -> Result<Id<GuildMarker>, AppError> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => parse_id::<GuildMarker>(s, "guild_id"),
            None => self.default_guild_id.ok_or_else(|| {
                AppError::InvalidInput(
                    "guild_id is required when DISCORD_DEFAULT_GUILD_ID is not configured".into(),
                )
            }),
        }
    }
}

fn json_result<T: Serialize>(value: &T) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| McpError::internal_error(format!("serialization error: {e}"), None))?;
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn parse_channel_kind(raw: &str) -> Result<ChannelType, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "text" | "guild_text" => Ok(ChannelType::GuildText),
        "voice" | "guild_voice" => Ok(ChannelType::GuildVoice),
        "category" | "guild_category" => Ok(ChannelType::GuildCategory),
        "announcement" | "news" | "guild_announcement" => Ok(ChannelType::GuildAnnouncement),
        "forum" | "guild_forum" => Ok(ChannelType::GuildForum),
        "stage" | "guild_stage_voice" => Ok(ChannelType::GuildStageVoice),
        other => Err(AppError::InvalidInput(format!(
            "unsupported channel type '{other}'. Valid types: text, voice, category, announcement, forum, stage"
        ))),
    }
}

/// Parse a batch of role ID strings, converting failures to MCP params errors.
fn parse_role_ids(raw: &[String], field: &str) -> Result<Vec<Id<RoleMarker>>, McpError> {
    raw.iter()
        .map(|value| parse_id::<RoleMarker>(value, field).map_err(AppError::into_mcp))
        .collect()
}

#[derive(Debug, Serialize)]
struct CompactOverwrite {
    id: String,
    kind: &'static str,
    allow: Vec<String>,
    deny: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ChannelDetail {
    id: String,
    guild_id: Option<String>,
    name: Option<String>,
    kind: &'static str,
    parent_id: Option<String>,
    position: Option<i32>,
    topic: Option<String>,
    nsfw: Option<bool>,
    rate_limit_per_user: Option<u16>,
    bitrate: Option<u32>,
    user_limit: Option<u32>,
    permission_overwrites: Vec<CompactOverwrite>,
}

fn format_channel_detail(ch: &Channel) -> ChannelDetail {
    let overwrites = ch
        .permission_overwrites
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|ow| CompactOverwrite {
            id: ow.id.get().to_string(),
            kind: match ow.kind {
                ChannelOverwriteType::Role => "role",
                ChannelOverwriteType::Member => "member",
                _ => "unknown",
            },
            allow: format_permissions(ow.allow),
            deny: format_permissions(ow.deny),
        })
        .collect();

    ChannelDetail {
        id: format_id(ch.id),
        guild_id: ch.guild_id.map(format_id),
        name: ch.name.clone(),
        kind: channel_type_name(ch.kind),
        parent_id: ch.parent_id.map(format_id),
        position: ch.position,
        topic: ch.topic.clone(),
        nsfw: ch.nsfw,
        rate_limit_per_user: ch.rate_limit_per_user,
        bitrate: ch.bitrate,
        user_limit: ch.user_limit,
        permission_overwrites: overwrites,
    }
}

#[derive(Debug, Serialize)]
struct CompactRole {
    id: String,
    name: String,
    position: i64,
    color: String,
    hoist: bool,
    managed: bool,
    mentionable: bool,
    permissions: Vec<String>,
}

fn format_role(r: &Role) -> CompactRole {
    CompactRole {
        id: format_id(r.id),
        name: r.name.clone(),
        position: r.position,
        color: format_hex_color(r.colors.primary_color),
        hoist: r.hoist,
        managed: r.managed,
        mentionable: r.mentionable,
        permissions: format_permissions(r.permissions),
    }
}

// ---------------------------------------------------------------------------
// Tool parameter structs
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct OptionalGuildParams {
    /// Target Discord guild (server) ID as a string. Falls back to DISCORD_DEFAULT_GUILD_ID if omitted.
    pub guild_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChannelIdParams {
    /// Target channel ID as a string.
    pub channel_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListMembersParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Maximum number of members to return (1-1000, default 100).
    pub limit: Option<u16>,
    /// Return members with user ID greater than this snowflake (pagination).
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadMessagesParams {
    /// Channel ID as a string.
    pub channel_id: String,
    /// Number of messages to fetch (1-100, default 25).
    pub limit: Option<u16>,
    /// Fetch messages before this message ID.
    pub before: Option<String>,
    /// Fetch messages after this message ID.
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetAuditLogParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Maximum entries to return (1-100, default 25).
    pub limit: Option<u16>,
    /// Filter by acting user ID.
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateChannelParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Channel name.
    pub name: String,
    /// Channel type: text, voice, category, announcement, forum, stage (default: text).
    pub kind: Option<String>,
    /// Optional parent category ID.
    pub parent_id: Option<String>,
    /// Optional channel topic.
    pub topic: Option<String>,
    /// Optional NSFW flag.
    pub nsfw: Option<bool>,
    /// Optional position index.
    pub position: Option<u64>,
    /// Optional slowmode delay in seconds (0-21600).
    pub rate_limit_per_user: Option<u16>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditChannelParams {
    /// Channel ID to edit.
    pub channel_id: String,
    /// New channel name.
    pub name: Option<String>,
    /// New channel topic.
    pub topic: Option<String>,
    /// New parent category ID. Pass empty string "" to detach from category.
    pub parent_id: Option<String>,
    /// New NSFW flag.
    pub nsfw: Option<bool>,
    /// New position index.
    pub position: Option<u64>,
    /// New slowmode delay in seconds (0-21600).
    pub rate_limit_per_user: Option<u16>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChannelPositionMove {
    /// Channel ID to move.
    pub channel_id: String,
    /// New position index.
    pub position: Option<u64>,
    /// New parent category ID (omit to keep unchanged).
    pub parent_id: Option<String>,
    /// Sync permissions with the new parent category.
    pub lock_permissions: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveChannelsParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Batch of channel position/parent updates.
    pub moves: Vec<ChannelPositionMove>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetChannelPermissionsParams {
    /// Target channel ID.
    pub channel_id: String,
    /// Role ID or Member (User) ID to set/remove permissions for.
    pub target_id: String,
    /// Target type: "role" or "member".
    pub target_type: String,
    /// Permissions to explicitly allow (human-readable names, e.g. ["VIEW_CHANNEL", "SEND_MESSAGES"]).
    pub allow: Option<Vec<String>>,
    /// Permissions to explicitly deny (human-readable names).
    pub deny: Option<Vec<String>>,
    /// If true, removes the permission overwrite for `target_id` instead of setting it.
    pub remove: Option<bool>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteChannelParams {
    /// Channel ID to delete.
    pub channel_id: String,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateRoleParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Role name.
    pub name: String,
    /// Optional hex color string (e.g. "#5865F2").
    pub color: Option<String>,
    /// Display role separately in sidebar.
    pub hoist: Option<bool>,
    /// Allow anyone to @mention this role.
    pub mentionable: Option<bool>,
    /// Human-readable permission names (e.g. ["VIEW_CHANNEL", "SEND_MESSAGES"]).
    pub permissions: Option<Vec<String>>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditRoleParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Role ID to edit.
    pub role_id: String,
    /// New role name.
    pub name: Option<String>,
    /// New hex color string (e.g. "#E06C43").
    pub color: Option<String>,
    /// Display role separately in sidebar.
    pub hoist: Option<bool>,
    /// Allow anyone to @mention this role.
    pub mentionable: Option<bool>,
    /// Replace role permissions with this list of human-readable permission names.
    pub permissions: Option<Vec<String>>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteRoleParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Role ID to delete.
    pub role_id: String,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageMemberRolesParams {
    /// Target guild ID (optional if DISCORD_DEFAULT_GUILD_ID is set).
    pub guild_id: Option<String>,
    /// Target member user ID.
    pub user_id: String,
    /// Role IDs to add to the member.
    pub add_roles: Option<Vec<String>>,
    /// Role IDs to remove from the member.
    pub remove_roles: Option<Vec<String>>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SimpleEmbedField {
    pub name: String,
    pub value: String,
    pub inline: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SimpleEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    /// Hex color string, e.g. "#5865F2".
    pub color: Option<String>,
    pub footer: Option<String>,
    pub fields: Option<Vec<SimpleEmbedField>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendMessageParams {
    /// Target channel ID.
    pub channel_id: String,
    /// Plain text message content.
    pub content: Option<String>,
    /// Optional simple embed.
    pub embed: Option<SimpleEmbed>,
    /// Optional message ID to reply to.
    pub reply_to_message_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditMessageParams {
    /// Channel ID containing the message.
    pub channel_id: String,
    /// Message ID to edit.
    pub message_id: String,
    /// New text content.
    pub content: Option<String>,
    /// Optional replacement embed.
    pub embed: Option<SimpleEmbed>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteMessageParams {
    /// Channel ID containing the message.
    pub channel_id: String,
    /// Message ID to delete.
    pub message_id: String,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateThreadParams {
    /// Parent channel ID.
    pub channel_id: String,
    /// Thread name.
    pub name: String,
    /// Optional message ID to start the thread from. If omitted, creates a standalone thread.
    pub message_id: Option<String>,
    /// Thread type when creating without a message: "public" (default) or "private".
    pub private: Option<bool>,
    /// Auto-archive duration in minutes: 60, 1440, 4320, or 10080.
    pub auto_archive_duration: Option<u16>,
    /// Optional audit log reason.
    pub reason: Option<String>,
}

fn build_embed(input: SimpleEmbed) -> Result<Embed, AppError> {
    let color = match input.color.as_deref() {
        Some(c) => Some(parse_hex_color(c)?),
        None => None,
    };
    let fields = input
        .fields
        .unwrap_or_default()
        .into_iter()
        .map(|f| EmbedField {
            inline: f.inline.unwrap_or(false),
            name: f.name,
            value: f.value,
        })
        .collect();
    let footer = input.footer.map(|text| EmbedFooter {
        icon_url: None,
        proxy_icon_url: None,
        text,
    });

    Ok(Embed {
        author: None,
        color,
        description: input.description,
        fields,
        flags: None,
        footer,
        image: None,
        kind: "rich".to_owned(),
        provider: None,
        thumbnail: None,
        timestamp: None,
        title: input.title,
        url: input.url,
        video: None,
    })
}

// ---------------------------------------------------------------------------
// MCP Tool Router (21 curated tools)
// ---------------------------------------------------------------------------

#[tool_router]
impl DiscordMcpServer {
    // --- Discovery ---

    #[tool(description = "List all Discord servers (guilds) the bot is a member of.")]
    async fn list_guilds(&self) -> Result<CallToolResult, McpError> {
        let resp = self
            .discord
            .current_user_guilds()
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?;
        let guilds = resp
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let compact: Vec<_> = guilds
            .into_iter()
            .map(|g| {
                serde_json::json!({
                    "id": format_id(g.id),
                    "name": g.name,
                    "owner": g.owner,
                    "permissions": format_permissions(g.permissions),
                })
            })
            .collect();

        json_result(&compact)
    }

    #[tool(
        description = "Get a compact, sorted tree of categories, channels, and roles for a Discord server in a single call."
    )]
    async fn get_server_blueprint(
        &self,
        Parameters(params): Parameters<OptionalGuildParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;

        let (guild_res, channels_res, roles_res) = tokio::join!(
            self.discord.guild(guild_id),
            self.discord.guild_channels(guild_id),
            self.discord.roles(guild_id),
        );

        let guild_name = match guild_res {
            Ok(resp) => resp.model().await.ok().map(|g| g.name),
            Err(_) => None,
        };
        let channels = channels_res
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let roles = roles_res
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let blueprint = build_server_blueprint(format_id(guild_id), guild_name, &channels, &roles);
        json_result(&blueprint)
    }

    #[tool(description = "List all channels in a Discord server.")]
    async fn list_channels(
        &self,
        Parameters(params): Parameters<OptionalGuildParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;

        let channels = self
            .discord
            .guild_channels(guild_id)
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let mut list: Vec<_> = channels
            .iter()
            .map(|ch| {
                serde_json::json!({
                    "id": format_id(ch.id),
                    "name": ch.name,
                    "kind": channel_type_name(ch.kind),
                    "parent_id": ch.parent_id.map(format_id),
                    "position": ch.position,
                })
            })
            .collect();
        list.sort_by_key(|v| v.get("position").and_then(|p| p.as_i64()).unwrap_or(0));
        json_result(&list)
    }

    #[tool(
        description = "Get detailed information about a single channel, including human-readable permission overwrites."
    )]
    async fn get_channel(
        &self,
        Parameters(params): Parameters<ChannelIdParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let ch = self
            .discord
            .channel(channel_id)
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&format_channel_detail(&ch))
    }

    #[tool(
        description = "List all roles in a Discord server, sorted from highest to lowest position."
    )]
    async fn list_roles(
        &self,
        Parameters(params): Parameters<OptionalGuildParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;

        let roles = self
            .discord
            .roles(guild_id)
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let mut compact: Vec<CompactRole> = roles.iter().map(format_role).collect();
        compact.sort_by(|a, b| b.position.cmp(&a.position).then_with(|| a.id.cmp(&b.id)));
        json_result(&compact)
    }

    #[tool(description = "List members of a Discord server with their roles and nicknames.")]
    async fn list_members(
        &self,
        Parameters(params): Parameters<ListMembersParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let limit = params.limit.unwrap_or(100).clamp(1, 1000);

        let mut req = self.discord.guild_members(guild_id).limit(limit);
        if let Some(after_raw) = params.after.as_deref() {
            let after_id =
                parse_id::<UserMarker>(after_raw, "after").map_err(AppError::into_mcp)?;
            req = req.after(after_id);
        }

        let members = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let compact: Vec<_> = members
            .into_iter()
            .map(|m| {
                serde_json::json!({
                    "user_id": format_id(m.user.id),
                    "username": m.user.name,
                    "global_name": m.user.global_name,
                    "nick": m.nick,
                    "bot": m.user.bot,
                    "roles": m.roles.into_iter().map(format_id).collect::<Vec<_>>(),
                })
            })
            .collect();

        json_result(&compact)
    }

    #[tool(description = "Read recent messages from a Discord channel.")]
    async fn read_messages(
        &self,
        Parameters(params): Parameters<ReadMessagesParams>,
    ) -> Result<CallToolResult, McpError> {
        if params.before.is_some() && params.after.is_some() {
            return Err(AppError::InvalidInput(
                "pass only one of `before` or `after`; they are mutually exclusive pagination cursors"
                    .into(),
            )
            .into_mcp());
        }

        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let limit = params.limit.unwrap_or(25).clamp(1, 100);

        let resp = if let Some(before) = params.before.as_deref() {
            let id = parse_id::<MessageMarker>(before, "before").map_err(AppError::into_mcp)?;
            self.discord
                .channel_messages(channel_id)
                .before(id)
                .limit(limit)
                .await
        } else if let Some(after) = params.after.as_deref() {
            let id = parse_id::<MessageMarker>(after, "after").map_err(AppError::into_mcp)?;
            self.discord
                .channel_messages(channel_id)
                .after(id)
                .limit(limit)
                .await
        } else {
            self.discord.channel_messages(channel_id).limit(limit).await
        };

        let messages = resp
            .map_err(|e| format_discord_error(e).into_mcp())?
            .models()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let compact: Vec<_> = messages
            .into_iter()
            .map(|m| {
                serde_json::json!({
                    "id": format_id(m.id),
                    "author_id": format_id(m.author.id),
                    "author": m.author.name,
                    "bot": m.author.bot,
                    "content": m.content,
                    "timestamp": m.timestamp.iso_8601().to_string(),
                    "embeds": m.embeds.len(),
                    "attachments": m.attachments.len(),
                })
            })
            .collect();

        json_result(&compact)
    }

    #[tool(description = "Fetch recent audit log entries for a Discord server.")]
    async fn get_audit_log(
        &self,
        Parameters(params): Parameters<GetAuditLogParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let limit = params.limit.unwrap_or(25).clamp(1, 100);

        let mut req = self.discord.audit_log(guild_id).limit(limit);
        if let Some(uid) = params.user_id.as_deref() {
            let user_id = parse_id::<UserMarker>(uid, "user_id").map_err(AppError::into_mcp)?;
            req = req.user_id(user_id);
        }

        let log = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        let entries: Vec<_> = log
            .entries
            .into_iter()
            .map(|e| {
                serde_json::json!({
                    "id": format_id(e.id),
                    "action_type": format!("{:?}", e.action_type),
                    "user_id": e.user_id.map(format_id),
                    "target_id": e.target_id.map(|id| id.get().to_string()),
                    "reason": e.reason,
                })
            })
            .collect();

        json_result(&entries)
    }

    // --- Channels & Categories ---

    #[tool(
        description = "Create a new channel or category (text, voice, category, announcement, forum, stage)."
    )]
    async fn create_channel(
        &self,
        Parameters(params): Parameters<CreateChannelParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let kind = parse_channel_kind(params.kind.as_deref().unwrap_or("text"))
            .map_err(AppError::into_mcp)?;

        let mut req = self
            .discord
            .create_guild_channel(guild_id, &params.name)
            .kind(kind);

        if let Some(pid) = params.parent_id.as_deref() {
            let parent_id =
                parse_id::<ChannelMarker>(pid, "parent_id").map_err(AppError::into_mcp)?;
            req = req.parent_id(parent_id);
        }
        if let Some(topic) = params.topic.as_deref() {
            req = req.topic(topic);
        }
        if let Some(nsfw) = params.nsfw {
            req = req.nsfw(nsfw);
        }
        if let Some(pos) = params.position {
            req = req.position(pos);
        }
        if let Some(rl) = params.rate_limit_per_user {
            req = req.rate_limit_per_user(rl);
        }
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }

        let ch = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&format_channel_detail(&ch))
    }

    #[tool(description = "Edit an existing channel (partial patch).")]
    async fn edit_channel(
        &self,
        Parameters(params): Parameters<EditChannelParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;

        let mut req = self.discord.update_channel(channel_id);
        if let Some(name) = params.name.as_deref() {
            req = req.name(name);
        }
        if let Some(topic) = params.topic.as_deref() {
            req = req.topic(topic);
        }
        if let Some(pid) = params.parent_id.as_deref() {
            if pid.trim().is_empty() {
                req = req.parent_id(None);
            } else {
                let parent_id =
                    parse_id::<ChannelMarker>(pid, "parent_id").map_err(AppError::into_mcp)?;
                req = req.parent_id(Some(parent_id));
            }
        }
        if let Some(nsfw) = params.nsfw {
            req = req.nsfw(nsfw);
        }
        if let Some(pos) = params.position {
            req = req.position(pos);
        }
        if let Some(rl) = params.rate_limit_per_user {
            req = req.rate_limit_per_user(rl);
        }
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }

        let ch = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&format_channel_detail(&ch))
    }

    #[tool(description = "Batch reposition or reparent multiple channels in a single API call.")]
    async fn move_channels(
        &self,
        Parameters(params): Parameters<MoveChannelsParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;

        let mut positions = Vec::with_capacity(params.moves.len());
        for m in &params.moves {
            let id = parse_id::<ChannelMarker>(&m.channel_id, "channel_id")
                .map_err(AppError::into_mcp)?;
            let parent_id = match m.parent_id.as_deref() {
                Some(raw) if raw.trim().is_empty() => Some(None),
                Some(raw) => Some(Some(
                    parse_id::<ChannelMarker>(raw, "parent_id").map_err(AppError::into_mcp)?,
                )),
                None => None,
            };
            positions.push(Position {
                id,
                lock_permissions: m.lock_permissions.map(Some),
                parent_id,
                position: m.position.map(Some),
            });
        }

        self.discord
            .update_guild_channel_positions(guild_id, &positions)
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?;

        json_result(&serde_json::json!({
            "ok": true,
            "moved": positions.len(),
        }))
    }

    #[tool(
        description = "Set or remove a channel permission overwrite for a role or member using human-readable permission names."
    )]
    async fn set_channel_permissions(
        &self,
        Parameters(params): Parameters<SetChannelPermissionsParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let target_id =
            parse_id::<twilight_model::id::marker::GenericMarker>(&params.target_id, "target_id")
                .map_err(AppError::into_mcp)?;

        let kind = match params.target_type.trim().to_ascii_lowercase().as_str() {
            "role" => PermissionOverwriteType::Role,
            "member" | "user" => PermissionOverwriteType::Member,
            other => {
                return Err(AppError::InvalidInput(format!(
                    "invalid target_type '{other}': expected 'role' or 'member'"
                ))
                .into_mcp());
            }
        };

        if params.remove.unwrap_or(false) {
            let mut req = match kind {
                PermissionOverwriteType::Role => {
                    let role_id = parse_id::<RoleMarker>(&params.target_id, "target_id")
                        .map_err(AppError::into_mcp)?;
                    self.discord
                        .delete_channel_permission(channel_id)
                        .role(role_id)
                }
                PermissionOverwriteType::Member => {
                    let user_id = parse_id::<UserMarker>(&params.target_id, "target_id")
                        .map_err(AppError::into_mcp)?;
                    self.discord
                        .delete_channel_permission(channel_id)
                        .member(user_id)
                }
                _ => {
                    return Err(AppError::InvalidInput("unsupported target_type".into()).into_mcp());
                }
            };
            if let Some(reason) = params.reason.as_deref() {
                req = req.reason(reason);
            }
            req.await.map_err(|e| format_discord_error(e).into_mcp())?;
            return json_result(&serde_json::json!({
                "ok": true,
                "action": "removed",
                "channel_id": format_id(channel_id),
                "target_id": params.target_id,
            }));
        }

        let allow = parse_permissions(params.allow.as_deref().unwrap_or(&[]))
            .map_err(AppError::into_mcp)?;
        let deny =
            parse_permissions(params.deny.as_deref().unwrap_or(&[])).map_err(AppError::into_mcp)?;

        let overwrite = PermissionOverwrite {
            allow: Some(allow),
            deny: Some(deny),
            id: target_id,
            kind,
        };

        let mut req = self
            .discord
            .update_channel_permission(channel_id, &overwrite);
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }
        req.await.map_err(|e| format_discord_error(e).into_mcp())?;

        json_result(&serde_json::json!({
            "ok": true,
            "action": "updated",
            "channel_id": format_id(channel_id),
            "target_id": params.target_id,
            "allow": format_permissions(allow),
            "deny": format_permissions(deny),
        }))
    }

    #[tool(description = "Delete a Discord channel or category.")]
    async fn delete_channel(
        &self,
        Parameters(params): Parameters<DeleteChannelParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let mut req = self.discord.delete_channel(channel_id);
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }
        req.await.map_err(|e| format_discord_error(e).into_mcp())?;

        json_result(&serde_json::json!({
            "ok": true,
            "deleted_channel_id": format_id(channel_id),
        }))
    }

    // --- Roles & Members ---

    #[tool(description = "Create a new role in a Discord server.")]
    async fn create_role(
        &self,
        Parameters(params): Parameters<CreateRoleParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;

        let mut req = self.discord.create_role(guild_id).name(&params.name);
        if let Some(color_hex) = params.color.as_deref() {
            req = req.color(parse_hex_color(color_hex).map_err(AppError::into_mcp)?);
        }
        if let Some(hoist) = params.hoist {
            req = req.hoist(hoist);
        }
        if let Some(mentionable) = params.mentionable {
            req = req.mentionable(mentionable);
        }
        if let Some(perms) = params.permissions.as_deref() {
            req = req.permissions(parse_permissions(perms).map_err(AppError::into_mcp)?);
        }
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }

        let role = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&format_role(&role))
    }

    #[tool(description = "Edit an existing role in a Discord server.")]
    async fn edit_role(
        &self,
        Parameters(params): Parameters<EditRoleParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let role_id =
            parse_id::<RoleMarker>(&params.role_id, "role_id").map_err(AppError::into_mcp)?;

        let mut req = self.discord.update_role(guild_id, role_id);
        if let Some(name) = params.name.as_deref() {
            req = req.name(Some(name));
        }
        if let Some(color_hex) = params.color.as_deref() {
            req = req.color(Some(
                parse_hex_color(color_hex).map_err(AppError::into_mcp)?,
            ));
        }
        if let Some(hoist) = params.hoist {
            req = req.hoist(hoist);
        }
        if let Some(mentionable) = params.mentionable {
            req = req.mentionable(mentionable);
        }
        if let Some(perms) = params.permissions.as_deref() {
            req = req.permissions(parse_permissions(perms).map_err(AppError::into_mcp)?);
        }
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }

        let role = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&format_role(&role))
    }

    #[tool(description = "Delete a role from a Discord server.")]
    async fn delete_role(
        &self,
        Parameters(params): Parameters<DeleteRoleParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let role_id =
            parse_id::<RoleMarker>(&params.role_id, "role_id").map_err(AppError::into_mcp)?;

        let mut req = self.discord.delete_role(guild_id, role_id);
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }
        req.await.map_err(|e| format_discord_error(e).into_mcp())?;

        json_result(&serde_json::json!({
            "ok": true,
            "deleted_role_id": format_id(role_id),
        }))
    }

    #[tool(description = "Add and/or remove multiple roles for a server member in a single call.")]
    async fn manage_member_roles(
        &self,
        Parameters(params): Parameters<ManageMemberRolesParams>,
    ) -> Result<CallToolResult, McpError> {
        let guild_id = self
            .resolve_guild_id(params.guild_id.as_deref())
            .map_err(AppError::into_mcp)?;
        let user_id =
            parse_id::<UserMarker>(&params.user_id, "user_id").map_err(AppError::into_mcp)?;

        // Validate every role ID before any API call so one malformed entry in a
        // batch cannot leave a member with a partially applied role change.
        let add_role_ids = parse_role_ids(params.add_roles.as_deref().unwrap_or(&[]), "add_roles")?;
        let remove_role_ids = parse_role_ids(
            params.remove_roles.as_deref().unwrap_or(&[]),
            "remove_roles",
        )?;

        let mut added = Vec::with_capacity(add_role_ids.len());
        for role_id in add_role_ids {
            let mut req = self
                .discord
                .add_guild_member_role(guild_id, user_id, role_id);
            if let Some(reason) = params.reason.as_deref() {
                req = req.reason(reason);
            }
            req.await.map_err(|e| format_discord_error(e).into_mcp())?;
            added.push(format_id(role_id));
        }

        let mut removed = Vec::with_capacity(remove_role_ids.len());
        for role_id in remove_role_ids {
            let mut req = self
                .discord
                .remove_guild_member_role(guild_id, user_id, role_id);
            if let Some(reason) = params.reason.as_deref() {
                req = req.reason(reason);
            }
            req.await.map_err(|e| format_discord_error(e).into_mcp())?;
            removed.push(format_id(role_id));
        }

        json_result(&serde_json::json!({
            "ok": true,
            "user_id": format_id(user_id),
            "added": added,
            "removed": removed,
        }))
    }

    // --- Messaging & Threads ---

    #[tool(
        description = "Send a message to a Discord channel (plain text, optional embed, optional reply)."
    )]
    async fn send_message(
        &self,
        Parameters(params): Parameters<SendMessageParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;

        if params.content.is_none() && params.embed.is_none() {
            return Err(AppError::InvalidInput(
                "at least one of `content` or `embed` must be provided".into(),
            )
            .into_mcp());
        }

        let embeds = match params.embed {
            Some(e) => vec![build_embed(e).map_err(AppError::into_mcp)?],
            None => Vec::new(),
        };

        let mut req = self.discord.create_message(channel_id);
        if let Some(content) = params.content.as_deref() {
            req = req.content(content);
        }
        if !embeds.is_empty() {
            req = req.embeds(&embeds);
        }
        if let Some(reply_raw) = params.reply_to_message_id.as_deref() {
            let reply_id = parse_id::<MessageMarker>(reply_raw, "reply_to_message_id")
                .map_err(AppError::into_mcp)?;
            req = req.reply(reply_id);
        }

        let msg = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&serde_json::json!({
            "id": format_id(msg.id),
            "channel_id": format_id(msg.channel_id),
            "timestamp": msg.timestamp.iso_8601().to_string(),
        }))
    }

    #[tool(description = "Edit an existing bot message in a Discord channel.")]
    async fn edit_message(
        &self,
        Parameters(params): Parameters<EditMessageParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let message_id = parse_id::<MessageMarker>(&params.message_id, "message_id")
            .map_err(AppError::into_mcp)?;

        let embeds = match params.embed {
            Some(e) => Some(vec![build_embed(e).map_err(AppError::into_mcp)?]),
            None => None,
        };

        let mut req = self.discord.update_message(channel_id, message_id);
        if let Some(content) = params.content.as_deref() {
            req = req.content(Some(content));
        }
        if let Some(ref e) = embeds {
            req = req.embeds(Some(e));
        }

        let msg = req
            .await
            .map_err(|e| format_discord_error(e).into_mcp())?
            .model()
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        json_result(&serde_json::json!({
            "id": format_id(msg.id),
            "channel_id": format_id(msg.channel_id),
            "edited_timestamp": msg.edited_timestamp.map(|t| t.iso_8601().to_string()),
        }))
    }

    #[tool(description = "Delete a message from a Discord channel.")]
    async fn delete_message(
        &self,
        Parameters(params): Parameters<DeleteMessageParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;
        let message_id = parse_id::<MessageMarker>(&params.message_id, "message_id")
            .map_err(AppError::into_mcp)?;

        let mut req = self.discord.delete_message(channel_id, message_id);
        if let Some(reason) = params.reason.as_deref() {
            req = req.reason(reason);
        }
        req.await.map_err(|e| format_discord_error(e).into_mcp())?;

        json_result(&serde_json::json!({
            "ok": true,
            "deleted_message_id": format_id(message_id),
        }))
    }

    #[tool(description = "Create a new thread in a channel (optionally attached to a message).")]
    async fn create_thread(
        &self,
        Parameters(params): Parameters<CreateThreadParams>,
    ) -> Result<CallToolResult, McpError> {
        let channel_id = parse_id::<ChannelMarker>(&params.channel_id, "channel_id")
            .map_err(AppError::into_mcp)?;

        let archive_duration = match params.auto_archive_duration {
            Some(60) => Some(twilight_model::channel::thread::AutoArchiveDuration::Hour),
            Some(1440) => Some(twilight_model::channel::thread::AutoArchiveDuration::Day),
            Some(4320) => Some(twilight_model::channel::thread::AutoArchiveDuration::ThreeDays),
            Some(10080) => Some(twilight_model::channel::thread::AutoArchiveDuration::Week),
            Some(other) => {
                return Err(AppError::InvalidInput(format!(
                    "invalid auto_archive_duration {other}: expected 60, 1440, 4320, or 10080"
                ))
                .into_mcp());
            }
            None => None,
        };

        let ch = if let Some(msg_raw) = params.message_id.as_deref() {
            let message_id =
                parse_id::<MessageMarker>(msg_raw, "message_id").map_err(AppError::into_mcp)?;
            let mut req =
                self.discord
                    .create_thread_from_message(channel_id, message_id, &params.name);
            if let Some(dur) = archive_duration {
                req = req.auto_archive_duration(dur);
            }
            if let Some(reason) = params.reason.as_deref() {
                req = req.reason(reason);
            }
            req.await
                .map_err(|e| format_discord_error(e).into_mcp())?
                .model()
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
        } else {
            let kind = if params.private.unwrap_or(false) {
                ChannelType::PrivateThread
            } else {
                ChannelType::PublicThread
            };
            let mut req = self.discord.create_thread(channel_id, &params.name, kind);
            if let Some(dur) = archive_duration {
                req = req.auto_archive_duration(dur);
            }
            if let Some(reason) = params.reason.as_deref() {
                req = req.reason(reason);
            }
            req.await
                .map_err(|e| format_discord_error(e).into_mcp())?
                .model()
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
        };

        json_result(&format_channel_detail(&ch))
    }
}

#[tool_handler]
impl ServerHandler for DiscordMcpServer {
    fn get_info(&self) -> McpServerConfig {
        McpServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "Lean Discord MCP server. Use `list_guilds` or `get_server_blueprint` first to inspect server structure. All Snowflake IDs are strings, permissions are human-readable names, and colors are #RRGGBB hex strings.",
            )
    }
}
