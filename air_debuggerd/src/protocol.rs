//! Socket protocol abstraction for the debuggerd service.
//!
//! The `CrashProtocol` trait abstracts how crash dump requests are interpreted
//! and how responses are formatted. This allows the same `CrashStore` to be
//! tested on host with a simple line protocol, and later served over the real
//! AOSP binary `TombstonedCrashPacket` protocol (seqpacket socket with
//! SCM_RIGHTS fd passing) on Android behind `cfg(target_os = "android")`.

use crate::store::CrashStore;

/// A debuggerd protocol: given a store and a raw request line, produce a
/// response string.
///
/// Implementations are stateless and can be shared across connections.
pub trait CrashProtocol: Send + Sync {
    /// Handle a single request line and return the response string.
    ///
    /// The request line has its trailing newline already stripped. The response
    /// should not include a trailing newline; the server adds one. Multi-line
    /// responses (e.g. LIST) embed newlines between lines but must not end
    /// with one.
    fn handle(&self, store: &CrashStore, line: &str) -> String;
}

/// A simple line-based debuggerd protocol for host development and testing.
///
/// Supported requests:
/// - `DUMP <pid> <dump_type>` → `OK` or `ERROR <reason>`
/// - `STATUS <pid>` → crash report summary or `ERROR not found`
/// - `LIST` → all crash reports, one per line
/// - `CLEAR <pid>` → `OK` or `ERROR not found`
/// - `COUNT` → total number of crash reports
/// - `HELP` → list of supported commands
#[derive(Debug, Default, Clone, Copy)]
pub struct LineProtocol;

impl CrashProtocol for LineProtocol {
    fn handle(&self, store: &CrashStore, line: &str) -> String {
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
            "DUMP" => {
                let pid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing pid".to_string(),
                };
                let dump_type_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing dump_type".to_string(),
                };

                let pid: u32 = match pid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid pid '{pid_str}'"),
                };

                let dump_type: u8 = match dump_type_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid dump_type '{dump_type_str}'"),
                };

                if crate::validation::validate_dump_type(dump_type).is_err() {
                    return format!("ERROR dump_type {dump_type} out of range (0..=4)");
                }

                let dump_type = match crate::entry::DumpType::try_from(dump_type) {
                    Ok(dt) => dt,
                    Err(_) => return format!("ERROR dump_type {dump_type} out of range"),
                };

                // Use timestamp 0 on host; Android integration will use the
                // kernel's monotonic clock.
                let report = crate::entry::CrashReport::new(pid, pid, dump_type, 0, None);
                match store.add(&report) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "STATUS" => {
                let pid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing pid".to_string(),
                };
                let pid: u32 = match pid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid pid '{pid_str}'"),
                };

                match store.get(pid) {
                    Ok(Some(report)) => report.summary(),
                    Ok(None) => "ERROR not found".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "LIST" => match store.list() {
                Ok(reports) => {
                    let mut out = String::new();
                    for r in reports {
                        out.push_str(&format!("{}\n", r.summary()));
                    }
                    if out.ends_with('\n') {
                        out.pop();
                    }
                    out
                }
                Err(e) => format!("ERROR {e}"),
            },
            "CLEAR" => {
                let pid_str = match parts.next() {
                    Some(s) => s,
                    None => return "ERROR missing pid".to_string(),
                };
                let pid: u32 = match pid_str.parse() {
                    Ok(v) => v,
                    Err(_) => return format!("ERROR invalid pid '{pid_str}'"),
                };

                match store.remove(pid) {
                    Ok(true) => "OK".to_string(),
                    Ok(false) => "ERROR not found".to_string(),
                    Err(e) => format!("ERROR {e}"),
                }
            }
            "COUNT" => match store.len() {
                Ok(n) => n.to_string(),
                Err(e) => format!("ERROR {e}"),
            },
            "HELP" => "DUMP <pid> <dump_type>\n\
                 STATUS <pid>\n\
                 LIST\n\
                 CLEAR <pid>\n\
                 COUNT\n\
                 HELP"
                .to_string(),
            _ => format!("ERROR unknown command '{cmd}'"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_then_status() {
        let store = CrashStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "DUMP 1234 1"), "OK");
        let resp = proto.handle(&store, "STATUS 1234");
        assert!(resp.contains("pid=1234"));
        assert!(resp.contains("type=tombstone"));
    }

    #[test]
    fn status_missing_returns_error() {
        let store = CrashStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "STATUS 9999");
        assert_eq!(resp, "ERROR not found");
    }

    #[test]
    fn dump_invalid_pid() {
        let store = CrashStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "DUMP 0 1");
        assert!(resp.starts_with("ERROR"));
    }

    #[test]
    fn dump_invalid_dump_type() {
        let store = CrashStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "DUMP 1234 99");
        assert!(resp.starts_with("ERROR"));
    }

    #[test]
    fn clear_then_status_missing() {
        let store = CrashStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "DUMP 1234 1"), "OK");
        assert_eq!(proto.handle(&store, "CLEAR 1234"), "OK");
        assert_eq!(proto.handle(&store, "STATUS 1234"), "ERROR not found");
    }

    #[test]
    fn count() {
        let store = CrashStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "COUNT"), "0");
        assert_eq!(proto.handle(&store, "DUMP 100 1"), "OK");
        assert_eq!(proto.handle(&store, "DUMP 200 2"), "OK");
        assert_eq!(proto.handle(&store, "COUNT"), "2");
    }

    #[test]
    fn list_multiple() {
        let store = CrashStore::new();
        let proto = LineProtocol;

        assert_eq!(proto.handle(&store, "DUMP 100 1"), "OK");
        assert_eq!(proto.handle(&store, "DUMP 200 2"), "OK");

        let resp = proto.handle(&store, "LIST");
        assert!(resp.contains("pid=100"));
        assert!(resp.contains("pid=200"));
        assert!(resp.contains("type=tombstone"));
        assert!(resp.contains("type=java_backtrace"));
    }

    #[test]
    fn unknown_command() {
        let store = CrashStore::new();
        let proto = LineProtocol;
        let resp = proto.handle(&store, "BOGUS arg");
        assert!(resp.starts_with("ERROR unknown command"));
    }
}
