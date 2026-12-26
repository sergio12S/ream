# 贡献指南

[English](../../CONTRIBUTING.md) | **简体中文**

## 环境

源码编译采用 Rust（edition 2021）；CI 与发行工作流固定为 Rust 1.100.1 的原生宿主工具链，覆盖 Linux x86-64、Windows x86-64、macOS arm64 与 Intel。Linux 需要 CJK 字体，`fonts-noto-cjk` 覆盖测试候选路径。

Windows GNU/lld 本地构建曾因非 ASCII 路径链接失败；若遇到该问题，可将 `target-dir` 指向 ASCII 目录。这是写入不入库的 `.cargo/config.toml` 的本地配置，不代表 MSVC 也存在同样限制：

```toml
[build]
target-dir = "C:/build-ream"
```

源码构建与 Rust 测试不依赖 Python、PowerShell 封装脚本或 Microsoft Office（字体依赖仍需满足）；发行归档演练另使用 Python 与独立 PDF 解析器检查解包后的实际产物。

## 提交前检查

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked --all
```

CI 要求格式、lint、锁定依赖测试与构建通过，并确认可执行文件不超过 2 MiB（2,097,152 字节）、CJK 测试字体实际存在、严格模式 CLI 单文件与批量输出一致；第三方许可证 inventory 必须匹配当前锁定依赖。

本地缺少可用 CJK 字体时，部分字体相关测试会跳过；CI 必须显式确认候选字体存在并设置 `REAM_TEST_FONT`，避免假通过。若要验证 CFF 字形（Linux/macOS 常见），可将 `REAM_TEST_FONT` 指定为 OTF：

```sh
REAM_TEST_FONT=/path/to/NotoSansCJKsc-Regular.otf cargo test --release --locked
```

## 语料与参照基线

`crates/ream-core/tests/` 下的集成测试在 `cargo test` 内直接对照已入库的 `samples/word-ref/manual/` Word 参照 PDF 运行，不调用 Word：转换与页数（`convert.rs`）、`keepNext`/`keepLines` 分页（`keep.rs`）、真变体字体、合成描边/斜切与 PDF 字体资源（`font_style.rs`）、`caps`（`caps.rs`）、列表编号（`numbering.rs`），以及行距、表格、链接、锚点和子集化测试。

在本机做临时核对时，用发布版 CLI 转换样本，再与对应参照 PDF 对比页数和逐页非空白字符：

```sh
cargo build --release --locked
target/release/ream convert samples/manual/zh-10p.docx target/zh-10p.pdf
```

`--font <路径>` 可指定基准字体文件，用于对照特定字体导出的参照 PDF；CI 与入库手工样本参照默认使用内置字体解析。

外部回归输入不入库。`samples/corpus.txt` 列出 `apache/poi` `test-data/document`（`trunk` 分支）的 128 个文件名，可从 `https://raw.githubusercontent.com/apache/poi/trunk/test-data/document/<name>` 下载到 `samples/corpus/`。语料文件可选的本地 Word 参照 PDF 放在 `samples/word-ref/corpus/`。`samples/corpus/`、`samples/word-ref/corpus/`、`.cmp/` 和 `.corpus-out/` 均已被 gitignore 忽略。

## 新增手工样本

1. 制作只隔离一种排版或格式行为的最小 `.docx`，放入 `samples/manual/`（纯西文场景放 `samples/manual/latin/`）。
2. 导出对应的 Word 参照 PDF（`ExportAsFixedFormat`，PDF 1.7）到 `samples/word-ref/manual/` 下相同层级（切勿把 Ream 自己生成的 PDF 当作参照提交）。
3. 在 `samples/README.md` 的表格中增加一行写明该样本验证的行为；不依赖解析参照 PDF 即可断言的行为，在 `crates/ream-core/tests/` 中补充 Rust 集成测试。
4. 运行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings` 与 `cargo test --release --locked --all`。

## 代码约定

- 注释记录约束与原因：Word 的实测行为、字段来源、单位换算、为什么不能用更直观的写法。不复述下一行代码做什么，不出现第三人称，不加装饰性描述。
- 涉及 Word 行为的常数需要样本与导出 PDF 的实测差值支撑，不接受按印象取值。把样本名与改前改后的测量值写进提交正文和 `CHANGELOG.md`。
- 解析层把 twips、EMU、half-point 换算成 pt，布局层只用 pt。
- 明确的非目标列在 `README.md` 的 Capabilities 一节中的 Out of scope（包括 VBA、加密文档包、修订标记原样渲染和正文浮动形状；页眉页脚浮动形状单独支持，不在此列）；已知局限写在 Known gaps。
- 注释、日志与错误信息统一用英文。`font.rs` 中的中文与东亚字体别名表是查找数据而非散文，保留其原生文字。

## 文档

英文是基准文本，根目录只放英文原件（`README.md`、`CONTRIBUTING.md`、`CHANGELOG.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`）。所有译本放在 `docs/i18n/`：

- 另外 9 种语言的 README 译本（`README.<locale>.md`），互链同目录下的其他译本文件，英文指向 `../../README.md`。
- `CHANGELOG.md`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md` 的简体中文镜像，通过 `../../` 链接回英文原件。
- 维护者说明：[依赖审计与可达性策略](../dependency-audit.md)（记录告警可达性与忽略策略）。

修改 README 某一节或政策条款时，在同一提交中同步更新所有译本，保持章节顺序与表格列数一致。

## 提交

- 一个提交只做一件逻辑上独立的事。
- 提交首行使用英文 Conventional Commits 格式（`type(scope): summary`，如 `fix(layout): ...` 或 `docs: ...`），长度不超过 72 字符。
- 改动影响分页时，正文写明改前改后的页数与对照样本名。

## 发布

1. 提升根目录 `Cargo.toml` 中 `[workspace.package] version` 的版本号，运行 `cargo check` 同步刷新 `Cargo.lock`，并把 `CHANGELOG.md` 与 `docs/i18n/CHANGELOG.zh-CN.md` 中 `## [Unreleased]` 下的条目移入带日期的 `## [<version>]` 小节。
2. 将发布改动提交到 `main`，确认 `ci` 在 Ubuntu、Windows 与 macOS 上全部通过。
3. 推送指向该提交的 `v<version>` 标签。`release.yml` 会拒绝与 `Cargo.toml` 不一致的标签；随后构建 Linux musl（静态链接）、Windows MSVC 与 macOS ARM64/x86_64 压缩包，在本机平台运行原生二进制冒烟测试与 2 MiB 体积检查，并把所有压缩包及 `SHA256SUMS.txt` 上传到 GitHub Releases。
