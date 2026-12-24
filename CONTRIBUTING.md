# Contributing

**English** | [简体中文](docs/i18n/CONTRIBUTING.zh-CN.md)

## Environment

Rust stable, edition 2021. Tests on Linux need a CJK font installed; `fonts-noto-cjk` covers the candidate paths.

On Windows, a project path holding non-ASCII characters breaks lld linking, so `target-dir` should point to a pure ASCII directory. That is a machine-local setting in `.cargo/config.toml` and stays untracked:

```toml
[build]
target-dir = "C:/build-ream"
```

Building and testing use Cargo and rustc alone. Neither Python, PowerShell wrapper scripts nor a Microsoft Office installation is required.

## Before committing

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
```

All three block CI, together with a 2 MB cap on the executable.

Tests pick the first usable CJK font on the system. To exercise CFF outlines (the common case on Linux and macOS), point `REAM_TEST_FONT` at an OTF:

```sh
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## Corpus and reference baseline

Integration tests in `crates/ream-core/tests/` run inside `cargo test` and compare output against the tracked Word reference PDFs in `samples/word-ref/manual/` without invoking Word: conversion and page counts (`convert.rs`), `keepNext`/`keepLines` pagination (`keep.rs`), font variants, synthetic stroke/shear and PDF font resources (`font_style.rs`), `caps` (`caps.rs`), list numbering (`numbering.rs`), spacing, tables, links, anchors and subsetting.

For ad-hoc checks on a local build, convert a fixture with the release CLI and compare its page count and per-page non-whitespace characters against the matching reference PDF:

```sh
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx target/zh-10p.pdf
```

`--font <path>` pins the base font file when comparing against references exported with a specific face; default font resolution is what CI and the tracked manual references assume.

External regression inputs are untracked. `samples/corpus.txt` lists 128 filenames from `apache/poi` `test-data/document` (branch `trunk`); download them from `https://raw.githubusercontent.com/apache/poi/trunk/test-data/document/<name>` into `samples/corpus/`. Optional locally exported Word reference PDFs for corpus files go into `samples/word-ref/corpus/`. `samples/corpus/`, `samples/word-ref/corpus/`, `.cmp/` and `.corpus-out/` are all gitignored.

## Adding a manual sample

1. Create a minimal `.docx` that isolates one layout or format behaviour; place it in `samples/manual/` (or `samples/manual/latin/` for Latin-only cases).
2. Export its Word reference PDF (`ExportAsFixedFormat`, PDF 1.7) into the matching folder under `samples/word-ref/manual/` (never commit Ream-generated PDFs as references).
3. Add one row describing the tested behaviour to the table in `samples/README.md`, and add a Rust integration test under `crates/ream-core/tests/` for assertions that run without parsing a reference PDF.
4. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --release --all`.

## Code conventions

- Comments record constraints and reasons: measured Word behaviour, where a field comes from, unit conversions, and why a less obvious form is required. No restating what the next line does, no third-person narration, no decorative prose.
- Constants describing Word behaviour need a sample and a measured difference against an exported PDF. Values from memory are rejected. Record the sample name and before/after measurements in the commit body and `CHANGELOG.md`.
- The parse layer converts twips, EMU and half-points to pt; the layout layer works in pt only.
- Explicit non-goals are listed under Out of scope in the Capabilities section of `README.md` (including VBA, encrypted packages, tracked-change rendering and floating shapes); known limitations live in Known gaps.
- Comments, log lines and error messages are English. The Chinese and East Asian font alias tables in `font.rs` are lookup data, not prose, and stay in their native scripts.

## Documentation

English is the canonical text and the repository root holds only the English documents (`README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`). All translations live in `docs/i18n/`:

- README translations in the other 9 languages (`README.<locale>.md`), linking to sibling files in the same directory and to `../../README.md` for English.
- Simplified Chinese mirrors of `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md`, linking back through `../../`.

A change to a README section or policy clause updates every translation in the same commit, keeping section order and table columns identical.

## Commits

- One commit does one logical change.
- Commit subjects use English Conventional Commits (`type(scope): summary`, such as `fix(layout): ...` or `docs: ...`) and stay within 72 characters.
- When a change moves pagination, the body records the page count before and after plus the sample name.

## Releases

1. Bump `[workspace.package] version` in the root `Cargo.toml` (and refresh `Cargo.lock` via `cargo check`), and move entries from `## [Unreleased]` into a dated `## [<version>]` section in `CHANGELOG.md` and `docs/i18n/CHANGELOG.zh-CN.md`.
2. Commit the release change to `main` and confirm `ci` is green on Ubuntu, Windows and macOS.
3. Push tag `v<version>` pointing to that commit. `release.yml` rejects tags that do not match `Cargo.toml`, builds Linux musl (static), Windows MSVC and macOS ARM64/x86_64 archives, runs smoke tests and the 2 MiB size check on native binaries, and uploads all archives plus `SHA256SUMS.txt` to GitHub Releases.
