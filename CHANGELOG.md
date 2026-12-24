# Changelog

**English** | [简体中文](docs/i18n/CHANGELOG.zh-CN.md)

Format follows Keep a Changelog; versions follow semantic versioning.

## [Unreleased]

The Windows x86_64 release binary is 837,120 B (817.5 KiB), below the 2 MB CI limit.

### Added

- Per-cell borders (`w:tcBorders`) with `nil` support, drawn edge by edge; cell text wraps inside the inner faces of the left and right borders, and `atLeast` row heights include the drawn bottom border for explicitly bordered rows.
- Multi-row vertical merges (`w:vMerge`): restart and continuation cells share group row heights and omit internal horizontal rules in explicitly bordered tables, with vertical alignment applied across the merged span.
- Line spacing rules (`w:spacing` with `auto`, multiple, `exact` and `atLeast`) now apply to paragraphs inside table cells as well as body paragraphs.
- Footnotes from `word/footnotes.xml` are laid out at the bottom of the page of their reference; references inside table cells do not yet join the page footnote area.
- `w:keepNext` and `w:keepLines` paragraph pagination with style inheritance and `w:val="0"` overrides, including chain-break prediction for consecutive `keepNext` paragraphs (`keep.rs`, 7 tests).
- `w:caps` character property with style inheritance and `w:val="0"` overrides (`caps.rs`, 6 tests).
- List numbering from `word/numbering.xml` (`numbering.rs`): abstract and instance levels, `lvlOverride` merging, label templates, indents and `suff` separators (`numbering.rs`, 11 tests).
- Real bold, italic and bold-italic outline loading alongside synthetic decoration fallback (PDF fill+stroke `2 Tr` at `size/35` pt line width for bold without a true bold face, 0.21 shear for italic without a true italic face), with PDF font metadata (`BaseFont` PostScript name plus 6-letter subset tag, `/FontName`, `/Flags`, `/ItalicAngle`, `/StemV`), sparse cross-reference entries and Flate-compressed content streams (`font_style.rs`, 3 tests).

### Changed

- `MS Mincho` fallback on systems without `msmincho.ttc` uses MS Gothic only as a JIS coverage oracle: JIS-covered kanji render in SimSun serif outlines, while non-JIS simplified Han characters go straight to Microsoft YaHei. This reproduces Word's mixed Mincho/YaHei weights under `themeFontLang eastAsia="ja-JP"` without line-height inflation from SimSun covering simplified characters.
- Font variant slots share glyph measurement (`width_ahead`, decimal alignment, tab stops and leaders) with character placement, so bold and italic runs advance by their own metrics; unused font slots are omitted from the PDF font resource dictionary.
- Empty paragraphs take their line height from the paragraph mark (`w:pPr/w:rPr`) rather than the document default font.
- Justified text adjusts space widths, right indents apply per paragraph, and table cell padding and table indent use independent left and right values.
- Star history in README uses the live `star-history.com` chart directly, with no repository-generated SVG or bot commit job.

### Removed

- Untracked development leftovers previously committed: four Ream-generated PDFs inside `samples/manual/`, `docs/evidence/` debug screenshots and legacy Chinese internal notes (`docs/00-项目总览.md`, `docs/01-可行性基线.md`).
- Probe scripts (`probe-*.py`, `corpus-check.ps1`), ad-hoc `make-*.py` sample generators, the custom star-history script and workflow, and all remaining Python/PowerShell helper scripts (`scripts/*.py`, `scripts/*.ps1`) together with the hardcoded-path `crates/ream-core/examples/probe.rs`. Building, testing and sample comparison now require only Cargo and the `ream` binary.

### Fixed

- Narrow table columns now wrap Cyrillic words at the same character as Word once border widths are deducted from the wrap width.
- Adjacent paragraphs on the same page separate by `max(after, before)` instead of summing both; deferred space after resets at page breaks.
- Paragraphs inside table cells inherit line spacing from the table style's `pPr` (`tblStyle` or default table style) over `docDefaults` unless the paragraph or its paragraph style sets `w:line`.
- Dot leaders snap to a page-origin grid whose pitch is the dot glyph advance rounded to twips, matching Word's dot count and positions on `zh-toc` and `zh-tabs`.
- Empty `a:ea` theme slots resolve script fonts from `<a:font script="...">` using `w:themeFontLang` `w:eastAsia` (`Jpan`, `Hang`, `Hant`, `Hans`); non-script languages keep the existing fallback. With built-in font resolution (no `--font`) 18/18 manual page counts match Word, including `zh-10p` (14 pages).
- Han glyphs missing from the chosen East Asian face fall back to Microsoft YaHei before SimSun (except under the JIS coverage model for `MS Mincho` described above).
- Baselines inside table cells center the single-spaced font box vertically instead of using the first glyph's ascent, matching Word's mixed-font cell baselines.
- Repository policy, sample index and pull-request templates now point only to tracked files and current sample counts.
- Documentation and all ten README translations rebuilt from fresh release-binary measurements (837,120 B; 18/18 manual page parity with 99.86% mean per-page character overlap, 17/18 at 100.00%; `bug65649` 177/177 pages; 115 valid and 13 malformed corpus outcomes with zero invalid PDFs; 15/15 page parity on the 15 Word-referenced corpus files), with regenerated Word-versus-Ream full-page and detail-crop images.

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
- Command line: `convert`, `parse`, `--font`, `--size`, `--single`, the `REAM_FONT` environment variable, `--help`, `--version`.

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
