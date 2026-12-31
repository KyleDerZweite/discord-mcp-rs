use twilight_model::guild::Permissions;

use crate::error::AppError;

/// Accepted non-canonical spellings. Canonical names live once in
/// [`CANONICAL_PERMISSIONS`]; this only covers Discord's older/short aliases so
/// the parse table cannot drift from the format table.
const PERMISSION_ALIASES: &[(&str, Permissions)] = &[
    ("CREATE_INVITE", Permissions::CREATE_INVITE),
    ("USE_SLASH_COMMANDS", Permissions::USE_SLASH_COMMANDS),
];

/// Canonical permission names used when formatting bitflags back to strings.
const CANONICAL_PERMISSIONS: &[(&str, Permissions)] = &[
    ("CREATE_INSTANT_INVITE", Permissions::CREATE_INVITE),
    ("KICK_MEMBERS", Permissions::KICK_MEMBERS),
    ("BAN_MEMBERS", Permissions::BAN_MEMBERS),
    ("ADMINISTRATOR", Permissions::ADMINISTRATOR),
    ("MANAGE_CHANNELS", Permissions::MANAGE_CHANNELS),
    ("MANAGE_GUILD", Permissions::MANAGE_GUILD),
    ("ADD_REACTIONS", Permissions::ADD_REACTIONS),
    ("VIEW_AUDIT_LOG", Permissions::VIEW_AUDIT_LOG),
    ("PRIORITY_SPEAKER", Permissions::PRIORITY_SPEAKER),
    ("STREAM", Permissions::STREAM),
    ("VIEW_CHANNEL", Permissions::VIEW_CHANNEL),
    ("SEND_MESSAGES", Permissions::SEND_MESSAGES),
    ("SEND_TTS_MESSAGES", Permissions::SEND_TTS_MESSAGES),
    ("MANAGE_MESSAGES", Permissions::MANAGE_MESSAGES),
    ("EMBED_LINKS", Permissions::EMBED_LINKS),
    ("ATTACH_FILES", Permissions::ATTACH_FILES),
    ("READ_MESSAGE_HISTORY", Permissions::READ_MESSAGE_HISTORY),
    ("MENTION_EVERYONE", Permissions::MENTION_EVERYONE),
    ("USE_EXTERNAL_EMOJIS", Permissions::USE_EXTERNAL_EMOJIS),
    ("VIEW_GUILD_INSIGHTS", Permissions::VIEW_GUILD_INSIGHTS),
    ("CONNECT", Permissions::CONNECT),
    ("SPEAK", Permissions::SPEAK),
    ("MUTE_MEMBERS", Permissions::MUTE_MEMBERS),
    ("DEAFEN_MEMBERS", Permissions::DEAFEN_MEMBERS),
    ("MOVE_MEMBERS", Permissions::MOVE_MEMBERS),
    ("USE_VAD", Permissions::USE_VAD),
    ("CHANGE_NICKNAME", Permissions::CHANGE_NICKNAME),
    ("MANAGE_NICKNAMES", Permissions::MANAGE_NICKNAMES),
    ("MANAGE_ROLES", Permissions::MANAGE_ROLES),
    ("MANAGE_WEBHOOKS", Permissions::MANAGE_WEBHOOKS),
    (
        "MANAGE_GUILD_EXPRESSIONS",
        Permissions::MANAGE_GUILD_EXPRESSIONS,
    ),
    ("USE_APPLICATION_COMMANDS", Permissions::USE_SLASH_COMMANDS),
    ("REQUEST_TO_SPEAK", Permissions::REQUEST_TO_SPEAK),
    ("MANAGE_EVENTS", Permissions::MANAGE_EVENTS),
    ("MANAGE_THREADS", Permissions::MANAGE_THREADS),
    ("CREATE_PUBLIC_THREADS", Permissions::CREATE_PUBLIC_THREADS),
    (
        "CREATE_PRIVATE_THREADS",
        Permissions::CREATE_PRIVATE_THREADS,
    ),
    ("USE_EXTERNAL_STICKERS", Permissions::USE_EXTERNAL_STICKERS),
    (
        "SEND_MESSAGES_IN_THREADS",
        Permissions::SEND_MESSAGES_IN_THREADS,
    ),
    (
        "USE_EMBEDDED_ACTIVITIES",
        Permissions::USE_EMBEDDED_ACTIVITIES,
    ),
    ("MODERATE_MEMBERS", Permissions::MODERATE_MEMBERS),
    ("USE_SOUNDBOARD", Permissions::USE_SOUNDBOARD),
    ("USE_EXTERNAL_SOUNDS", Permissions::USE_EXTERNAL_SOUNDS),
    ("SEND_VOICE_MESSAGES", Permissions::SEND_VOICE_MESSAGES),
    ("SEND_POLLS", Permissions::SEND_POLLS),
    ("USE_EXTERNAL_APPS", Permissions::USE_EXTERNAL_APPS),
];

