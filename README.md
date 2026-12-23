<div align="center">

**English** | [简体中文](docs/i18n/README.zh-CN.md) | [繁體中文](docs/i18n/README.zh-TW.md) | [日本語](docs/i18n/README.ja.md) | [한국어](docs/i18n/README.ko.md) | [Español](docs/i18n/README.es.md) | [Français](docs/i18n/README.fr.md) | [Deutsch](docs/i18n/README.de.md) | [Русский](docs/i18n/README.ru.md) | [Português (BR)](docs/i18n/README.pt-BR.md)

# Ream

**Deterministic `.docx` → `.pdf` conversion in a single binary.**

No Office. No LibreOffice. No Chromium. No Skia. No Typst.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#build)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#build)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#measurements)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#translations)

[Contents](#contents) · [Build](#build) · [Usage](#usage) · [Fonts](#fonts) · [Measurements](#measurements) · [Known gaps](#known-gaps) · [Contributing](#contributing)

</div>

---

Ream renders `.docx` to PDF from one static binary. It carries its own ZIP reader, OOXML parser, line breaker, TrueType subsetter and PDF writer, so the host needs no Office, LibreOffice, Chromium, Skia or Typst installation, and the release binary stays below 2 MB.

## Contents

- [Scope](#scope)
- [Build](#build)
- [Usage](#usage)
- [Fonts](#fonts)
- [Measurements](#measurements)
- [Pagination model](#pagination-model)
- [Known gaps](#known-gaps)
- [Repository layout](#repository-layout)
- [Translations](#translations)
- [Contributing](#contributing)
- [License](#license)
- [Star history](#star-history)
## Scope

| In | Out |
|---|---|
| `.docx` packages written by Word, LibreOffice or other OOXML tools | PDF 1.7, one CID font per used face, glyph subsets embedded |
| Documents up to hundreds of pages with sections, tables, headers and footers | Text, borders, shading, inline images, headers and footers, page-number fields |

Out of scope by design: VBA, encrypted packages, rendering revision marks as-is, `OMML` math output, floating shapes and text wrapping, EMF/WMF/GIF images.

Hyperlinks from `w:hyperlink` runs become link annotations over the same rectangle as the text. Anchored links (`w:anchor`) open the page holding the bookmark.

## Build

```
cargo build --release
```

The binary lands at `target/release/ream` (`ream.exe` on Windows). The release profile sets `opt-level="z"`, LTO, `codegen-units=1`, `strip` and `panic=abort`; the resulting size is 769,024 B.

Rust stable, edition 2021. `scripts/cargo.ps1` restores the rustup location and forwards its arguments, for shells that do not inherit the toolchain environment. A Windows machine whose project path contains non-ASCII characters must redirect `target-dir` to an ASCII path or lld fails to link; that setting belongs in a local `.cargo/config.toml` and is not tracked.

## Usage

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` accepts:

| Option | Meaning |
|---|---|
| `--font <path>` | Font file (`.ttf`, `.ttc`, `.otf`). Defaults to platform candidates, then `REAM_FONT` |
| `--size <pt>` | Size used when the document declares none; 10.5 pt |
| `--single` | One font for every character, for glyph-level comparison against Word |

`parse` reports structure counts without writing a PDF. Both commands print one statistics line: pages, lines, glyphs, tables, images, fonts, bytes and per-stage timings.

## Fonts

Font names come from the document: `rFonts` in `styles.xml`, then the `fontScheme` of `theme1.xml` (`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). Resolution order is the Chinese alias table (SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri), then a lazily built directory index, which costs about 6 ms on a cold start.

- CJK and Latin characters in one run may use different faces: each character is classified and takes its own slot, falling back to the secondary then the default font when a glyph is missing.
- Characters no chosen face can draw fall back to script families loaded on demand (Hangul, Thai, Devanagari, Hebrew, Arabic, symbols). Right-to-left and cursive scripts keep the order the document gives them: nothing is reordered or shaped.
- Han text and Latin letters or digits are separated by a quarter em on each side, as `autoSpaceDE` and `autoSpaceDN` direct; a paragraph can switch this off.
- When a theme's `a:ea` is empty, `eastAsian` resolution first picks `<a:font script="...">` from `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `script="Hans"` applies as a fallback only for Chinese. A missing `MS Mincho` face falls back to `MS Gothic`, which shares its JIS coverage and metrics.
- The font's `lineGap` stays out of the line height: Word spaces a line by ascender and descender alone, so a face that declares a gap (SimSun, Times) does not grow.
- Han text in a run that names only a Latin face is drawn with the platform Han face, and that face's metrics set the line height.
- Line height is `(ascender - descender) / upem` of the first character's font, multiplied by the Word headroom constant.
- CFF outlines (Noto CJK on Linux, PingFang on macOS) have no `glyf` table. Subsetting converts cubic curves to quadratics at a 1/500 em tolerance and emits TrueType, so a 72 pt glyph stays smooth when magnified.
- A font file referenced by several names is loaded once; each face becomes one Type0 CID font with its own subset.

## Measurements

| Item | Target | Current |
|---|---|---|
| Release binary | ≤ 2 MB | 769,024 B |
| 14 pages, 12,572 glyphs, 3 fonts | ≤ 60 ms | 49.0 ms |
| 1 page, 291 glyphs, 5 fonts | — | 34.5 ms |
| 1 page, two images, 59 glyphs | — | 28.6 ms |
| 2 pages with header and footer, 1,110 glyphs | — | 18.4 ms |
| 1 page, logo in header, 312 glyphs | — | 16.4 ms |
| 1 page, tab stops, 344 glyphs | — | 28.1 ms |
| Peak resident memory | ≤ 30 MB | 23.5 MB |
| Output, 14 pages Chinese, one face | ≤ 5× input + 120 KB | 65,505 B from 38,160 B |
| Page count against Word export (same font via `--font`) | ≥ 90 % agreement | 18/18 match page count; mean per-page non-whitespace character overlap 99.86 % (17/18 samples at 100.00 %) |
| Corpus, 128 public documents | — | 115 convert, 13 rejected as malformed, 55.5 ms mean |
| Corpus page counts (15 documents with Word reference PDFs) | — | 15/15 match Word |

Page parity is measured with `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc` (without `--single`), which compares non-whitespace character multisets page by page (Sørensen–Dice). Without `--font` (built-in font resolution) the numbers on this machine are identical: 18/18 page counts and 99.86 % mean character overlap.

Timings cover font loading, parsing, layout, subsetting and writing, without process creation. Cold start measures 50–70 ms on the development machine, dominated by security-software scanning of the binary, and is reported separately.

## Pagination model

Line height depends only on font metrics and `w:spacing`.

| Rule | Value |
|---|---|
| Single | 1.1499 em for Times-style metrics, 1.298 × CJK metrics, times the font size |
| Multiple (`auto`) | single spacing × factor |
| At least (`atLeast`) | larger of the point value and single spacing |
| Exact (`exact`) | the point value |

`docGrid` with `type="lines"` rounds a line up to the next whole `linePitch`. A multiple spacing lands between two runs, the pitch scaled by the factor and the scaled text height rounded up to whole pitches, and Word keeps the smaller. Measured against Word: 11 pt SimSun in an 18 pt grid advances 18 pt, 27 pt at 1.5 spacing, 36 pt at double; 10.5 pt Microsoft YaHei in a 15.55 pt grid takes two pitches at all three factors. `exact` and `atLeast` override the grid.

Each line takes the height of the tallest font it holds, so a Latin-only line is shorter than a CJK line inside the same paragraph. Widow and orphan control keeps two lines of a paragraph on each side of a page break.

Adjacent paragraphs on the same page separate by max(previous after, next before) rather than their sum; space before is dropped when a paragraph flows naturally onto a new page.

Table rows split at the page bottom by remaining space; rows with `exact` `trHeight` or `cantSplit` move whole, unless the row is taller than the page.

Inside table cells, paragraph line spacing follows the same `w:spacing` rules. `tcBorders` sets per-edge widths including `nil`; cell text wraps inside the inner faces of the left and right borders. Multi-row vertical merges (`w:vMerge`) share group row heights and omit internal horizontal rules between merged rows. The table style's `pPr` (`tblStyle` or the default table style) overrides `docDefaults` line spacing unless the paragraph or its paragraph style sets `w:line`. Dot leaders (`w:leader="dot"`) sit on a grid anchored at the page origin with pitch equal to the dot glyph advance rounded to twips, each slot ending before the aligned text. In table cells, each line's baseline centers the single-spaced font box (`(font_lh + ascent - descent) / 2`) rather than following the first glyph's ascent.

## Known gaps

| Area | Status |
|---|---|
| `bug65649` (16 sections, 21 tables) | page count matches Word (177); section 6 heading falls on page 87 instead of Word's 88 |
| Footnotes inside tables | references inside table cells are not attached to the page footnote area; 5 of 6 footnotes in `bug65649` match Word's pages |
| `cantSplit` | rows stay whole; corpus contains 5 such rows |
| Table vertical position | `zh-table` row pitch matches Word (18.49 vs 18.48 pt) and the first `行1` baseline sits 2.64 pt above Word's (288.53 vs 291.17), but ~0.5 pt line-height differences on earlier rows push row 24 onto the next page (97.53 % per-page character overlap) |
| Table column widths | 1–10 pt off Word's resolved widths |
| Header baseline | 0.2–2.6 pt below Word's |
| Watermarks, shapes in headers | skipped |
| Bidirectional text, complex shaping | characters keep the order the document gives; Arabic and Indic text is neither joined nor reordered |

## Repository layout

| Path | Contents |
|---|---|
| `crates/ream-core` | ZIP container, OOXML parsing, layout, subsetting, PDF output |
| `crates/ream-cli` | The `ream` command-line front end |
| `samples/manual` | Handwritten samples with Word reference PDFs |
| `samples/corpus` | Public Apache POI corpus, fetched by `python scripts/fetch-corpus.py`, untracked |
| `scripts` | Regression, comparison and diagnostic scripts |
| `docs` | Feasibility baseline, per-round measurements, design notes |
| `docs/i18n` | README and policy-document translations, one file per language |
| `docs/evidence` | Rendered images referenced by the measurements |

## Translations

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports follow [SECURITY.md](SECURITY.md). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## License

MIT OR Apache-2.0, at your option. Full texts in `LICENSE-MIT` and `LICENSE-APACHE`.

## Star history

[![Star history chart](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

