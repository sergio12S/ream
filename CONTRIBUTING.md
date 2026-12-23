# Contributing

**English** | [简体中文](docs/i18n/CONTRIBUTING.zh-CN.md)

## Environment

Rust stable, edition 2021. Tests on Linux need a CJK font installed; `fonts-noto-cjk` covers the candidate paths.

On Windows, a project path holding non-ASCII characters breaks lld linking, so `target-dir` should point to a pure ASCII directory. That is a machine-local setting in `.cargo/config.toml` and stays untracked:

```toml
[build]
target-dir = "C:/build-ream"
```

Python is only needed for optional regression comparison scripts (not for building or testing Ream). Those scripts require Python 3.10+ and PyMuPDF (`pip install pymupdf`).

## Before committing

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
```

All three block CI, together with a 2 MB cap on the executable. On PowerShell, `scripts/cargo.ps1` forwards the same arguments and supplies `RUSTUP_HOME` when unset.

Tests pick the first usable CJK font on the system. To exercise CFF outlines (the common case on Linux and macOS), point `REAM_TEST_FONT` at an OTF:

```sh
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## Corpus and reference baseline

`crates/ream-core/tests/convert.rs` and the tracked Word reference PDFs in `samples/word-ref/manual/` run in CI without Word or Python. The external regression sets stay untracked: `samples/corpus/` is the public Apache POI test set (about 4.7 MB), and `samples/word-ref/corpus/` is optional Word-exported PDFs for that corpus.

```sh
python scripts/fetch-corpus.py     # download the corpus listed in samples/corpus.txt
python scripts/corpus-convert.py   # convert all corpus files and verify output PDFs
python scripts/paginate-compare.py # compare samples/manual against samples/word-ref/manual
```

`paginate-compare.py` and `corpus-convert.py` use `target/release/ream` (`.exe` on Windows) unless `REAM_EXE` points to another binary. Default font resolution matches Word on 18/18 manual page counts; pass `--font <path>` when comparing against references exported with a specific font file. Generated PDFs go to `.cmp/` and `.corpus-out/`, both gitignored.

On Windows with Word installed, `scripts/word-export.ps1` exports Word reference PDFs (`ExportAsFixedFormat`) into a reference directory without overwriting existing PDFs unless `-Force` is passed:

```powershell
powershell -File scripts/word-export.ps1 -Source samples/manual -Target samples/word-ref/manual
```

## Adding a manual sample

1. Create a minimal `.docx` that isolates one layout or format behaviour; place it in `samples/manual/` (or `samples/manual/latin/` for Latin-only cases).
2. Export its Word reference PDF with `scripts/word-export.ps1` into the matching folder under `samples/word-ref/manual/` (never commit Ream-generated PDFs as references).
3. Add one row describing the tested behaviour to the table in `samples/README.md`.
4. Run `python scripts/paginate-compare.py` and `cargo test --release --all`.

## Code conventions

- Comments record constraints and reasons: measured Word behaviour, where a field comes from, unit conversions, and why a less obvious form is required. No restating what the next line does, no third-person narration, no decorative prose.
- Constants describing Word behaviour need a sample and a measured difference against an exported PDF. Values from memory are rejected. Record the sample name and before/after measurements in the commit body and `CHANGELOG.md`.
- The parse layer converts twips, EMU and half-points to pt; the layout layer works in pt only.
- Explicit non-goals are listed under Out of scope in the Capabilities section of `README.md` (including VBA, encrypted packages, tracked-change rendering and floating shapes); known limitations live in Known gaps.
- Comments, log lines, error messages and script CLI output are English. The Chinese and East Asian font alias tables in `font.rs` are lookup data, not prose, and stay in their native scripts.

## Documentation

English is the canonical text and the repository root holds only the English documents (`README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`). All translations live in `docs/i18n/`:

- README translations in the other 9 languages (`README.<locale>.md`), linking to sibling files in the same directory and to `../../README.md` for English.
- Simplified Chinese mirrors of `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md`, linking back through `../../`.

A change to a README section or policy clause updates every translation in the same commit, keeping section order and table columns identical.

## Commits

- One commit does one logical change.
- Commit subjects use English Conventional Commits (`type(scope): summary`, such as `fix(layout): ...` or `docs: ...`) and stay within 72 characters.
- When a change moves pagination, the body records the page count before and after plus the sample name.