/// Resolve one normalized permission name against the canonical table and aliases.
fn lookup_permission(normalized: &str) -> Option<Permissions> {
    CANONICAL_PERMISSIONS
        .iter()
        .find(|(name, _)| *name == normalized)
        .map(|(_, perm)| *perm)
        .or_else(|| {
            PERMISSION_ALIASES
                .iter()
                .find(|(name, _)| *name == normalized)
                .map(|(_, perm)| *perm)
        })
}

/// Parse a list of case-insensitive human-readable permission names into `Permissions`.
/// Returns a helpful error listing all valid names if any entry is unrecognized.
pub fn parse_permissions(names: &[String]) -> Result<Permissions, AppError> {
    let mut flags = Permissions::empty();
    let mut invalid = Vec::new();

    for raw in names {
        let normalized = raw.trim().to_ascii_uppercase().replace(['-', ' '], "_");
        if let Some(perm) = lookup_permission(&normalized) {
            flags |= perm;
        } else {
            invalid.push(raw.clone());
        }
    }

    if !invalid.is_empty() {
        let valid: Vec<&str> = CANONICAL_PERMISSIONS.iter().map(|(k, _)| *k).collect();
        return Err(AppError::InvalidInput(format!(
            "unknown permission(s): {}. Valid permissions: {}",
            invalid.join(", "),
            valid.join(", ")
        )));
    }

    Ok(flags)
}

/// Convert `Permissions` bitflags into a sorted list of human-readable permission names.
pub fn format_permissions(perms: Permissions) -> Vec<String> {
    CANONICAL_PERMISSIONS
        .iter()
        .filter(|(_, flag)| perms.contains(*flag))
        .map(|(name, _)| (*name).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_names_are_unique_and_round_trip() {
        let mut seen = std::collections::HashSet::new();
        for (name, flag) in CANONICAL_PERMISSIONS {
            assert!(seen.insert(*name), "duplicate canonical permission {name}");

            let parsed = parse_permissions(&[(*name).to_owned()])
                .unwrap_or_else(|err| panic!("canonical {name} must parse: {err}"));
            assert!(parsed.contains(*flag), "{name} must set its own bit");
            assert!(
                format_permissions(*flag).iter().any(|n| n == name),
                "formatting {name}'s bit must include {name}"
            );
        }
    }

    #[test]
    fn aliases_resolve_to_the_same_flags() {
        for (alias, flag) in PERMISSION_ALIASES {
            let parsed = parse_permissions(&[(*alias).to_owned()])
                .unwrap_or_else(|err| panic!("alias {alias} must parse: {err}"));
            assert_eq!(parsed, *flag, "alias {alias} maps to the wrong bit");
        }
    }

    #[test]
    fn every_alias_has_a_canonical_spelling() {
        for (alias, flag) in PERMISSION_ALIASES {
            assert!(
                CANONICAL_PERMISSIONS
                    .iter()
                    .any(|(name, canonical_flag)| name != alias && canonical_flag == flag),
                "alias {alias} should share its bit with a distinct canonical name"
            );
        }
    }
}
