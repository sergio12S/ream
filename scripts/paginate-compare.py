"""Compare Ream pagination with Word-exported PDF references page by page.

For every .docx target, converts with Ream and compares against the reference PDF
of the same stem. Page overlap is the mean Sorensen-Dice similarity between the
per-page character multisets (whitespace removed, character multiplicities kept),
so characters placed on the wrong page lower the score proportionally.

Usage:
    python scripts/paginate-compare.py [docx or directory ...] [--ref DIR] [--font FILE] [--single]
"""

import argparse
from collections import Counter
import os
import pathlib
import re
import subprocess
import sys

import pymupdf

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_EXE = ROOT / "target" / "release" / ("ream.exe" if sys.platform == "win32" else "ream")
REAM = pathlib.Path(os.environ.get("REAM_EXE", str(DEFAULT_EXE)))
OUT = ROOT / ".cmp"
REF = ROOT / "samples" / "word-ref"

SPACE = re.compile(r"\s+")


def page_counters(pdf_path):
    """Return one Counter of non-whitespace characters per page."""
    with pymupdf.open(pdf_path) as doc:
        return [Counter(SPACE.sub("", page.get_text("text"))) for page in doc]


def page_overlap(ref_counters, ream_counters):
    """Mean per-page multiset Dice overlap; penalizes characters landing on another page."""
    total = max(len(ref_counters), len(ream_counters))
    if total == 0:
        return 1.0
    scores = []
    for i in range(total):
        ca = ref_counters[i] if i < len(ref_counters) else Counter()
        cb = ream_counters[i] if i < len(ream_counters) else Counter()
        sa, sb = sum(ca.values()), sum(cb.values())
        if sa + sb == 0:
            scores.append(1.0)
        else:
            inter = sum((ca & cb).values())
            scores.append(2 * inter / (sa + sb))
    return sum(scores) / total


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("targets", nargs="*", default=[str(ROOT / "samples" / "manual")])
    ap.add_argument("--ref", default=str(REF / "manual"))
    ap.add_argument("--font", default=None, help="Fallback font file passed to `ream --font`")
    ap.add_argument("--single", action="store_true", help="Force a single font via `--single`")
    args = ap.parse_args()

    ref_dir = pathlib.Path(args.ref)
    files = []
    for t in args.targets:
        p = pathlib.Path(t)
        files.extend(sorted(p.glob("*.docx")) if p.is_dir() else [p])

    OUT.mkdir(exist_ok=True)
    rows = []
    for docx in files:
        ref_pdf = ref_dir / (docx.stem + ".pdf")
        if not ref_pdf.exists():
            print(f"SKIP {docx.name}: no Word reference PDF")
            continue
        ream_pdf = OUT / (docx.stem + ".ream.pdf")
        cmd = [str(REAM), "convert", str(docx), str(ream_pdf)]
        if args.font:
            cmd += ["--font", args.font]
        if args.single:
            cmd += ["--single"]
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode != 0:
            print(f"SKIP {docx.name}: {r.stderr.strip()[:120]}")
            continue
        with pymupdf.open(ref_pdf) as wd:
            pages_word = wd.page_count
        with pymupdf.open(ream_pdf) as rd:
            pages_ream = rd.page_count
        ref_c = page_counters(ref_pdf)
        ream_c = page_counters(ream_pdf)
        rows.append((docx.name, pages_word, pages_ream, page_overlap(ref_c, ream_c)))

    print()
    print(f"{'document':34s} {'word':>5s} {'ream':>5s} {'page char overlap':>18s}")
    ok = 0
    for name, pw, pr, ov in rows:
        if pw == pr:
            ok += 1
        print(f"{name[:34]:34s} {pw:5d} {pr:5d} {ov * 100:17.2f}%")
    if rows:
        ov = sum(r[3] for r in rows) / len(rows)
        print(f"\nPage counts match {ok}/{len(rows)}; mean per-page character overlap {ov * 100:.2f}%")
        return 0 if ok == len(rows) else 1
    return 2


if __name__ == "__main__":
    sys.exit(main())
