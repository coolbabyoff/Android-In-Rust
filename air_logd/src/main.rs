//! AIR logd binary entry point.
//!
//! On Android, binds to /dev/socket/logd (control), /dev/socket/logdr (read),
//! and /dev/socket/logdw (write) and serves logging requests. On host, this
//! binary is not intended to be run directly; use `cargo test` for host
//! testing instead.

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(target_os = "android")]
    {
        use air_logd::server::{SOCKET_PATH, run};
        use std::os::unix::net::UnixListener;

        match UnixListener::bind(SOCKET_PATH) {
            Ok(listener) => match run(listener) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("logd: server error: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("logd: failed to bind to {SOCKET_PATH}: {e}");
                ExitCode::FAILURE
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        eprintln!("logd: this binary is intended for Android targets only.");
        eprintln!("  Use 'cargo test' for host testing.");
        ExitCode::FAILURE
    }
}
