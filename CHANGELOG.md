# Changelog

**English** | [简体中文](docs/i18n/CHANGELOG.zh-CN.md)

Format follows Keep a Changelog; versions follow semantic versioning.

## [Unreleased]

The Windows x86_64 release binary is 877,056 B (856.5 KiB), below the 2 MB CI limit.

### Added

- Batch conversion in the CLI: `ream convert` accepts multiple `.docx` files or directories alongside `--out-dir <dir>` and a `--jobs <n>` worker pool (directories expand to their direct `.docx` files, non-recursive and sorted; default `--jobs` is available CPU parallelism bounded by task count). Duplicate output stems are disambiguated as `name-2.pdf` case-insensitively, result lines print in input order, per-file failures leave remaining jobs running (exit `0` all succeeded, `1` at least one failed, `2` invalid usage), and single-file `convert <input> <output>` keeps its original behavior and stdout format (5 CLI unit tests in `ream-cli`, plus `crates/ream-core/tests/parallel.rs` verifying cold serial, warm serial and 4-thread parallel PDFs match byte for byte).
- Per-cell borders (`w:tcBorders`) with `nil` support, drawn edge by edge; cell text wraps inside the inner faces of the left and right borders, and `atLeast` row heights include the drawn bottom border for explicitly bordered rows.
- Multi-row vertical merges (`w:vMerge`): restart and continuation cells share group row heights and omit internal horizontal rules in explicitly bordered tables, with vertical alignment applied across the merged span.
- Line spacing rules (`w:spacing` with `auto`, multiple, `exact` and `atLeast`) now apply to paragraphs inside table cells as well as body paragraphs.
- Footnotes from `word/footnotes.xml` are laid out at the bottom of the page of their reference; references inside table cells do not yet join the page footnote area.
- `w:keepNext` and `w:keepLines` paragraph pagination with style inheritance and `w:val="0"` overrides, including chain-break prediction for consecutive `keepNext` paragraphs (`keep.rs`, 7 tests).
- `w:caps` character property with style inheritance and `w:val="0"` overrides (`caps.rs`, 6 tests).
- List numbering from `word/numbering.xml` (`numbering.rs`): abstract and instance levels, `lvlOverride` merging, label templates, indents and `suff` separators (`numbering.rs`, 11 tests).
- Real bold, italic and bold-italic outline loading alongside synthetic decoration fallback (PDF fill+stroke `2 Tr` at `size/35` pt line width for bold without a true bold face, 0.21 shear for italic without a true italic face), with PDF font metadata (`BaseFont` PostScript name plus 6-letter subset tag, `/FontName`, `/Flags`, `/ItalicAngle`, `/StemV`), sparse cross-reference entries and Flate-compressed content streams (`font_style.rs`, 3 tests).
- Text `w:color` rendering across the pipeline: resolved run color is carried on laid-out glyphs and emitted as PDF fill (`rg`) and stroke (`RG`) operators for glyph outlines, synthetic bold strokes (`2 Tr`) and underline/strike rules. `w:color` with value `auto` breaks color inheritance from a base style.
- Table conditional styles: `tblStylePr` character formatting (`rPr` run properties such as `w:b`, `w:i` and `w:color`) and cell shading (`w:shd`) are collected along `basedOn` chains and selected by `tblLook` (`wholeTable`, `band1Horz`/`band2Horz`, `band1Vert`/`band2Vert`, `firstRow`, `lastRow`, `firstCol`, `lastCol` and corner cells), with explicit `w:firstRow`/`w:firstColumn`/`w:noHBand` flags overriding `w:val` bits. Explicit cell shading and higher-precedence character properties override conditional layers.
- Full character style cascade inside styled table cells: `tblStyle` `rPr` and matching `tblStylePr` `rPr` fill properties not declared by paragraph styles (`pStyle` chain and `w:pPr/w:rPr`), below which `rStyle` and direct run `w:rPr` take precedence.
- Word ink behavior for TOC entries: TOC paragraph styles (`w:name` matching `toc <N>`) suppress cached `Hyperlink` character style color and underline from field results while still honoring direct run `w:color` on runs inside the TOC.
- `color.rs` (6 tests) covers direct and inherited `w:color`, `auto` reset, TOC `Hyperlink` suppression, PDF color operators, and `tblStylePr` `tblLook` selection and cascade precedence.

### Changed

