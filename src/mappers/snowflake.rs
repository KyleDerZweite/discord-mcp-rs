use twilight_model::id::Id;

use crate::error::AppError;

/// Parse a Discord Snowflake string into a typed `Id<T>`.
/// Snowflakes are always represented as strings in MCP inputs/outputs to avoid
/// 64-bit integer precision loss in JSON clients.
pub fn parse_id<T>(raw: &str, field_name: &str) -> Result<Id<T>, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "{field_name} must be a non-empty Discord snowflake string"
        )));
    }
    let value: u64 = trimmed.parse().map_err(|_| {
        AppError::InvalidInput(format!(
            "{field_name} ('{trimmed}') is not a valid Discord snowflake (expected unsigned 64-bit integer string)"
        ))
    })?;
    Id::new_checked(value).ok_or_else(|| {
        AppError::InvalidInput(format!(
            "{field_name} ('{trimmed}') cannot be 0 (Discord snowflakes are non-zero)"
        ))
    })
}

/// Format any typed Discord `Id<T>` as a String.
pub fn format_id<T>(id: Id<T>) -> String {
    id.get().to_string()
}
