# Build integration — Android In Rust (AIR)

Strategy for building AIR's Rust components and integrating them into an Android system image, without sacrificing compatibility with the existing AOSP build and the unchanged Linux kernel.

## Two build modes

AIR supports two build modes during the incremental replacement phase:

| Mode | Toolchain | Purpose |
|------|-----------|---------|
| **Host development** | Cargo, host target (`x86_64-unknown-linux-gnu`) | Write, unit-test, and iterate on Rust components quickly. No Android NDK required. |
| **Android target** | Cargo + Android NDK (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `riscv64-linux-android`) | Produce native binaries/libraries for the Android system image. |

Host mode is the default for development. Android-target builds are run only when a component is ready for device integration. This respects the rule: "Never sacrifice functionality just to increase the percentage of Rust code" — components are proven on host before targeting Android.

## 1. Host development (default)

The root `Cargo.toml` is a virtual workspace. Components are added as members as they are implemented.

```toml
# Root Cargo.toml (virtual workspace)
[workspace]
members = []
resolver = "2"
```

Each component crate:

```toml
[package]
name = "air_property_service"
version = "0.1.0"
edition = "2024"

[dependencies]
# only host-available crates during early development
```

Run:

```bash
cargo build
cargo test        # unit tests on host
cargo clippy      # lint
cargo fmt         # format
```

Host-mode tests exercise pure-Rust logic (property parsing, validation, storage). Android-specific syscalls (`/dev/binder`, property sockets) are abstracted behind traits so they can be mocked on host and implemented on Android.

## 2. Android target integration

AOSP already has first-class Rust support in its build system (Soong/Blueprint): `rust_binary`, `rust_library`, `rust_ffi`, `rust_proc_macro`, etc., available since Android 12/13. AIR leverages this rather than inventing a separate build.

### Environment setup (completed)

The Android NDK (r25b, version 25.1.8937393) is installed at
`/home/aos/Android/Sdk/ndk/25.1.8937393`. The NDK provides the `clang` linker
for Android targets, which `rustc` invokes automatically for `...-android`
targets.

Cargo cross-compilation is configured in `.cargo/config.toml`, which maps each
Android target to its NDK `clang` linker:

- `aarch64-linux-android` → `aarch64-linux-android33-clang`
- `armv7-linux-androideabi` → `armv7a-linux-androideabi33-clang`
- `x86_64-linux-android` → `x86_64-linux-android33-clang`
- `riscv64-linux-android` → `riscv64-linux-android33-clang` (Rust target not
  available as prebuilt; see limitations below)

Rust targets installed via `rustup target add`:
- `aarch64-linux-android` ✅
- `armv7-linux-androideabi` ✅
- `x86_64-linux-android` ✅
- `riscv64-linux-android` ❌ (not available as prebuilt artifact; low-tier target)

### Integration options (in preference order)

**Option A — Build inside AOSP via Soong (preferred for system image).**

AIR Rust components become Soong modules within an AOSP source tree. The
`Android.bp` at the repository root defines `rust_library` and `rust_binary`
modules for `air_property_service`:

```bp
// Android.bp
rust_library {
    name: "air_property_service_lib",
    crate_name: "air_property_service",
    srcs: ["src/lib.rs", "src/protocol.rs", "src/server.rs", "src/store.rs", "src/validation.rs"],
    target: { android: { enabled: true } },
}

rust_binary {
    name: "air_property_service",
    crate_name: "air_property_service_bin",
    srcs: ["src/main.rs"],
    rustlibs: ["air_property_service_lib"],
    target: { android: { enabled: true } },
}
```

The resulting binary lands in the system image alongside C++ daemons
(`/system/bin/`), speaking the same socket contract. SELinux domains and
capabilities are assigned identically to the C++ daemon being replaced via
the component's `init.rc`.

**Option B — Cargo cross-compile + prebuilt module (for iteration outside a full AOSP tree).**

Cross-compile with the Android NDK:

```bash
cargo check --target aarch64-linux-android   # all crates
cargo build --target aarch64-linux-android -p air_property_service
```

The output binary is packaged as a Soong `prebuilt` module and copied into the
system image.

Option B is used for local device iteration when a full AOSP checkout is not
available; Option A is the canonical integration path.

### Toolchain requirements

- Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi`,
  `x86_64-linux-android` (match AOSP device ABIs; `riscv64-linux-android`
  not available as prebuilt Rust target).
- Add targets: `rustup target add <target>`
- Linker: NDK `clang` via `.cargo/config.toml`
- NDK: installed via `sdkmanager --install "ndk;25.1.8937393"`

### Android-specific dependencies

Crates that talk to Android kernel interfaces (`/dev/binder`, `ashmem`,
property sockets) are gated behind `target_os = "android"` cfg and feature
flags. They are not required for host unit tests.

### Cross-compilation status

| Target | Status |
|--------|--------|
| `aarch64-linux-android` | ✅ All 3 crates compile |
| `armv7-linux-androideabi` | ✅ All 3 crates compile |
| `x86_64-linux-android` | ✅ All 3 crates compile |
| `riscv64-linux-android` | ❌ Rust target not available as prebuilt |

### Soong integration status

`Android.bp` at repository root defines `rust_library` + `rust_binary` Soong
module pairs for all three crates:

- `air_property_service` — `air_property_service_lib` / `air_property_service`
- `air_logd` — `air_logd_lib` / `air_logd`
- `air_debuggerd` — `air_debuggerd_lib` / `air_debuggerd`

## 3. Integration contract with AOSP

A Rust replacement is integrated into the build only when:

1. It builds as a Soong `rust_binary` / `rust_library` (or Cargo cross-compile prebuilt).
2. It exposes the same Binder/AIDL/HIDL interface as the C++ daemon it replaces.
3. It is assigned the same SELinux domain, user/group, and capabilities as the original.
4. It is placed in the same system-image path (`/system/bin`, `/system/lib64`, etc.).
5. It passes the component's test suite on the target ABI.

Until all five hold, the C++ daemon remains in the system image; the Rust version runs side-by-side in host/test mode.

## 4. CI / verification

- `cargo test` on every change (host).
- Cross-compile check for all four Android ABIs (cargo check, no device needed).
- Device integration test only after the five integration-contract conditions above are met.
