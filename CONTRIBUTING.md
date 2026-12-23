# Contributing

**English** | [简体中文](docs/i18n/CONTRIBUTING.zh-CN.md)

## Environment

Rust stable, edition 2021. Tests on Linux need a CJK font installed; `fonts-noto-cjk` covers the candidate paths.

On Windows, a project path holding non-ASCII characters breaks the lld link, so the build directory moves to a pure ASCII path. That is a machine-local setting in `.cargo/config.toml` and stays untracked:

```toml
[build]
target-dir = "C:/build-ream"
```

## Before committing

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
```

All three block CI, together with a 2 MB cap on the executable. On PowerShell, `scripts/cargo.ps1` forwards the same arguments.

Tests pick the first usable CJK font on the system. To exercise CFF outlines (the common case on Linux and macOS) point `REAM_TEST_FONT` at an OTF:

```
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## Corpus and reference baseline

`samples/corpus` and `samples/word-ref/corpus` stay untracked: the first is the public Apache POI test set, about 4.7 MB; the second is exported by Word, and the same docx renders differently under a different font set.

```
python scripts/fetch-corpus.py              # fetch the corpus listed in samples/corpus.txt
powershell -File scripts/word-export.ps1 samples/corpus samples/word-ref/corpus
python scripts/corpus-convert.py            # full conversion regression
python scripts/paginate-compare.py samples/manual --font <the font Word used>
```

`--font` of `paginate-compare.py` must name the font Word actually used, or a page difference comes from the font rather than the engine. Comparison output goes to `.cmp` and `.corpus-out`, neither of which is tracked.

## Code conventions

- Comments record constraints and reasons: measured Word behaviour, where a field comes from, unit conversions, why a less obvious form is required. Not what the code does, and no decorative prose.
- Constants describing Word behaviour need a sample and a measured difference against an exported PDF. Values from memory are rejected. New findings go into `docs/01-可行性基线.md` with the sample name and before-and-after numbers.
- The parse layer converts twips, EMU and half-points to pt; the layout layer works in pt only.
- Explicit non-goals are listed under 不做 in `docs/00-项目总览.md`, including VBA, encrypted documents and rendering revision marks as-is.
- Comments, log lines and error messages are English, matching the current output. The Chinese font alias table in `font.rs` is data, not prose, and stays in Chinese.

## Documentation

English is the canonical text, and nothing else sits in the repository root. `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md` stay there in English; every translation, including the 简体中文 mirrors of those four policy documents, lives in `docs/i18n/` and reaches its English original through `../../`. A change to a section means the same edit in every file, keeping the section order and the tables identical.

## Star history chart

The README embeds the live chart from `api.star-history.com`; nothing in the repository feeds it. `docs/assets/star-history.svg` is the offline copy and is generated, never edited by hand:

```
GH_TOKEN=<token> python scripts/star-history.py
```

`.github/workflows/star-history.yml` runs the same command weekly with `GITHUB_TOKEN` and commits the result. Regenerate it after the repository is renamed or moved, since the chart takes the full name.

## Commits

- One commit does one thing.
- The subject stays under 60 characters, a statement, with no `feat:` prefix.
- When a change moves pagination, the body records the page count before and after plus the sample name.
