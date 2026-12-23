# Android Property Service Binary Protocol Design

## Overview

This document describes the binary protocol implementation for the `air_property_service` crate, based on reverse-engineered analysis of [Android 15 AOSP `system/core/init/property_service.cpp`](https://android.googlesource.com/platform/system/core/+/refs/heads/android15-release/init/property_service.cpp).

The protocol runs over a Unix domain socket at `/dev/socket/property_service`, created and managed by `init` during boot.

---

## 1. Protocol Variants

Two binary protocol variants are supported, selected at compile time via `cfg`:

### 1.1 `LineProtocol` (host development — already exists)

Used for host testing with `cargo test`. Clients connect via `UnixStream` and send plain-text commands.

**Supported requests:**
- `GET <name>\n` → responds with property value or empty line
- `SET <name> <value>\n` → responds with `OK` or error
- `LIST` → responds with comma-separated list of property names

**Response format:** Text lines terminated by the server adding `\n`.

**Usage:** `cargo test --package air_property_service --lib -- property_service_test`

---

### 1.2 `BinaryProtocol` (Android runtime — new)

Used when `target_os = "android"`. Clients connect via `UnixStream` and send binary packets.

**Packet framing:** All multi-byte fields are sent as **[uint32_t length (4 bytes, big-endian)] [payload]**. This matches the AOSP `SocketConnection::RecvUint32`/`SendUint32` pattern.

#### 1.2.1 `PROP_MSG_SETPROP` (command = 1)

**Client → Server (3 packets):**

| Field | Type | Description |
|-------|------|-------------|
| `cmd` | `uint32_t` | Must be `1` (PROP_MSG_SETPROP) |
| `name` | `[u8; 32]` | Fixed-32-byte buffer; property name in first `N` bytes (null-terminated, max 31 chars) |
| `value` | `[u8; 92]` | Fixed-92-byte buffer; property value in first `M` bytes (null-terminated, max 91 chars) |

**Server → Client (1 packet):**

| Field | Type | Description |
|-------|------|-------------|
| `result` | `uint32_t` | `PROP_SUCCESS` (0) or `PROP_ERROR_*` code |

---

#### 1.2.2 `PROP_MSG_SETPROP2` (command = 2)

**Client → Server (5 packets):**

| Field | Type | Description |
|-------|------|-------------|
| `cmd` | `uint32_t` | Must be `2` (PROP_MSG_SETPROP2) |
| `name_len` | `uint32_t` | Length of name string in bytes |
| `name` | `u8[name_len]` | Property name as UTF-8 bytes |
| `value_len` | `uint32_t` | Length of value string in bytes |
| `value` | `u8[value_len]` | Property value as UTF-8 bytes |

**Optional: source context (SELinux)**

| Field | Type | Description |
|-------|------|-------------|
| `source_context_len` | `uint32_t` | Length of source context string |
| `source_context` | `u8[source_context_len]` | SELinux source context (optional; if omitted, `getpeercon()` is used) |

**Server → Client (1 packet):**

| Field | Type | Description |
|-------|------|-------------|
| `result` | `uint32_t` | `PROP_SUCCESS` (0) or `PROP_ERROR_*` code |

---

#### 1.2.3 `PROP_MSG_GETPROP` (command = 3) — Get a property value

**Client → Server (2 packets):**

| Field | Type | Description |
|-------|------|-------------|
| `cmd` | `uint32_t` | Must be `3` (PROP_MSG_GETPROP) |
| `name_len` | `uint32_t` | Length of property name string in bytes |
| `name` | `u8[name_len]` | Property name as UTF-8 bytes |

**Server → Client (2 packets):**

| Field | Type | Description |
|-------|------|-------------|
| `value_len` | `uint32_t` | Length of value string in bytes |
| `value` | `u8[value_len]` | Property value as UTF-8 bytes (empty if property not found) |

**Additional:** Server sends `PROP_SUCCESS`/`PROP_ERROR_INVALID_NAME` as the first response packet to indicate command validity.

---

### 1.3 Response Codes

All responses are a single `uint32_t`:

| Code | Value | Meaning |
|------|-------|---------|
| `PROP_SUCCESS` | `0` | Operation succeeded |
| `PROP_ERROR_INVALID_NAME` | `1` | Property name failed validation |
| `PROP_ERROR_INVALID_VALUE` | `2` | Property value too long (>91 chars) |
| `PROP_ERROR_READ_DATA` | `3` | Error reading request data |
| `PROP_ERROR_PERMISSION_DENIED` | `13` | SELinux permission denied |
| `PROP_ERROR_SET_FAILED` | `4` | Property set failed (e.g., read-only) |
| `PROP_ERROR_INVALID_CMD` | `5` | Unknown command code |

These codes match the `PropertyError` enum in the existing AIR implementation.

---

### 1.4 SELinux Integration

The server obtains peer credentials via `getsockopt(s, SOL_SOCKET, SO_PEERCRED, &ucred, &len)`. The `ucred` struct provides `{pid, uid, gid}`.

These peer credentials are useful for:
- Identifying the connecting process (PID)
- Checking the connecting user (UID) and group (GID)
- Basic permission filtering based on UID

**SELinux context retrieval**: The server does NOT currently implement `getpeercon()` to retrieve the full SELinux security context. The `source_context` field in `PROP_MSG_SETPROP2` is accepted as client-supplied metadata but is **NOT trusted** as an authorization mechanism. Actual SELinux permission checking via `selinux_check_access()` requires the Android NDK and `getpeercon()` calls, which are behind `cfg(target_os = "android")` and not available in the host testing mode.

The `source_context` provided via `PROP_MSG_SETPROP2` is stored as metadata but is explicitly **NOT** used to replace or supplement SELinux authorization. Permission enforcement must rely on the Android SELinux subsystem when running on device, not on client-provided context strings.

For `PROP_MSG_SETPROP`, the peer credentials (PID, UID, GID) obtained via `getsockopt SO_PEERCRED` are available for inspection but are insufficient for full SELinux authorization.

### 1.5 Property Validation Rules (AOSP-compliant)

| Rule | Description |
|------|-------------|
| Name must start with `[A-Za-z_]` | First character must be a letter or underscore |
| Name body `[A-Za-z0-9_.]` | Subsequent characters letters, digits, underscore, dot |
| Name max 31 characters | `PROP_NAME_MAX = 31` |
| Value max 91 characters | `PROP_VALUE_MAX = 91` |
| Empty names rejected | `""` is not a valid property name |
| Empty values allowed | `""` is a valid property value (property exists with empty value) |

These rules are already implemented in `air_property_service/src/validation.rs` and must be preserved.

### 1.6 Security Architecture

| Component | Host-side | Android-side |
|-----------|-----------|--------------|
| **Peer credentials (PID/UID/GID)** | Retrieved via `getsockopt(SO_PEERCRED)` — available for diagnostics | Same syscall on device, usable for permission filtering |
| **SELinux context** | NOT implemented (requires `getpeercon()` from Android NDK) | `getpeercon()` retrieves the peer's SELinux security label |
| **Client-provided source_context** | Accepted as optional metadata in `PROP_MSG_SETPROP2` but NOT trusted for authorization | Same — never used to replace `getpeercon()` results |
| **Permission checks** | Disabled in host mode | `selinux_check_access()` via Android NDK |

---

---

### 1.5 Property Validation Rules (AOSP-compliant)

| Rule | Description |
|------|-------------|
| Name must start with `[A-Za-z_]` | First character must be a letter or underscore |
| Name body `[A-Za-z0-9_.]` | Subsequent characters letters, digits, underscore, dot |
| Name max 31 characters | `PROP_NAME_MAX = 31` |
| Value max 91 characters | `PROP_VALUE_MAX = 91` |
| Empty names rejected | `""` is not a valid property name |
| Empty values allowed | `""` is a valid property value (property exists with empty value) |

These rules are already implemented in `air_property_service/src/validation.rs` and must be preserved.

---

## 2. Design Recommendations for AIR Implementation

### 2.1 Protocol Trait Extension

Extend the existing `Protocol` trait (currently with `handle(&self, store, line: &str) -> String`) to support the binary protocol. The cleanest approach is to add a second trait or use a strategy pattern.

**Recommendation:** Add `BinaryProtocol` trait alongside existing `LineProtocol`:

```rust
pub trait Protocol: Send + Sync {
    fn handle(&self, store: &PropertyStore, line: &str) -> String;  // host LineProtocol
}

pub trait BinaryProtocol: Send + Sync {
    fn handle_setprop(&self, store: &PropertyStore, name: &str, value: &str) -> Result<(), PropertyError>;
    fn handle_getprop(&self, store: &PropertyStore, name: &str) -> Result<String, PropertyError>;
}
```

Or alternatively, make the existing trait object-based with `cfg` dispatch:

```rust
pub enum ProtocolMode {
    Line,     // host binary
    Binary,   // Android binary
}
```

### 2.2 Server Binary Handling

The server (`air_property_service/src/server.rs`) already has `UnixListener` binding. Add a `Protocol` selector that dispatches based on the first byte/uint32 command:

1. Read first uint32_t as command code
2. Branch to `SETPROP`, `SETPROP2`, or `GETPROP` handler
3. Each handler reads the remaining fields per the protocol spec
4. Calls `PropertyStore` operations (already validated)
5. Sends response uint32_t result code

### 2.3 Host / Android Compatibility

Use `cfg(target_os = "android")` to gate the binary protocol code:

- **Host** (`not(target_os = "android")`): Use `LineProtocol` with text-based `GET`/`SET` over Unix socket. Existing tests continue to pass.
- **Android** (`target_os = "android"`): Use `BinaryProtocol` with binary packet format.

Both protocols share the same `PropertyStore` and `validation` logic — only the wire format differs.

### 2.4 Required Changes

1. **`air_property_service/src/protocol.rs`**: Add `BinaryProtocol` trait with `handle_setprop`/`handle_getprop` methods
2. **`air_property_service/src/server.rs`**: Add binary protocol request dispatcher that reads command byte and routes to correct handler
3. **`air_property_service/src/main.rs`**: Ensure `run()` function uses the protocol trait (already mostly done)
4. **`air_property_service/src/lib.rs`**: Export `BinaryProtocol` trait if needed externally
5. **Tests**: Add binary protocol integration tests (host-side, using mock streams)

### 2.5 What Requires Android-Specific Code

| Component | Host-side | Android-side |
|-----------|-----------|--------------|
| Socket path | N/A (use random temp path) | `/dev/socket/property_service` |
| Protocol format | Text line-based (`GET`/`SET`) | Binary (uint32_t command + payload) |
| SELinux checks | Disabled (host mode); `getsockopt(SO_PEERCRED)` available for PID/UID/GID | `getpeercon()` for full SELinux context; `selinux_check_access()` for permission enforcement |
| Property persistence | In-memory only | Persisted by `init` ramdisk |
| Property info queries | Not needed | `property_info_area->GetPropertyInfo` for target context |
| **Peer credentials** | `getsockopt(SO_PEERCRED)` retrieves PID, UID, GID | Same syscall on device, usable for UID-based filtering |
| **SELinux context** | NOT implemented; `getpeercon()` required | `getpeercon()` retrieves the peer's SELinux security label |

---

### 2.6 Migration Path

1. **Phase 1** (current): Implement `BinaryProtocol` trait alongside `LineProtocol`
2. **Phase 2**: Update server to auto-detect protocol based on first command packet (or use different socket path)
3. **Phase 3**: When targeting actual Android, the binary protocol is used over `/dev/socket/property_service`
4. **Phase 4**: Remove `LineProtocol` once binary protocol is proven on device

---

## 3. Implementation Priority

1. **Add `BinaryProtocol` trait** to `protocol.rs` — the core abstraction
2. **Update `server.rs`** to dispatch binary commands
3. **Implement `BinaryProtocol` for `LineProtocol`** on host (dual-mode, using text commands with different semantics, or separate struct)
4. **Implement `BinaryProtocol` for a new `BinaryProtocolStruct`** for Android use
5. **Add integration tests** for binary protocol on host (using `UnixStream`)
6. **Run `cargo test --workspace`** to verify all 111 tests still pass
7. **Run `cargo clippy --workspace --all-targets`** and `cargo fmt --all -- --check`
