use std::net::SocketAddr;

use discord_mcp_rs::blueprint::build_server_blueprint;
use discord_mcp_rs::config::{ServerConfig, TransportMode};
use discord_mcp_rs::mappers::color::{format_hex_color, parse_hex_color};
use discord_mcp_rs::mappers::permissions::{format_permissions, parse_permissions};
use discord_mcp_rs::mappers::snowflake::{format_id, parse_id};
use twilight_model::channel::{Channel, ChannelType};
use twilight_model::guild::{Permissions, Role};
use twilight_model::id::marker::{ChannelMarker, GuildMarker};

#[test]
fn snowflake_parsing_and_formatting() {
    let id = parse_id::<GuildMarker>("1234567890123456789", "guild_id").expect("valid snowflake");
    assert_eq!(format_id(id), "1234567890123456789");

    // Trims surrounding whitespace
    let trimmed = parse_id::<ChannelMarker>("  987654321098765432  ", "channel_id")
        .expect("trimmed snowflake");
    assert_eq!(format_id(trimmed), "987654321098765432");

    // Rejects zero, empty, and non-numeric values
    assert!(parse_id::<GuildMarker>("0", "guild_id").is_err());
    assert!(parse_id::<GuildMarker>("", "guild_id").is_err());
    assert!(parse_id::<GuildMarker>("not-a-snowflake", "guild_id").is_err());
    assert!(parse_id::<GuildMarker>("-12345", "guild_id").is_err());
}

#[test]
fn hex_color_parsing_and_formatting() {
    assert_eq!(parse_hex_color("#5865F2").expect("valid hex"), 0x5865F2);
    assert_eq!(parse_hex_color("5865f2").expect("without hash"), 0x5865F2);
    assert_eq!(parse_hex_color(" #000000 ").expect("black"), 0x000000);
    assert_eq!(format_hex_color(0x5865F2), "#5865F2");
    assert_eq!(format_hex_color(0x0000FF), "#0000FF");
    assert_eq!(format_hex_color(0), "#000000");

    assert!(parse_hex_color("#FFF").is_err());
    assert!(parse_hex_color("#GGGGGG").is_err());
    assert!(parse_hex_color("").is_err());
}

#[test]
fn permission_mapper_case_insensitive_and_helpful_errors() {
    let perms = parse_permissions(&[
        "view_channel".into(),
        "SEND_MESSAGES".into(),
        "manage-channels".into(),
        "Read Message History".into(),
    ])
    .expect("valid permissions");

    assert!(perms.contains(Permissions::VIEW_CHANNEL));
    assert!(perms.contains(Permissions::SEND_MESSAGES));
    assert!(perms.contains(Permissions::MANAGE_CHANNELS));
    assert!(perms.contains(Permissions::READ_MESSAGE_HISTORY));

    let formatted = format_permissions(perms);
    assert_eq!(
        formatted,
        vec![
            "MANAGE_CHANNELS",
            "VIEW_CHANNEL",
            "SEND_MESSAGES",
            "READ_MESSAGE_HISTORY",
        ]
    );

    let err = parse_permissions(&["VIEW_CHANNEL".into(), "SEND_MESAGES".into()])
        .expect_err("typo should fail");
    let msg = err.to_string();
    assert!(msg.contains("SEND_MESAGES"));
    assert!(msg.contains("Valid permissions:"));
    assert!(msg.contains("ADMINISTRATOR"));
}

fn make_channel(
    id: u64,
    name: &str,
    kind: ChannelType,
    position: i32,
    parent_id: Option<u64>,
) -> Channel {
    let mut json = serde_json::json!({
        "id": id.to_string(),
        "type": u8::from(kind),
        "name": name,
        "position": position,
    });
    if let Some(pid) = parent_id {
        json["parent_id"] = serde_json::json!(pid.to_string());
    }
    serde_json::from_value(json).expect("valid channel json")
}