- Font bytes and stem lookups are now shared across documents in a process: `FontSet::Slot` holds `Arc<[u8]>` backed by a process-wide cache (files above 256 MiB are read per call without retention), concurrent first-time misses on the same path coalesce into one disk read via per-entry `OnceLock`, stem-to-path lookups (including misses) and the font directory index are memoized once per process, and `prefetch` only spawns scoped reader threads for cache-cold files. `convert` keeps all document and layout state call-local with no global mutable state, so parallel library calls are byte-identical to serial output while eliminating repeated font reads and path probes. Measured on a 136-task pool (34 documents repeated 4 times, AMD Ryzen 5 5500U 6C/12T, median of runs 2–4 after warm-up), in-process calls to `convert` complete in 4.78 s with 1 thread (28.4 files/s, 295 MB peak private memory) and 1.77 s with 12 threads (76.9 files/s, 513 MB peak private memory); CLI folder batches of 136 files complete in 4.86 s with `--jobs 1` and 1.89 s with `--jobs 12` (71.9 files/s). All worker counts produce byte-identical PDFs (0 byte differences). Cached font paths and bytes assume unchanged font files and directories for the lifetime of the process.
- `MS Mincho` fallback on systems without `msmincho.ttc` uses MS Gothic only as a JIS coverage oracle: JIS-covered kanji render in SimSun serif outlines, while non-JIS simplified Han characters go straight to Microsoft YaHei. This reproduces Word's mixed Mincho/YaHei weights under `themeFontLang eastAsia="ja-JP"` without line-height inflation from SimSun covering simplified characters.
- Font variant slots share glyph measurement (`width_ahead`, decimal alignment, tab stops and leaders) with character placement, so bold and italic runs advance by their own metrics; unused font slots are omitted from the PDF font resource dictionary.
- Empty paragraphs take their line height from the paragraph mark (`w:pPr/w:rPr`) rather than the document default font.
- Justified text adjusts space widths, right indents apply per paragraph, and table cell padding and table indent use independent left and right values.
- Star history in README uses the live `star-history.com` chart directly, with no repository-generated SVG or bot commit job.

### Removed

- Untracked development leftovers previously committed: four Ream-generated PDFs inside `samples/manual/`, `docs/evidence/` debug screenshots and legacy Chinese internal notes (`docs/00-项目总览.md`, `docs/01-可行性基线.md`).
- Probe scripts (`probe-*.py`, `corpus-check.ps1`), ad-hoc `make-*.py` sample generators, the custom star-history script and workflow, and all remaining Python/PowerShell helper scripts (`scripts/*.py`, `scripts/*.ps1`) together with the hardcoded-path `crates/ream-core/examples/probe.rs`. Building, testing and sample comparison now require only Cargo and the `ream` binary.

### Fixed

