use rmcp::ErrorData as McpError;
use thiserror::Error;
use twilight_http::api_error::ApiError;
use twilight_http::error::ErrorType;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("discord API error: {0}")]
    Discord(String),
}

impl AppError {
    pub fn into_mcp(self) -> McpError {
        match self {
            AppError::Config(msg) | AppError::InvalidInput(msg) => {
                McpError::invalid_params(msg, None)
            }
            AppError::Discord(msg) => McpError::internal_error(msg, None),
        }
    }
}

/// Format a `twilight_http::Error` into a concise, actionable message including
/// HTTP status, Discord JSON error code, and remediation hints for common errors.
pub fn format_discord_error(err: twilight_http::Error) -> AppError {
    match err.kind() {
        ErrorType::Response {
            body,
            error,
            status,
        } => {
            let status_code = status.get();
            match error {
                ApiError::General(general) => {
                    let hint = discord_error_hint(general.code);
                    let mut msg = format!(
                        "HTTP {status_code} (Discord code {}): {}",
                        general.code, general.message
                    );
                    if let Some(hint) = hint {
                        msg.push_str(&format!(" | hint: {hint}"));
                    }
                    AppError::Discord(msg)
                }
                ApiError::Ratelimited(rl) => AppError::Discord(format!(
                    "HTTP {status_code} (rate limited): retry after {:.2}s (global: {})",
                    rl.retry_after, rl.global
                )),
                other => {
                    let raw = String::from_utf8_lossy(body);
                    let snippet = if raw.len() > 300 {
                        format!("{}...", &raw[..300])
                    } else {
                        raw.into_owned()
                    };
                    AppError::Discord(format!("HTTP {status_code}: {other} ({snippet})"))
                }
            }
        }
        _ => AppError::Discord(err.to_string()),
    }
}

pub fn discord_error_hint(code: u64) -> Option<&'static str> {
    match code {
        10003 => Some("Unknown channel — verify the channel_id snowflake."),
        10004 => Some(
            "Unknown guild — ensure the bot is invited to this server and guild_id is correct.",
        ),
        10007 => Some("Unknown member — verify the user_id is a member of this guild."),
        10008 => Some("Unknown message — verify channel_id and message_id."),
        10011 => Some("Unknown role — verify the role_id snowflake."),
        50001 => {
            Some("Missing Access — the bot cannot view this resource or lacks channel access.")
        }
        50013 => Some(
            "Missing Permissions — check bot permissions and role hierarchy (the bot's highest role must be above the target role/member).",
        ),
        50035 => Some(
            "Invalid Form Body — one or more field values violated Discord's validation limits.",
        ),
        _ => None,
    }
}
