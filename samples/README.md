# Test samples

Two groups: a public corpus for broad parsing coverage, and handwritten samples that pair a `.docx` with a Word-exported PDF for measurement.

## corpus/

`samples/corpus/` holds 128 `.docx` files taken from the public Apache POI test set `apache/poi:test-data/document` (branch `trunk`), fetched on 2026-12-23. Selection: `.docx` extension, size under 1.2 MB. 13 of them are fuzzer output or truncated packages, kept to exercise error handling on malformed input.

| Kind | Count |
|---|---|
| Regular document | 115 |
| Malformed (clusterfuzz, truncated) | 13 |

Coverage: multiple sections, headers and footers, nested tables, images, charts, multi-script fonts, style inheritance, numbering and overrides.

The corpus is untracked; `python scripts/fetch-corpus.py` rebuilds it from `samples/corpus.txt`. Files are used for regression only and are not redistributed with the project.

## manual/

Handwritten Chinese and Latin samples, each isolating one behaviour. `samples/word-ref/manual/` holds the Word export of the same input, produced with the font the engine is told to use; comparison scripts read that PDF, so reference and engine must share one font or page counts differ for font reasons rather than engine reasons.

| File | Behaviour under test |
|---|---|
| `zh-sample.docx` | 10 paragraphs, 898 characters, 18 pt centred heading over 10.5 pt body text, A4; line breaking, kinsoku rules, mixed Latin and CJK runs, page breaks |
| `zh-10p.docx` | `zh-sample` paragraphs repeated into a 10-page document; time and output size at that length |
| `zh-deco.docx` | Regular, bold, italic, underline, strike and bold-italic-underline combined, six cases checked one by one |
| `zh-first-even.docx` | Three pages with `titlePg` and `evenAndOddHeaders` both on: default, first-page and even-page header and footer pairs |
| `zh-grid.docx` | `docGrid` with `linePitch` 360 twips (18 pt), Songti 11 pt; single lines advance 18 pt, 1.5 spacing 27 pt, as in Word |
| `zh-grid-none.docx` | The same text without a grid, as the control for `docGrid` snapping |
| `zh-header.docx` | Header text, and the page-number field in the footer |
| `zh-header-logo.docx` | 120×40 transparent PNG placed at 42 pt width in the header, text following it |
| `zh-image.docx` | 240×160 PNG with alpha at 6 cm width, 320×200 JPEG at 8 cm width |
| `zh-mixed.docx` | 22 pt heiti heading, 10.5 pt Songti body at 1.5 line spacing, a Latin-only paragraph, mixed runs inside a paragraph, kaiti italic |
| `zh-sections.docx` | Three sections: A4 portrait with 72 pt margins, A4 landscape with 40 pt, A4 portrait with 90 pt; each with its own header and footer |
| `zh-sizecjk.docx` | Font sizes around the CJK size ladder, line height per size |
| `zh-table.docx` | Three tables: fixed 4/5/6 cm column widths, a three-column merge, a 40-row table crossing pages |
| `zh-table2.docx` | Cell shading `D9E2F3` on a repeating header row, `tcMar` overriding table padding, 9 pt cell runs under a 10.5 pt default |
| `zh-scripts.docx` | Twelve paragraphs across Latin, Cyrillic, Greek, Hebrew, Arabic, Thai, Devanagari, Japanese, Korean, combining marks, bidirectional marks and emoji; checks that every covered character gets a glyph from the nearest face |
| `zh-links.docx` | Four paragraphs, two carrying external hyperlinks, one URI containing parentheses; the Word reference provides link annotations to compare against |
| `zh-toc.docx` | Eight headings under a table of contents, twelve body paragraphs each; TOC entries are `w:hyperlink` anchors, so the file exercises both anchor destinations and grid-snapped line heights with a 1.158 multiple |
| `zh-tabs.docx` | Four tab sections: right-aligned dot leader for a table of contents, left-aligned two-column, default spacing with no tab stop defined, centred |
| `zh-tblgap.docx` | Cell margins applied on one side only, row height against Word |
| `latin/` | `zh-sizelatin.docx`, `zh-sizetbl.docx`, `zh-linerule.docx` in Times New Roman; excluded from the `--font msyh.ttc` comparison because the injected font would not match |

`src/` holds the XML source of `zh-sample.docx`: edit it, repack the archive and rename it to `.docx` to rebuild. `_img-alpha.png`, `_img-photo.jpg` and `_logo.png` are the images those samples embed.

`zh-sample.pdf`, `zh-10p.pdf`, `zh-deco.pdf` and `zh-table.pdf` next to the inputs are engine output captured when those samples were added, kept for visual inspection. The comparison baseline is the Word export in `word-ref/`, never the engine output.

## word-ref/

Word export of all inputs that have a reference; `zh-scripts` is checked by glyph coverage instead, because Word's shaping of Arabic and Indic text has no counterpart here. Eighteen inputs, seventeen of them with a Word export. `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font <same font as Word>` reports page count, page overlap and the share of characters landing on the same page. `zh-table2` lands one page earlier than Word: its 9 pt table rows stay 0.5 pt shorter per row, and forty rows accumulate twenty points. `zh-toc` matches Word page for page at seven pages and all eight link destinations land on the same pages; its TOC text still reads 98.3 % because dot leaders and heading offsets differ.
