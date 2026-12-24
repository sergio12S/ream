<div align="center">

<img src="docs/assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Deterministic .docx → .pdf conversion in a single native binary.**

Pure-Rust layout engine, TrueType/CFF subsetter and PDF 1.7 writer — no Office, LibreOffice or browser runtime.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-828.5%20KiB-blue)](#benchmarks) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)

**English** | [简体中文](docs/i18n/README.zh-CN.md) | [繁體中文](docs/i18n/README.zh-TW.md) | [日本語](docs/i18n/README.ja.md) | [한국어](docs/i18n/README.ko.md)<br>
[Español](docs/i18n/README.es.md) | [Français](docs/i18n/README.fr.md) | [Deutsch](docs/i18n/README.de.md) | [Русский](docs/i18n/README.ru.md) | [Português (BR)](docs/i18n/README.pt-BR.md)

[Capabilities](#capabilities) · [Architecture](#architecture) · [Quick start](#quick-start) · [Benchmarks](#benchmarks) · [Pagination](#pagination-model) · [Known gaps](#known-gaps)

</div>

---

Ream converts `.docx` to PDF 1.7 from a single stripped binary of **848,384 B (828.5 KiB)**. Container parsing, style cascade, font resolution, layout, subsetting and PDF writing live in `ream-core`, which links **4 direct crates** (`zip` with only `deflate` enabled, `quick-xml`, `ttf-parser`, `miniz_oxide`; 16 external crates in the normal dependency tree). Workspace-wide `unsafe_code = "forbid"` and ordered (`BTreeSet`/`BTreeMap`) iteration make repeated conversions of the same input with the same fonts byte-identical.

![Word vs Ream on page 1 of zh-10p](docs/assets/preview-word-vs-ream.png)

Left: Word `ExportAsFixedFormat` reference PDF. Right: Ream release binary with default font resolution (no `--font` flag). Both pages carry the same non-whitespace characters; page count matches across all 14 pages of `zh-10p`.

## Capabilities

| Area | Support |
|---|---|
| Documents | Multiple sections with per-section page size, margins and orientation (`sectPr`); `docDefaults` plus paragraph, run and table style inheritance along `basedOn`. |
| Character styling | Font size, `w:color` (`auto` breaks style color inheritance), bold, italic, `w:caps`, underline and strike across Latin, CJK and multi-script runs. Color is emitted for glyph fills, synthetic bold strokes and decorations; real bold/italic faces are used when available with PDF stroke and shear fallback. |
| Typography and scripts | Per-character CJK/Latin slot selection, `rFonts` and `theme1.xml` `fontScheme` with `themeFontLang` script fonts, East Asian kinsoku line-breaking rules, 1/4 em `autoSpaceDE`/`autoSpaceDN` spacing. |
| Tables | Table style `pPr` spacing cascade, `tblStylePr` conditional character formatting and cell shading selected by `tblLook` (`wholeTable`, row/column bands, first/last rows and columns, corner cells), `gridSpan`, `vMerge`, per-edge `tcBorders` including `nil`, `tcMar`/`tblCellMar`, `trHeight` (`atLeast`/`exact`), `cantSplit` and `tblHeader` header repetition. Table `tblInd` positioning follows `settings.xml` `compatibilityMode` (border offset for 15 and later, first-cell text offset for 14 and earlier), with `w:tblPr/w:jc` horizontal alignment (`left`, `center`, `right`). |
| Lists and numbering | `word/numbering.xml` `abstractNum`/`num` levels, `lvlOverride` merging, `w:numPr` label templates, indents and `suff` separators; `decimal`, `decimalZero`, `upperLetter`/`lowerLetter`, `upperRoman`/`lowerRoman` and `ordinal` formats. |
| Spacing and breaks | `w:spacing` `auto`/`atLeast`/`exact`, `docGrid` (`type="lines"`) pitch snapping, widow/orphan control, `w:keepNext` and `w:keepLines` pagination, `max(after, before)` between adjacent paragraphs, left/center/right/justified alignment, tabs and dot leaders. |
| Page furniture and fields | Default, first-page and even/odd headers and footers (`titlePg`, `evenAndOddHeaders`), footnotes at the bottom of the reference page, `PAGE`, `NUMPAGES` and `PAGEREF` fields. |
| Images | JPEG embedded directly as DCTDecode without re-decoding; 8-bit non-interlaced PNG (RGB/RGBA) decoded and embedded. |
| PDF output | PDF 1.7 with FlateDecode content streams, one Type0 CID subset per drawn face (`glyf` outlines, CFF converted to TrueType quadratics) carrying PostScript `BaseFont` names and 6-letter subset tags, and URI/anchor link annotations. |

**Out of scope by design.** VBA macros, encrypted packages, tracked-change markup rendering, OMML math typesetting, floating shapes and text wrapping, EMF/WMF/GIF images, bidirectional reordering and Arabic/Indic complex shaping.

`w:hyperlink` runs produce URI link annotations over the text rectangle; anchored links (`w:anchor` and TOC bookmarks) link to the page holding the bookmark.

## Architecture

Conversion is a straight pipeline through `ream-core/src`, with font loading orchestrated by `lib.rs` and rendering isolated to deterministic passes that touch no OS graphics API.

![Ream conversion pipeline](docs/assets/architecture.svg)

| Module | Responsibility |
|---|---|
| `container.rs` · `xml.rs` | ZIP entry access via `zip` (deflate feature only) and XML traversal helpers built on `quick-xml`. |
| `doc.rs` | Document body, tables, headers/footers and footnote XML parsed into runs, paragraphs, rows and sections. |
| `styles.rs` · `theme.rs` | Style cascade (`basedOn` chains, `docDefaults`, `tblStyle` `pPr`/`rPr`, `tblStylePr` conditional layers) and `theme1.xml` font scheme resolution by script. |
| `model.rs` | In-memory document structures shared between parser, layout engine and PDF writer. |
| `numbering.rs` | List numbering from `word/numbering.xml`: level lookup, `lvlOverride` merging, counter state, label templates, formats and paragraph indents. |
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

The release profile sets `opt-level="z"`, LTO, `codegen-units=1`, `strip` and `panic="abort"`. On Windows, a project path containing non-ASCII characters breaks lld linking; set `target-dir` to an ASCII directory in an untracked `.cargo/config.toml`.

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

Platform candidate files are checked in order: DengXian / Microsoft YaHei / SimSun / SimHei on Windows, PingFang / Hiragino Sans GB / Arial Unicode on macOS, Noto Sans CJK / WenQuanYi Micro Hei / WenQuanYi Zen Hei on Linux. `parse` prints structure counts (paragraphs, tables, runs, characters, font names, sizes, colors) without writing a PDF.

Single-run example output (each command prints one statistics line with output counts and per-stage timings in ms; wrapped below for display, per-run timings fluctuate and medians are in Benchmarks):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=10
  font=91444 bytes pdf=92223 bytes  load=181.2ms(scan=6.3,read=117.1) parse=9.9ms layout=41.7ms
  subset=4.2ms write=22.6ms total=265.5ms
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
| Stripped release binary | 848,384 B (828.5 KiB) | `cargo build --release` on Windows x86_64 (`opt-level="z"`, LTO, `strip`) |
| Direct / external normal crates | 4 / 16 | `cargo tree -p ream-core --edges normal` (excluding `ream-core` itself) |
| Peak resident memory (`zh-10p`) | 145.9 MB | Max `PeakWorkingSetSize` over 4 warm-up and 10 measured runs on `zh-10p`, default fonts; includes preloaded bold/italic variant faces |
| Process wall time (18 manual samples) | 195.3–264.5 ms | Median process wall time per sample over 10 runs after 4 warm-up runs, including process spawn and exit |
| Output `pdf` / input `docx` byte ratio (median / total) | 0.47 / 0.63 | Byte ratio `pdf/docx` over the 115 valid converted corpus files (median and total); max per-file ratio 4.80 |

### Stage timings

| Sample | Pages / glyphs | Load (read), ms | Parse, ms | Layout, ms | Subset, ms | Write, ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 173.8 (112.8) | 9.4 | 10.7 | 3 | 23.1 | **232.4** |
| `zh-toc` | 7 / 5,600 | 165.1 (17.2) | 3.2 | 3.3 | 0.7 | 5.3 | **184.3** |
| `zh-sections` | 5 / 2,349 | 175.5 (116.2) | 9.2 | 0.95 | 0.5 | 2.6 | **195.9** |
| `zh-table` | 2 / 1,067 | 170.8 (112.1) | 9.2 | 1 | 0.85 | 3.5 | **192.2** |
| `zh-sample` | 1 / 898 | 156.4 (10.0) | 0.6 | 0.45 | 2.95 | 9.8 | **174.9** |

Median of 10 measured runs after 4 warm-up runs on Windows with default font resolution (no `--font`). Font loading dominates the pipeline: `load` includes font index and face reads, and disk-read time alone appears in parentheses. Layout itself takes 10.7 ms on the 14-page `zh-10p`. `total` is total engine time and also includes font coverage and character-slot resolution not shown in separate columns.

### Word fidelity and corpus

| Suite | Result |
|---|---|
| Manual suite (18 samples with Word reference PDFs) | 18/18 page counts match Word; mean per-page non-whitespace character overlap **100.00%** (18/18 documents at 100.00% on every page) |
| Public corpus (128 Apache POI / ClusterFuzz files) | **115** converted to valid PDFs (`pdf-fail=0`, zero panics); **13** malformed ClusterFuzz archives rejected at ZIP EOCD/CDFH parsing; **162.1 ms** mean engine time per converted file |
| Corpus subset with Word reference PDFs (15 documents) | **15/15** page counts match Word; mean per-document character overlap **99.08%** (`55966` scores 90.98% due to Word's GUI rendering of a second `w:showingPlcHdr` control; see Known gaps) |
| `bug65649` (15 `sectPr`, 21 tables) | **177/177** pages; `ЛОКАЛЬНАЯ СМЕТА № 1–5` start on Word's exact pages (22, 35, 53, 70, 78) and № 6 starts on page 87 (Word: 88); mean per-page character overlap **95.28%** |
| Deterministic output (`sha256` of generated PDFs) | **18/18** byte-identical SHA-256 across consecutive runs with default fonts |

![Detail crops](docs/assets/detail-crops.png)

### Reproducing the numbers

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx out.pdf
```

Build with `cargo build --release` and run `target/release/ream` (`target/release/ream.exe` on Windows). Character overlap is the Sørensen–Dice coefficient between the multisets of non-whitespace characters extracted from each page of the Ream PDF and the corresponding page of the tracked Word reference PDFs in `samples/word-ref/manual/`. Page parity checks require equal page counts on all 18 reference-backed manual fixtures (`zh-scripts.docx` has no reference PDF because Arabic/Indic shaping is out of scope). Timings are medians of 10 runs after 4 warm-up runs of the release binary. The untracked public corpus is listed in `samples/corpus.txt` (filenames in `apache/poi` `test-data/document`, branch `trunk`, downloadable into `samples/corpus/`); the 15 local Word reference PDFs in `samples/word-ref/corpus/` are optional. Per-sample behaviour notes are in `samples/README.md`.

## Fonts

Fonts are resolved per character rather than per document or per run.

1. **Document declaration**: `w:rFonts` on the run, inherited through its `rStyle`/`pStyle` chain and `docDefaults`, then `theme1.xml` `fontScheme` (`latin`, `ea`, and `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Theme script language**: when `a:ea` is empty, `<a:font script="...">` is selected from `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` is only the fallback for Chinese.
3. **Name to file and variants**: Chinese and Latin aliases (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri, …) map to file stems, then a lazily built directory index scans system font directories. Bold, italic and bold-italic face files (`bd`/`b`/`bold`, `i`/`it`/`italic`, `bi`/`z`/`bolditalic` stems, verified by OS/2 and head flags) are prefetched alongside base faces.
4. **Glyph coverage and script fallback**: characters missing from the chosen face fall back to the secondary face, then platform Han faces (Microsoft YaHei and SimSun on Windows), then script faces loaded on demand (Hangul, Thai, Devanagari, Hebrew, Arabic, symbols). For `MS Mincho` without `msmincho.ttc`, MS Gothic serves only as a coverage oracle: covered kanji render in SimSun serif outlines, while characters outside MS Gothic's repertoire (simplified-only Han) go straight to Microsoft YaHei.

- Han characters and Latin letters/digits in the same run can use different faces, each taking its own metric slot; a Han run that names only a Latin face uses the platform Han face and its metrics for line height.
- A quarter em is inserted on each side between Han and Latin/digits as `autoSpaceDE` and `autoSpaceDN` direct; paragraphs can switch this off.
- The `lineGap` declared by a font is excluded for CJK faces (`base_lh = em_height × 1.298`); Latin faces use `em_height + line_gap` (Times-style `1.15` em).
- CFF outlines (Noto CJK on Linux, PingFang on macOS) lack a `glyf` table; cubic curves are converted to quadratics at a 1/500 em tolerance so embedded subsets stay pure TrueType and sharp at high zoom.
- Real bold, italic and bold-italic outlines advance by their own metrics and clear synthetic flags. Faces lacking a true variant fall back to PDF fill+stroke (`2 Tr`, line width `size/35` pt) for bold and a 0.21 text-matrix shear for italic. Font dictionaries are emitted only for faces that draw glyphs, with PostScript `BaseFont` names and deterministic 6-letter subset prefixes.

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
- **Page breaks**: widow/orphan control keeps at least two lines on each side of a break. `w:keepLines` moves a paragraph that fits on one page in full to the next page; `w:keepNext` keeps a paragraph's last line with the next block's first line, with chain-break prediction that also moves a `keepNext` paragraph when the next paragraph's own keep rules would place no line on the current page (pairwise fitting avoids pushing whole chains across every page). Adjacent paragraphs on one page separate by `max(prev.after, next.before)`.
- **Table flow**: rows split at the page bottom at whole line boundaries inside the space remaining after cell top/bottom padding, unless `cantSplit` or `exact` `trHeight` applies (whole rows move unless taller than a page). If the first segment of a row on a page cannot take at least one line from every cell that still has lines, the segment moves to the next page instead of cutting a line band; a line taller than the full text area still advances one line per cell per pass so layout always terminates. Leading `tblHeader` rows repeat on each page. Table style `pPr` `before`/`after` and line spacing override `docDefaults` unless the paragraph or its `pStyle` declares the same property, and a cell's trailing paragraph `after` adds to row height.
- **Tabs and baselines**: `w:leader="dot"` steps on a grid anchored at page origin `x=0` with pitch `round(advance × 20) / 20` pt, placing every dot that ends before the target. Outside `docGrid`, `auto` spacing puts each baseline `ascent + (font_lh − ascent − descent) / 2` below the line-box top so extra multiple spacing hangs below the baseline; under `docGrid` (`type="lines"`) the em box centers in the snapped line height. Table cell baselines sit at `max((font_lh + ascent − descent) / 2, ascent)` below the line-box top.

## Known gaps

| Area | Status |
|---|---|
| `bug65649` section placement | Total page count matches Word (177 pages), sections 1–5 start on Word's pages (22, 35, 53, 70, 78), but section 6 (`ЛОКАЛЬНАЯ СМЕТА № 6`) starts on page 87 instead of Word's 88 (mean per-page character overlap 95.28%). |
| Footnotes inside tables | Footnote references inside table cells are not attached to the page footnote area. |
| Placeholder content controls (`w:sdt`) | Controls marked `w:showingPlcHdr` render their stored `sdtContent` runs. On `55966`, Word's GUI export repeats the preceding control's text inside the second control (which contains `<w:br/>` and lacks the `PlaceholderText` style) and drops the line break instead of drawing the stored second line (90.98% character overlap on a 1/1 page match). |
| Table column widths | Manual fixed-width tables (`zh-table`, `zh-table2`) place vertical borders within 0.15 pt of Word; `tblInd` placement and `w:jc` alignment put `bug65649` page 100 borders at 0.18–0.33 pt from Word and centered-table outer borders within 0.12 pt. Content-based auto-fit (`tblLayout="auto"`) is not modelled: columns come from `tblGrid` and `tcW`, or an equal split of `tblW` (or body width) when `tblGrid` is absent. |
| Footer baseline | Footer baselines sit 0.64–0.83 pt from Word's on header/footer reference fixtures (page-top y difference, Ream minus Word: `zh-header` +0.64 pt, `zh-sections` +0.81 pt, `zh-first-even` −0.78 pt); `zh-toc` footers differ by 0.08–0.16 pt. |
| Watermarks and header shapes | Skipped rather than rendered. |
| Bidirectional text and complex shaping | Characters keep document order; Arabic and Indic text is neither joined nor reordered. |
| Oversized merged cells across pages | `vMerge` slices crossing a page break are placed per remaining space rather than using a dedicated continuation layout. |
| Body start below low headers | When a section's `pgMar.top` lies inside the header's vertical extent, Word pushes the first body line below the header, whereas Ream starts at `pgMar.top` (`zh-sections` page 3, `pgMar.top` 40 pt, header baseline 49.20 pt: Word first body baseline 67.22 pt, Ream 53.18 pt). |

## Contributing

Build setup, sample regeneration rules, coding conventions (English comments and CLI output, no `unsafe` code) and CI gates are in [CONTRIBUTING.md](CONTRIBUTING.md).

Security reports follow [SECURITY.md](SECURITY.md), community conduct follows [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), and unreleased and released changes are listed in [CHANGELOG.md](CHANGELOG.md).

The behaviour isolated by each manual `.docx` fixture is indexed in [samples/README.md](samples/README.md).

## License

Dual-licensed under MIT or Apache-2.0, at your option. Full texts: [LICENSE-MIT](LICENSE-MIT) · [LICENSE-APACHE](LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
