//! Integration tests for the AIR debuggerd.
//!
//! Exercises the full stack: client → Unix socket → CrashProtocol → CrashStore,
//! using a connected UnixStream pair with a server thread (no Android NDK or
//! syscalls required).

use air_debuggerd::entry::DumpType;
use air_debuggerd::protocol::LineProtocol;
use air_debuggerd::server::handle_connection;
use air_debuggerd::store::CrashStore;
use std::io::{BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;

/// Spawns a server thread that handles one connection on the shared store, then exits.
fn spawn_server(stream: UnixStream, store: Arc<CrashStore>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let proto = LineProtocol;
        let _ = handle_connection(stream, &store, &proto);
    })
}

/// Sends a request on `stream` and reads the full response until EOF.
///
/// The server handles one request per connection and then closes, so the
/// client reads until EOF.
fn send_request(stream: &mut UnixStream, request: &str) -> String {
    stream.write_all(request.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.flush().unwrap();

    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_to_string(&mut response).unwrap();
    response.trim_end_matches(['\n', '\r']).to_string()
}

fn connected_pair_with_store(store: Arc<CrashStore>) -> (UnixStream, thread::JoinHandle<()>) {
    let (client, server) = UnixStream::pair().unwrap();
    let handle = spawn_server(server, store);
    (client, handle)
}

/// Sends a single request over a fresh socket pair against the shared store.
/// Each call is independent: a new server thread handles one request, then closes.
fn send_request_fresh(store: &Arc<CrashStore>, request: &str) -> String {
    let (client, server) = UnixStream::pair().unwrap();
    let store = Arc::clone(store);
    let _handle = thread::spawn(move || {
        let proto = LineProtocol;
        let _ = handle_connection(server, &store, &proto);
    });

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
fn dump_then_status_roundtrip() {
    let store = Arc::new(CrashStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "DUMP 1234 1"), "OK");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "STATUS 1234");
    assert!(resp.contains("pid=1234"));
    assert!(resp.contains("tid=1234"));
    assert!(resp.contains("type=tombstone"));
    drop(_h2);

    // STATUS for missing PID returns error.
    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "STATUS 9999"), "ERROR not found");
    drop(_h3);
}

#[test]
fn dump_invalid_inputs() {
    let store = Arc::new(CrashStore::new());

    // Invalid PID (0).
    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "DUMP 0 1");
    assert!(resp.starts_with("ERROR"));
    drop(_h1);

    // Invalid dump type.
    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "DUMP 1234 99");
    assert!(resp.starts_with("ERROR"));
    drop(_h2);

    // Malformed command.
    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "DUMP not-a-number 1");
    assert!(resp.starts_with("ERROR"));
    drop(_h3);
}

#[test]
fn clear_removes_report() {
    let store = Arc::new(CrashStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "DUMP 1234 1");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "CLEAR 1234"), "OK");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "STATUS 1234"), "ERROR not found");
    drop(_h3);
}

#[test]
fn clear_missing_returns_error() {
    let store = Arc::new(CrashStore::new());

    let (mut client, _h) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "CLEAR 9999"), "ERROR not found");
    drop(_h);
}

#[test]
fn per_pid_isolation() {
    let store = Arc::new(CrashStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "DUMP 100 1");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "DUMP 200 2");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "STATUS 100");
    assert!(resp.contains("pid=100"));
    assert!(resp.contains("type=tombstone"));
    assert!(!resp.contains("pid=200"));
    drop(_h3);

    let (mut client, _h4) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "STATUS 200");
    assert!(resp.contains("pid=200"));
    assert!(resp.contains("type=java_backtrace"));
    assert!(!resp.contains("pid=100"));
    drop(_h4);
}

#[test]
fn count_and_list() {
    let store = Arc::new(CrashStore::new());

    assert_eq!(send_request_fresh(&store, "COUNT"), "0");

    send_request_fresh(&store, "DUMP 100 1");
    send_request_fresh(&store, "DUMP 200 2");
    send_request_fresh(&store, "DUMP 300 3");

    assert_eq!(send_request_fresh(&store, "COUNT"), "3");

    let resp = send_request_fresh(&store, "LIST");
    assert!(resp.contains("pid=100"));
    assert!(resp.contains("pid=200"));
    assert!(resp.contains("pid=300"));
    assert!(resp.contains("type=tombstone"));
    assert!(resp.contains("type=java_backtrace"));
    assert!(resp.contains("type=any_intercept"));
}

#[test]
fn unknown_command_rejected() {
    let store = Arc::new(CrashStore::new());

    let (mut client, _h) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "BOGUS arg");
    assert!(resp.starts_with("ERROR unknown command"));
    drop(_h);
}

#[test]
fn validation_direct() {
    assert!(air_debuggerd::validation::validate_pid(1).is_ok());
    assert!(air_debuggerd::validation::validate_pid(1234).is_ok());
    assert!(air_debuggerd::validation::validate_pid(0).is_err());

    assert!(air_debuggerd::validation::validate_signal(6).is_ok());
    assert!(air_debuggerd::validation::validate_signal(11).is_ok());
    assert!(air_debuggerd::validation::validate_signal(33).is_ok());
    assert!(air_debuggerd::validation::validate_signal(0).is_err());
    assert!(air_debuggerd::validation::validate_signal(65).is_err());

    assert!(air_debuggerd::validation::validate_dump_type(0).is_ok());
    assert!(air_debuggerd::validation::validate_dump_type(4).is_ok());
    assert!(air_debuggerd::validation::validate_dump_type(5).is_err());

    assert_eq!(DumpType::try_from(0), Ok(DumpType::NativeBacktrace));
    assert_eq!(DumpType::try_from(1), Ok(DumpType::Tombstone));
    assert_eq!(DumpType::try_from(2), Ok(DumpType::JavaBacktrace));
    assert_eq!(DumpType::try_from(3), Ok(DumpType::AnyIntercept));
    assert_eq!(DumpType::try_from(4), Ok(DumpType::TombstoneProto));
    assert!(DumpType::try_from(5).is_err());
}
