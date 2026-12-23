//! AIR debuggerd — Android native crash dumping daemon in Rust.
//!
//! This crate implements a host-testable subset of the AOSP debuggerd / tombstoned
//! crash dumping subsystem. It stores crash reports and serves dump/status/clear
//! requests over a socket protocol.
//!
//! The design follows the AOSP debuggerd in `system/core/debuggerd/`:
//! - Dump types match AOSP `DebuggerdDumpType` (NativeBacktrace, Tombstone,
//!   JavaBacktrace, AnyIntercept, TombstoneProto).
//! - Crash reports are stored per-PID in an in-memory store.
//! - A `CrashProtocol` trait abstracts the socket protocol so the same store can
//!   be tested on host (line protocol) and later served over the real AOSP binary
//!   `TombstonedCrashPacket` protocol (seqpacket socket with SCM_RIGHTS fd passing)
//!   on Android.
//! - No Android NDK or syscalls are required for host development and testing.
//!
//! Android-specific functionality (signal handling, ptrace, /proc inspection,
//! tombstone file writing to /data/tombstones) is intentionally excluded from this
//! milestone and will be added behind cfg(target_os = "android") in a later
//! milestone.

pub mod entry;
pub mod protocol;
pub mod server;
pub mod store;
pub mod validation;

pub use entry::{CrashReport, DumpType, SignalInfo, ThreadInfo};
pub use store::CrashStore;
pub use validation::{CrashError, validate_dump_type, validate_pid, validate_signal};
