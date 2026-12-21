# Android In Rust (AIR)

<p align="center">
  <img src="logo.png" alt="Android In Rust official logo" width="700">
</p>

<p align="center">
  <strong>Android Recreated In Rust.</strong>
  <br>
  Rebuilding Android with Rust, one component at a time.
</p>

<p align="center">
  <a href="https://github.com/coolbabyoff/Android-In-Rust">
    <img src="https://img.shields.io/badge/GitHub-Repository-black?style=flat-square&logo=github" alt="GitHub">
  </a>
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=flat-square&logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/Platform-Android-green?style=flat-square&logo=android" alt="Android">
  <img src="https://img.shields.io/badge/Reference-AOSP-blue?style=flat-square" alt="AOSP">
  <img src="https://img.shields.io/badge/Status-Early%20Development-yellow?style=flat-square" alt="Development status">
</p>

---

> [!WARNING]
> **Vibe-coded project**
>
> Android In Rust (AIR) is a vibe-coded project developed with significant assistance from AI coding tools.
>
> All code is experimental and may contain bugs, incomplete implementations or architectural issues.
>
> AI-generated contributions are not guaranteed to be correct, secure or production-ready. Human review, testing and validation are required.
>
> **Use at your own risk. This project is not ready for production use.**

## About

**Android In Rust (AIR)** is an open-source project aiming to progressively reimplement the Android Open Source Project (AOSP) using Rust.

The idea is simple but ambitious: take the Android operating system and rebuild its internal software components with Rust as the primary programming language.

AIR is not a new operating system inspired by Android. It is a project focused on recreating Android itself while preserving its architecture, functionality and compatibility.

The existing Linux kernel will remain unchanged. The primary focus is Android userspace, system services, native components and, eventually, parts of the Android framework.

## Vision

Android is built on a combination of Linux, C, C++, Java, Kotlin and other technologies.

Although these technologies have served Android well, systems programming can benefit significantly from Rust's memory-safety guarantees and modern language features.

AIR aims to explore a different approach to Android development.

Our vision is to build an Android implementation that is:

- **Memory-safe:** Reduce memory-related vulnerabilities by using safe Rust.
- **Reliable:** Improve the robustness of system components.
- **Modern:** Adopt modern systems programming practices.
- **Modular:** Develop independent and maintainable components.
- **Compatible:** Preserve the existing Android ecosystem.
- **Open source:** Make development transparent and accessible.

## Core Principles

AIR follows several fundamental principles.

| Principle | Description |
|---|---|
| Rust-first | Rust is the primary language for new eligible components. |
| AOSP-based | Android Open Source Project remains the reference. |
| Compatibility | Preserve existing Android interfaces whenever possible. |
| Incremental migration | Replace components progressively. |
| Linux-based | Keep the Android Linux kernel. |
| Security | Minimize unsafe code and memory-safety risks. |
| Open development | Document decisions and share progress. |

## Architecture

AIR follows the architecture of Android rather than introducing an entirely new operating system architecture.

The long-term objective is to replace selected implementations while maintaining compatibility between old and new components.

### Target architecture

```text
+---------------------------------------+
|             Applications              |
|                 APK                   |
+---------------------------------------+
                    |
+---------------------------------------+
|           Android API Layer           |
+---------------------------------------+
                    |
+---------------------------------------+
|         Android Framework             |
|       Progressive Rust Migration      |
+---------------------------------------+
                    |
+---------------------------------------+
|          AIR System Components        |
|                                       |
|  Init | Services | IPC | Permissions  |
|                                       |
+---------------------------------------+
                    |
+---------------------------------------+
|           Native System Layer         |
|                                       |
|       Rust | C++ | C | JNI             |
+---------------------------------------+
                    |
+---------------------------------------+
|          Android Hardware HAL         |
+---------------------------------------+
                    |
+---------------------------------------+
|              Linux Kernel             |
+---------------------------------------+
```

This represents the intended direction of the project, not the current implementation.

### Main development areas

**1. System initialization**

Study and progressively reimplement Android's initialization infrastructure.

**2. System services**

Develop Rust implementations of suitable Android system services while maintaining their existing interfaces.

**3. Inter-process communication**

Investigate Binder and its Rust interfaces to maintain communication between Android processes.

**4. Permissions and security**

Explore Rust implementations of suitable permission-related components without breaking Android's security model.

**5. Android Framework**

Investigate how existing framework functionality can be progressively migrated while preserving public Android APIs and application compatibility.

**6. Native system components**

Replace suitable C and C++ components with Rust where technically and architecturally possible.

## Technology Stack

| Technology | Role |
|---|---|
| Rust | Primary development language |
| AOSP | Android source code and architecture |
| Linux Kernel | Operating system kernel |
| Soong | Android build system |
| Cargo | Rust development and testing |
| Binder | Inter-process communication |
| Android HAL | Hardware abstraction |
| JNI / FFI | Interoperability with existing components |
| Git | Version control |

AIR will use existing Android infrastructure whenever possible instead of unnecessarily recreating already functional components.

## Development Roadmap

AIR is a long-term experimental project. Development will take place through small, independently testable milestones.

### Phase 1 — Research and foundations

- [ ] Analyze AOSP architecture.
- [ ] Select the target AOSP branch.
- [ ] Identify existing Rust implementations in AOSP.
- [ ] Identify components suitable for migration.
- [ ] Establish the AIR architecture.
- [ ] Document compatibility requirements.
- [ ] Establish development conventions.

