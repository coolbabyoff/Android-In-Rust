//! Log entry validation.
//!
//! Mirrors AOSP logd validation logic from `system/logging/logd/`:
//! - Log IDs must be in the valid range (0..=6).
//! - Message payloads must not exceed LOGGER_ENTRY_MAX_PAYLOAD (4076 bytes).

use crate::entry::{LogId, MAX_LOG_PAYLOAD};

/// Error returned when a log entry or log ID is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogError {
    /// The log store's lock is poisoned (a thread panicked while holding it).
    StorePoisoned,
    /// A log ID is invalid.
    InvalidLogId(u32),
    /// A log message payload is too long.
    MessageTooLong { len: usize, max: usize },
    /// A log buffer size is too large.
    BufferSizeTooLarge { requested: usize, max: usize },
}

impl std::fmt::Display for LogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogError::StorePoisoned => write!(f, "log store lock is poisoned"),
            LogError::InvalidLogId(v) => write!(f, "invalid log ID: {v} (valid range 0..=6)"),
            LogError::MessageTooLong { len, max } => {
                write!(f, "log message is {len} bytes, max {max}")
            }
            LogError::BufferSizeTooLarge { requested, max } => {
                write!(f, "log buffer size {requested} exceeds max {max}")
            }
        }
    }
}

impl std::error::Error for LogError {}

/// Validates a raw log ID value against AOSP semantics.
///
/// Rules:
/// - Value must be in the range 0..=6.
pub fn validate_log_id(value: u32) -> Result<(), LogError> {
    if !LogId::is_valid(value) {
        return Err(LogError::InvalidLogId(value));
    }
    Ok(())
}

/// Validates a log entry before it is stored.
///
/// Rules:
/// - Log ID must be valid (0..=6).
/// - Message payload must not exceed `MAX_LOG_PAYLOAD` (4076 bytes).
pub fn validate_entry(entry: &crate::entry::LogEntry) -> Result<(), LogError> {
    validate_log_id(entry.log_id as u32)?;
    if entry.message_too_long() {
        return Err(LogError::MessageTooLong {
            len: entry.message.len(),
            max: MAX_LOG_PAYLOAD,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::LogEntry;

    #[test]
    fn validate_log_id_valid() {
        assert!(validate_log_id(0).is_ok());
        assert!(validate_log_id(3).is_ok());
        assert!(validate_log_id(6).is_ok());
    }

    #[test]
    fn validate_log_id_invalid() {
        assert!(validate_log_id(7).is_err());
        assert!(validate_log_id(100).is_err());
        assert!(validate_log_id(u32::MAX).is_err());
    }

    #[test]
    fn validate_entry_valid() {
        let entry = LogEntry::new(LogId::Main, 100, 1000, 1234, 1234, "hello".to_string());
        assert!(validate_entry(&entry).is_ok());
    }

    #[test]
    fn validate_entry_message_too_long() {
        let entry = LogEntry::new(LogId::Main, 0, 0, 0, 0, "x".repeat(MAX_LOG_PAYLOAD + 1));
        assert!(validate_entry(&entry).is_err());
    }

    #[test]
    fn validate_entry_empty_message_ok() {
        let entry = LogEntry::new(LogId::Events, 0, 0, 0, 0, String::new());
        assert!(validate_entry(&entry).is_ok());
    }
}
