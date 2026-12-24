# Changelog

**English** | [简体中文](docs/i18n/CHANGELOG.zh-CN.md)

Format follows Keep a Changelog; versions follow semantic versioning.

## [Unreleased]

### Fixed

- Table pagination and row slicing (`crates/ream-core/src/layout.rs`, `doc.rs`, `model.rs`):
  - Empty paragraphs outside table cells and inside `wrap_para_avail` lookahead now size their line box from the paragraph mark (`w:pPr/w:rPr` font size and font slot), and `RawLine` carries its font slot through `line_box` so pagination lookahead and placement compute identical line heights.
  - Row heights reserve the bottom shared border width (`max(own bottom, next top)`), while a row's starting top border on a page or continuation segment is positioned outside the content box (first-row inner-top offset on a fresh page and explicit border rectangles centred on the top/bottom inner rule).
  - `Border.inner_h_explicit` records whether `tblBorders/insideH` was declared in the document so bottom-rule reservation treats the next row's inherited inside-border width as a drawn shared border on explicit-edge tables.
  - `atLeast` row slices reserve their remaining `trHeight` minimum (`slice_min_h`) and reserve room for the bottom border on non-final slices; a slice whose framed height (`seg_h`) exceeds the remaining page height moves whole to a fresh page once instead of painting past the bottom margin.
- Result on `bug65649` (177/177 pages matching Word): all six section titles (`ЛОКАЛЬНАЯ СМЕТА № 1–6`) now start on Word's exact pages (22, 35, 53, 70, 78, 88) with top coordinates within 0.82 pt of Word; mean per-page character overlap rises from 96.45% to 98.80% and pages at 100.00% overlap rise from 48 to 98 (pages 22–34 and 53–88 all at 100.00%). The 15-document Word-reference corpus mean stays at 99.32% with 15/15 page counts matching and zero page-count changes on the other 14 documents; the 18 Word-reference manual samples all remain at 100.00% overlap and page-count parity (all 21 tracked manual fixtures match page counts and score 100.00%). Six equipment-table pages (148, 155, 156, 170–172) shift by one line relative to Word due to narrow-column word-wrap differences; see Known gaps.

## [0.1.0] - 2026-12-24

First tagged release. The Windows x86_64 release binary is 877,056 B (856.5 KiB), below the 2 MiB (`2,097,152` B) CI limit.

### Added

