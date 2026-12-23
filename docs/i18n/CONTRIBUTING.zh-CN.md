# 贡献指南

[English](../../CONTRIBUTING.md) | **简体中文**

## 环境

Rust 稳定版，edition 2021。Linux 上跑测试需要一套中日韩字体，`fonts-noto-cjk` 即可覆盖候选路径。

Windows 下项目路径含非 ASCII 字符时 lld 链接失败，因此 `target-dir` 应指向纯 ASCII 目录。这属于本机配置，写在 `.cargo/config.toml` 中，不入库：

```toml
[build]
target-dir = "C:/build-ream"
```

Python 只用于可选的回归对比脚本，构建和测试 Ream 本身不需要 Python。这些脚本要求 Python 3.10+ 与 PyMuPDF（`pip install pymupdf`）。

## 提交前检查

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
```

三项在 CI 上都是阻断条件，另有 2 MB 的可执行文件上限。PowerShell 下可用 `scripts/cargo.ps1` 透传同样的参数，并在未设置时补上 `RUSTUP_HOME`。

测试取系统中第一个可用的中日韩字体。要专门验证 CFF 轮廓（Linux 与 macOS 的常见情形），用 `REAM_TEST_FONT` 指定一个 OTF：

```sh
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## 语料与参照基线

`crates/ream-core/tests/convert.rs` 和 `samples/word-ref/manual/` 中已入库的 Word 参照 PDF 在无 Word、无 Python 的 CI 环境中即可运行。外部回归集不入库：`samples/corpus/` 是 Apache POI 公开测试集（约 4.7 MB），`samples/word-ref/corpus/` 是该语料可选的 Word 导出 PDF。

```sh
python scripts/fetch-corpus.py     # 按 samples/corpus.txt 下载语料
python scripts/corpus-convert.py   # 全量转换语料并验证输出 PDF 可打开
python scripts/paginate-compare.py # 用 samples/word-ref/manual 对比 samples/manual
```

`paginate-compare.py` 与 `corpus-convert.py` 默认使用 `target/release/ream`（Windows 为 `.exe`），也可通过 `REAM_EXE` 指定二进制。默认字体解析在 18/18 手工样本页数上与 Word 一致；与指定字体导出的参照 PDF 对比时可传 `--font <路径>`。生成的 PDF 写入 `.cmp/` 与 `.corpus-out/`，均已被 gitignore 忽略。

在装有 Word 的 Windows 机器上，可用 `scripts/word-export.ps1` 通过 `ExportAsFixedFormat` 导出 Word 参照 PDF（未加 `-Force` 时不覆盖已有 PDF）：

```powershell
powershell -File scripts/word-export.ps1 -Source samples/manual -Target samples/word-ref/manual
```

## 新增手工样本

1. 制作只隔离一种排版或格式行为的最小 `.docx`，放入 `samples/manual/`（纯西文场景放 `samples/manual/latin/`）。
2. 用 `scripts/word-export.ps1` 导出对应的 Word 参照 PDF 到 `samples/word-ref/manual/` 下相同层级（切勿把 Ream 自己生成的 PDF 当作参照提交）。
3. 在 `samples/README.md` 的表格中增加一行，写明该样本验证的行为。
4. 运行 `python scripts/paginate-compare.py` 与 `cargo test --release --all`。

## 代码约定

- 注释记录约束与原因：Word 的实测行为、字段来源、单位换算、为什么不能用更直观的写法。不复述下一行代码做什么，不出现第三人称，不加装饰性描述。
- 涉及 Word 行为的常数需要样本与导出 PDF 的实测差值支撑，不接受按印象取值。把样本名与改前改后的测量值写进提交正文和 `CHANGELOG.md`。
- 解析层把 twips、EMU、half-point 换算成 pt，布局层只用 pt。
- 明确的非目标列在 `README.md` 的 Capabilities 一节中的 Out of scope（包括 VBA、加密文档包、修订标记原样渲染和浮动形状）；已知局限写在 Known gaps。
- 注释、日志、错误信息与脚本 CLI 输出统一用英文。`font.rs` 中的中文与东亚字体别名表是查找数据而非散文，保留其原生文字。

## 文档

英文是基准文本，根目录只放英文原件（`README.md`、`CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`）。所有译本放在 `docs/i18n/`：

- 另外 9 种语言的 README 译本（`README.<locale>.md`），互链同目录下的其他译本文件，英文指向 `../../README.md`。
- `CHANGELOG.md`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md` 的简体中文镜像，通过 `../../` 链接回英文原件。

修改 README 某一节或政策条款时，在同一提交中同步更新所有译本，保持章节顺序与表格列数一致。

## 提交

- 一个提交只做一件逻辑上独立的事。
- 提交首行使用英文 Conventional Commits 格式（`type(scope): summary`，如 `fix(layout): ...` 或 `docs: ...`），长度不超过 72 字符。
- 改动影响分页时，正文写明改前改后的页数与对照样本名。
