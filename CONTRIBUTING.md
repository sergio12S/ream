# 贡献指南

## 环境

Rust 稳定版，edition 2021。Linux 上跑测试需要装一套中日韩字体，`fonts-noto-cjk` 即可覆盖候选路径。

Windows 下项目路径含非 ASCII 字符时，lld 链接会失败，需要把构建目录挪到纯 ASCII 路径。这一项属于本机配置，写在 `.cargo/config.toml`，不入库：

```toml
[build]
target-dir = "C:/build-ream"
```

## 提交前检查

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
```

三项在 CI 上都是阻断条件，另有 2 MB 的可执行文件上限。PowerShell 下可用 `scripts/cargo.ps1` 透传同样的参数。

测试默认取系统里第一个可用的中文字体。要专门验证 CFF 轮廓（Linux/macOS 常见的那种），用 `REAM_TEST_FONT` 指定一个 OTF：

```
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## 语料与对照基线

`samples/corpus` 与 `samples/word-ref/corpus` 不入库：前者是 Apache POI 的公开测试集，体积约 4.7 MB；后者由 Word 导出，同一份 docx 在不同字体环境下结果不同。

```
python scripts/fetch-corpus.py              # 按 samples/corpus.txt 拉取语料
powershell -File scripts/word-export.ps1 samples/corpus samples/word-ref/corpus
python scripts/corpus-convert.py            # 全量转换回归
python scripts/paginate-compare.py samples/manual --font <与 Word 相同的字体>
```

`paginate-compare.py` 的 `--font` 必须与 Word 实际使用的字体一致，否则页数差异来自字体而非引擎。脚本产出的对比文件写到 `.cmp`、`.corpus-out`，两个目录都不入库。

## 代码约定

- 注释写约束与原因：Word 的实测行为、字段来源、单位换算、为什么不能用更直观的写法。不复述代码在做什么，不加装饰性描述。
- 涉及 Word 行为的常数要有对照样本与导出 PDF 的实测差值支撑，不接受按印象取值。新增结论写进 `docs/01-可行性基线.md`，含样本名、改前改后数字。
- 解析层把 twips、EMU、half-point 换算成 pt，布局层只用 pt。
- 明确的非目标见 `docs/00-项目总览.md` 的「不做」一节，包括 VBA、加密文档、修订标记原样呈现。
- 日志与错误信息用中文，与现有输出保持一致。

## 提交

- 一个提交只做一件事。
- 首行不超过 60 字，陈述句，不加 `feat:` 之类前缀。
- 改动影响分页时，在提交正文里写上改前改后的页数与对照样本名。
