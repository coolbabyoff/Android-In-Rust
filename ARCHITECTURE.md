# Architecture — Android In Rust (AIR)

This document records the foundational architectural decisions for AIR. It is a living document: decisions are revisited as components are implemented and tested.

## 1. Target AOSP version

**Decision: target Android 15 (API level 35) as the baseline.**

### Rationale

- **Mature and stable.** Android 15 shipped in late 2024. Its framework, native daemon, and HAL interfaces are settled, which is essential when the guiding principle is to preserve compatibility rather than chase novelty.
- **Broad deployment base.** API 35 is a well-deployed release, so reimplementing it targets real-world devices rather than a moving target.
- **Well documented.** The framework, native services, binder contracts, and SELinux policy surface are extensively documented, making it feasible to study AOSP before rewriting (a required development rule).
- **Locally available.** The Android SDK in this environment ships `android-35` platform files, so reference headers and API surface are present without network access.

### Future retarget

The SDK also ships `android-37.0` sources (Android 17). Once the first components are stable and tested against API 35, AIR may retarget to API 37. Retargeting is an explicit, documented milestone — not an implicit drift. Until then, API 35 is the contract.

### Explicitly out of scope

- Targeting a pre-release or daily-mainline AOSP snapshot. Interface churn would violate the "preserve compatibility" principle and make testing meaningless.

## 2. What stays, what gets replaced

| Layer | Decision | Rationale |
|-------|----------|-----------|
| Linux Android kernel | **Keep unchanged** | Core principle. Rust components run on top of it. |
| Binder / HIDL / AIDL IPC | **Preserve as the contract** | Rust components must speak the same IPC as C++/Java counterparts. |
| Native daemons (C/C++) | **Replace progressively in Rust** | Each daemon studied before rewrite; interface preserved. |
| Java framework (`frameworks/base`) | **Studied; replaced where feasible** | Highest value but highest coupling. Deferred until native layer is proven. |
| ART runtime | **Keep initially** | Replacing ART is not required to demonstrate userspace replacement; deferred. |
| HALs | **Preserve interfaces; reimplement selectively** | Hardware compatibility is a core principle; HAL churn avoided. |

## 3. Design pillars

### Binder is the integration seam

Android userspace talks over Binder. Every Rust daemon that replaces a C++ daemon must expose the same Binder interface (AIDL or HIDL as appropriate) so the rest of the system — including unchanged Java framework components — can talk to it without knowing it is Rust.

### Rust components are native executables / shared libraries

AIR Rust code builds as native userspace binaries and libraries that slot into the Android system image in the same layout as the C++ daemons they replace (`/system/bin`, `/system/lib64`, etc.).

### The kernel boundary is respected

Rust components interact with the kernel via standard Linux syscalls (seccomp, epoll, inotify, /dev/binder, /dev/ashmem, etc.) exactly as the C++ daemons do. No custom kernel modules.

### Security boundaries unchanged

SELinux domains, capabilities, and sandboxing applied to a C++ daemon are applied identically to its Rust replacement. Rewriting in Rust never weakens a security boundary.

## 4. Interface compatibility

A Rust replacement is considered complete only when:

- It implements the same Binder/AIDL/HIDL interface as the AOSP component it replaces.
- It passes the same test suites (VTS/CTS where applicable, plus component-specific tests).
- It is integrated into the build so the system image is functionally identical.

Compatibility is claimed **only after testing**, per the development rules.

## 5. Documented but not yet implemented

No component code exists yet (greenfield). This document sets the contract that the first component — and every component after it — must satisfy.
