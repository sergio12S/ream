"""Convert every corpus document and verify each output PDF opens with at least one page."""

import argparse
import glob
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = os.environ.get(
    "REAM_EXE",
    os.path.join(ROOT, "target", "release", "ream.exe" if sys.platform == "win32" else "ream"),
)
CORPUS = os.path.join(ROOT, "samples", "corpus")
OUT = os.path.join(ROOT, ".corpus-out")

os.makedirs(OUT, exist_ok=True)

files = sorted(
    glob.glob(os.path.join(CORPUS, "*.docx")) + glob.glob(os.path.join(CORPUS, "*.docm"))
)

ok = 0
convert_fail = []
pdf_fail = []
total_ms = 0.0
pdf_bytes = 0
docx_bytes = 0
ratios = []

for f in files:
    pdf = os.path.join(OUT, os.path.basename(f) + ".pdf")
    r = subprocess.run([EXE, "convert", f, pdf], capture_output=True, text=True)
    if r.returncode != 0:
        convert_fail.append((os.path.basename(f), r.stderr.strip()[:120]))
        continue
    m = re.search(r"total=([0-9.]+)ms", r.stdout)
    if m:
        total_ms += float(m.group(1))
    try:
        import pymupdf

        d = pymupdf.open(pdf)
        if d.page_count == 0:
            raise ValueError("no pages")
        d.close()
    except Exception as e:
        pdf_fail.append((os.path.basename(f), str(e)[:80]))
        continue
    ok += 1
    size = os.path.getsize(pdf)
    pdf_bytes += size
    docx_bytes += os.path.getsize(f)
    ratios.append(size / max(os.path.getsize(f), 1))

print("files=%d ok=%d convert-fail=%d pdf-fail=%d" % (len(files), ok, len(convert_fail), len(pdf_fail)))
if ok:
    print("engine ms avg %.1f" % (total_ms / ok))
    print("ratio pdf/docx total %.2f  median %.2f  max %.2f" % (
        pdf_bytes / max(docx_bytes, 1),
        sorted(ratios)[len(ratios) // 2],
        max(ratios),
    ))
for x in convert_fail[:5]:
    print("FAIL", x)
for x in pdf_fail[:5]:
    print("BADPDF", x)

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--allow-fail", type=int, default=13, help="expected parse failures among malformed upstream samples")
args = parser.parse_args()
sys.exit(0 if not pdf_fail and len(convert_fail) == args.allow_fail else 1)
