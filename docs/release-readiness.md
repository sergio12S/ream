# Build verification and release boundaries

## Verified private rehearsal, 2026-12-26

The frozen candidate 10 source passed the complete native CI matrix on Ubuntu 24.04, Windows Server 2025, and macOS 15 on both Apple Silicon and Intel. The Windows development matrix previously passed 540 tests for each of five installed fonts (2,700 executions); after a behavior-preserving lint refactor, all 347 historical PDF outputs and eight double-border controls matched byte-for-byte. These are separate measurements, not independent-document counts.

| Target | Native CI tests passed | Packaged executable bytes | Observed host evidence |
|---|---:|---:|---|
| Linux x86-64 musl | 538 (x86-64 Linux CI) | 1,987,536 | ELF64 static PIE, no interpreter or dynamic dependency |
| Windows x64 MSVC | 540 | 1,521,152 | PE32+ x64, imports VC Runtime/UCRT and system DLLs |
| macOS ARM64 | 537 | 1,351,632 | Mach-O, deployment target 11.0.0, SDK 15.5.0 |
| macOS Intel | 537 | 1,608,080 | Mach-O, deployment target 10.12.0, SDK 15.5.0 |

The four native CI jobs ran 2,152 test executions in total, with zero reported failures or ignored tests. The release rehearsal used the same engine source with a branch-only workflow trigger, pinned Rust 1.100.1 and the locked dependency graph. It passed the executable size/architecture gate (2 MiB), third-party crate inventory, 13 Rust standard-library notice copies and their archive round-trip checks, positive strict-mode single/batch conversion, a native equation check, and a negative strict-mode document that correctly reported a recognized omission and retained its PDF. Independent PDF parsing checked text/structure. All four artifacts were downloaded and independently hash-verified; no public release was created.

These verified figures refer specifically to the frozen rehearsal builds, not arbitrary subsequent builds. Measurements for candidate 9 in [the 86-document quality study](../benchmarks/heldout86/README.md) and [throughput study](../benchmarks/throughput86/README.md) remain unchanged and should not be represented as a new candidate-10 blind benchmark. They do not establish universal compatibility.

## Runtime compatibility and licensing

- Linux: no dynamic loader or dynamic library dependency was found in this Linux x86-64 executable. A suitable kernel, architecture, filesystem access and fonts are still required; not every distribution or kernel has been tested.
- Windows: the inspected executable imports VCRUNTIME140.dll, UCRT API-set DLLs and Windows system DLLs (including bcryptprimitives.dll, KERNEL32.dll and ntdll.dll). It is not a fully static Windows executable. A PE header version is not a verified Windows OS compatibility floor. Test on clean supported client installations before making a minimum-version or redistributable-runtime availability promise.
- macOS: both binaries reference the system libSystem.B.dylib. The Mach-O deployment target is a compiler/linker declaration, not a demonstrated minimum supported OS. Actual hosted tests were macOS 15; older versions and unsigned artifact handling have not been tested. The workflow does not sign or notarize binaries. Do not tell users to disable OS security protections.
- The license inventory includes the project's MIT/Apache-2.0 licenses, external Rust crate notices and the actual pinned toolchain standard-library notices. This is **not** proof of complete attribution for OS/toolchain runtimes. The Linux rehearsal installed musl, musl-dev and musl-tools 1.2.4-2; Rust may also provide a separate self-contained libc.a. The next release workflow adds a Linux-only collector for the installed package copyright originals and the identity of any Rust self-contained libc.a, with unpacked manifest/hash verification. Local fixture tests included actual Debian documentation symlinks and simulated musl package metadata; these are not the next real Ubuntu runner test. Resolve actual static link provenance and any additional notice requirements before public binary distribution. Installation records or a candidate archive hash alone do not prove which object was linked.
- The project does not redistribute system fonts as fonts. Embedding rights and redistribution of generated reference PDFs or third-party material still depend on their licenses; a font's fsType flags are technical metadata, not a blanket permission. Confirm fixture and benchmark source provenance/attribution before public visibility. The benchmark folders contain evidence and retrieval scripts, not redistributed source corpus documents.
- A public GitHub source/binary release is separate from publication to a package registry. Registry packages with local path dependencies must meet that registry's requirements; the repository does not claim crates.io readiness.
- Prior local dependency audit evidence and the exception rationale are documented in [dependency audit policy](dependency-audit.md). The private rehearsal branch did not run the separate GitHub security audit workflow. A clean scan of reviewed text blobs and the successful native builds are useful but not a certification of the entire repository's history or arbitrary document safety. Before making the repository public, confirm all exposed refs/history, action artifacts and logs, fixture metadata, contact details and repository settings. See [security policy](../SECURITY.md).

## Local-first maintenance

The repository contains native platform CI, release packaging, cargo-audit and Dependabot configuration, issue and pull request templates, contributor instructions, code of conduct, and dual project licenses. CI and tagged release automation are separate: manual release workflow dispatch builds and checks packages without publishing, and only a matching tag can publish. Scheduled security audit and ordinary Dependabot version-update pull requests are temporarily paused while private GitHub Actions quota is constrained. Dependabot alert and private vulnerability reporting settings are independent and should be confirmed in repository settings; do not claim they are enabled until verified. Restore scheduling and nonzero version-update PR limits only when the maintainer approves resuming automated quota consumption.

Before spending hosted Actions minutes, run locally from the repository root with the pinned toolchain and applicable fonts:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --workspace --no-fail-fast
cargo build --locked --release -p ream-cli
cargo audit --file Cargo.lock
```

Routine CI runs the complete development-profile test suite, then separately builds and smoke-tests the release executable with its actual LTO profile. This avoids repeating release LTO for every integration-test binary, not dropping any tests. On the unchanged candidate-10 source, the local Windows development suite passed 540 tests (61 targets, zero failures or ignored), format and strict Clippy. For release-specific changes, also test the exact release profile and intended input/negative cases; record command, artifact hash and actual outputs. Run the local Python preflight (`PyYAML`, Bash and PowerShell required; on Windows specify Git Bash with `--bash` if necessary): `python -B .github/scripts/check_workflows.py` and `python -B .github/scripts/test_collect_musl_notices.py`. Verify upstream Action commit identities, packaging layout and license hash round-trip locally as well. The static preflight passed three workflow YAML files, 14 explicit Bash blocks and one PowerShell block; nine local musl notice fixtures passed, and all seven pinned external Action metadata files were resolved at their exact official source SHAs. These are not hosted-run results. Do not equate static script checks or mock dependency metadata with real native-runner success. When a new hosted verification is authorized, run one deliberate matrix after local readiness rather than using hosted runs as an iterative debugger.

Formal public visibility or a version tag requires a separate maintainer decision after these checks. Ream intentionally reports known unsupported features as partial; see [compatibility limits](compatibility.md).
