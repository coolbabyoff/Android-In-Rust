//! Crash report data structures.
//!
//! Mirrors AOSP types from `system/core/debuggerd/`:
//! - `common/include/dump_type.h` — `DebuggerdDumpType` enum
//! - `protocol.h` — `DumpRequest`, `TombstonedCrashPacket`, `CrashInfo`
//! - `libdebuggerd/include/libdebuggerd/types.h` — `ThreadInfo`, `ProcessInfo`

use std::fmt;

/// Android crash dump types, matching AOSP `DebuggerdDumpType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DumpType {
    NativeBacktrace = 0,
    Tombstone = 1,
    JavaBacktrace = 2,
    AnyIntercept = 3,
    TombstoneProto = 4,
}

impl DumpType {
    /// Returns `true` if the raw value is a valid dump type (0..=4).
    pub fn is_valid(value: u8) -> bool {
        matches!(value, 0..=4)
    }

    /// Returns a human-readable name for the dump type.
    pub fn name(self) -> &'static str {
        match self {
            DumpType::NativeBacktrace => "native_backtrace",
            DumpType::Tombstone => "tombstone",
            DumpType::JavaBacktrace => "java_backtrace",
            DumpType::AnyIntercept => "any_intercept",
            DumpType::TombstoneProto => "tombstone_proto",
        }
    }
}

impl TryFrom<u8> for DumpType {
    type Error = DumpTypeError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DumpType::NativeBacktrace),
            1 => Ok(DumpType::Tombstone),
            2 => Ok(DumpType::JavaBacktrace),
            3 => Ok(DumpType::AnyIntercept),
            4 => Ok(DumpType::TombstoneProto),
            _ => Err(DumpTypeError::Invalid(value)),
        }
    }
}

impl fmt::Display for DumpType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl fmt::Display for DumpTypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DumpTypeError::Invalid(v) => write!(f, "invalid dump type: {v} (valid range 0..=4)"),
        }
    }
}

impl std::error::Error for DumpTypeError {}

/// Error returned when a dump type value is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DumpTypeError {
    Invalid(u8),
}

/// Information about the signal that triggered a crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalInfo {
    /// Signal number (e.g. SIGSEGV=11, SIGABRT=6).
    pub signo: i32,
    /// Signal code (e.g. SEGV_MAPERR=1, SI_USER=0).
    pub si_code: i32,
    /// Fault address, if applicable (e.g. for SIGSEGV).
    pub si_addr: Option<usize>,
    /// Sending process ID.
    pub si_pid: u32,
    /// Sending user ID.
    pub si_uid: u32,
}

impl SignalInfo {
    /// Creates a new `SignalInfo`.
    pub fn new(signo: i32, si_code: i32, si_addr: Option<usize>, si_pid: u32, si_uid: u32) -> Self {
        Self {
            signo,
            si_code,
            si_addr,
            si_pid,
            si_uid,
        }
    }

    /// Returns the signal name for common signals, or "unknown".
    pub fn signame(&self) -> &'static str {
        match self.signo {
            1 => "SIGHUP",
            2 => "SIGINT",
            3 => "SIGQUIT",
            4 => "SIGILL",
            5 => "SIGTRAP",
            6 => "SIGABRT",
            7 => "SIGBUS",
            8 => "SIGFPE",
            9 => "SIGKILL",
            11 => "SIGSEGV",
            13 => "SIGPIPE",
            14 => "SIGALRM",
            15 => "SIGTERM",
            31 => "SIGSYS",
            33 => "SIGDEBUG", // BIONIC_SIGNAL_DEBUGGER on Android
            _ => "unknown",
        }
    }
}

/// Information about a crashing thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadInfo {
    /// Thread ID.
    pub tid: u32,
    /// Thread name (from /proc/self/comm on Android).
    pub thread_name: Option<String>,
    /// Process ID the thread belongs to.
    pub pid: u32,
    /// User ID of the process.
    pub uid: u32,
    /// Command line of the process.
    pub command_line: Vec<String>,
    /// SELinux label of the process.
    pub selinux_label: Option<String>,
}

impl ThreadInfo {
    /// Creates a new `ThreadInfo`.
    pub fn new(tid: u32, pid: u32, uid: u32) -> Self {
        Self {
            tid,
            thread_name: None,
            pid,
            uid,
            command_line: Vec::new(),
            selinux_label: None,
        }
    }
}

