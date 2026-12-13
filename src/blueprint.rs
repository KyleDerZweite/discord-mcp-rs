use std::collections::HashMap;

use serde::Serialize;
use twilight_model::channel::{Channel, ChannelType};
use twilight_model::guild::Role;

use crate::mappers::color::format_hex_color;
use crate::mappers::permissions::format_permissions;
use crate::mappers::snowflake::format_id;

/// Compact, token-efficient server blueprint returned by `get_server_blueprint`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ServerBlueprint {
    pub guild_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guild_name: Option<String>,
    pub categories: Vec<CategoryNode>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uncategorized: Vec<ChannelSummary>,
    pub roles: Vec<RoleSummary>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CategoryNode {
    pub id: String,
    pub name: String,
    pub position: i32,
    pub channels: Vec<ChannelSummary>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ChannelSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub position: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub nsfw: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RoleSummary {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub color: String,
    #[serde(skip_serializing_if = "is_false")]
    pub hoist: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub managed: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub mentionable: bool,
    pub permissions: Vec<String>,
}

fn is_false(v: &bool) -> bool {
    !*v
}

pub fn channel_type_name(kind: ChannelType) -> &'static str {
    match kind {
        ChannelType::GuildText => "text",
        ChannelType::GuildVoice => "voice",
        ChannelType::GuildCategory => "category",
        ChannelType::GuildAnnouncement => "announcement",
        ChannelType::GuildStageVoice => "stage",
        ChannelType::GuildForum => "forum",
        ChannelType::GuildMedia => "media",
        ChannelType::AnnouncementThread => "announcement_thread",
        ChannelType::PublicThread => "public_thread",
        ChannelType::PrivateThread => "private_thread",
        ChannelType::Private => "dm",
        ChannelType::Group => "group_dm",
        _ => "other",
    }
}

/// Build a sorted, compact `ServerBlueprint` from raw Discord channels and roles.
pub fn build_server_blueprint(
    guild_id: String,
    guild_name: Option<String>,
    channels: &[Channel],
    roles: &[Role],
) -> ServerBlueprint {
    let mut categories: Vec<CategoryNode> = Vec::new();
    let mut category_index: HashMap<String, usize> = HashMap::new();
    let mut children: Vec<(Option<String>, ChannelSummary)> = Vec::new();

    for ch in channels {
        let id = format_id(ch.id);
        let name = ch.name.clone().unwrap_or_default();
        let position = ch.position.unwrap_or(0);

        if ch.kind == ChannelType::GuildCategory {
            categories.push(CategoryNode {
                id,
                name,
                position,
                channels: Vec::new(),
            });
        } else {
            let parent = ch.parent_id.map(format_id);
            let topic = ch
                .topic
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            children.push((
                parent,
                ChannelSummary {
                    id,
                    name,
                    kind: channel_type_name(ch.kind).to_owned(),
                    position,
                    topic,
                    nsfw: ch.nsfw.unwrap_or(false),
                },
            ));
        }
    }

    categories.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));
    for (idx, cat) in categories.iter().enumerate() {
        category_index.insert(cat.id.clone(), idx);
    }

    let mut uncategorized = Vec::new();
    for (parent, summary) in children {
        if let Some(pid) = parent
            && let Some(&idx) = category_index.get(&pid)
        {
            categories[idx].channels.push(summary);
            continue;
        }
        uncategorized.push(summary);
    }

    for cat in &mut categories {
        cat.channels
            .sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));
    }
    uncategorized.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));

    let mut role_summaries: Vec<RoleSummary> = roles
        .iter()
        .map(|r| RoleSummary {
            id: format_id(r.id),
            name: r.name.clone(),
            position: r.position,
            color: format_hex_color(r.colors.primary_color),
            hoist: r.hoist,
            managed: r.managed,
            mentionable: r.mentionable,
            permissions: format_permissions(r.permissions),
        })
        .collect();

    // Roles sorted highest-hierarchy first, then by ID.
    role_summaries.sort_by(|a, b| b.position.cmp(&a.position).then_with(|| a.id.cmp(&b.id)));

    ServerBlueprint {
        guild_id,
        guild_name,
        categories,
        uncategorized,
        roles: role_summaries,
    }
}
