# Frozen candidate 9: warm CLI throughput (516 measured attempts)

Companion to the 86-document quality benchmark, using the same frozen candidate, source corpus and Word references. Not a new blind quality test. No Word application is launched. All executable sizes and SHA-256 values are in `manifest.portable.json`. Ream 0.1.0 candidate 9 (1,639,936 bytes) and official office2pdf 0.12.1 Windows x86_64 MSVC (72,211,968 bytes). Same Windows 11 build 23620, Python 3.12.3, 64-bit. Installed machine CPU reported as AMD Ryzen 5 5500U, 12 logical processors (queried after the run). Original font inventory matched the quality run exactly (258 system plus eight user font files); no explicit font override. Reference Word data and licensing are documented in the companion quality bundle.

Fixed random seed 2026122601; frozen schedule of 86 files × 3 repetitions × 2 engines = 516 measured attempts, four warmups excluded. Sequential single-process CLI launch + conversion + stdout/stderr capture using perf_counter. Thread-count environment limits are set for OMP/OpenBLAS/MKL (not a guarantee the engines never spawn other threads). No competing conversion/build workload; 120s timeout. Hashing, validation and Win32 main-process CPU/PeakWorkingSetSize counters queried after wall timer. PDF validation checks open, page geometry, no password, not visual/text correctness. Timing P95 uses linear interpolation; all attempts remain in denominator, even failures/timeouts. CPU counters are coarsely quantized; peak working set is main process resident physical memory, not process-tree or private memory. The throughput command is deliberately **default nonstrict** (`ream convert input.docx output.pdf`; `office2pdf input.docx -o output.pdf`), and therefore not comparable to strict-success quality metrics without the partial count.

| Metric | Ream | office2pdf |
|---|---:|---:|
| Ordinary valid outputs | 258/258 | 258/258 |
| Timeouts/process failures | 0 | 0 |
| Wall median | 136.876 ms | 423.803 ms |
| Wall P95 | 201.502 ms | 593.550 ms |
| Total per-engine elapsed | 37.350 s | 112.041 s |
| Ordinary valid PDFs/s | 6.908 | 2.303 |
| Known PARTIAL attempts | 6 | unknown (no equivalent diagnostics) |
| Valid output with no known omission | 252/258 | unknown |
| Valid outputs with no known omission/s | 6.747 | unknown |
| Main-process CPU median | 62.5 ms | 203.125 ms |
| Main-process CPU P95 | 140.625 ms | 296.875 ms |
| Main-process peak working set median | 113.717 MiB | 43.188 MiB |
| Main-process peak working set P95 | 122.872 MiB | 48.802 MiB |
| Identical PDF SHA all 3 repeats | 86/86 cases | 86/86 cases |

Ream's aggregate valid-output throughput is 2.9998×, median wall speed 3.096×, P95 ratio 2.945×; all 258 matching case/repetition pairs were faster, median paired ratio 2.981×. Its median peak resident working set is 2.63× higher; this is an important memory disadvantage, not hidden by the smaller executable. Six partial attempts are the same two double-line paragraph-border cases repeated three times. A PDF that opens is not proof of correct rendering. Refer to the companion strict quality report. Do not extrapolate to untested large/complex workloads, concurrent server throughput, or candidate 10/later.

## Reproduce, not yet rerun

Original executed artifacts are hash-pinned in `ORIGINAL-HASHES.json`. Summary and per-case JSON are original byte copies. The full 516-row validated records and CSV have private paths and raw log text removed; metrics are unchanged. The portable manifest keeps the fixed schedule/INPUT hashes and uses relative corpus paths. Original font inventory is not included. The path-parameterized copy `paired_throughput_portable.py` has a different SHA and has only been AST syntax-checked, **not actually executed**. Timing, analysis and CPU/memory helper ASTs used for calculation are unchanged. Portable rerun writes raw logs and font inventory locally; sanitize before sharing. No source files, binaries or fonts are included. Acquire only the pinned 86 pairs via the quality bundle and keep Apache license and notices alongside them.

```powershell
python paired_throughput_portable.py timing --quality-bundle ..\heldout86 --corpus ..\corpus86 --ream-exe ..\bin\ream.exe --office2pdf-exe ..\bin\office2pdf.exe --output ..\speed-rerun
python paired_throughput_portable.py analyze --quality-bundle ..\heldout86 --corpus ..\corpus86 --ream-exe ..\bin\ream.exe --office2pdf-exe ..\bin\office2pdf.exe --output ..\speed-rerun
```

The output folder must not exist for timing; reuse it for analysis. To compare the local inventory of a separate quality rerun, optionally pass `--quality-font-inventory <path>`; otherwise the portable report records null for that match. Only use the exact pinned versions and identical font environment when comparing to the measured candidate. The source quality bundle must retain its original selection, availability and engines JSON hashes; manually verify renderer package version before calling a rerun equivalent. Do not run while builds, background conversion or Word automation are active.