/// A single crash report stored in the crash store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReport {
    /// Target process ID.
    pub pid: u32,
    /// Crashing thread ID.
    pub tid: u32,
    /// Type of dump requested.
    pub dump_type: DumpType,
    /// Monotonic timestamp in nanoseconds since boot.
    pub timestamp: u64,
    /// Signal that triggered the crash, if any.
    pub signal: Option<SignalInfo>,
    /// Process name, if known.
    pub process_name: Option<String>,
    /// Path where the tombstone was written (Android only; None on host).
    pub tombstone_path: Option<String>,
}

impl CrashReport {
    /// Creates a new crash report.
    pub fn new(
        pid: u32,
        tid: u32,
        dump_type: DumpType,
        timestamp: u64,
        signal: Option<SignalInfo>,
    ) -> Self {
        Self {
            pid,
            tid,
            dump_type,
            timestamp,
            signal,
            process_name: None,
            tombstone_path: None,
        }
    }

    /// Returns a one-line summary of the crash report.
    pub fn summary(&self) -> String {
        let signal_part = match &self.signal {
            Some(sig) => format!(" signal={} ({})", sig.signo, sig.signame()),
            None => String::new(),
        };
        format!(
            "pid={} tid={} type={} ts={}{}",
            self.pid, self.tid, self.dump_type, self.timestamp, signal_part
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_type_try_from() {
        assert_eq!(DumpType::try_from(0), Ok(DumpType::NativeBacktrace));
        assert_eq!(DumpType::try_from(1), Ok(DumpType::Tombstone));
        assert_eq!(DumpType::try_from(2), Ok(DumpType::JavaBacktrace));
        assert_eq!(DumpType::try_from(3), Ok(DumpType::AnyIntercept));
        assert_eq!(DumpType::try_from(4), Ok(DumpType::TombstoneProto));
        assert!(DumpType::try_from(5).is_err());
        assert!(DumpType::try_from(255).is_err());
    }

    #[test]
    fn dump_type_is_valid() {
        assert!(DumpType::is_valid(0));
        assert!(DumpType::is_valid(4));
        assert!(!DumpType::is_valid(5));
        assert!(!DumpType::is_valid(255));
    }

    #[test]
    fn dump_type_name() {
        assert_eq!(DumpType::NativeBacktrace.name(), "native_backtrace");
        assert_eq!(DumpType::Tombstone.name(), "tombstone");
        assert_eq!(DumpType::JavaBacktrace.name(), "java_backtrace");
        assert_eq!(DumpType::TombstoneProto.name(), "tombstone_proto");
    }

    #[test]
    fn crash_report_new() {
        let signal = Some(SignalInfo::new(11, 1, Some(0xdeadbeef), 0, 0));
        let report = CrashReport::new(1234, 1234, DumpType::Tombstone, 5000, signal.clone());

        assert_eq!(report.pid, 1234);
        assert_eq!(report.tid, 1234);
        assert_eq!(report.dump_type, DumpType::Tombstone);
        assert_eq!(report.timestamp, 5000);
        assert_eq!(report.signal, signal);
        assert!(report.process_name.is_none());
        assert!(report.tombstone_path.is_none());
    }

    #[test]
    fn crash_report_summary() {
        let report = CrashReport::new(1234, 1234, DumpType::NativeBacktrace, 1000, None);
        let summary = report.summary();
        assert!(summary.contains("pid=1234"));
        assert!(summary.contains("tid=1234"));
        assert!(summary.contains("type=native_backtrace"));
        assert!(summary.contains("ts=1000"));

        let signal = Some(SignalInfo::new(11, 1, None, 0, 0));
        let report = CrashReport::new(1234, 1234, DumpType::Tombstone, 2000, signal);
        let summary = report.summary();
        assert!(summary.contains("signal=11"));
        assert!(summary.contains("(SIGSEGV)"));
    }

    #[test]
    fn signal_info_signame() {
        assert_eq!(SignalInfo::new(11, 1, None, 0, 0).signame(), "SIGSEGV");
        assert_eq!(SignalInfo::new(6, 0, None, 0, 0).signame(), "SIGABRT");
        assert_eq!(SignalInfo::new(33, 0, None, 0, 0).signame(), "SIGDEBUG");
        assert_eq!(SignalInfo::new(99, 0, None, 0, 0).signame(), "unknown");
    }

    #[test]
    fn thread_info_new() {
        let info = ThreadInfo::new(5678, 1234, 1000);
        assert_eq!(info.tid, 5678);
        assert_eq!(info.pid, 1234);
        assert_eq!(info.uid, 1000);
        assert!(info.thread_name.is_none());
        assert!(info.command_line.is_empty());
        assert!(info.selinux_label.is_none());
    }
}
