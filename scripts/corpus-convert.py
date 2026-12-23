"""Convert every corpus document with Ream and verify each output PDF opens."""

import argparse
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_EXE = ROOT / "target" / "release" / ("ream.exe" if sys.platform == "win32" else "ream")
TOTAL_RE = re.compile(r"total=([0-9.]+)ms")


def parse_args():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--exe",
        default=os.environ.get("REAM_EXE", str(DEFAULT_EXE)),
        help="path to the ream binary (defaults to REAM_EXE or target/release/ream)",
    )
    parser.add_argument(
        "--allow-fail",
        type=int,
        default=13,
        help="expected conversion failures from malformed upstream ZIP packages (default: 13)",
    )
    return parser.parse_args()


def main():
    args = parse_args()
    exe = Path(args.exe)
    if not exe.is_file():
        print(f"ream binary not found: {exe}; run cargo build --release or set REAM_EXE", file=sys.stderr)
        return 2

    try:
        import pymupdf
    except ImportError:
        print("pymupdf is required to validate PDF outputs: pip install pymupdf", file=sys.stderr)
        return 2

    corpus = ROOT / "samples" / "corpus"
    out = ROOT / ".corpus-out"
    out.mkdir(exist_ok=True)
    files = sorted(list(corpus.glob("*.docx")) + list(corpus.glob("*.docm")))
    if not files:
        print(f"no corpus files in {corpus}; run python scripts/fetch-corpus.py first", file=sys.stderr)
        return 2

    ok = 0
    convert_fail = []
    pdf_fail = []
    total_ms = 0.0
    pdf_bytes = 0
    docx_bytes = 0
    ratios = []

    for f in files:
        pdf = out / (f.name + ".pdf")
        r = subprocess.run([str(exe), "convert", str(f), str(pdf)], capture_output=True, text=True)
        if r.returncode != 0:
            convert_fail.append((f.name, r.stderr.strip()[:120]))
            continue
        m = TOTAL_RE.search(r.stdout)
        if m:
            total_ms += float(m.group(1))
        try:
            with pymupdf.open(pdf) as doc:
                if doc.page_count == 0:
                    raise ValueError("PDF has 0 pages")
        except Exception as exc:
            pdf_fail.append((f.name, str(exc)[:80]))
            continue
        ok += 1
        size = pdf.stat().st_size
        in_size = f.stat().st_size
        pdf_bytes += size
        docx_bytes += in_size
        ratios.append(size / max(in_size, 1))

    print(f"files={len(files)} ok={ok} convert-fail={len(convert_fail)} pdf-fail={len(pdf_fail)}")
    if ok:
        print(f"engine ms avg {total_ms / ok:.1f}")
        print(
            f"ratio pdf/docx total {pdf_bytes / max(docx_bytes, 1):.2f}  "
            f"median {statistics.median(ratios):.2f}  max {max(ratios):.2f}"
        )
    for name, err in convert_fail[:5]:
        print(f"FAIL {name}: {err}")
    for name, err in pdf_fail[:5]:
        print(f"BADPDF {name}: {err}")

    return 0 if not pdf_fail and len(convert_fail) == args.allow_fail else 1


if __name__ == "__main__":
    sys.exit(main())
