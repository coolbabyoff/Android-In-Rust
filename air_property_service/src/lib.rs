//! AIR property service — Android system property get/set daemon in Rust.
//!
//! This crate implements the AOSP property service in Rust. It stores key-value
//! system properties and serves get/set requests over a socket protocol.
//!
//! The design follows the AOSP property service in `system/core/init/`:
//! - Property names must start with a letter or underscore, then contain only
//!   letters, digits, underscores, or dots, and be at most 31 characters.
//! - Property values are at most 91 characters.
//! - A `Protocol` trait abstracts the socket protocol so the same store can be
//!   tested on host (line protocol) and later served over the real AOSP
//!   binary property protocol on Android.
//!
//! No Android NDK or syscalls are required for host development and testing.

pub mod protocol;
pub mod server;
pub mod store;
pub mod validation;

pub use store::PropertyStore;
pub use validation::{PropertyError, PropertyNameError, PropertyValueError};
pub use validation::{validate_property_name, validate_property_value};