- Non-final slices of split table rows reserve the bottom border rule width in both the line budget and slice height. Explicit-bordered `atLeast` rows whose `trHeight` minimum bounds a taller content box move whole to the next page instead of leaving a first slice narrower than `trHeight`, while rows where `trHeight` adds pure extra slack continue to absorb that slack in the final slice. On `bug65649`, pages 54–58 align item sequences with Word and mean per-page character overlap rises from 95.28% to 96.45% (15-document Word-reference corpus mean 99.08% to 99.16%); `table_test.rs` now has 21 tests (`table_test.rs`).
- Splittable table rows no longer slice a first line band at the bottom of a page when the remaining line budget fits zero lines of a cell that still has lines (`zh-table` row 24 no longer crosses into page 1). Such segments move whole to the next page, with a single retry and a guaranteed one-line-per-cell fallback when a line exceeds a full text area (`table_test.rs`).
- Splitting a multi-line `atLeast` row across pages no longer sizes its final segment by text lines alone when an earlier slice already advanced `placed_h`; the last slice reserves the remaining `trHeight` minimum and bottom rule so pushed rows keep their intended height (`table_test.rs`).
- Table cell content height now includes the trailing paragraph's `after` spacing, and table style `pPr` `before`/`after` values override `docDefaults` inside cells unless the paragraph or its `pStyle` declares them (`spacing.rs`, 4 tests). On `65099`, data-row pitch advances by 19.15 pt against Word's 19.2 pt with zero cumulative drift across bands.
- Non-grid `auto` line spacing positions baselines at `ascent + (font_lh − ascent − descent) / 2` below the line-box top so extra multiple leading hangs below the baseline, while `docGrid` (`type="lines"`) lines center the em box in the snapped line height. Header baselines on reference fixtures now lie within 0.09 pt of Word's (`zh-sections` 49.17 vs 49.20 pt, `zh-header` 53.79 vs 53.88 pt, `zh-first-even` 45.08 vs 45.00 pt, `zh-header-logo` 56.50 vs 56.52 pt), down from 1.27–2.09 pt of deviation; mean absolute line baseline deviation on `line=240 auto` body text (`zh-grid-none`) drops from 1.77 pt to 0.05 pt.
- Table horizontal placement honours `settings.xml` `compatibilityMode` for `w:tblInd` (border offset from the left text margin for `compatibilityMode >= 15`, first-cell text offset one left cell margin inward for `<= 14`) and supports `w:tblPr/w:jc` (`left`, `center`, `right`) against the body text width (`table_test.rs`, 18 tests including settings XML parsing). On `bug65649` page 100 vertical borders move from 5.6 pt off to 0.18–0.33 pt of Word; centered tables (`jc=center`) place outer borders within 0.12 pt of Word.
- When a header's line-box bottom extends below `pgMar.top`, body lines on every page of the section start below the active header slot's box bottom instead of overlapping the header (`header_clear.rs`, 5 tests). On `zh-sections` page 3 (`pgMar.top` 40 pt, header bottom 54 pt) the first body baseline moves from 53.18 pt to 67.16 pt against Word's 67.22 pt, and the last of the 16 body lines moves from 513.47 pt to 527.45 pt against Word's 527.98 pt; that Known gap is removed.
- Narrow table columns now wrap Cyrillic words at the same character as Word once border widths are deducted from the wrap width.
- Adjacent paragraphs on the same page separate by `max(after, before)` instead of summing both; deferred space after resets at page breaks.
- Paragraphs inside table cells inherit line spacing and paragraph spacing (`before`/`after`) from the table style's `pPr` (`tblStyle` or default table style) over `docDefaults` unless the paragraph or its paragraph style sets the same property.
- Dot leaders snap to a page-origin grid whose pitch is the dot glyph advance rounded to twips, matching Word's dot count and positions on `zh-toc` and `zh-tabs`.
- Empty `a:ea` theme slots resolve script fonts from `<a:font script="...">` using `w:themeFontLang` `w:eastAsia` (`Jpan`, `Hang`, `Hant`, `Hans`); non-script languages keep the existing fallback. With built-in font resolution (no `--font`) 18/18 manual page counts match Word, including `zh-10p` (14 pages).
- Han glyphs missing from the chosen East Asian face fall back to Microsoft YaHei before SimSun (except under the JIS coverage model for `MS Mincho` described above).
- Baselines inside table cells center the single-spaced font box vertically instead of using the first glyph's ascent, matching Word's mixed-font cell baselines.
- Repository policy, sample index and pull-request templates now point only to tracked files and current sample counts.
- Documentation and all ten README translations rebuilt from fresh release-binary measurements (849,408 B; 18/18 manual page parity with 100.00% mean per-page character overlap, 18/18 documents at 100.00% on every page; `bug65649` 177/177 pages with 95.28% mean per-page character overlap; 115 valid and 13 malformed corpus outcomes with zero invalid PDFs; 15/15 page parity on the 15 Word-referenced corpus files), with regenerated Word-versus-Ream full-page and detail-crop images.

## [0.1.0] - 2026-12-23

First usable release, single binary of 741,888 B.

### Added

