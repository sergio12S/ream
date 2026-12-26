---
name: Rendering difference
about: A page, line or glyph that differs from Word
labels: rendering
---

<!--
Attach the smallest redistributable or synthetic .docx that shows the difference, and its Word-exported PDF. Remove confidential and personal information; do not upload documents you cannot share.
Without a document and a page number the report cannot be acted on.
-->

## Document

- File attached:
- Pages in Word / pages in Ream:
- Font passed with `--font` (or the platform default):

## Where it differs

- Page and line:
- Expected (Word): coordinates or a crop of the rendered page
- Actual (Ream):

## Command and output

```
ream convert input.docx output.pdf --strict
```

```
paste exit status and the statistics/diagnostic line, including expected partial output
```

## Environment

- OS and version:
- `ream --version`:
- Rust toolchain, if built from source:
