//! AIR logd — Android system logging daemon in Rust.
//!
//! This crate implements a host-testable subset of the AOSP logd daemon.
//! It stores log entries in per-log-ID ring buffers and serves get/write/clear
//! requests over a socket protocol.
//!
//! The design follows the AOSP logd in `system/logging/logd/`:
//! - Log IDs match AOSP `log_id_t` (MAIN=0, RADIO=1, EVENTS=2, SYSTEM=3,
//!   CRASH=4, SECURITY=5, KERNEL=6).
//! - Each log ID has an independent bounded ring buffer.
//! - A `LogProtocol` trait abstracts the socket protocol so the same store can
//!   be tested on host (line protocol) and later served over the real AOSP
//!   binary protocol (android_log_header_t + payload over datagram socket with
//!   SCM_CREDENTIALS) on Android.
//! - Message payloads are limited to `MAX_LOG_PAYLOAD` (4076 bytes), matching
//!   AOSP LOGGER_ENTRY_MAX_PAYLOAD.
//!
//! No Android NDK or syscalls are required for host development and testing.

pub mod entry;
pub mod protocol;
pub mod server;
pub mod store;
pub mod validation;

pub use entry::{LogEntry, LogId, LogIdError, MAX_LOG_PAYLOAD};
pub use store::LogStore;
pub use validation::{LogError, validate_entry, validate_log_id};
