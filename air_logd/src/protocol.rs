//! Socket protocol abstraction for the logd service.
//!
//! The `LogProtocol` trait abstracts how client requests are interpreted and how
//! responses are formatted. This allows the same `LogStore` to be tested on host
//! with a simple line protocol, and later served over the real AOSP binary
//! protocol (android_log_header_t + payload over datagram socket with
//! SCM_CREDENTIALS) on Android behind `cfg(target_os = "android")`.

use crate::store::LogStore;

/// A logd protocol: given a store and a raw request line, produce a response
/// string.
///
/// Implementations are stateless and can be shared across connections.
pub trait LogProtocol: Send + Sync {
    /// Handle a single request line and return the response string.
    ///
    /// The request line has its trailing newline already stripped. The response
    /// should not include a trailing newline; the server adds one. Multi-line
    /// responses (e.g. READ, LIST) embed newlines between lines but must not
    /// end with one.
    fn handle(&self, store: &LogStore, line: &str) -> String;
}

/// A simple line-based logd protocol for host development and testing.
///
/// Supported requests:
/// - `WRITE <log_id> <uid> <pid> <tid> <message>` → `OK` or `ERROR <reason>`
/// - `READ <log_id> [count]` → `log_id realtime uid pid tid message` lines
/// - `CLEAR <log_id>` → `OK` or `ERROR <reason>`
/// - `SIZE <log_id>` → configured buffer size (number)
/// - `LEN <log_id>` → current entry count (number)
/// - `TOTAL` → total entry count across all buffers (number)
/// - `LIST` → all entries as `log_id realtime uid pid tid message` lines
/// - `HELP` → list of supported commands
#[derive(Debug, Default, Clone, Copy)]
pub struct LineProtocol;

