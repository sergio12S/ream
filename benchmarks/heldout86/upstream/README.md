---
pretty_name: Office Render Corpus
license: other
license_name: mixed
license_link: https://huggingface.co/datasets/happendev/office-render-corpus/blob/main/LICENSES.md
language:
- en
tags:
- docx
- xlsx
- pptx
- pdf
- document-conversion
- rendering
- benchmark
size_categories:
- 10K<n<100K
---

# Office Render Corpus

20,733 Word, Excel and PowerPoint documents with what Microsoft Office on Windows made of them: a
PDF exported by Office for each, and 225,266 page images drawn by Office itself. It is meant as
ground truth for testing document converters and renderers against Office.

Every input comes from a public source under a licence that allows redistribution (see
[LICENSES.md](LICENSES.md)). The inputs are unchanged copies. The PDFs and page images were made
for this dataset with Microsoft 365 on Windows in November 2026.

| Format | Source | Documents | Office PDFs | Page images | Size (GiB) | Licence |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| docx | [napierone](documents/docx/napierone/NOTICE.md) | 5,000 | 4,940 | 73,597 | 14.92 | ENU + OGL v3 |
| docx | [minipdf](documents/docx/minipdf/NOTICE.md) | 178 | 178 | 604 | 0.08 | Apache-2.0 |
| pptx | [napierone](documents/pptx/napierone/NOTICE.md) | 4,213 | 4,007 | 79,218 | 41.95 | ENU + OGL v3 |
| pptx | [zenodo10k](documents/pptx/zenodo10k/NOTICE.md) | 100 | 100 | 1,189 | 0.42 | CC BY 4.0 / CC0, per deck |
| pptx | [apache-poi](documents/pptx/apache-poi/NOTICE.md) | 95 | 83 | 519 | 0.15 | Apache-2.0 |
| pptx | [generated](documents/pptx/generated/NOTICE.md) | 5 | 5 | 7 | < 0.01 | CC BY 4.0 |
| pptx | [minipdf](documents/pptx/minipdf/NOTICE.md) | 1 | 1 | 12 | < 0.01 | Apache-2.0 |
| xlsx | [napierone](documents/xlsx/napierone/NOTICE.md) | 5,000 | 3,603 | 45,333 | 10.64 | ENU + OGL v3 |
| xlsx | [spreadsheetbench-v1](documents/xlsx/spreadsheetbench-v1/NOTICE.md) | 5,458 | 5,119 | 20,959 | 2.78 | CC BY-SA 4.0 |
| xlsx | [spreadsheetbench-v2](documents/xlsx/spreadsheetbench-v2/NOTICE.md) | 471 | 344 | 3,400 | 0.75 | CC BY-SA 4.0 |
| xlsx | [minipdf/classic](documents/xlsx/minipdf/classic/NOTICE.md) | 191 | 189 | 315 | 0.10 | Apache-2.0 |
| xlsx | [minipdf/issue](documents/xlsx/minipdf/issue/NOTICE.md) | 21 | 21 | 113 | 0.02 | Apache-2.0 |

A document has no PDF when Office could not open or export it, or found nothing to print.
Macro-enabled workbooks (`.xlsm`) are left out.

## Layout

```
documents/<format>/<source>/...        inputs, each beside <name>.pdf from Office, plus NOTICE.md
images/<format>/<source>/<method>-NNNNN.tar   page images, about 1 GiB per tar
index/documents.csv                    every input: path, SHA-256, size, its PDF, PDF note, licence
index/renders.csv                      every page-image render: method, status, page count, tar
index/pages.csv                        every page image: tar, member name, SHA-256, size, pixels
index/text.csv                         Office text export path, SHA-256, size, method and status
text/<format>/<source>/<input>.txt      Office text exports with the input extension in the filename
index/markdown.csv                     every input's MarkItDown Markdown: path, SHA-256, size, status
markdown/<format>/<source>/<input>.md  each input converted to Markdown by MarkItDown
licenses/                              licence texts and NapierOne's subset descriptions
scripts/build.py                       builds this tree from the local export folders
scripts/markitdown.py                  writes markdown/ and index/markdown.csv
```

Within a tar, a page image is named `<input path within its source folder>/<page file>`, for
example `0001-docx.docx/page-00001.png` in `images/docx/napierone/xps-00000.tar`. All pages of one
document and method are in the same tar, which `index/renders.csv` names.

