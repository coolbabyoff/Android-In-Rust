//! Integration tests for the AIR property service.
//!
//! Exercises the full stack: client → Unix socket → Protocol → PropertyStore,
//! using a connected UnixStream pair with a server thread (no Android NDK or
//! syscalls required).

use air_property_service::protocol::LineProtocol;
use air_property_service::server::handle_connection;
use air_property_service::store::PropertyStore;
use air_property_service::validation::{validate_property_name, validate_property_value};
use std::io::{BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;

/// Spawns a server thread that handles one connection on the shared store, then exits.
fn spawn_server(stream: UnixStream, store: Arc<PropertyStore>) -> thread::JoinHandle<()> {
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

fn connected_pair_with_store(store: Arc<PropertyStore>) -> (UnixStream, thread::JoinHandle<()>) {
    let (client, server) = UnixStream::pair().unwrap();
    let handle = spawn_server(server, store);
    (client, handle)
}

#[test]
fn get_missing_returns_empty() {
    let store = Arc::new(PropertyStore::new());
    let (mut client, _handle) = connected_pair_with_store(Arc::clone(&store));

    assert_eq!(
        send_request(&mut client, "GET ro.build.version.release"),
        ""
    );
}

#[test]
fn set_then_get_roundtrip() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(
        send_request(&mut client, "SET ro.build.version.release 15"),
        "OK"
    );
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(
        send_request(&mut client, "GET ro.build.version.release"),
        "15"
    );
    drop(_h2);
}

#[test]
fn set_overwrites_and_returns_ok() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "SET ro.product.model Pixel8");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "GET ro.product.model"), "Pixel8");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(
        send_request(&mut client, "SET ro.product.model Pixel9"),
        "OK"
    );
    drop(_h3);

    let (mut client, _h4) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "GET ro.product.model"), "Pixel9");
    drop(_h4);
}

#[test]
fn list_contains_all_properties() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "SET a 1");
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    send_request(&mut client, "SET b 2");
    drop(_h2);

    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    let list = send_request(&mut client, "LIST");
    drop(_h3);

    assert!(list.contains("a=1"));
    assert!(list.contains("b=2"));
}

#[test]
fn invalid_name_is_rejected() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "SET 123bad value");
    assert!(resp.starts_with("ERROR"));
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "SET has-dash value");
    assert!(resp.starts_with("ERROR"));
    drop(_h2);

    // Value still not set — each GET on its own connection.
    let (mut client, _h3) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "GET 123bad"), "");
    drop(_h3);

    let (mut client, _h4) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "GET has-dash"), "");
    drop(_h4);
}

#[test]
fn value_too_long_is_rejected() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h1) = connected_pair_with_store(Arc::clone(&store));
    let long_value = "x".repeat(92);
    let resp = send_request(&mut client, &format!("SET valid.name {long_value}"));
    assert!(resp.starts_with("ERROR"));
    drop(_h1);

    let (mut client, _h2) = connected_pair_with_store(Arc::clone(&store));
    assert_eq!(send_request(&mut client, "GET valid.name"), "");
    drop(_h2);
}

#[test]
fn unknown_command_is_rejected() {
    let store = Arc::new(PropertyStore::new());

    let (mut client, _h) = connected_pair_with_store(Arc::clone(&store));
    let resp = send_request(&mut client, "BOGUS arg");
    assert!(resp.starts_with("ERROR unknown command"));
    drop(_h);
}

#[test]
fn validation_direct() {
    assert!(validate_property_name("ro.build.version.release").is_ok());
    assert!(validate_property_name("_prop").is_ok());
    assert!(validate_property_name("").is_err());
    assert!(validate_property_name("1bad").is_err());
    assert!(validate_property_name("has-dash").is_err());

    assert!(validate_property_value("").is_ok());
    assert!(validate_property_value("short").is_ok());
    assert!(validate_property_value(&"x".repeat(91)).is_ok());
    assert!(validate_property_value(&"x".repeat(92)).is_err());
}
