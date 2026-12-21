//! Socket protocol abstraction for the property service.
//!
//! The `Protocol` trait abstracts how client requests are interpreted and how
//! responses are formatted. This allows the same `PropertyStore` to be tested
//! on host with a simple line protocol, and later served over the real AOSP
//! binary property protocol on Android behind `cfg(target_os = "android")`.

use crate::store::PropertyStore;

/// A property service protocol: given a store and a raw request line, produce a
/// response string.
///
/// Implementations are stateless and can be shared across connections.
pub trait Protocol: Send + Sync {
    /// Handle a single request line and return the response string.
    ///
    /// The request line has its trailing newline already stripped. The response
    /// should not include a trailing newline; the server adds one.
    fn handle(&self, store: &PropertyStore, line: &str) -> String;
}

/// A simple line-based property protocol for host development and testing.
///
/// Supported requests:
/// - `GET <name>` → `<value>` (or empty line if not found)
/// - `SET <name> <value>` → `OK` or `ERROR <reason>`
/// - `LIST` → `name=value` lines, one per property
/// - `HELP` → list of supported commands
#[derive(Debug, Default, Clone, Copy)]
pub struct LineProtocol;

impl Protocol for LineProtocol {
    fn handle(&self, store: &PropertyStore, line: &str) -> String {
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
                match store.get(rest) {
                    Ok(Some(value)) => value,
                    Ok(None) => String::new(),
                    Err(_) => "ERROR internal error".to_string(),
                }
            }
            "SET" => {
                // Split rest into name and value at the first space.
                let (name, value) = match rest.find(' ') {
                    Some(idx) => (&rest[..idx], &rest[idx + 1..]),
                    None => (rest, ""),
                };
                match store.set(name, value) {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "LIST" => match store.list() {
                Ok(props) => {
                    let mut out = String::new();
                    for p in props {
                        out.push_str(&format!("{}={}\n", p.name, p.value));
                    }
                    // Trim trailing newline for consistency.
                    if out.ends_with('\n') {
                        out.pop();
                    }
                    out
                }
                Err(_) => "ERROR internal error".to_string(),
            },
            "HELP" => "GET <name>\nSET <name> <value>\nLIST\nHELP".to_string(),
            _ => format!("ERROR unknown command '{cmd}'"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_set_roundtrip() {
        let store = PropertyStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "GET ro.version"), "");
        assert_eq!(proto.handle(&store, "SET ro.version 15"), "OK");
        assert_eq!(proto.handle(&store, "GET ro.version"), "15");
    }

    #[test]
    fn set_invalid_name() {
        let store = PropertyStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "SET 123bad value");
        assert!(resp.starts_with("ERROR"));
    }

    #[test]
    fn list() {
        let store = PropertyStore::new();
        let proto = LineProtocol;
        store.set("a", "1").unwrap();
        store.set("b", "2").unwrap();

        let resp = proto.handle(&store, "LIST");
        assert!(resp.contains("a=1"));
        assert!(resp.contains("b=2"));
    }

    #[test]
    fn unknown_command() {
        let store = PropertyStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "FOO bar");
        assert!(resp.starts_with("ERROR unknown command"));
    }
}
