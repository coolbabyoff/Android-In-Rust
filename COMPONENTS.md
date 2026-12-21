# Component inventory — Android In Rust (AIR)

Inventory of AOSP userspace components, assessed for migration to Rust. This is a study document, not an implementation. Every entry notes the AOSP location, current language, interface boundary, and migration suitability.

## Assessment criteria

A component is **suitable for migration** when it scores well on:

- **Bounded interface** — narrow, stable IPC (Binder/AIDL/HIDL) or socket contract.
- **Leaf or near-leaf** — few in-process dependencies on other C++/Java components being rewritten at the same time.
- **No mandatory Java coupling** — can run as a native daemon without the Java framework.
- **Well-defined protocol** — message formats, property names, and SELinux domain are documented.
- **High value / low risk** — widely used by the system but small enough to rewrite and test completely.

Components are ranked: **P1** = first wave, **P2** = second wave, **P3** = deferred.

## Component inventory

| # | Component | AOSP location | Language | Interface | Suitability | Rank |
|---|-----------|---------------|----------|-----------|-------------|------|
| 1 | Property service (`init` property subsystem) | `system/core/init/` | C++ | Unix domain socket + `/dev/binder` get/set properties | Bounded, leaf, used by everything, no Java dependency | P1 |
| 2 | logd / logcat | `system/core/logd/` | C++ | Socket (`/dev/socket/logdrw`), reads kernel log buffer | Small, isolated, read-mostly | P1 |
| 3 | debuggerd / tombstones | `system/core/debuggerd/` | C++ | Socket, signal handling, writes tombstones | Small, narrow, no Java dependency | P1 |
| 4 | servicemanager / hwservicemanager | `system/libhwbinder`, `system/servicemanager` | C++ / Rust | Binder/HWBinder service lookup | Already partly Rust; a natural integration point | P2 |
| 5 | dnsresolver | `system/netd/` | C++ | Binder (AIDL) DNS resolution | Pure logic, well-defined AIDL | P2 |
| 6 | healthd / health HAL | `hardware/interfaces/health`, `system/core/health/` | C++ | Binder HAL + `/sys` polling | Hardware-coupled; defer until HAL strategy settled | P3 |
| 7 | vold | `system/vold/` | C++ | Binder + netlink + sysfs | Complex, storage-coupled, high risk | P3 |
| 8 | installd | `system/installd/` | C++ | Binder + Java framework (`PackageManagerService`) | Deep Java coupling; deferred until framework wave | P3 |
| 9 | netd | `system/netd/` | C++ | Binder + netlink | Large, networking-coupled | P3 |
| 10 | mediaserver / media codec | `frameworks/av/media/` | C++ | Binder + codec HAL | Large, codec/hardware-coupled | P3 |
| 11 | surfaceflinger | `frameworks/native/services/surfaceflinger` | C++ | Binder + graphics HAL | Graphics-coupled; deferred | P3 |
| 12 | audioserver | `frameworks/av/services/audioflinger` | C++ | Binder + audio HAL | Audio-coupled; deferred | P3 |
| 13 | ART runtime | `art/` | C++ | VM runtime | Not a userspace daemon; deferred | P3 |
| 14 | Java framework (`frameworks/base`) | `frameworks/base/` | Java | Binder + SDK API | Largest component; last wave | P3 |

## Components already implemented in Rust

**Three:** the property service (`air_property_service`), logd (`air_logd`), and debuggerd (`air_debuggerd`), implemented in this repository as Milestones 1 and 2.

- Crate: `air_property_service` (host-testable, no Android NDK required)
  - Location: `air_property_service/`
  - Design: in-memory property store, get/set/list over a line-based socket protocol, property name/value validation matching AOSP semantics.
  - Tests: unit tests in `src/` and an integration test in `tests/property_service_test.rs`.
  - Android integration: `src/main.rs` binary entry point binds to `/dev/socket/property_service` under `cfg(target_os = "android")`; `Android.bp` defines Soong `rust_library` + `rust_binary` modules; cross-compiles for `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`.

- Crate: `air_logd` (host-testable, no Android NDK required)
  - Location: `air_logd/`
  - Design: per-log-ID ring buffer store, write/read/clear/list over a line-based socket protocol, log entry validation matching AOSP semantics (log IDs 0..=6, max 4076-byte payloads).
  - Tests: unit tests in `src/` and an integration test in `tests/logd_test.rs`.
  - Android integration: `src/main.rs` binary entry point binds to `/dev/socket/logd` under `cfg(target_os = "android")`; `Android.bp` defines Soong `rust_library` + `rust_binary` modules; cross-compiles for `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`.

- Crate: `air_debuggerd` (host-testable, no Android NDK required)
  - Location: `air_debuggerd/`
  - Design: in-memory crash report store, dump/status/clear/list over a line-based socket protocol, crash report validation matching AOSP semantics (dump types 0..=4, signal numbers 1..=64, non-zero PIDs).
  - Tests: unit tests in `src/` and an integration test in `tests/debuggerd_test.rs`.
  - Design note: `docs/debuggerd_design.md`.
  - Android integration: `src/main.rs` binary entry point binds to `/dev/socket/tombstoned_crash` under `cfg(target_os = "android")`; `Android.bp` defines Soong `rust_library` + `rust_binary` modules; cross-compiles for `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`.

Note: AOSP upstream already ships some Rust components (e.g. parts of `hwservicemanager`, `keymint`, selected HALs). AIR may reuse upstream Rust crates where they match the AOSP version target, but reuse is a separate decision from reimplementation.

## Components suitable for migration — first wave (P1)

The first wave targets small, bounded native daemons with clean socket/Binder contracts and no Java coupling:

1. **Property service** — get/set system properties over a Unix domain socket. Every Android component reads properties, yet the property service itself is a leaf. Rewriting it demonstrates the Rust-for-native-daemon pattern with minimal blast radius.
2. **logd** — serves logcat by reading the kernel log buffer and multiplexing over sockets. Read-mostly, isolated, easy to test against the host kernel's `/dev/log` or a shim.
3. **debuggerd** — generates tombstones on native crashes. Narrow scope, signal/socket driven, no Java dependency.

## First realistic component to reimplement

**The property service.**

Justification (see `ROADMAP.md`):

- Smallest well-defined interface of any system daemon.
- Leaf component: nothing in userspace depends on its internals, only on the property get/set contract.
- High leverage: once in Rust, every other daemon can be tested against a Rust property service.
- No Java framework dependency, so it can be built and unit-tested outside a full AOSP tree.
- Direct C++ analogue in `system/core/init/` to study before rewriting (required development rule).

## Documentation rule

Every component rewritten in Rust must have a design note recorded here (or linked from here) before implementation begins, and must be tested before compatibility is claimed.
