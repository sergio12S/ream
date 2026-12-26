# Reproducibility bundle draft (not a reproduced run)

This is an offline evidence bundle for the candidate-9 86-document benchmark. No source DOCX, reference PDF, converter binary, font file, original private font inventory or local conversion logs are included. The Apache 2.0 license and upstream NOTICE/README/LICENSES are provided verbatim in `upstream/`; preserve these with downloaded samples, and attribute the dataset index (CC BY 4.0). The frozen selection is not a new holdout after this run. Do not use this report as evidence for a later binary.

- `PUBLIC-BENCHMARK-DRAFT.md` describes the original executed run. Its evidence filenames refer to original frozen artifacts, not new conversion runs.
- `selection.json` is the exact original, frozen preregistration, not a freshly sampled list.
- `results/summary.json`, `metrics.json`, `category-summary.json`, `engines.json` reproduce the original verified files unchanged. `rows.csv` is a derived table; `conversions.jsonl` has paths reduced to filenames. `font-summary.json` retains aggregate counts and family names only. These do not contain user-specific font filenames.
- `benchmark_blind86_portable.py` is a separate, path-parameterized copy of the executed harness, with the same score rules. Its SHA differs from the original. **It has only been statically syntax-checked; no conversion was rerun and no independent reproduction claimed.** The original script SHA is `4bf997a4494da43e0f13da75a23d52c716a3ad02d7e40a6153deb32e65130b6b`.
- `fetch_frozen_corpus.py` is an optional helper for downloading from the public pinned upstream dataset. It has only been syntax-checked, not executed. Existing files that disagree with the manifest are not overwritten. No alternate documents are selected.

## Reproduce locally on Windows

Use Python 3.12, NumPy 2.4.6, and the same PyMuPDF binding version reported as 2.3 by the original run. Exact renderer distribution/build should be verified on the original controlled environment before making a byte-identical reproduction claim. Install dependencies in a separate environment; do not change the Ream project. Obtain the candidate 9 release executable (SHA in the report; it is not published by this draft) and official office2pdf 0.12.1 Windows x86_64 MSVC release. Verify binary hashes. Use the same fonts and record any differences. Neither the dataset's upstream Word build nor its complete font inventory is specified, so the frozen Word exports are the reference, not local Word conversion.

Download only the 86 pinned pairs and the index, keeping license files alongside them. From the bundle directory:

```powershell
python fetch_frozen_corpus.py --corpus ..\corpus86
```

The public pinned dataset path is https://huggingface.co/datasets/happendev/office-render-corpus/tree/39314a8516bc5f49cafd6972ad603d21ccbf6b17. Alternatively, manually retrieve each `document` and `pdf` path in `selection.json` using the corresponding pinned `resolve` URL, check byte size and SHA256, and save `index/documents.csv` as `corpus86/documents.csv`. Copy the verbatim license files under `upstream/` to their original relative paths inside the corpus. Do not bundle the broader dataset into a source repository. Do not open external inputs in Word or execute links/macros.

Run only if both executable hashes, input/reference files, fonts, and renderer are appropriately verified, with no competing workload and a new output directory:

```powershell
python benchmark_blind86_portable.py --corpus ..\corpus86 `
  --ream-exe ..\bin\ream.exe `
  --ream-sha 13ee861ab4e25abb2a4af0c668fdfa7bf4006576bfb5d91431a50b7c99357ff2 `
  --office2pdf-exe ..\bin\office2pdf.exe --output ..\rerun86
```

The portable harness checks office2pdf SHA `6e85c5fb5c9b143f78256e1fbf567fb3478e2b09005e8e88a74bd48a7d0f79dc`, selection and all input/reference sizes/hashes. Keep raw run output and `font-inventory.local.json` private; use only sanitized evidence for sharing. Output directories are new and kept outside the corpus. Strict failures remain zero in all primary aggregates, regardless of whether a diagnostic PDF exists. Never tune a candidate on these samples and call its subsequent result independently held out.
