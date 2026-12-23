//! Integration tests for the AIR logd.
//!
//! Exercises the full stack: client → Unix socket → LogProtocol → LogStore,
//! using a connected UnixStream pair with a server thread (no Android NDK or
//! syscalls required).

use air_logd::entry::LogId;
use air_logd::protocol::LineProtocol;
use air_logd::server::handle_connection;
use air_logd::store::LogStore;
use std::io::{BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;

/// Spawns a server thread that handles one connection on the shared store, then exits.
fn spawn_server(stream: UnixStream, store: Arc<LogStore>) -> thread::JoinHandle<()> {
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

fn connected_pair_with_store(store: Arc<LogStore>) -> (UnixStream, thread::JoinHandle<()>) {
    let (client, server) = UnixStream::pair().unwrap();
    let handle = spawn_server(server, store);
    (client, handle)
}

#[test]
fn write_then_read_roundtrip() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(
        send_request(&mut client, "WRITE 0 1000 1234 1234 boot_complete"),
        "OK"
    );
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "READ 0");
    assert!(resp.contains("boot_complete"));
    assert!(resp.contains("1000"));
    assert!(resp.contains("1234"));
    assert!(resp.contains("1234"));
    drop(_h2);

    // Read from empty buffer returns empty.
    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "READ 1"), "");
    drop(_h3);
}

#[test]
fn read_count_limits() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 1000 1234 1234 msg_a");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 2000 1234 1234 msg_b");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 3000 1234 1234 msg_c");
    drop(_h3);

    let (mut client, _h4) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "READ 0 2");
    assert!(resp.contains("msg_c"));
    assert!(resp.contains("msg_b"));
    assert!(!resp.contains("msg_a")); // count=2, only newest 2
    drop(_h4);
}

#[test]
fn clear_removes_entries() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 1000 1234 1234 temp");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "CLEAR 0"), "OK");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "READ 0"), "");
    drop(_h3);
}

#[test]
fn per_log_id_isolation() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 1000 1234 1234 main-msg");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 1 2000 1234 1234 radio-msg");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    let main_resp = send_request(&mut client, "READ 0");
    assert!(main_resp.contains("main-msg"));
    assert!(!main_resp.contains("radio-msg"));
    drop(_h3);

    let (mut client, _h4) = connected_pair_with_store(Arc::clone(&store));
    let radio_resp = send_request(&mut client, "READ 1");
    assert!(radio_resp.contains("radio-msg"));
    assert!(!radio_resp.contains("main-msg"));
    drop(_h4);
}

#[test]
fn invalid_log_id_rejected() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "WRITE 7 1000 1234 1234 msg");
    assert!(resp.starts_with("ERROR"));
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "READ 100");
    assert!(resp.starts_with("ERROR"));
    drop(_h2);
}

/// Sends a single request over a fresh socket pair and returns the response.
/// Each call is independent: a new server thread handles one request, then closes.
fn send_request_fresh(store: &Arc<LogStore>, request: &str) -> String {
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
fn size_len_total() {
    let store = Arc::new(LogStore::new());

    assert_eq!(
        send_request_fresh(&store, "SIZE 0"),
        air_logd::store::MAX_ENTRIES_PER_BUFFER.to_string()
    );
    assert_eq!(send_request_fresh(&store, "LEN 0"), "0");
    assert_eq!(send_request_fresh(&store, "TOTAL"), "0");

    send_request_fresh(&store, "WRITE 0 1000 1234 1234 msg1");
    send_request_fresh(&store, "WRITE 1 2000 1234 1234 msg2");

    assert_eq!(send_request_fresh(&store, "LEN 0"), "1");
    assert_eq!(send_request_fresh(&store, "LEN 1"), "1");
    assert_eq!(send_request_fresh(&store, "TOTAL"), "2");
}

#[test]
fn unknown_command_rejected() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "BOGUS arg");
    assert!(resp.starts_with("ERROR unknown command"));
    drop(_h);
}

#[test]
fn list_contains_all_entries() {
    let store = Arc::new(LogStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 0 1000 1234 1234 main-entry");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "WRITE 5 3000 1234 1234 security-entry");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "LIST");
    assert!(resp.contains("main-entry"));
    assert!(resp.contains("security-entry"));
    drop(_h3);
}

#[test]
fn validation_direct() {
    assert!(air_logd::validation::validate_log_id(0).is_ok());
    assert!(air_logd::validation::validate_log_id(6).is_ok());
    assert!(air_logd::validation::validate_log_id(7).is_err());
    assert!(air_logd::validation::validate_log_id(255).is_err());

    assert_eq!(LogId::try_from(0), Ok(LogId::Main));
    assert_eq!(LogId::try_from(5), Ok(LogId::Security));
    assert!(LogId::try_from(7).is_err());
}
