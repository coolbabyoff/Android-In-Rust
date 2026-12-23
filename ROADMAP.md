# Roadmap — Android In Rust (AIR)

Realistic, incremental milestones. No fake implementations: each milestone produces tested, reviewable Rust code, or explicitly produces nothing.

## Milestone 0 — Foundations (this commit)

Deliverables:
- `README.md` — project identity and principles.
- `ARCHITECTURE.md` — target AOSP version (Android 15 / API 35), design pillars.
- `COMPONENTS.md` — component inventory and migration suitability.
- `BUILD.md` — host + Android build integration strategy.
- Root Cargo workspace (virtual, no members yet).
- `.gitignore`, `LICENSE` (Apache 2.0).

Exit criteria: All five foundation questions from the first objective are answered in writing.

## Milestone 1 — First component: property service

**Component:** property service (get/set Android system properties).

**Why first (per COMPONENTS.md):** smallest bounded interface, leaf daemon, high leverage, no Java framework dependency, direct C++ analogue in `system/core/init/` to study before rewriting.

Work:
1. Study AOSP `system/core/init/property_service.cpp` and `property_info.h` — document the property get/set protocol, property namespaces, and SELinux domain.
2. Write a Rust design note (linked from `COMPONENTS.md`) covering the property store, validation rules, and socket protocol.
3. Implement the Rust property service as a host-testable crate (`air_property_service`):
   - in-memory property store
   - property get/set over a Unix domain socket (protocol abstracted behind a trait for host mocking)
   - property name/value validation matching AOSP semantics
4. Unit tests: property set/get, invalid names rejected, value-length limits, namespace separation.
5. `cargo test` passes on host.

Exit criteria:
- Property service crate exists with tests, `cargo test` green on host.
- Design note recorded; AOSP `system/core/init` studied and referenced.
- No claim of Android device compatibility yet (not cross-compiled, not integrated into a system image).

## Milestone 2 — Second and third P1 components

Candidates: `logd` and `debuggerd`. Same pattern: study AOSP source, write design note, implement host-testable crate with tests, `cargo test` green.

Progress:
- `logd` (`air_logd`): ✅ Implemented and tested. Crate exists with 41 tests (32 unit + 9 integration), `cargo test` green on host.
- `debuggerd` (`air_debuggerd`): ✅ Implemented and tested. Crate exists with 43 tests (35 unit + 8 integration), design note at `docs/debuggerd_design.md`, `cargo test` green on host.

Exit criteria: Two additional P1 crates exist with tests; property service still green. ✅ Met.

## Milestone 3 — Android target integration

Progress:
- Android NDK (r25b, 25.1.8937393) installed via sdkmanager ✅
- Rust targets installed: `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` ✅
- `riscv64-linux-android` not available as prebuilt Rust target ❌
- `.cargo/config.toml` with NDK linker configuration ✅
- `Android.bp` with Soong `rust_library` + `rust_binary` for `air_property_service`, `air_logd`, and `air_debuggerd` ✅
- `cargo check --target <abi>` passes for all 3 crates on all 3 available ABIs ✅
- Binary entry points (`src/main.rs`) with `cfg(target_os = "android")` socket binding:
  - `air_property_service` → `/dev/socket/property_service` ✅
  - `air_logd` → `/dev/socket/logd` ✅
  - `air_debuggerd` → `/dev/socket/tombstoned_crash` ✅
- Device/emulator runtime validation ❌ (no Android device/emulator available)

Remaining: Device/emulator runtime validation — at least one Rust daemon must run on Android and pass a smoke test against the C++ counterpart's interface.

Exit criteria: At least one AIR Rust component runs on Android and passes a device-level smoke test against its C++ counterpart's interface. ❌ Not yet met (no device/emulator).

## Milestone 4 — Side-by-side replacement

Replace a C++ daemon with its Rust equivalent in a system image, with SELinux domain/capabilities/path identical to the original. Verify with VTS/CTS-adjacent tests where applicable.

Exit criteria: Compatibility claimed **only after testing** (per development rules). Before this milestone, no Android compatibility claim is made for any AIR component.

## Sequencing principle

Each milestone completes before the next begins. Components are rewritten one at a time. The percentage of Rust code is never a milestone; functionality and tested compatibility are.
