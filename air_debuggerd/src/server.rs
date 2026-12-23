//! Debuggerd server.
//!
//! Accepts connections on a Unix domain socket, reads request lines, dispatches
//! them through a `CrashProtocol`, and writes responses back.
//!
//! On host, the server can run over any `std::io::Read + std::io::Write` stream
//! (e.g. a `UnixStream` pair or a TCP stream) so it can be tested without
//! Android-specific sockets. On Android, it binds to the tombstoned socket paths
//! matching AOSP.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};

use crate::protocol::{CrashProtocol, LineProtocol};
use crate::store::CrashStore;

/// Path to the tombstoned crash socket, matching AOSP.
#[cfg(target_os = "android")]
pub const CRASH_SOCKET_PATH: &str = "/dev/socket/tombstoned_crash";

/// Path to the tombstoned intercept socket, matching AOSP.
#[cfg(target_os = "android")]
pub const INTERCEPT_SOCKET_PATH: &str = "/dev/socket/tombstoned_intercept";

/// Path to the tombstoned java trace socket, matching AOSP.
#[cfg(target_os = "android")]
pub const JAVA_TRACE_SOCKET_PATH: &str = "/dev/socket/tombstoned_java_trace";

/// Runs the debuggerd server, accepting connections from `listener`.
///
/// Each connection is handled sequentially (one at a time). For a production
/// Android daemon this would be forked or threaded per-connection, but
/// sequential handling is sufficient and simpler for the initial
/// implementation.
///
/// `protocol` defaults to [`LineProtocol`] if `None`.
pub fn run(listener: UnixListener) -> std::io::Result<()> {
    run_with_protocol(listener, &LineProtocol)
}

/// Runs the debuggerd server with a custom protocol.
pub fn run_with_protocol(
    listener: UnixListener,
    protocol: &dyn CrashProtocol,
) -> std::io::Result<()> {
    let store = CrashStore::new();

    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                eprintln!("debuggerd: failed to accept connection: {e}");
                continue;
            }
        };

        handle_connection(stream, &store, protocol)?;
    }

    Ok(())
}

/// Handles a single client connection: read one request line, dispatch, write
/// one response, then close the connection.
///
/// Each connection handles exactly one request. This keeps the initial
/// implementation simple and avoids timing issues in tests. A production
/// Android daemon would loop or spawn per-connection threads.
pub fn handle_connection(
    mut stream: UnixStream,
    store: &CrashStore,
    protocol: &dyn CrashProtocol,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(&mut stream);

    let mut line = String::new();
    let n = reader.read_line(&mut line)?;

    // `read_line` returns 0 on EOF (client closed before sending anything).
    if n == 0 {
        return Ok(());
    }

    // Strip trailing newline/carriage return.
    let line = line.trim_end_matches(['\n', '\r']);

    let response = protocol.handle(store, line);

    // Write the response followed by a newline, through the buffered reader.
    let writer = reader.get_mut();
    writer.write_all(response.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::thread;

    fn server_thread(stream: UnixStream, store: Arc<CrashStore>) {
        let proto = LineProtocol;
        let _ = handle_connection(stream, &store, &proto);
    }

    /// Sends a single request over a fresh socket pair against the shared store.
    /// Each call is independent: a new server thread handles one request, then closes.
    /// All calls share the same `CrashStore`, so entries persist across requests.
    fn send_request(store: &Arc<CrashStore>, request: &str) -> String {
        let (client, server) = UnixStream::pair().unwrap();
        let store = Arc::clone(store);
        let _handle = thread::spawn(move || server_thread(server, store));

        let mut client = client;
        client.write_all(request.as_bytes()).unwrap();
        client.write_all(b"\n").unwrap();
        client.flush().unwrap();

        let mut reader = BufReader::new(client);
        let mut response = String::new();
        reader.read_to_string(&mut response).unwrap();
        response.trim_end_matches(['\n', '\r']).to_string()
    }

    #[test]
    fn connection_dump_status_roundtrip() {
        let store = Arc::new(CrashStore::new());

        // DUMP then STATUS — each on its own connection, but sharing the same store.
        assert_eq!(send_request(&store, "DUMP 1234 1"), "OK");
        let resp = send_request(&store, "STATUS 1234");
        assert!(resp.contains("pid=1234"));
        assert!(resp.contains("type=tombstone"));

        // STATUS missing.
        assert_eq!(send_request(&store, "STATUS 9999"), "ERROR not found");
    }

    #[test]
    fn connection_clear() {
        let store = Arc::new(CrashStore::new());

        send_request(&store, "DUMP 1234 1");
        assert_eq!(send_request(&store, "CLEAR 1234"), "OK");

        assert_eq!(send_request(&store, "STATUS 1234"), "ERROR not found");
    }

    #[test]
    fn connection_invalid_requests() {
        let store = Arc::new(CrashStore::new());

        let resp = send_request(&store, "DUMP 0 1");
        assert!(resp.starts_with("ERROR"));

        let resp = send_request(&store, "DUMP 1234 99");
        assert!(resp.starts_with("ERROR"));

        let resp = send_request(&store, "BOGUS arg");
        assert!(resp.starts_with("ERROR unknown command"));
    }

    #[test]
    fn connection_count_and_list() {
        let store = Arc::new(CrashStore::new());

        assert_eq!(send_request(&store, "COUNT"), "0");
        send_request(&store, "DUMP 100 1");
        send_request(&store, "DUMP 200 2");
        assert_eq!(send_request(&store, "COUNT"), "2");

        let resp = send_request(&store, "LIST");
        assert!(resp.contains("pid=100"));
        assert!(resp.contains("pid=200"));
    }
}
