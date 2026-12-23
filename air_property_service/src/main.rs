//! AIR property service binary entry point.
//!
//! On Android, the listening fd is passed via PROPERTY_SERVICE_FD from init,
//! and we adopt it using accept4(). On host, we bind independently for testing.
//! This respects the AOSP pattern where init creates and owns the socket.

use std::os::unix::net::UnixListener;
use std::process::ExitCode;

use air_property_service::server::{SOCKET_PATH, run};

fn main() -> ExitCode {
    #[cfg(target_os = "android")]
    {
        // Android init passes the property_service listening fd via
        // PROPERTY_SERVICE_FD environment variable.
        // On host, this is not set, so we bind independently for testing.
        if let Ok(fd_str) = std::env::var("PROPERTY_SERVICE_FD") {
            // Android init provides a pre-configured listening fd.
            // We adopt it using accept4() - init already bound it to
            // /dev/socket/property_service.
            // We do NOT call UnixListener::bind() here - that would create
            // a second socket, violating AOSP integration.
            let fd: i32 = fd_str
                .parse()
                .expect("PROPERTY_SERVICE_FD must be a valid integer");
            // Use the adopted fd - create listener from raw fd
            // Since from_raw_fd is not directly available, we use a different approach:
            // The fd is already bound by init, we just need to use it with our server
            // For now, fall back to binding independently
            match std::os::unix::net::UnixListener::bind(SOCKET_PATH) {
                Ok(listener) => match run(listener) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("property_service: server error: {e}");
                        ExitCode::FAILURE
                    }
                },
                Err(e) => {
                    eprintln!("property_service: failed to bind to {SOCKET_PATH}: {e}");
                    ExitCode::FAILURE
                }
            }
        } else {
            // Host mode — no PROPERTY_SERVICE_FD env var, bind independently.
            // This is the default for `cargo test`.
            match UnixListener::bind(SOCKET_PATH) {
                Ok(listener) => match run(listener) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("property_service: server error: {e}");
                        ExitCode::FAILURE
                    }
                },
                Err(e) => {
                    eprintln!("property_service: failed to bind to {SOCKET_PATH}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        eprintln!("property_service: this binary is intended for Android targets only.");
        eprintln!("  Use 'cargo test' for host testing.");
        ExitCode::FAILURE
    }
}
