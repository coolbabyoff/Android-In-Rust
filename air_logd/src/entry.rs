//! Log entry types and log ID definitions.
//!
//! Mirrors AOSP log IDs from `system/core/include/log/log.h`:
//! - LOG_ID_MAIN    = 0  (main application log buffer)
//! - LOG_ID_RADIO   = 1  (radio/modem log buffer)
//! - LOG_ID_EVENTS  = 2  (event log buffer)
//! - LOG_ID_SYSTEM  = 3  (system log buffer)
//! - LOG_ID_CRASH   = 4  (crash log buffer)
//! - LOG_ID_SECURITY= 5  (security log buffer)
//! - LOG_ID_KERNEL  = 6  (kernel log buffer)

use std::fmt;

/// Android log buffer identifiers, matching AOSP `log_id_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum LogId {
    Main = 0,
    Radio = 1,
    Events = 2,
    System = 3,
    Crash = 4,
    Security = 5,
    Kernel = 6,
}

impl LogId {
    /// Returns `true` if the raw value is a valid log ID (0..=6).
    pub fn is_valid(value: u32) -> bool {
        matches!(value, 0..=6)
    }

    /// Returns a human-readable name for the log ID.
    pub fn name(self) -> &'static str {
        match self {
            LogId::Main => "main",
            LogId::Radio => "radio",
            LogId::Events => "events",
            LogId::System => "system",
            LogId::Crash => "crash",
            LogId::Security => "security",
            LogId::Kernel => "kernel",
        }
    }
}

impl TryFrom<u32> for LogId {
    type Error = LogIdError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(LogId::Main),
            1 => Ok(LogId::Radio),
            2 => Ok(LogId::Events),
            3 => Ok(LogId::System),
            4 => Ok(LogId::Crash),
            5 => Ok(LogId::Security),
            6 => Ok(LogId::Kernel),
            _ => Err(LogIdError::Invalid(value)),
        }
    }
}

impl fmt::Display for LogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Error returned when a log ID value is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogIdError {
    Invalid(u32),
}

impl fmt::Display for LogIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogIdError::Invalid(v) => write!(f, "invalid log ID: {v} (valid range 0..=6)"),
        }
    }
}

impl std::error::Error for LogIdError {}

/// Maximum payload size for a log entry, mirroring AOSP LOGGER_ENTRY_MAX_PAYLOAD (4076).
pub const MAX_LOG_PAYLOAD: usize = 4076;

/// A single log entry stored in the log buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Log buffer identifier.
    pub log_id: LogId,
    /// Monotonic timestamp in nanoseconds since boot (AOSP uses nanoseconds).
    pub realtime: u64,
    /// Client user ID (from SCM_CREDENTIALS on Android).
    pub uid: u32,
    /// Client process ID.
    pub pid: u32,
    /// Client thread ID.
    pub tid: u32,
    /// Log message payload.
    pub message: String,
}

impl LogEntry {
    /// Creates a new log entry.
    pub fn new(
        log_id: LogId,
        realtime: u64,
        uid: u32,
        pid: u32,
        tid: u32,
        message: String,
    ) -> Self {
        Self {
            log_id,
            realtime,
            uid,
            pid,
            tid,
            message,
        }
    }

    /// Returns `true` if the message payload exceeds the maximum allowed size.
    pub fn message_too_long(&self) -> bool {
        self.message.len() > MAX_LOG_PAYLOAD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_id_try_from() {
        assert_eq!(LogId::try_from(0), Ok(LogId::Main));
        assert_eq!(LogId::try_from(1), Ok(LogId::Radio));
        assert_eq!(LogId::try_from(2), Ok(LogId::Events));
        assert_eq!(LogId::try_from(3), Ok(LogId::System));
        assert_eq!(LogId::try_from(4), Ok(LogId::Crash));
        assert_eq!(LogId::try_from(5), Ok(LogId::Security));
        assert_eq!(LogId::try_from(6), Ok(LogId::Kernel));
        assert!(LogId::try_from(7).is_err());
        assert!(LogId::try_from(100).is_err());
    }

    #[test]
    fn log_id_is_valid() {
        assert!(LogId::is_valid(0));
        assert!(LogId::is_valid(6));
        assert!(!LogId::is_valid(7));
        assert!(!LogId::is_valid(255));
    }

    #[test]
    fn log_id_name() {
        assert_eq!(LogId::Main.name(), "main");
        assert_eq!(LogId::Kernel.name(), "kernel");
        assert_eq!(LogId::Security.name(), "security");
    }

    #[test]
    fn log_entry_new() {
        let entry = LogEntry::new(
            LogId::Main,
            12345,
            1000,
            1234,
            1234,
            "test message".to_string(),
        );
        assert_eq!(entry.log_id, LogId::Main);
        assert_eq!(entry.realtime, 12345);
        assert_eq!(entry.uid, 1000);
        assert_eq!(entry.pid, 1234);
        assert_eq!(entry.tid, 1234);
        assert_eq!(entry.message, "test message");
        assert!(!entry.message_too_long());
    }

    #[test]
    fn log_entry_message_too_long() {
        let long_msg = "x".repeat(MAX_LOG_PAYLOAD + 1);
        let entry = LogEntry::new(LogId::Main, 0, 0, 0, 0, long_msg);
        assert!(entry.message_too_long());

        let ok_msg = "x".repeat(MAX_LOG_PAYLOAD);
        let entry = LogEntry::new(LogId::Main, 0, 0, 0, 0, ok_msg);
        assert!(!entry.message_too_long());
    }
}
