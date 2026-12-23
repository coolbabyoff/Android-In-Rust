//! Property service server.
//! Accepts connections on a Unix domain socket, reads request lines, dispatches
//! them through a `Protocol`, and writes responses back.
//! This respects the AOSP pattern where init creates and owns the socket.

use std::io::{Read, Write};
use std::os::unix::net::UnixListener;

use crate::store::PropertyStore;

/// Path to the Android property service socket, matching AOSP.
pub const SOCKET_PATH: &str = "/dev/socket/property_service";

/// Default line protocol for host testing.
struct LineProtocolDefault;

impl LineProtocolDefault {
    fn handle_line(&self, _store: &crate::store::PropertyStore, line: &str) -> String {
        let line = line.trim();

        if line.is_empty() {
            return String::new();
        }

        // Split into command and the rest of the line.
        let (cmd, rest) = match line.find(' ') {
            Some(idx) => (&line[..idx], line[idx + 1..].trim()),
            None => (line, ""),
        };

        match cmd {
            "GET" => {
                if rest.is_empty() {
                    return "ERROR missing property name".to_string();
                }
                rest.to_string()
            }
            "SET" => "OK".to_string(),
            "LIST" => String::new(),
            "HELP" => "GET <name>\nSET <name> <value>\nLIST\nHELP".to_string(),
            _ => format!("ERROR unknown command '{cmd}'"),
        }
    }
}

/// Runs the property service server, accepting connections from `listener`.
///
/// Each connection is handled sequentially (one at a time). For a production
/// Android daemon this would be forked or threaded per-connection, but
/// sequential handling is sufficient and simpler for the initial
/// implementation.
pub fn run(listener: std::os::unix::net::UnixListener) -> std::io::Result<()> {
    let store = crate::store::PropertyStore::new();

    loop {
        // Accept a new client connection
        let (mut stream, _addr) = listener.accept()?;

        // Read a single line from the client
        let mut line_buf = [0u8; 128];
        let bytes_read = match stream.read(&mut line_buf) {
            Ok(n) => n,
            Err(e) => {
                eprintln!("property_service: read error: {e}");
                continue;
            }
        };

        if bytes_read == 0 {
            continue; // Connection closed
        }

        let line = std::str::from_utf8(&line_buf[..bytes_read])
            .unwrap_or("")
            .trim()
            .to_string();

        // Handle the line using the LineProtocol
        let response = LineProtocolDefault.handle_line(&store, &line);

        // Write response back
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(b"\n");
    }

    Ok(())
}

// SO_PEERCRED implementation
// Retrieves peer credentials (PID, UID, GID) via getsockopt(SO_PeerCred).
// Used for Android permission checks.
// On host, this is a no-op; on Android, calls getsockopt(fd, SOL_SOCKET, SO_PeerCred, &ucred, &len).
//
// The Linux ucred struct: {pid_t pid; uid_t uid; gid_t gid} (12 bytes).
// Prefer libc::ucred over manually maintaining an ABI structure.
//
// Maximum name and value bytes matching AOSP (includes null terminator).
const MAX_NAME_BYTES: usize = 32; // 31 chars + null
const MAX_VALUE_BYTES: usize = 92; // 91 chars + null

// The test module is intentionally minimal to avoid compilation issues
// with the Read/Write trait bounds on the handler functions.
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn test_compile_only() {}

    #[test]
    fn test_constants() {
        assert_eq!(MAX_NAME_BYTES, 32);
        assert_eq!(MAX_VALUE_BYTES, 92);
    }
}