fn make_role(id: u64, name: &str, position: i64, color: u32, perms: Permissions) -> Role {
    let json = serde_json::json!({
        "id": id.to_string(),
        "name": name,
        "color": color,
        "colors": { "primary_color": color },
        "hoist": false,
        "position": position,
        "permissions": perms.bits().to_string(),
        "managed": false,
        "mentionable": false,
        "flags": 0
    });
    serde_json::from_value(json).expect("valid role json")
}

#[test]
fn server_blueprint_builds_sorted_tree() {
    let channels = vec![
        make_channel(200, "Voice", ChannelType::GuildCategory, 2, None),
        make_channel(100, "General", ChannelType::GuildCategory, 1, None),
        make_channel(102, "off-topic", ChannelType::GuildText, 2, Some(100)),
        make_channel(101, "welcome", ChannelType::GuildText, 1, Some(100)),
        make_channel(201, "Lounge", ChannelType::GuildVoice, 1, Some(200)),
        make_channel(50, "announcements", ChannelType::GuildAnnouncement, 0, None),
    ];

    let roles = vec![
        make_role(1, "@everyone", 0, 0x000000, Permissions::VIEW_CHANNEL),
        make_role(3, "Admin", 10, 0xE06C43, Permissions::ADMINISTRATOR),
        make_role(2, "Mod", 5, 0x5865F2, Permissions::MANAGE_MESSAGES),
    ];

    let bp = build_server_blueprint("999".into(), Some("Test Guild".into()), &channels, &roles);

    assert_eq!(bp.guild_id, "999");
    assert_eq!(bp.guild_name.as_deref(), Some("Test Guild"));

    // Categories sorted by position
    assert_eq!(bp.categories.len(), 2);
    assert_eq!(bp.categories[0].name, "General");
    assert_eq!(bp.categories[1].name, "Voice");

    // Channels inside "General" sorted by position
    let general_names: Vec<&str> = bp.categories[0]
        .channels
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(general_names, vec!["welcome", "off-topic"]);

    // Uncategorized channels preserved
    assert_eq!(bp.uncategorized.len(), 1);
    assert_eq!(bp.uncategorized[0].name, "announcements");
    assert_eq!(bp.uncategorized[0].kind, "announcement");

    // Roles sorted highest position first with hex colors & human-readable permissions
    let role_names: Vec<&str> = bp.roles.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(role_names, vec!["Admin", "Mod", "@everyone"]);
    assert_eq!(bp.roles[0].color, "#E06C43");
    assert_eq!(bp.roles[0].permissions, vec!["ADMINISTRATOR"]);
}

fn test_config(bind: &str, transport: TransportMode, token: Option<&str>) -> ServerConfig {
    ServerConfig {
        discord_token: "test-token".to_owned(),
        default_guild_id: None,
        transport,
        bind: bind.parse::<SocketAddr>().expect("valid socket address"),
        bearer_token: token.map(str::to_owned),
    }
}

#[test]
fn unauthenticated_network_exposure_detection() {
    let exposed = test_config("0.0.0.0:8080", TransportMode::StreamableHttp, None);
    assert!(exposed.is_unauthenticated_network_exposure());

    let loopback = test_config("127.0.0.1:8080", TransportMode::StreamableHttp, None);
    assert!(!loopback.is_unauthenticated_network_exposure());

    let authenticated = test_config(
        "0.0.0.0:8080",
        TransportMode::StreamableHttp,
        Some("secret"),
    );
    assert!(!authenticated.is_unauthenticated_network_exposure());

    let stdio = test_config("0.0.0.0:8080", TransportMode::Stdio, None);
    assert!(!stdio.is_unauthenticated_network_exposure());

    let ipv6_loopback = test_config("[::1]:8080", TransportMode::StreamableHttp, None);
    assert!(!ipv6_loopback.is_unauthenticated_network_exposure());
}
