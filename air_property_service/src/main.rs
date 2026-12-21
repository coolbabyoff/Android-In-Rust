//! AIR property service binary entry point.
//!
//! On Android, binds to /dev/socket/property_service and serves property
//! get/set requests. On host, this binary is not intended to be run directly;
//! use `cargo test` for host testing instead.

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(target_os = "android")]
    {
        use air_property_service::server::{SOCKET_PATH, run};
        use std::os::unix::net::UnixListener;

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
    #[cfg(not(target_os = "android"))]
    {
        eprintln!("property_service: this binary is intended for Android targets only.");
        eprintln!("  Use 'cargo test' for host testing.");
        ExitCode::FAILURE
    }
}
