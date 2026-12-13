use crate::error::AppError;

/// Parse a hex color string (`#RRGGBB` or `RRGGBB`) into Discord's 24-bit integer format (`0x00RRGGBB`).
pub fn parse_hex_color(raw: &str) -> Result<u32, AppError> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::InvalidInput(format!(
            "invalid hex color '{trimmed}': expected 6-digit hex string like '#5865F2'"
        )));
    }
    u32::from_str_radix(hex, 16)
        .map_err(|_| AppError::InvalidInput(format!("invalid hex color '{trimmed}'")))
}

/// Format Discord's 24-bit integer color (`0x00RRGGBB`) as an uppercase `#RRGGBB` string.
pub fn format_hex_color(color: u32) -> String {
    format!("#{:06X}", color & 0x00FF_FFFF)
}
