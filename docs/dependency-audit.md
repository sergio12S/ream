# Dependency audit policy

Ream configures `cargo audit` against `Cargo.lock` on push, pull requests and manual security workflow runs. Weekly scheduling and automatic Dependabot version-update PRs are temporarily paused; repository vulnerability alerts and security updates must be confirmed separately. The policy file is `.cargo/audit.toml`.

An ignore entry is **not** a blanket statement that a crate version has no advisories. It is a time-bounded, code-path-specific exception. Every entry below must be removed when the dependency upgrade makes it unnecessary, or revisited when the cited call site changes.

## Fixed XML advisories

### `quick-xml 0.41.0`

The dependency was upgraded from 0.37.5 to 0.41.0 after new chart and native-shape readers introduced namespace resolution. The previous `RUSTSEC-2026-0194` and `RUSTSEC-2026-0195` exceptions were no longer valid and have been removed from `.cargo/audit.toml`. Both advisories identify 0.41.0 as a patched release.

Ream additionally validates XML input with bounded part size (128 MiB), tag size (128 KiB), attribute count (256), QName length (1 KiB), active namespace bindings (256) and declaration bytes (256 KiB), and nesting depth (1024). Duplicate raw QNames and DTDs are rejected. All namespace-aware chart and shape readers use this preflight before constructing namespace tables. A compatibility adapter preserves contiguous escaped text when quick-xml yields separate general-reference events. These are defense-in-depth limits, not a statement that XML parsing is risk-free.

## Candidate scoped exceptions

### `zip 2.6.1` (features: `deflate` only, default features off)

Ream's complete ZIP usage in `crates/ream-core/src/container.rs` is:

- `ZipArchive::new` over a local file;
- `by_index`, `by_name`, `entry.name()`, and bounded `Read::take(...).read_to_end(...)` into memory;
- no `ZipArchive::extract`, no `ZipStreamReader` extraction, no filesystem extraction paths, no symlink creation, and no permission application.

`Cargo.lock` and `cargo tree -p ream-core --edges normal` confirm that the `aes-crypto` feature is disabled and no AES crate is compiled.

| Advisory | Upstream affected operation | Why Ream does not reach it |
|---|---|---|
| `RUSTSEC-2026-0548` / `GHSA-m665-v7pm-7grj` | `ZipStreamReader` extracting using local file headers | Ream uses `ZipArchive` (central directory) and never constructs `ZipStreamReader` or uses local headers. |
| `RUSTSEC-2026-0429` / `GHSA-q7v9-x93c-xqv3` | `ZipArchive::extract` symlink path bypass on large entries | Ream never calls `extract` or writes archive paths to the filesystem. |
| `RUSTSEC-2026-0367` | `extract` applying SUID permission bits on Unix | Ream never applies archived Unix permissions. |
| `RUSTSEC-2026-0368` | `extract` following symlink targets | Ream never extracts entries or follows archive-created symlinks. |
| `RUSTSEC-2026-0369` | `extract` setting permissions through symlinks | Ream never extracts entries or sets filesystem permissions. |
| `RUSTSEC-2026-0545` / `GHSA-8hxf-qr8p-62x4` | AES-encrypted entry premature EOF bypass | AES support is a disabled Cargo feature; Ream opens deflate or stored streams only and never handles AES encryption headers. |

`GHSA-*` IDs are GitHub's aliases for the same `RUSTSEC-*` records, not additional independent vulnerabilities. On GitHub, corresponding Dependabot alerts may be dismissed as `not_used` only after the exact code-path restriction is independently verified, with a link to this document.

Revisit condition: any call to `extract`, `ZipStreamReader`, permission setting, symlink handling, or enabling default/AES features invalidates these exceptions.

## Visible informational warning

### `ttf-parser 0.25.1` (informational, unmaintained)

`RUSTSEC-2026-0192` reports that `ttf-parser` is no longer maintained. It is an informational status notice, **not** a known memory-safety or security vulnerability, and it has no patched `ttf-parser` release. Ream uses `ttf-parser` for read-only metrics, cmap lookup and glyph outline extraction on locally installed fonts. Migrating to `skrifa` is a substantial font-engine change that touches glyph metrics and subsetting; it is tracked as future hardening rather than silently changing text fidelity under a public-readiness patch. This advisory remains visible in audit output and is not ignored.

## Maintainer rules

1. Do not add an advisory to `ignore` without naming the exact unreachable API in this file.
2. Never use broad crate-name ignores.
3. New vulnerability advisories outside `ignore` must fail CI; informational advisories remain visible for review.
4. Dependabot alerts for ignored advisories may be dismissed only with reason `not_used` and a comment linking to this file. Alerts for reachable paths must be fixed by dependency upgrades or code changes.
