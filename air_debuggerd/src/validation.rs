//! Crash report validation.
//!
//! Validates PIDs, signal numbers, and dump types before they are stored or
//! processed. Mirrors AOSP debuggerd input validation from `system/core/debuggerd/`.

use crate::entry::DumpType;

/// Error returned when crash report input is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashError {
    /// The crash store's lock is poisoned (a thread panicked while holding it).
    StorePoisoned,
    /// A PID is invalid (must be non-zero).
    InvalidPid(u32),
    /// A signal number is invalid.
    InvalidSignal(i32),
    /// A dump type is invalid.
    InvalidDumpType(u8),
}

impl std::fmt::Display for CrashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CrashError::StorePoisoned => write!(f, "crash store lock is poisoned"),
            CrashError::InvalidPid(p) => write!(f, "invalid PID: {p} (must be non-zero)"),
            CrashError::InvalidSignal(s) => write!(f, "invalid signal number: {s}"),
            CrashError::InvalidDumpType(v) => {
                write!(f, "invalid dump type: {v} (valid range 0..=4)")
            }
        }
    }
}

impl std::error::Error for CrashError {}

/// Validates a process ID.
///
/// Rules:
/// - PID must be non-zero (PID 0 is reserved for the scheduler on Linux).
pub fn validate_pid(pid: u32) -> Result<(), CrashError> {
    if pid == 0 {
        return Err(CrashError::InvalidPid(pid));
    }
    Ok(())
}

/// Validates a Linux signal number.
///
/// Rules:
/// - Signal number must be in the range 1..=64 (Linux supports signals 1-64).
/// - Signal 0 is reserved for existence checks and is not a real signal.
pub fn validate_signal(signal: i32) -> Result<(), CrashError> {
    if !(1..=64).contains(&signal) {
        return Err(CrashError::InvalidSignal(signal));
    }
    Ok(())
}

/// Validates a dump type value.
///
/// Rules:
/// - Value must be in the range 0..=4.
pub fn validate_dump_type(value: u8) -> Result<(), CrashError> {
    if !DumpType::is_valid(value) {
        return Err(CrashError::InvalidDumpType(value));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_pid_valid() {
        assert!(validate_pid(1).is_ok());
        assert!(validate_pid(1234).is_ok());
        assert!(validate_pid(u32::MAX).is_ok());
    }

    #[test]
    fn validate_pid_invalid() {
        assert!(validate_pid(0).is_err());
    }

    #[test]
    fn validate_signal_valid() {
        assert!(validate_signal(1).is_ok());
        assert!(validate_signal(6).is_ok()); // SIGABRT
        assert!(validate_signal(11).is_ok()); // SIGSEGV
        assert!(validate_signal(33).is_ok()); // BIONIC_SIGNAL_DEBUGGER
        assert!(validate_signal(64).is_ok());
    }

    #[test]
    fn validate_signal_invalid() {
        assert!(validate_signal(0).is_err());
        assert!(validate_signal(-1).is_err());
        assert!(validate_signal(65).is_err());
        assert!(validate_signal(100).is_err());
    }

    #[test]
    fn validate_dump_type_valid() {
        assert!(validate_dump_type(0).is_ok());
        assert!(validate_dump_type(2).is_ok());
        assert!(validate_dump_type(4).is_ok());
    }

    #[test]
    fn validate_dump_type_invalid() {
        assert!(validate_dump_type(5).is_err());
        assert!(validate_dump_type(255).is_err());
    }
}