### Phase 2 — AIR Core

- [ ] Study Android Init.
- [ ] Design the first Rust system component.
- [ ] Establish Rust integration with Soong.
- [ ] Create automated tests.
- [ ] Establish component communication interfaces.

### Phase 3 — System components

- [ ] Investigate Service Manager.
- [ ] Study Android system services.
- [ ] Develop suitable Rust implementations.
- [ ] Investigate permission management.
- [ ] Preserve compatibility with existing interfaces.

### Phase 4 — Binder and IPC

- [ ] Analyze Binder architecture.
- [ ] Study existing Rust Binder support.
- [ ] Develop and test compatible Rust components.
- [ ] Validate communication between Rust and existing Android processes.

### Phase 5 — Android Framework

- [ ] Analyze framework dependencies.
- [ ] Identify suitable migration boundaries.
- [ ] Investigate Rust interoperability with Java and C++.
- [ ] Preserve Android API compatibility.
- [ ] Develop experimental Rust alternatives.

### Phase 6 — System integration

- [ ] Integrate AIR components into AOSP.
- [ ] Configure Android build definitions.
- [ ] Compile experimental Android images.
- [ ] Test using an Android emulator.
- [ ] Validate system initialization.
- [ ] Test Android applications.
- [ ] Evaluate hardware compatibility.

### Phase 7 — Long-term development

- [ ] Expand Rust coverage.
- [ ] Reduce legacy native code dependencies.
- [ ] Improve reliability and security.
- [ ] Expand automated testing.
- [ ] Work toward a functional AIR Android build.

**Important:** All roadmap items are objectives. A checked item must represent a completed and verified implementation.

## Repository Structure

The repository will progressively adopt a modular structure.

An example of the planned organization:

```text
Android-In-Rust/
│
├── README.md
├── logo.png
├── LICENSE
│
├── docs/
│   ├── architecture.md
│   ├── roadmap.md
│   ├── compatibility.md
│   └── development.md
│
├── rust/
│   ├── init/
│   ├── services/
│   ├── permissions/
│   ├── ipc/
│   └── runtime/
│
├── integration/
│   └── aosp/
│
├── tests/
│
└── scripts/
```

This is a proposed organization, not a description of files that necessarily exist today.

## Compatibility

Compatibility is one of the most important objectives of AIR.

The project aims to preserve:

- Android APK compatibility.
- Existing Android application APIs.
- Android system interfaces.
- Binder communication.
- Android HAL compatibility.
- Existing hardware support.
- Android's permission and security architecture.

Compatibility must be validated through real builds and tests.

AIR does not currently guarantee that existing Android applications or devices will work with an experimental implementation.

## Security

Rust provides strong memory-safety guarantees when used correctly.

AIR intends to use these capabilities to improve the security of Android's system components.

Security priorities include:

- Prefer safe Rust.
- Minimize unsafe code.
- Review FFI boundaries carefully.
- Validate external inputs.
- Use explicit error handling.
- Test critical system components.
- Preserve Android's existing security boundaries.

Rust alone does not guarantee a secure operating system. Security must be evaluated across the entire platform.

## Development Environment

Development is expected to use a Linux-based environment.

The main tools include:

- Git
- Rust toolchain
- AOSP source tree
- Soong build system
- Android SDK tools
- Android emulator
- ADB

Detailed setup and build instructions will be provided once the first integration workflow is established.

## Building

**AIR is currently in early development.**

A complete build procedure is not yet available.

The initial development phase focuses on AOSP research, architecture and establishing the first Rust components.

Build instructions will be added when a reproducible build workflow exists.

## Contributing

Contributions from developers, Rust enthusiasts and Android researchers are welcome.

Before contributing:

1. Read the project documentation.
2. Check existing issues.
3. Discuss major architectural changes.
4. Follow Rust coding conventions.
5. Include tests with new functionality.
6. Document important technical decisions.

All contributions should prioritize correctness, compatibility, security and maintainability.

## Project Status

| Area | Status |
|---|---|
| Project architecture | Planning |
| AOSP integration | Not established |
| Rust system components | Experimental / planned |
| Android Init replacement | Planned |
| Binder integration | Research |
| Framework migration | Planned |
| Complete Android build | Not available |

The status of each area will be updated as development progresses.

## Licensing

AIR's licensing and contribution policy must account for the licenses of AOSP components and any third-party code incorporated into the project.

The project license will be explicitly documented once established.

AIR is an independent community project. It is not affiliated with, sponsored by or endorsed by Google.

Android is a trademark of Google LLC.

## Project Information

| Property | Information |
|---|---|
| Name | Android In Rust |
| Acronym | AIR |
| Owner | coolbabyoff |
| Main language | Rust |
| Reference project | Android Open Source Project |
| Kernel | Linux |
| Development model | Open source |
| Current stage | Early Development |

## Links

- [GitHub Repository](https://github.com/coolbabyoff/Android-In-Rust)
- [Issues](https://github.com/coolbabyoff/Android-In-Rust/issues)
- [Pull Requests](https://github.com/coolbabyoff/Android-In-Rust/pulls)
- [Android Open Source Project](https://source.android.com/)
- [Rust Language](https://www.rust-lang.org/)

---

<p align="center">
  <img src="logo.png" alt="Android In Rust" width="280">
  <br><br>
  <strong>ANDROID IN RUST</strong>
  <br>
  Android Recreated In Rust.
  <br><br>
  Built with Rust. Based on Android. Open to everyone.
</p>
