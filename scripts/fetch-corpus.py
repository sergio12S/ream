"""按清单拉取 Apache POI 的 docx 测试集到 samples/corpus。

语料不入库：合计约 4.7 MB，是上游测试数据，随 POI 修订漂移，其中部分样本由
fuzzer 从畸形 ZIP 生成，不适合当作本仓库的产物分发。清单见 samples/corpus.txt。
"""

import concurrent.futures
import pathlib
import sys
import urllib.parse
import urllib.request

BASE = "https://raw.githubusercontent.com/apache/poi/trunk/test-data/document/"
ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "samples" / "corpus.txt"
DEST = ROOT / "samples" / "corpus"


def fetch(name: str) -> tuple[str, int]:
    url = BASE + urllib.parse.quote(name)
    with urllib.request.urlopen(url, timeout=60) as resp:
        data = resp.read()
    (DEST / name).write_bytes(data)
    return name, len(data)


def main() -> int:
    if not MANIFEST.exists():
        print(f"missing manifest: {MANIFEST}")
        return 2
    names = [
        line.strip()
        for line in MANIFEST.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    DEST.mkdir(parents=True, exist_ok=True)
    failures = []
    total = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        futures = {pool.submit(fetch, n): n for n in names}
        for fut in concurrent.futures.as_completed(futures):
            name = futures[fut]
            try:
                _, size = fut.result()
                total += size
            except Exception as exc:
                failures.append((name, exc))
    print(f"fetched {len(names) - len(failures)}/{len(names)}, {total / 1048576:.2f} MB")
    for name, exc in sorted(failures):
        print(f"  fail {name}: {exc}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