## How the references were made

All references come from Microsoft 365 desktop apps on Windows, driven by automation.

- **PDFs:** each app's own PDF export. The PDFs' document information and XMP metadata (creator,
  producer, dates) were removed afterwards; pages and content are as Office wrote them. Where
  Office's usual export failed, `pdf_note` in `index/documents.csv` says how the PDF was made:
  Office's fixed-format export (`ExportAsFixedFormat`), or for one deck PowerPoint's own slide
  images assembled into a PDF.
- **Page images, Word:** two independent renders of every page. `emf` draws the page metafiles Word
  returns for each page (`Pages(n).EnhMetaFileBits`); `xps` draws Word's XPS export with WPF.
- **Page images, Excel:** `xps`, Excel's XPS export, drawn with WPF.
- **Page images, PowerPoint:** `native`, PowerPoint's own `Slide.Export`. Hidden slides are skipped,
  and `hidden_slides` in `index/renders.csv` counts them.
- Images are 8-bit RGB PNGs at 150 dpi (a US Letter page is 1275 × 1650; a 4:3 slide 1500 × 1125).
- Documents with more than 60 pages or slides were not drawn to images (`skipped_over_60`); their
  PDFs are complete.

`status` in `index/renders.csv` is one of `rendered`, `partial` (Word returned no metafile for some
pages; `detail` names them), `skipped_over_60`, `failed` and `no_printable_pages`.
`detail` keeps the export tool's notes as written.

## Office text

`text/` mirrors `documents/` with `.txt` appended to the input filename. For example, the text for
`documents/docx/napierone/0001-docx.docx` is `text/docx/napierone/0001-docx.docx.txt`. The files
preserve the original export bytes, including line endings and any UTF-8 byte order mark.

Join `index/text.csv` to `index/documents.csv` on `document` and `document_sha256`. The index records
the export method and section count supplied by the export tool. Methods include Word's UTF-8
text export, Excel's CSV export grouped by worksheet, and PowerPoint slide text or the Office
Open XML text filter. A successful export can be empty. `failed` records the error in `detail`.

## Markdown

`markdown/` holds what [MarkItDown](https://github.com/microsoft/markitdown) 0.1.9, with its default
settings, makes of each input: one file covering all its pages, slides or sheets, named after the
input's path with `.md` added (`documents/docx/minipdf/classic/docx/a.docx` →
`markdown/docx/minipdf/classic/docx/a.docx.md`). It is not ground truth from Office, but a common
baseline for document-to-Markdown converters. `status` in `index/markdown.csv` is `converted`,
`failed` (MarkItDown's error in `detail`) or `timeout` (no result in 10 minutes).

## Use

Download one source, or everything, with the Hugging Face CLI:

```sh
hf download happendev/office-render-corpus --repo-type dataset \
  --include "documents/docx/napierone/*" "images/docx/napierone/*" \
  "text/docx/napierone/*" "index/*" --local-dir corpus
```

Read the page images without unpacking:

```python
import csv, tarfile
rows = [r for r in csv.DictReader(open('corpus/index/renders.csv')) if r['status'] == 'rendered']
r = rows[0]
with tarfile.open('corpus/' + r['shard']) as tar:
    pages = sorted(m for m in tar.getnames() if m.startswith(r['member_prefix']))
    png = tar.extractfile(pages[0]).read()
```

Check downloaded files against the SHA-256 values in `index/`.

## Not included

Two sources used alongside this dataset have no licence that allows redistribution, so neither
they nor their Office renders are here. The first is shared, behind an access request, in the
companion [Office Render Corpus (web documents)](https://huggingface.co/datasets/happendev/office-render-corpus-web).

- documents from [superdoc-dev/docx-corpus](https://huggingface.co/datasets/superdoc-dev/docx-corpus),
  collected from the web; its ODC-By licence covers the collection, not the documents.
- decks from [charlink/ppt_eval_3](https://huggingface.co/datasets/charlink/ppt_eval_3), whose
  licence is unspecified.

## Licence

Mixed; see [LICENSES.md](LICENSES.md) and each source folder's `NOTICE.md`. PDFs, images, Office text
and Markdown follow the source document's licence. The index files, scripts and this card are
CC BY 4.0. Microsoft, Word, Excel and PowerPoint are trademarks of Microsoft Corporation; this
dataset is not affiliated with or endorsed by Microsoft.
