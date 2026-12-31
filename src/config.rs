use std::net::SocketAddr;

use clap::{Parser, Subcommand, ValueEnum};
use twilight_model::id::{Id, marker::GuildMarker};

use crate::error::AppError;
use crate::mappers::snowflake::parse_id;

/// Lean, token-efficient Discord MCP server for AI agents.
#[derive(Debug, Parser)]
#[command(name = "discord-mcp-rs", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Discord bot token (required for running the server).
    #[arg(long, env = "DISCORD_TOKEN", global = true, hide_env_values = true)]
    pub discord_token: Option<String>,

    /// Optional default guild ID used when a tool call omits `guild_id`.
    #[arg(long, env = "DISCORD_DEFAULT_GUILD_ID", global = true)]
    pub default_guild_id: Option<String>,

    /// MCP transport mode.
    #[arg(long, env = "MCP_TRANSPORT", value_enum, default_value_t = TransportMode::Stdio, global = true)]
    pub transport: TransportMode,

    /// Bind address for `streamable-http` transport.
    #[arg(
        long,
        env = "MCP_BIND",
        default_value = "127.0.0.1:8080",
        global = true
    )]
    pub bind: SocketAddr,

    /// Optional Bearer token required on `streamable-http` requests.
    #[arg(long, env = "MCP_BEARER_TOKEN", global = true, hide_env_values = true)]
    pub bearer_token: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the MCP server (default if no subcommand is given).
    Serve,
    /// Self-update the binary from the latest GitHub Release.
    Update {
        /// Check for a newer version without installing it.
        #[arg(long)]
        check: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TransportMode {
    /// Standard input/output (for local agents and IDEs). Logs go strictly to stderr.
    Stdio,
    /// Streamable HTTP server (for remote/server deployments).
    StreamableHttp,
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub discord_token: String,
    pub default_guild_id: Option<Id<GuildMarker>>,
    pub transport: TransportMode,
    pub bind: SocketAddr,
    pub bearer_token: Option<String>,
}

impl ServerConfig {
    pub fn from_cli(cli: &Cli) -> Result<Self, AppError> {
        let discord_token = cli
            .discord_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Config(
                    "DISCORD_TOKEN is required (set DISCORD_TOKEN or pass --discord-token)".into(),
                )
            })?
            .to_owned();

        let default_guild_id = match cli
            .default_guild_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(parse_id::<GuildMarker>(raw, "DISCORD_DEFAULT_GUILD_ID")?),
            None => None,
        };

        let bearer_token = cli
            .bearer_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        Ok(Self {
            discord_token,
            default_guild_id,
            transport: cli.transport,
            bind: cli.bind,
            bearer_token,
        })
    }

    /// True when the HTTP transport listens on a non-loopback address without
    /// any bearer authentication. Such a deployment lets every host that can
    /// reach the port drive the bot, so callers should warn loudly.
    pub fn is_unauthenticated_network_exposure(&self) -> bool {
        self.transport == TransportMode::StreamableHttp
            && self.bearer_token.is_none()
            && !self.bind.ip().is_loopback()
    }
}
