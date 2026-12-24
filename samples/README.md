# Test samples

Two groups: an untracked public corpus for broad parsing coverage, and tracked manual `.docx` fixtures paired with Word-exported reference PDFs.

## manual/

Handwritten Chinese and Latin samples, each isolating one behaviour. `samples/word-ref/manual/` holds the Word export of each input as the comparison baseline (tracked so page-count and overlap checks run without Word). Never place Ream-generated PDFs in `samples/manual/` or `samples/word-ref/` as baselines.

The 19 `.docx` files directly in `samples/manual/` are the primary comparison set: 18 have a Word reference PDF and `zh-scripts.docx` has none because Arabic and Indic complex shaping are out of scope. Three additional fixtures live in `samples/manual/latin/` with references in `samples/word-ref/manual/latin/`.

| File | Behaviour under test |
|---|---|
| `zh-sample.docx` | 10 paragraphs, 898 characters, 18 pt centred heading over 10.5 pt body text, A4; line breaking, kinsoku rules, mixed Latin and CJK runs, page breaks |
| `zh-10p.docx` | `zh-sample` content extended to 14 pages under current default metrics; multi-page pagination, font subsetting and timing at that length |
| `zh-deco.docx` | Regular, bold, italic, underline, strike and bold-italic-underline combinations |
| `zh-first-even.docx` | Three pages with `titlePg` and `evenAndOddHeaders` both on: default, first-page and even-page header and footer pairs |
| `zh-grid.docx` | `docGrid` with `linePitch` 360 twips (18 pt), Songti 11 pt; single lines advance 18 pt, 1.5 spacing 27 pt |
| `zh-grid-none.docx` | The same text without a document grid, as the control for `docGrid` snapping |
| `zh-header.docx` | Header text and `PAGE` / `NUMPAGES` fields in the footer |
| `zh-header-logo.docx` | 120×40 transparent PNG placed at 42 pt width in the header, text following it |
| `zh-image.docx` | 240×160 PNG with alpha at 6 cm width and 320×200 JPEG at 8 cm width |
| `zh-mixed.docx` | 22 pt heiti heading, 10.5 pt Songti body at 1.5 line spacing, a Latin-only paragraph, mixed runs, kaiti italic |
| `zh-sections.docx` | Three sections with distinct orientation and margins (A4 portrait 72 pt, landscape 40 pt, portrait 90 pt), each with its own header and footer |
| `zh-sizecjk.docx` | Font sizes around the CJK size ladder and line height per size |
| `zh-table.docx` | Three tables: fixed 4/5/6 cm column widths, a three-column merge, a 40-row table crossing pages |
| `zh-table2.docx` | Cell shading `D9E2F3` on a repeating header row (`tblHeader`), `tcMar` overriding table padding, 9 pt cell runs |
| `zh-scripts.docx` | Latin, Cyrillic, Greek, Hebrew, Arabic, Thai, Devanagari, Japanese, Korean, combining marks, directional marks and emoji; glyph coverage fallback |
| `zh-links.docx` | External hyperlinks (including a URI with parentheses) and internal anchor links |
| `zh-toc.docx` | Table of contents with dot leaders and bookmark anchors (`w:hyperlink`, `PAGEREF`) plus multi-level spacing |
| `zh-tabs.docx` | Right-aligned dot leader, left-aligned two-column, default tab spacing without tab stops, and centred tabs |
| `zh-tblgap.docx` | Per-edge cell margins (`tcMar`) applied on one side only and row height |
| `latin/zh-sizelatin.docx` | Times New Roman Latin font-size ladder (compared with `latin/` Word references; run with `--font` pointing to Times or default resolution) |
| `latin/zh-sizetbl.docx` | Times New Roman table row heights and sizes |
| `latin/zh-linerule.docx` | Line spacing rules on Latin runs in Times New Roman |

`samples/manual/src/` holds the XML package source of `zh-sample.docx`: edit `src/word/document.xml`, repack the contents of `src/` into a ZIP and rename it to `.docx` to rebuild that fixture.

Current measurements with default font resolution on Windows (release CLI compared against `samples/word-ref/manual/`): 18/18 compared page counts match Word, mean per-page non-whitespace character overlap is 99.86% (17/18 at 100.00%; `zh-table` is 97.53% because one table row of 25 non-whitespace characters is placed at the bottom of page 1 instead of the top of page 2). All 18 fixtures produce byte-identical PDFs across consecutive runs.

## word-ref/

Word reference PDFs exported with `ExportAsFixedFormat` (PDF 1.7):

- `manual/*.pdf` (18 files): reference PDFs for the 18 top-level manual inputs (all except `zh-scripts`).
- `manual/latin/*.pdf` (3 files): reference PDFs for `samples/manual/latin/`.

## corpus/

`samples/corpus/` holds 128 `.docx` files from the public Apache POI test set `apache/poi:test-data/document` (branch `trunk`), listed in `samples/corpus.txt`. They are untracked and not redistributed with the repository; fetch each `<name>` from `https://raw.githubusercontent.com/apache/poi/trunk/test-data/document/<name>` into `samples/corpus/` for local extended runs.

| Kind | Count |
|---|---|
| Regular document | 115 |
| Malformed (ClusterFuzz output or truncated packages) | 13 |

Coverage: multiple sections, headers and footers, nested tables, images, charts, multi-script fonts, style inheritance, numbering and numbering overrides.

With the current release binary, the 115 regular packages convert to PDFs that open cleanly and the 13 malformed packages exit non-zero at ZIP EOCD/CDFH parsing, with zero invalid output PDFs. `samples/word-ref/corpus/` is an optional local directory for Word-exported PDFs of corpus files (untracked; 15 such reference PDFs were used for the 15/15 corpus page-count comparison reported in `README.md`).