- Command-line interface: `ream convert <input.docx> <output.pdf>` for single files, and batch conversion accepting multiple `.docx` files or directories alongside `--out-dir <dir>` and `--jobs <n>` (non-recursive, sorted directory expansion; default `--jobs` is available CPU parallelism bounded by task count). Output name collisions resolve case-insensitively as `name-2.pdf`, result lines print in input order, per-file failures leave remaining jobs running (exit `0` all succeeded, `1` at least one failed, `2` invalid usage). Also provides `parse`, `--font`, `--size`, `--single`, `--help`, `--version` and the `REAM_FONT` environment variable.
- Process-wide font sharing for concurrent conversion: font bytes (`Arc<[u8]>`, files above 256 MiB read per call without retention), concurrent first-time misses coalesced by per-entry `OnceLock`, memoized stem-to-path lookups and a process-lifetime directory index; `convert` keeps all document and layout state call-local with no global mutable state, producing byte-identical PDFs across serial and parallel runs.
- Measured throughput on a 136-task pool (34 documents repeated 4 times, AMD Ryzen 5 5500U 6C/12T, median of runs 2–4 after warm-up): in-process `convert` takes 4.78 s on 1 thread (28.4 files/s, 295 MB peak private memory) and 1.77 s on 12 threads (76.9 files/s, 513 MB); CLI folder batches of 136 files take 4.86 s with `--jobs 1` and 1.89 s with `--jobs 12` (71.9 files/s), with zero byte differences across thread counts.
- ZIP container and OOXML parsing: `document.xml`, `styles.xml` inheritance chain (including default paragraph style over `docDefaults`), `theme1.xml` font scheme, `settings.xml` (`compatibilityMode`, `evenAndOddHeaders`), `numbering.xml`, `footnotes.xml` and `document.xml.rels`.
- Font pipeline: on-demand system font discovery across Windows, Linux and macOS, per-character face selection with separate CJK and Latin slots, real bold, italic and bold-italic outline loading with synthetic fallback (PDF `2 Tr` fill+stroke for bold without a true face, 0.21 shear for italic without a true face), glyph width metrics shared between measurement and placement, `w:caps` with style inheritance, and `w:color` emitted as PDF `rg`/`RG` operators across glyph outlines, synthetic bold strokes and rules.
- In-house TrueType and CFF subsetting and PDF 1.7 writer: CFF cubic curves convert to quadratics so embedded programs are always TrueType, system fonts are embedded only by subset, and font metadata (`BaseFont` with 6-letter subset tag, `/FontName`, `/Flags`, `/ItalicAngle`, `/StemV`), sparse cross-reference entries and Flate-compressed content streams are written deterministically.
- Text layout: word wrapping with CJK line-break prohibition rules, paragraph alignment (left, center, right, justified with space-width adjustment), per-paragraph right indent, first-line and left indents, `contextualSpacing`, `max(after, before)` spacing between adjacent paragraphs (dropped at flow page breaks and kept at the document start and after manual/section breaks), and space-before handling consistent with Word.
- Line spacing and line grid: `auto` (multiple), `exact` and `atLeast` rules inside body and table cell paragraphs, `docGrid` (`type="lines"`) pitch snapping with baseline placement rules, paragraph-mark-driven empty line heights, per-line face metrics (1.298 em for Han faces, declared ascent+descent+gap for Latin faces), and baselines matched against Word reference baselines.
- CJK and theme typography: half-em spaces inside Han text, `autoSpaceDE` and `autoSpaceDN` quarter-em spacing between Han and Latin/digits, script-specific theme East Asian font resolution via `w:themeFontLang` (`Jpan`, `Hang`, `Hant`, `Hans`) and empty `a:ea` `<a:font script="...">` slots, Han glyph fallback (Microsoft YaHei before SimSun, with an MS Gothic JIS coverage oracle for `MS Mincho` fallback), and on-demand script font fallback for Hangul, Thai, Devanagari, Hebrew, Arabic and symbols.
- Lists and inline formatting: `numbering.xml` list numbering (abstract/instance levels, `lvlOverride` merging, label templates, indents, `suff` separators), tab stops with four leader kinds, dot leaders snapped to a page-origin twip-rounded dot advance grid, underline and strike-through.
- Paragraph pagination controls: `w:keepNext` and `w:keepLines` with style inheritance and `w:val="0"` overrides, chain-break prediction for consecutive `keepNext` paragraphs, and `w:widowControl` widow/orphan control.
- Tables: three column-width sources, `gridSpan` horizontal merges and `w:vMerge` vertical merges, vertical alignment, `w:tcBorders` per-edge borders with `nil` support and `w:tblBorders` rules, cell shading (`w:shd`) and cell margins (`tcMar`), conditional table styles (`tblStylePr` `rPr` and `shd` along `basedOn` chains selected by `tblLook`, with explicit flag overrides and a full character-style cascade), `tblStyle` paragraph spacing inheritance, `cantSplit` rows kept whole, header rows repeated across pages, row slicing across pages with `trHeight` (`atLeast`/`exact`) and bottom-border accounting, and horizontal placement honouring `compatibilityMode` `tblInd` and `w:jc` (`left`, `center`, `right`).
- Sections, headers and footers: per-section page parameters and orientation (portrait/landscape), `continuous` section flow, default/first/even header and footer slots selected by `titlePg` and `evenAndOddHeaders`, `PAGE` and `NUMPAGES` fields refilled per page, images inside header parts, body text pushed below a header whose line box extends past `pgMar.top`, and footnotes from `word/footnotes.xml` placed at the bottom of the page of their reference (body references).
- Hyperlinks, bookmarks and fields: `w:hyperlink` external links emitted as PDF link annotations with URI escaping, `w:hyperlink/@w:anchor` emitted as PDF `Dest` annotations pointing at the bookmark page, `PAGEREF` fields resolved by a second layout pass, and `toc <N>` paragraph styles suppressing cached `Hyperlink` character style color and underline while honoring direct run `w:color`.
- Inline images: JPEG embedded directly with `DCTDecode`, PNG decoded and Flate-recompressed with alpha through `SMask`, scaled proportionally from `wp:extent`.
- Test suite: 91 Rust unit and integration tests (`cargo test --workspace`), with deterministic PDF output and cross-thread byte-identical checks in `crates/ream-core/tests/parallel.rs`.
- Continuous integration on Ubuntu, Windows and macOS: `cargo fmt`, `cargo clippy -D warnings`, `cargo test --release --all`, a 2 MiB (`2,097,152` B) release binary size gate, CLI single-file and batch smoke tests, and a Linux musl target check.
- Release automation (`release.yml`): pushing a `v*` tag matching the Cargo workspace version builds and verifies prebuilt archives (`ream-linux-x86_64.tar.gz` static musl, `ream-windows-x86_64.zip` MSVC, `ream-macos-aarch64.tar.gz` and `ream-macos-x86_64.tar.gz`), each under 2 MiB, and publishes them with `SHA256SUMS.txt` and generated release notes to GitHub Releases.

