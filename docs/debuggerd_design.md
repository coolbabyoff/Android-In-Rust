# AIR debuggerd Design Document

**Component:** air_debuggerd — Android native crash dumping daemon in Rust  
**AOSP Reference:** `system/core/debuggerd/` at `android15-release`  
**Target:** Android 15 / API level 35  
**Status:** Design (host-testable implementation)

## 1. Overview

`air_debuggerd` is a Rust reimplementation of the AOSP `debuggerd` / `tombstoned` crash
dumping subsystem. It provides the host-testable core: crash report data structures,
tombstone metadata, protocol handling, and an in-memory crash report store.

Android-specific functionality (signal handling, ptrace, /proc inspection, tombstone
file writing to `/data/tombstones`, seccomp) is intentionally excluded from this
milestone and will be added behind `cfg(target_os = "android")` in Milestone 3.

## 2. Component Architecture

Following the established AIR pattern (see `air_property_service`, `air_logd`), the
crate is organized into modules:

```
air_debuggerd/
├── Cargo.toml
├── src/
│   ├── lib.rs         — public API
│   ├── entry.rs       — crash report data structures, dump types, signal info
│   ├── store.rs       — in-memory crash report store (RwLock-protected)
│   ├── validation.rs  — input validation (PID, signal numbers, dump types)
│   ├── protocol.rs    — LogProtocol-style trait abstraction + line protocol
│   └── server.rs      — Unix domain socket server (one request per connection)
└── tests/
    └── debuggerd_test.rs — integration tests over Unix socket pairs
```

### Module responsibilities

| Module | Responsibility | Host-testable? |
|--------|--------------|----------------|
| `entry.rs` | CrashReport struct, DumpType enum, SignalInfo, ThreadInfo, ProcessInfo | Yes |
| `store.rs` | In-memory crash report store, per-PID report storage | Yes |
| `validation.rs` | Validate PID, signal numbers, dump types | Yes |
| `protocol.rs` | `CrashProtocol` trait + `LineProtocol` implementation | Yes |
| `server.rs` | Unix domain socket server, one request per connection | Yes |
| `lib.rs` | Public API re-exports | Yes |

## 3. Data Structures (mirroring AOSP)

### DumpType

Matches AOSP `DebuggerdDumpType` from `common/include/dump_type.h`:
- `NativeBacktrace` — native stack backtrace only
- `Tombstone` — full tombstone
- `JavaBacktrace` — Java thread stack traces
- `AnyIntercept` — intercept any crash type
- `TombstoneProto` — protobuf-format tombstone

### CrashReport

The primary data structure stored per crash event:

```rust
pub struct CrashReport {
    pub pid: u32,                 // target process ID
    pub tid: u32,                 // crashing thread ID
    pub dump_type: DumpType,      // type of dump requested
    pub timestamp: u64,           // nanoseconds since boot
    pub signal: Option<SignalInfo>, // signal that triggered the crash (if any)
    pub process_name: Option<String>,
    pub thread_name: Option<String>,
    pub tombstone_path: Option<String>, // where the tombstone was written (Android only)
}
```

### SignalInfo

```rust
pub struct SignalInfo {
    pub signo: i32,       // signal number (e.g. SIGSEGV=11)
    pub si_code: i32,     // signal code (e.g. SEGV_MAPERR=1)
    pub si_addr: Option<usize>, // fault address (if applicable)
    pub si_pid: u32,      // sending process ID
    pub si_uid: u32,      // sending user ID
}
```

## 4. Socket Protocol (AOSP compatibility)

AOSP `tombstoned` uses seqpacket sockets with a binary `TombstonedCrashPacket`
protocol (`protocol.h`). For host development, `air_debuggerd` uses a line-based
text protocol over Unix domain sockets, abstracted behind the `CrashProtocol` trait.

### Host line protocol commands:

| Command | Arguments | Response |
|---------|-----------|----------|
| `DUMP <pid> <dump_type>` | pid, dump_type name | `OK` or `ERROR <reason>` |
| `STATUS <pid>` | pid | crash report summary or `ERROR not found` |
| `LIST` | — | all crash reports, one per line |
| `CLEAR <pid>` | pid | `OK` or `ERROR not found` |
| `COUNT` | — | total number of crash reports |
| `HELP` | — | list of commands |

### Android protocol (deferred to Milestone 3)

On Android, `CrashProtocol` will be implemented over seqpacket sockets using the
binary `TombstonedCrashPacket` format from `protocol.h`, with SCM_RIGHTS fd passing
for output file descriptors.

## 5. Server

The server accepts connections on a Unix domain socket, reads one request line,
dispatches through `CrashProtocol`, writes one response, then closes. This matches
the pattern used by `air_property_service` and `air_logd`.

Android socket paths (documented, `cfg(target_os = "android")` only):
- `/dev/socket/tombstoned_crash`
- `/dev/socket/tombstoned_intercept`
- `/dev/socket/tombstoned_java_trace`

## 6. Security Considerations

- **Root required**: AOSP `debuggerd` binary requires `getuid() == 0`. The host
  implementation does not enforce this; Android integration will.
- **Signal handling**: Only runs in signal handler context on Android (async-signal
  safe). Host implementation does not handle signals.
- **ptrace**: crash_dump uses ptrace on the crashing process. Not implemented on host.
- **No unsafe code**: All host functionality uses safe Rust.
- **Input validation**: All user inputs (PID, dump type, signal numbers) are validated.

## 7. Host vs. Android functionality

| Feature | Host (this milestone) | Android (Milestone 3+) |
|---------|----------------------|----------------------|
| Crash report storage | ✅ In-memory | ✅ In-memory + file persistence |
| Line protocol | ✅ Unix domain socket | ❌ Binary seqpacket protocol |
| Dump type validation | ✅ | ✅ |
| Signal handling | ❌ | ✅ (signal handler) |
| ptrace / process inspection | ❌ | ✅ |
| Tombstone file writing | ❌ | ✅ (`/data/tombstones`) |
| Socket paths | Documented only | ✅ Bound and served |
| Root requirement | ❌ | ✅ |

## 8. Compatibility Claims

- **Not claimed**: No Android device compatibility. This is a host-testable design
  document and implementation. Compatibility will be claimed only after testing on
  Android (Milestone 3/4), per the AIR development rules.
- **Protocol**: The host line protocol is an AIR-specific debugging interface. It is
  NOT the AOSP binary `TombstonedCrashPacket` protocol. The binary protocol will be
  implemented on Android behind `cfg(target_os = "android")`.

## 9. Test Plan

Unit tests (`src/`):
- CrashReport creation and field access
- DumpType parsing and display
- SignalInfo validation
- CrashReport store: add, retrieve, list, clear, count
- Ring buffer eviction (max reports)
- Protocol: DUMP, STATUS, LIST, CLEAR, COUNT, HELP commands
- Validation: valid/invalid PIDs, dump types, signal numbers

Integration tests (`tests/debuggerd_test.rs`):
- Full stack: client → Unix socket → CrashProtocol → CrashReportStore
- Write then read crash report roundtrip
- Invalid inputs rejected
- Multiple crash reports isolation
