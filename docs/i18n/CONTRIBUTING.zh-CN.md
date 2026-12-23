# 贡献指南

[English](../../CONTRIBUTING.md) | **简体中文**

## 环境

Rust 稳定版，edition 2021。Linux 上跑测试需要一套中日韩字体，`fonts-noto-cjk` 即可覆盖候选路径。

Windows 下项目路径含非 ASCII 字符时 lld 链接失败，需要把构建目录指向 ASCII 路径。这属于本机配置，写在 `.cargo/config.toml`，不入库：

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

测试取系统中第一个可用的中日韩字体。要专门验证 CFF 轮廓（Linux 与 macOS 的常见情形），用 `REAM_TEST_FONT` 指定一个 OTF：

```
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release
```

## 语料与参照基线

`samples/corpus` 与 `samples/word-ref/corpus` 不入库：前者是 Apache POI 的公开测试集，约 4.7 MB；后者由 Word 导出，同一份 docx 在不同字体环境下结果不同。

```
python scripts/fetch-corpus.py              # 按 samples/corpus.txt 拉取语料
powershell -File scripts/word-export.ps1 samples/corpus samples/word-ref/corpus
python scripts/corpus-convert.py            # 全量转换回归
python scripts/paginate-compare.py samples/manual --font <与 Word 相同的字体>
```

`paginate-compare.py` 的 `--font` 必须与 Word 实际使用的字体一致，否则页数差异来自字体而非引擎。对比产物写到 `.cmp` 与 `.corpus-out`，两个目录都不入库。

## 代码约定

- 注释记录约束与原因：Word 的实测行为、字段来源、单位换算、为什么不能用更直观的写法。不复述代码在做什么，不加装饰性描述，不出现第三人称。
- 涉及 Word 行为的常数需要样本与导出 PDF 的实测差值支撑，不接受按印象取值。新增结论写进 `docs/01-可行性基线.md`，附样本名与改前改后数字。
- 解析层把 twips、EMU、half-point 换算成 pt，布局层只用 pt。
- 明确的非目标列在 `docs/00-项目总览.md` 的「不做」一节，包括 VBA、加密文档、按原样呈现修订标记。
- 注释、日志与错误信息用英文，与现有输出一致。`font.rs` 的中文字体别名表是数据，保留中文。

## 文档

英文是基准文本，根目录不放英文以外的文档。`README.md`、`CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md` 以英文留在根目录，所有译本都在 `docs/i18n/`，四份政策文档的简体中文镜像也在那里，用 `../../` 指回英文原件。改动某一节时所有版本同步修改，章节顺序与表格结构保持一致。

## 星标历史图

README 嵌入的是 `api.star-history.com` 的实时图，仓库内不向它提供任何数据。`docs/assets/star-history.svg` 是离线副本，由脚本生成，不手工编辑：

```
GH_TOKEN=<token> python scripts/star-history.py
```

`.github/workflows/star-history.yml` 每周用 `GITHUB_TOKEN` 执行同一命令并提交结果。仓库改名或迁移后需重新生成，图中坐标按完整仓库名取数。

## 提交

- 一个提交只做一件事。
- 首行不超过 60 字符，陈述句，不加 `feat:` 一类前缀。
- 改动影响分页时，正文写明改前改后的页数与对照样本名。
