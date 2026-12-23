<div align="center">

<img src="docs/assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Deterministic .docx → .pdf conversion in a single native binary.**

Pure-Rust layout engine, TrueType/CFF subsetter and PDF 1.7 writer — no Office, LibreOffice or browser runtime.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#benchmarks) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)

**English** | [简体中文](docs/i18n/README.zh-CN.md) | [繁體中文](docs/i18n/README.zh-TW.md) | [日本語](docs/i18n/README.ja.md) | [한국어](docs/i18n/README.ko.md)<br>
[Español](docs/i18n/README.es.md) | [Français](docs/i18n/README.fr.md) | [Deutsch](docs/i18n/README.de.md) | [Русский](docs/i18n/README.ru.md) | [Português (BR)](docs/i18n/README.pt-BR.md)

[Capabilities](#capabilities) · [Architecture](#architecture) · [Quick start](#quick-start) · [Benchmarks](#benchmarks) · [Pagination](#pagination-model) · [Known gaps](#known-gaps)

</div>

---

Ream converts `.docx` to PDF 1.7 from a stripped binary of **769,024 B (751 KiB)**. Layout, line breaking, font resolution, subsetting and PDF writing live in `ream-core`, which links **4 direct crates** (`zip` with default features off and only `deflate` enabled, `quick-xml`, `ttf-parser`, `miniz_oxide`) and `16` crates in total across its normal dependency tree. The workspace sets `unsafe_code = "forbid"`, and repeated conversions of the same input with the same font files produce byte-identical PDFs.

![Word vs Ream on page 1 of zh-10p](docs/assets/preview-word-vs-ream.png)

Left: Word `ExportAsFixedFormat` reference PDF. Right: Ream release binary with default font resolution (no `--font` flag). Both pages carry the same non-whitespace characters; page count matches across all 14 pages of `zh-10p`.

## Capabilities

| Area | Support |
|---|---|
| Documents | Multiple sections with per-section page size, margins and orientation (`sectPr`); `docDefaults` plus paragraph, run and table style inheritance along `basedOn`. |
| Character styling | Font size, color, bold, italic, underline and strike styles across Latin, CJK and multi-script runs. |
| Typography and scripts | Per-character CJK/Latin slot selection, `rFonts` and `theme1.xml` `fontScheme` with `themeFontLang` script fonts, East Asian kinsoku line-breaking rules, 1/4 em `autoSpaceDE`/`autoSpaceDN` spacing. |
| Tables | `tblStyle` and default table style inheritance, `gridSpan`, `vMerge`, per-edge `tcBorders` including `nil`, `tcMar`/`tblCellMar`, cell shading, `trHeight` (`atLeast`/`exact`), `cantSplit` and `tblHeader` header repetition. |
| Spacing and breaks | `w:spacing` `auto`/`atLeast`/`exact`, `docGrid` (`type="lines"`) pitch snapping, widow/orphan control, `max(after, before)` between adjacent paragraphs, left/center/right/justified alignment, tabs and dot leaders. |
| Page furniture and fields | Default, first-page and even/odd headers and footers (`titlePg`, `evenAndOddHeaders`), footnotes at the bottom of the reference page, `PAGE`, `NUMPAGES` and `PAGEREF` fields. |
| Images | JPEG embedded directly as DCTDecode without re-decoding; 8-bit non-interlaced PNG (RGB/RGBA) decoded and embedded. |
| PDF output | PDF 1.7, one Type0 CID font per embedded face with `glyf` subsets (CFF outlines converted to TrueType quadratics), FlateDecode streams. |

**Out of scope by design.** VBA macros, encrypted packages, tracked-change markup rendering, OMML math typesetting, floating shapes and text wrapping, EMF/WMF/GIF images, bidirectional reordering and Arabic/Indic complex shaping.

`w:hyperlink` runs produce URI link annotations over the text rectangle; anchored links (`w:anchor` and TOC bookmarks) link to the page holding the bookmark.

## Architecture

Conversion is a straight pipeline through `ream-core/src`, with font loading orchestrated by `lib.rs` and rendering isolated to deterministic passes that touch no OS graphics API.

![Ream conversion pipeline](docs/assets/architecture.svg)

| Module | Responsibility |
|---|---|
| `container.rs` · `xml.rs` | ZIP entry access via `zip` (deflate feature only) and XML traversal helpers built on `quick-xml`. |
| `doc.rs` | Document body, tables, headers/footers and footnote XML parsed into runs, paragraphs, rows and sections. |
| `styles.rs` · `theme.rs` | Style cascade (`basedOn` chains, `docDefaults`, `tblStyle`) and `theme1.xml` font scheme resolution by script. |
| `model.rs` | In-memory document structures shared between parser, layout engine and PDF writer. |
| `font.rs` | Alias table, lazy font directory index, `rFonts` fallback, `themeFontLang` script lookup, per-face `Metrics` (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Line breaking, kinsoku, grid snapping, spacing and justification, pagination, tables, footnotes, tabs, leaders and baseline placement. |
| `subset.rs` | TrueType `glyf` subsetting and CFF cubic-to-quadratic curve conversion at 1/500 em tolerance, emitting TrueType outlines. |
| `image.rs` · `pdf.rs` | JPEG/PNG probing and decoding, PDF 1.7 object graph, content streams, Type0 CID font embedding and link annotations. |

### Design invariants

- **Conditional two-pass pagination**: layout runs once to collect bookmark pages, and runs a second time only when `PAGEREF` references exist.
- **Deterministic iteration**: font names, character sets and used glyph IDs pass through `BTreeSet`/`BTreeMap`; 18/18 manual samples produced byte-identical SHA-256 hashes across repeated runs.
- **Small, auditable dependency surface**: 4 direct crates, `zip` with `default-features = false` and only `deflate` enabled, `unsafe_code` forbidden workspace-wide.

## Quick start

### Build

Requires Rust stable (edition 2021). From the repository root:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

The release profile uses `opt-level="z"`, LTO, `codegen-units=1`, `strip` and `panic="abort"`, yielding 769,024 B. `scripts/cargo.ps1` restores the rustup environment and forwards arguments for shells that do not inherit `RUSTUP_HOME`. On Windows, a project path containing non-ASCII characters breaks lld linking; set `target-dir` to an ASCII directory in an untracked `.cargo/config.toml`.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| Option | Meaning |
|---|---|
| `--font <path>` | Base font file (`.ttf`, `.ttc`, `.otf`). Precedence: `--font` > `REAM_FONT` environment variable > platform candidate list. |
| `--size <pt>` | Font size used when a document declares none; defaults to `10.5` pt. |
| `--single` | Force one font for every character, for glyph-level comparison against Word. |

Platform candidates are checked in order: DengXian / Microsoft YaHei / SimSun / SimHei on Windows, PingFang / Hiragino Sans GB on macOS, Noto Sans CJK / WenQuanYi on Linux. `parse` prints structure counts (paragraphs, tables, runs, characters, font names, sizes, colors) without writing a PDF.

Both commands print a statistics line with output metrics and per-stage timings in milliseconds (one real run; stdout is a single line wrapped here for display — medians in Benchmarks):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### Library

`ream-core` exposes `convert` and `parse_file` directly. Pass any valid `.ttf`, `.ttc` or `.otf` path as `font_path`; additional fonts are resolved from the document and system font directories.

```toml
[dependencies]
ream-core = { path = "path/to/ream/crates/ream-core" }
```

```rust
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stats = ream_core::convert(
        Path::new("input.docx"),
        Path::new("output.pdf"),
        Path::new("C:/Windows/Fonts/msyh.ttc"), // base font file (.ttf, .ttc or .otf)
        10.5,                                  // default font size (pt)
        false,                                 // single_font: force one face for every character
    )?;
    println!("{} pages, {} bytes", stats.pages, stats.pdf_bytes);
    Ok(())
}
```

## Benchmarks

### Binary, memory and output size

| Metric | Measured | Basis |
|---|---|---|
| Stripped release binary | 769,024 B (751.0 KiB) | `opt-level="z"` release profile (`cargo build --release`) |
| Normal crate dependencies | 4 / 16 | Direct / total crates from `cargo tree -p ream-core --edges normal` |
| Peak resident memory (`zh-10p`) | 53.4 MB | Max `PeakWorkingSetSize` via `GetProcessMemoryInfo` over 14 runs, default fonts |
| Process wall time (18 manual samples) | 57.8–184.4 ms | Median per sample over 10 runs, including process spawn and exit |
| Output `pdf` / input `docx` byte ratio (median / total) | 0.48 / 0.60 | 115 converted corpus documents (min per-file median 0.48, max ratio 4.80) |

### Stage timings

| Sample | Pages / glyphs | Load (read), ms | Parse, ms | Layout, ms | Subset, ms | Write, ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Median of 10 runs after 4 warm-up runs on Windows with default font resolution (no `--font`). Font loading is dominated by reading TTF/TTC collections from disk — the figure in parentheses is the pure disk-read time —; layout itself takes 6.55 ms on the 14-page `zh-10p`.

### Word fidelity and corpus

| Suite | Result |
|---|---|
| Manual suite (18 samples with Word reference PDFs) | 18/18 page counts match Word; mean per-page non-whitespace character overlap **99.86%** (17/18 at 100.00%, `zh-table` 97.53%) |
| Public corpus (128 Apache POI / ClusterFuzz files) | **115** converted to valid PDFs (`pdf-fail=0`); **13** malformed archives rejected at ZIP EOCD/CDFH parsing; **0** panics; **51.8 ms** mean internal time (median of 3 warm-cache runs) |
| Corpus subset with Word reference PDFs (15 documents) | **15/15** page counts match Word |
| `bug65649` (16 sections, 21 tables) | **177** pages, matching Word's total; section 6 heading lands on page 87 (Word: 88) |
| Deterministic output (`sha256` of generated PDFs) | **18/18** byte-identical across two consecutive runs |

![Detail crops](docs/assets/detail-crops.png)

### Reproducing the numbers

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` compares non-whitespace character multisets page by page (Sørensen–Dice) against the tracked PDFs in `samples/word-ref/manual/` and looks for the binary at `target/release/ream` unless `REAM_EXE` is set. On this machine default font resolution matches `--font C:\Windows\Fonts\msyh.ttc` (18/18 page counts, 99.86% mean overlap). The public corpus is untracked: rebuild it with `python scripts/fetch-corpus.py` and run `python scripts/corpus-convert.py` (honors `REAM_EXE`) to reproduce the corpus rows. Per-sample coverage notes are in `samples/README.md`.

## Fonts

Fonts are resolved per character rather than per document or per run.

1. **Document declaration**: `w:rFonts` on the run, inherited through its `rStyle`/`pStyle` chain and `docDefaults`, then `theme1.xml` `fontScheme` (`latin`, `ea`, and `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Theme script language**: when `a:ea` is empty, `<a:font script="...">` is selected from `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` is only the fallback for Chinese.
3. **Name to file**: Chinese and Latin aliases (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri, …) map to file stems first, then a lazily built directory index scans system font directories (~6 ms on first query).
4. **Glyph coverage fallback**: characters missing from the chosen face fall back to the secondary font, then Microsoft YaHei and SimSun for Han text (`MS Mincho` falls back to `MS Gothic` when Mincho is absent), then script faces loaded on demand (Hangul, Thai, Devanagari, Hebrew, Arabic, symbols).

- Han characters and Latin letters/digits in the same run can use different faces, each taking its own metric slot; a Han run that names only a Latin face uses the platform Han face and its metrics for line height.
- A quarter em is inserted on each side between Han and Latin/digits as `autoSpaceDE` and `autoSpaceDN` direct; paragraphs can switch this off.
- The `lineGap` declared by a font is excluded for CJK faces (`base_lh = em_height × 1.298`); Latin faces use `em_height + line_gap` (Times-style `1.15` em).
- CFF outlines (Noto CJK on Linux, PingFang on macOS) lack a `glyf` table; cubic curves are converted to quadratics at a 1/500 em tolerance so embedded subsets stay pure TrueType and sharp at high zoom.
- A font file referenced under several names is loaded once; each loaded face is embedded as one Type0 CID font with only its used glyphs.

## Pagination model

Line height is computed from font metrics and `w:spacing`, independent of any rendering surface.

| Rule | Formula |
|---|---|
| Single (`auto` at 1.0) | `base_lh` of each face: CJK faces `1.298 × (ascender − descender) / upem`, Latin faces `(ascender − descender + lineGap) / upem` |
| Multiple (`auto` at factor `m`) | `min(snap(f) × m, snap(f × m))` where `f = base_lh × size` (reduces to `f × m` when `docGrid` is absent) |
| At least (`atLeast`) | `max(point, single)` in points; overrides `docGrid` |
| Exact (`exact`) | `point` in points; overrides `docGrid` |

- **Per-line tallest font**: a line's natural height takes the largest `size × base_lh` across its glyphs, so Latin-only lines inside a CJK paragraph are shorter. Empty paragraphs take their size from the paragraph mark (`w:pPr/w:rPr`).
- **`docGrid` (`type="lines"`)**: `snap` rounds up to the next whole `linePitch`. With a grid of 18 pt and 11 pt SimSun, single, 1.5× and double spacing advance 18, 27 and 36 pt; 10.5 pt Microsoft YaHei in a 15.55 pt grid advances two pitches (31.1 pt) at all three factors. A `docGrid` with `linePitch` but no `w:type` does not snap.
- **Page breaks**: widow/orphan control keeps at least two lines of a paragraph on each side of a break. Adjacent paragraphs on the same page separate by `max(prev.after, next.before)`; `before` is dropped when a paragraph flows onto a new page and deferred `after` resets at a break.
- **Table flow**: rows split at the page bottom by remaining space unless `cantSplit` or `exact` `trHeight` applies (whole rows move unless taller than a page). Leading `tblHeader` rows repeat on each page. `tblStyle` `pPr` line spacing overrides `docDefaults` unless the paragraph or its `pStyle` sets `w:line`.
- **Tabs and baselines**: `w:leader="dot"` steps on a grid anchored at page origin `x=0` with pitch `round(advance × 20) / 20` pt, placing every dot that ends before the target. In table cells each line's baseline sits at `max((font_lh + ascent − descent) / 2, ascent)` below the line-box top.

## Known gaps

| Area | Status |
|---|---|
| `bug65649` section placement | Total page count matches Word (177), but section 6 heading falls on page 87 instead of Word's 88. |
| Footnotes inside tables | Footnote references inside table cells are not attached to the page footnote area; 5 of 6 footnotes in `bug65649` land on Word's pages. |
| Table vertical position (`zh-table`) | Row pitch is close to Word (18.49 vs 18.48 pt) and page-1 character overlap is 98.09%, but ~0.5 pt line-height differences accumulate and push the row labeled `行24` across a page boundary (97.53% mean overlap). |
| Table column widths | Resolved column widths are 1–10 pt off Word's on some tables. |
| Header baseline | Header baselines sit 0.2–2.6 pt below Word's. |
| Watermarks and header shapes | Skipped rather than rendered. |
| Bidirectional text and complex shaping | Characters keep document order; Arabic and Indic text is neither joined nor reordered. |
| Oversized merged cells across pages | `vMerge` slices crossing a page break are placed per remaining space rather than using a dedicated continuation layout. |

## Repository layout

| Path | Contents |
|---|---|
| `crates/ream-core` | Conversion engine: ZIP/XML parsing, style and theme model, fonts, layout, subsetting, PDF writer. |
| `crates/ream-cli` | `ream` CLI front end (`convert`, `parse`). |
| `samples/manual` | Manual `.docx` fixtures (top-level and `latin/`), with XML package source of `zh-sample` in `src/`. |
| `samples/word-ref/manual` | Word reference PDFs for the manual fixtures (tracked so parity checks run without Word). |
| `samples/README.md` | Index of manual fixtures, tested behaviours and corpus composition. |
| `samples/corpus` | Public Apache POI corpus (untracked; rebuilt by `python scripts/fetch-corpus.py` from `samples/corpus.txt`). |
| `scripts` | Corpus download and conversion checks, page-overlap comparison, Word PDF export and `cargo` wrapper. |
| `docs/assets` | SVG diagrams and Word comparison renders embedded in the README. |
| `docs/i18n` | README translations and Simplified Chinese mirrors of policy documents and changelog. |
| `.github/workflows` | `ci.yml`: formatting, Clippy, release tests, build and 2 MB binary size check. |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) for build setup, adding manual samples, coding rules (English comments and CLI output, no `unsafe` code) and CI checks.

Security reports follow [SECURITY.md](SECURITY.md), community conduct follows [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), and released and unreleased changes are listed in [CHANGELOG.md](CHANGELOG.md).

What each manual sample isolates is documented in [samples/README.md](samples/README.md).

## License

Dual-licensed under MIT or Apache-2.0, at your option. Full texts: [LICENSE-MIT](LICENSE-MIT) · [LICENSE-APACHE](LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