### Documentation

- README in ten languages: `README.md` at the repository root and nine translations in `docs/i18n/` (`zh-CN`, `zh-TW`, `ja`, `ko`, `es`, `fr`, `de`, `ru`, `pt-BR`), sharing the same section order, tables, badges and live `star-history.com` star-history chart.
- `CONTRIBUTING.md`, `CHANGELOG.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md` in English at the root, with Simplified Chinese mirrors in `docs/i18n/`.
- GitHub issue templates (`bug_report`, `feature_request`) and pull request template referencing tracked sample and benchmark files only.

### Known limits

- **`bug65649` section placement**: Total page count matches Word (177 pages), sections 1–5 start on Word's pages (22, 35, 53, 70, 78), but section 6 (`ЛОКАЛЬНАЯ СМЕТА № 6`) starts on page 87 instead of Word's 88 (mean per-page character overlap 96.45%).
- **Footnotes inside tables**: Footnote references inside table cells are not attached to the page footnote area.
- **Placeholder content controls (`w:sdt`)**: Controls marked `w:showingPlcHdr` render their stored `sdtContent` runs. On `55966`, Word's GUI export repeats the preceding control's text inside the second control (which contains `<w:br/>` and lacks the `PlaceholderText` style) and drops the line break instead of drawing the stored second line (90.98% character overlap on a 1/1 page match).
- **Table column widths**: Manual fixed-width tables (`zh-table`, `zh-table2`) place vertical borders within 0.15 pt of Word; `tblInd` placement and `w:jc` alignment put `bug65649` page 100 borders at 0.18–0.33 pt from Word and centered-table outer borders within 0.12 pt. Content-based auto-fit (`tblLayout="auto"`) is not modelled: columns come from `tblGrid` and `tcW`, or an equal split of `tblW` (or body width) when `tblGrid` is absent.
- **Footer baseline**: Footer baselines sit within 0.83 pt of Word's (page-top y difference, Ream minus Word: `zh-header` +0.64 pt, `zh-sections` +0.81–0.83 pt, `zh-first-even` −0.78 pt).
- **Watermarks and header shapes**: Skipped rather than rendered.
- **Bidirectional text and complex shaping**: Characters keep document order; Arabic and Indic text is neither joined nor reordered.
- **Oversized merged cells across pages**: `vMerge` slices crossing a page break are placed per remaining space rather than using a dedicated continuation layout.

**Out of scope by design.** VBA macros, encrypted packages, tracked-change markup rendering, OMML math typesetting, floating shapes and text wrapping, EMF/WMF/GIF images, bidirectional reordering and Arabic/Indic complex shaping.

Numeric sample names (`bug65649`, `55966`) refer to filenames in the external corpus list [samples/corpus.txt](samples/corpus.txt) (Apache POI `test-data/document`); `zh-*` names refer to the manual fixtures indexed in [samples/README.md](samples/README.md).