- ZIP container and OOXML parsing: `document.xml`, the `styles.xml` inheritance chain, the `theme1.xml` font scheme, `sectPr` page parameters.
- Text layout: glyph metrics, per-character font selection with separate CJK and Latin slots, word wrapping with line-break prohibition rules, pagination, paragraph alignment, space before and after, first-line and left indent.
- Line spacing: single, multiple (`auto`), exact and at-least rules, plus `contextualSpacing` suppressing space before between paragraphs of one style.
- Tables: three column-width sources, row and column merges, vertical alignment, row height from cell size and `tcMar`, rows sliced across pages, repeated header rows, shading, `cantSplit` rows kept whole, `tblInd` table indent honoured with the border hanging one cell margin left of the text.
- Sections: per-section page parameters and header and footer slots, `continuous` flow, landscape pages.
- Headers and footers: default, first and even slots driven by `titlePg` and `evenAndOddHeaders`, `PAGE` and `NUMPAGES` fields refilled per page, images inside header parts.
- Character decoration: bold, italic, underline, strike-through; tab stops with four leader kinds.
- Inline images: JPEG embedded as `DCTDecode`, PNG decoded and recompressed, alpha through `SMask`, scaled proportionally from `wp:extent`.
- Hyperlinks: `w:hyperlink` runs resolved through `document.xml.rels` and emitted as PDF link annotations, with parentheses in the URI escaped.
- In-document links: `w:hyperlink/@w:anchor` resolves to the page that holds the bookmark, written as a PDF `Dest` pointing at the top of that page's text area; a target whose bookmark is missing produces no annotation.
- Table of contents page numbers: `PAGEREF` fields resolve to the page of their bookmark through a second layout pass, and a bookmark missing from the document leaves the field empty.
- Table rows count the inside horizontal rule into their height, up to half a point, because Word measures a row from border to border; 9 pt body rows now advance 15.92 pt against Word's 15.94 instead of 0.5 pt short.
- A space inside a paragraph holding Chinese text advances half an em, as in Word, where the western face alone would give a narrower space.
- Han text and Latin letters or digits sit a quarter em apart on both sides, following `autoSpaceDE` and `autoSpaceDN`; the switch is read per paragraph and defaults to on.
- Line grid: `docGrid type="lines"` rounds a line up to the next whole `linePitch`. For a multiple spacing Word keeps the smaller of the pitch times the factor and the scaled text height rounded up, which an 11 pt Songti line in an 18 pt grid reproduces at 18, 27 and 36 pt. A grid line centres the em box in the pitch, so a first baseline sits 12.95 pt below the top margin instead of 10.3 pt.
- Line height follows the face that draws the line. A face with Han coverage spaces at 1.298 em of its body and ignores the gap, which puts SimSun at 1.298 em instead of 1.481; a Latin face adds its declared gap, which puts Times 12 pt at 13.8 pt and Calibri at 14.64 pt, matching Word on six faces.
- Han text in a run naming only a Latin face is drawn with the platform Han face, and that face sets the line height, which is where Word lands: Calibri, Cambria and Times text with Han characters now advances 1.298 em at 11 pt.
- Theme East Asian fonts follow the document language: `script="Hans"` applies only when `w:lang/@w:eastAsia` is Chinese, so an `en-US` document spaces its Han lines by the default face, matching Word's 21.72 pt advance at 11 pt instead of 18.73.
- Font fallback: characters no chosen face can draw are taken from script-specific system families (Hangul, Thai, Devanagari, Hebrew, Arabic, symbols), read only when the document needs them; a face that covers nothing is discarded.
- In-house font subsetting and PDF 1.7 output, fonts loaded on demand and embedded per subset. TrueType and CFF outlines both supported; cubic CFF curves become quadratics, so output is always TrueType and Linux and macOS system fonts are never embedded whole.
- Command line: `convert` (single-file, multiple-input and folder batch modes with `--out-dir`, `--jobs`), `parse`, `--font`, `--size`, `--single`, the `REAM_FONT` environment variable, `--help`, `--version`.

### Documentation

- README in ten languages: `README.md` at the root, nine translations in `docs/i18n/`. Each file carries the language switcher, the same section order and the same tables.
- `CONTRIBUTING.md`, `CHANGELOG.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md` in English; their 简体中文 mirrors live in `docs/i18n/`, which keeps the repository root to English documents only.
- Star history chart: the README embeds the live chart from `api.star-history.com`, and `scripts/star-history.py` keeps `docs/assets/star-history.svg` as an offline copy, refreshed weekly by a workflow.

### Changed

- Line height is resolved per line from the tallest font the line holds, instead of once per paragraph from its first character, so a Latin-only line is shorter than a CJK line in the same paragraph.
- Widow and orphan control follows `w:widowControl`: a paragraph never leaves a single line at the bottom or the top of a page.
- Line height takes the font size of the run that owns the text, so a 9 pt run stays 9 pt in a document whose default is 10.5 pt.
- Paragraphs and runs that name no style inherit the default paragraph style, so a document whose Normal style differs from `docDefaults` keeps Word's font size, line breaks and table-cell wrapping.
- `cant_split_row_moves_whole` compares fragment heights with the row measured on its own page instead of with page numbers, so platform fonts no longer decide the result.
- Space before is applied at the top of the document and after manual page and section breaks, while a paragraph pushed onto a fresh page by flow drops it, as Word does.
- CI step names are English, and a push that only touches `**.md` or `docs/assets/**` no longer starts a build.

### Known limits

- `bug65649` (16 sections, 21 tables, 177 pages) converts to 178 pages, one over Word. Its six footnotes are not laid out, and the cover table on page 1 packs about 57 pt tighter than Word's, so the body text drifts from page 3 on.
- Floating images and text wrapping, EMF/WMF/GIF images, watermarks and shapes inside headers and footers, and images inside tables are not handled.
- VBA, encrypted documents and rendering revision marks as-is are out of scope.
- Dot leaders in a table of contents still differ by one glyph per line, so leader-heavy pages match Word one character short on every entry.
- Bidirectional layout and complex shaping are absent: characters keep the order the document gives them, so Arabic and Indic text is neither joined nor reordered.