impl LogProtocol for LineProtocol {
    fn handle(&self, store: &LogStore, line: &str) -> String {
        let line = line.trim();

        if line.is_empty() {
            return String::new();
        }

        let mut parts = line.split_whitespace();
        let cmd = match parts.next() {
            Some(c) => c,
            None => return String::new(),
        };

        match cmd {
            "WRITE" => {
                let log_id_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing log_id".to_string(),
                };
                let uid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing uid".to_string(),
                };
                let pid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing pid".to_string(),
                };
                let tid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing tid".to_string(),
                };
                // The rest of the line is the message (may contain spaces).
                let message = parts.collect::<Vec<&str>>().join(" ");

                let log_id: u32 = match log_id_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid log_id '{log_id_str}'"),
                };
                let uid: u32 = match uid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid uid '{uid_str}'"),
                };
                let pid: u32 = match pid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid pid '{pid_str}'"),
                };
                let tid: u32 = match tid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid tid '{tid_str}'"),
                };

                let log_id = match crate::entry::LogId::try_from(log_id) {
                    Ok(id) => id,
                    Err(_) => return format!("ERROR log_id {log_id} out of range (0..=6)"),
                };

                let entry = crate::entry::LogEntry::new(log_id, 0, uid, pid, tid, message);
                match store.log(&entry) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "READ" => {
                let log_id_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing log_id".to_string(),
                };
                let log_id: u32 = match log_id_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid log_id '{log_id_str}'"),
                };
                let count: usize = match parts.next() {
                    Some(s) => match s.parse() {
                        Ok(v) => v,
                        Err(_) => return format!("ERROR invalid count '{s}'"),
                    },
                    None => 0,
                };

                let log_id = match crate::entry::LogId::try_from(log_id) {
                    Ok(id) => id,
                    Err(_) => return format!("ERROR log_id {log_id} out of range (0..=6)"),
                };

                match store.read(log_id, count) {
                    Ok(entries) => {
                        let mut out = String::new();
                        for e in entries {
                            out.push_str(&format!(
                                "{} {} {} {} {} {}\n",
                                e.log_id, e.realtime, e.uid, e.pid, e.tid, e.message
                            ));
                        }
                        // Trim trailing newline for consistency.
                        if out.ends_with('\n') {
                            out.pop();
                        }
                        out
                    }
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "CLEAR" => {
                let log_id_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing log_id".to_string(),
                };
                let log_id: u32 = match log_id_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid log_id '{log_id_str}'"),
                };
                let log_id = match crate::entry::LogId::try_from(log_id) {
                    Ok(id) => id,
                    Err(_) => return format!("ERROR log_id {log_id} out of range (0..=6)"),
                };
                match store.clear(log_id) {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "SIZE" => {
                let log_id_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing log_id".to_string(),
                };
                let log_id: u32 = match log_id_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid log_id '{log_id_str}'"),
                };
                let log_id = match crate::entry::LogId::try_from(log_id) {
                    Ok(id) => id,
                    Err(_) => return format!("ERROR log_id {log_id} out of range (0..=6)"),
                };
                match store.get_size(log_id) {
                    Ok(size) => size.to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "LEN" => {
                let log_id_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing log_id".to_string(),
                };
                let log_id: u32 = match log_id_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid log_id '{log_id_str}'"),
                };
                let log_id = match crate::entry::LogId::try_from(log_id) {
                    Ok(id) => id,
                    Err(_) => return format!("ERROR log_id {log_id} out of range (0..=6)"),
                };
                match store.len(log_id) {
                    Ok(n) => n.to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "TOTAL" => match store.total_len() {
                Ok(n) => n.to_string(),
                Err(e) => format!("ERROR {e}"),
            },
            "LIST" => {
                let mut out = String::new();
                for log_id_value in 0..=6u32 {
                    let log_id = match crate::entry::LogId::try_from(log_id_value) {
                        Ok(id) => id,
                        Err(_) => continue,
                    };
                    match store.read(log_id, 0) {
                        Ok(entries) => {
                            for e in entries {
                                out.push_str(&format!(
                                    "{} {} {} {} {} {}\n",
                                    e.log_id, e.realtime, e.uid, e.pid, e.tid, e.message
                                ));
                            }
                        }
                        Err(e) => return format!("ERROR {e}"),
                    }
                }
                if out.ends_with('\n') {
                    out.pop();
                }
                out
            }
            "HELP" => "WRITE <log_id> <uid> <pid> <tid> <message>\n\
                 READ <log_id> [count]\n\
                 CLEAR <log_id>\n\
                 SIZE <log_id>\n\
                 LEN <log_id>\n\
                 TOTAL\n\
                 LIST\n\
                 HELP"
                .to_string(),
            _ => format!("ERROR unknown command '{cmd}'"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::LogEntry;

    #[test]
    fn write_then_read() {
        let store = LogStore::new();
        let proto = LineProtocol;

        assert_eq!(
            proto.handle(&store, "WRITE 0 1000 1234 1234 hello world"),
            "OK"
        );
        let resp = proto.handle(&store, "READ 0");
        assert!(resp.contains("hello world"));
        assert!(resp.contains("1000"));
        assert!(resp.contains("1234"));
    }

    #[test]
    fn write_invalid_log_id() {
        let store = LogStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "WRITE 7 1000 1234 1234 msg");
        assert!(resp.starts_with("ERROR"));
    }

    #[test]
    fn write_invalid_uid() {
        let store = LogStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "WRITE 0 not-a-number 1234 1234 msg");
        assert!(resp.starts_with("ERROR"));
    }

    #[test]
    fn clear_then_read_empty() {
        let store = LogStore::new();
        let proto = LineProtocol;

        proto.handle(&store, "WRITE 0 1000 1234 1234 msg");
        assert_eq!(proto.handle(&store, "CLEAR 0"), "OK");
        let resp = proto.handle(&store, "READ 0");
        assert!(resp.is_empty());
    }

    #[test]
    fn size_and_len() {
        let store = LogStore::new();
        let proto = LineProtocol;

        let size = proto.handle(&store, "SIZE 0");
        assert_eq!(size, crate::store::MAX_ENTRIES_PER_BUFFER.to_string());

        proto.handle(&store, "WRITE 0 1000 1234 1234 msg1");
        proto.handle(&store, "WRITE 0 1000 1234 1234 msg2");
        let len = proto.handle(&store, "LEN 0");
        assert_eq!(len, "2");
    }

    #[test]
    fn total() {
        let store = LogStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "TOTAL"), "0");
        proto.handle(&store, "WRITE 0 1000 1234 1234 msg1");
        proto.handle(&store, "WRITE 1 1000 1234 1234 msg2");
        assert_eq!(proto.handle(&store, "TOTAL"), "2");
    }

    #[test]
    fn unknown_command() {
        let store = LogStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "BOGUS arg");
        assert!(resp.starts_with("ERROR unknown command"));
    }

    #[test]
    fn list_multiple_buffers() {
        let store = LogStore::new();
        let proto = LineProtocol;

        store
            .log(&LogEntry::new(
                crate::entry::LogId::Main,
                100,
                1000,
                1234,
                1234,
                "main-msg".to_string(),
            ))
            .unwrap();
        store
            .log(&LogEntry::new(
                crate::entry::LogId::Radio,
                200,
                1000,
                1234,
                1234,
                "radio-msg".to_string(),
            ))
            .unwrap();

        let resp = proto.handle(&store, "LIST");
        assert!(resp.contains("main-msg"));
        assert!(resp.contains("radio-msg"));
    }
}
