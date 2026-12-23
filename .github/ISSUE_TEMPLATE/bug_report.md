---
name: Rendering difference
about: A page, line or glyph that differs from Word
labels: rendering
---

<!--
Attach the smallest .docx that shows the difference, and the PDF Word exported from it.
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
ream convert input.docx output.pdf
```

```
paste the statistics line here
```

## Environment

- OS and version:
- `ream --version`:
- Rust toolchain, if built from source:
