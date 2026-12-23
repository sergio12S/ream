"""按页比较 Word 与 Ream 的分页结果。

对每个 docx：Ream 转换一次，读取同名的 Word 导出 PDF，把两边全文都映射到页码，
再按字符核对同页率。字符流用去空白文本，按块的上边缘、左边缘排序还原阅读顺序，
Word 与 Ream 的提取差异通过序列匹配吸收。

用法：
    python scripts/paginate-compare.py [docx 或目录 ...] [--ref 目录]
"""

import argparse
import difflib
import os
import pathlib
import re
import subprocess
import sys

import pymupdf

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_EXE = ROOT / "target" / "release" / ("ream.exe" if sys.platform == "win32" else "ream")
REAM = pathlib.Path(os.environ.get("REAM_EXE", DEFAULT_EXE))
OUT = ROOT / ".cmp"
REF = ROOT / "samples" / "word-ref"

SPACE = re.compile(r"\s+")


def page_chars(pdf_path):
    """返回 (去掉空白的全文, 每个字符的页码)。"""
    doc = pymupdf.open(pdf_path)
    text = []
    page_of = []
    for no, page in enumerate(doc, start=1):
        for block in sorted(page.get_text("blocks"), key=lambda b: (round(b[1]), b[0])):
            raw = block[4]
            if block[6] != 0:
                continue
            for ch in SPACE.sub("", raw):
                text.append(ch)
                page_of.append(no)
    return "".join(text), page_of


def page_overlap(ref_pdf, ream_pdf):
    """同页号页面的字符集合重合度，反映页边界错位的规模。"""
    def pages(path):
        return [
            set(SPACE.sub("", p.get_text()))
            for p in pymupdf.open(path)
        ]
    a, b = pages(ref_pdf), pages(ream_pdf)
    scores = []
    for i in range(min(len(a), len(b))):
        union = a[i] | b[i]
        scores.append(len(a[i] & b[i]) / len(union) if union else 1.0)
    return sum(scores) / len(scores) if scores else 0.0


def compare(docx, ref_pdf, ream_pdf):
    a, pa = page_chars(ref_pdf)
    b, pb = page_chars(ream_pdf)
    same = 0
    matched = 0
    first_break = None
    to_b = {}
    matcher = difflib.SequenceMatcher(None, a, b, autojunk=False)
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            for k in range(i2 - i1):
                to_b[i1 + k] = j1 + k
                matched += 1
                if pa[i1 + k] == pb[j1 + k]:
                    same += 1
                elif first_break is None:
                    first_break = (a[i1 + k], pa[i1 + k], pb[j1 + k])
        elif first_break is None:
            first_break = (a[i1:i1 + 12] + "|" + b[j1:j1 + 12], 0, 0)
    rate = same / matched if matched else 0.0
    text_rate = matched / len(a) if a else 0.0
    return {
        "word_chars": len(a),
        "ream_chars": len(b),
        "rate": rate,
        "text_rate": text_rate,
        "first_break": first_break,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("targets", nargs="*", default=[str(ROOT / "samples" / "manual")])
    ap.add_argument("--ref", default=str(REF / "manual"))
    ap.add_argument("--font", default=None, help="与 Word 相同的字体文件，否则行距没有可比性")
    args = ap.parse_args()

    ref_dir = pathlib.Path(args.ref)
    files = []
    for t in args.targets:
        p = pathlib.Path(t)
        if p.is_dir():
            files.extend(sorted(p.glob("*.docx")))
        else:
            files.append(p)

    OUT.mkdir(exist_ok=True)
    rows = []
    for docx in files:
        ream_pdf = OUT / (docx.stem + ".ream.pdf")
        cmd = [str(REAM), "convert", str(docx), str(ream_pdf)]
        if args.font:
            cmd += ["--font", args.font, "--single"]
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode != 0:
            print(f"SKIP {docx.name}: {r.stderr.strip()[:120]}")
            continue
        pages_ream = int(re.search(r"pages=(\d+)", r.stdout).group(1))
        ref_pdf = ref_dir / (docx.stem + ".pdf")
        if not ref_pdf.exists():
            print(f"SKIP {docx.name}: 缺少 Word 参照")
            continue
        pages_word = pymupdf.open(ref_pdf).page_count
        res = compare(docx, ref_pdf, ream_pdf)
        rows.append((docx.name, pages_word, pages_ream, res))

    print()
    print(f"{'文档':34s} {'word':>5s} {'ream':>5s} {'文本匹配':>8s} {'字符同页':>8s} {'页重合':>7s}")
    ok = 0
    for name, pw, pr, res in rows:
        if pw == pr:
            ok += 1
        ov = page_overlap(ref_pdf, ream_pdf) if pw == pr else 0.0
        print(f"{name[:34]:34s} {pw:5d} {pr:5d} {res['text_rate']*100:7.1f}% {res['rate']*100:7.1f}% {ov*100:7.1f}%")
        if res["first_break"] and res["rate"] < 0.999:
            ch, a, b = res["first_break"]
            print(f"    首个分歧 {ch[:28]!r} word p{a} / ream p{b}")
    if rows:
        rate = sum(r[3]["rate"] for r in rows) / len(rows)
        text = sum(r[3]["text_rate"] for r in rows) / len(rows)
        ov = sum(page_overlap(r[0], r[1]) for r in []) if False else 0.0
        print(f"\n页数一致 {ok}/{len(rows)}，平均文本匹配率 {text*100:.1f}%，"
              f"匹配字符同页率 {rate*100:.1f}%")
        return 0 if ok == len(rows) else 1
    return 2


if __name__ == "__main__":
    sys.exit(main())
