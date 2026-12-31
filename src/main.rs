use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use clap::Parser;
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;
use twilight_http::Client as DiscordClient;

use discord_mcp_rs::config::{Cli, Command, ServerConfig, TransportMode};
use discord_mcp_rs::server::DiscordMcpServer;
use discord_mcp_rs::update;

#[tokio::main]
async fn main() -> Result<()> {
    // Strictly log to stderr so stdout remains exclusive to MCP JSON-RPC in stdio mode.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Some(Command::Update { check }) => {
            update::run_update(check).await?;
            return Ok(());
        }
        Some(Command::Serve) | None => {}
    }

    let config = ServerConfig::from_cli(&cli)?;
    let discord = Arc::new(DiscordClient::new(config.discord_token.clone()));

    if config.is_unauthenticated_network_exposure() {
        tracing::warn!(
            bind = %config.bind,
            "streamable-http is reachable from the network without MCP_BEARER_TOKEN; \
             any client that can reach this port can control the bot. Set \
             MCP_BEARER_TOKEN or bind MCP_BIND to 127.0.0.1."
        );
    }

    match config.transport {
        TransportMode::Stdio => run_stdio(discord, config.default_guild_id).await,
        TransportMode::StreamableHttp => run_streamable_http(discord, config).await,
    }
}

async fn run_stdio(
    discord: Arc<DiscordClient>,
    default_guild_id: Option<twilight_model::id::Id<twilight_model::id::marker::GuildMarker>>,
) -> Result<()> {
    tracing::info!("starting discord-mcp-rs on stdio transport");
    let server = DiscordMcpServer::new(discord, default_guild_id);
    let service = server
        .serve(stdio())
        .await
        .context("failed to initialize stdio MCP service")?;
    service.waiting().await?;
    Ok(())
}

async fn run_streamable_http(discord: Arc<DiscordClient>, config: ServerConfig) -> Result<()> {
    let ct = CancellationToken::new();
    let default_guild_id = config.default_guild_id;

    let mut http_config = StreamableHttpServerConfig::default();
    http_config.cancellation_token = ct.child_token();

    let service = StreamableHttpService::new(
        move || {
            Ok(DiscordMcpServer::new(
                Arc::clone(&discord),
                default_guild_id,
            ))
        },
        LocalSessionManager::default().into(),
        http_config,
    );

    let mut router = Router::new().nest_service("/mcp", service);

    if let Some(expected_token) = config.bearer_token {
        let expected = Arc::new(format!("Bearer {expected_token}"));
        router = router.layer(middleware::from_fn(move |req: Request, next: Next| {
            let expected = Arc::clone(&expected);
            async move {
                let authorized = req
                    .headers()
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v == expected.as_str());
                if !authorized {
                    return Response::builder()
                        .status(StatusCode::UNAUTHORIZED)
                        .body(axum::body::Body::from("Unauthorized"))
                        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()));
                }
                next.run(req).await
            }
        }));
    }

    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("failed to bind streamable-http listener on {}", config.bind))?;

    tracing::info!(
        bind = %config.bind,
        "starting discord-mcp-rs on streamable-http transport at /mcp"
    );

    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            ct.cancel();
        })
        .await
        .context("streamable-http server exited with error")?;

    Ok(())
}
