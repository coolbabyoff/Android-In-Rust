//! AIR debuggerd binary entry point.
//!
//! On Android, binds to /dev/socket/tombstoned_crash and serves crash dump
//! requests. On host, this binary is not intended to be run directly; use
//! `cargo test` for host testing instead.

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(target_os = "android")]
    {
        use air_debuggerd::server::{CRASH_SOCKET_PATH, run};
        use std::os::unix::net::UnixListener;

        match UnixListener::bind(CRASH_SOCKET_PATH) {
            Ok(listener) => match run(listener) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("debuggerd: server error: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("debuggerd: failed to bind to {CRASH_SOCKET_PATH}: {e}");
                ExitCode::FAILURE
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        eprintln!("debuggerd: this binary is intended for Android targets only.");
        eprintln!("  Use 'cargo test' for host testing.");
        ExitCode::FAILURE
    }
}
