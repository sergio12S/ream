# 语料说明

`corpus/` 下的 128 份 docx 取自 Apache POI 公开测试集 `apache/poi:test-data/document`（分支 `trunk`），下载日期 2026-12-23，筛选条件为后缀 `.docx` 且体积小于 1.2 MB。

用途仅为解析与排版回归测试，不随项目分发。其中 13 份是 fuzzer 产物或截断文件，用于验证畸形输入的错误处理。

| 类别 | 数量 |
|---|---|
| 正常文档 | 115 |
| 畸形文件（clusterfuzz、truncated） | 13 |

覆盖内容：多节、页眉页脚、嵌套表格、图片、图表、多语言字体、样式继承、编号与覆盖。

## manual/

自造的中文回归样本，用于逐版比对渲染结果，不依赖外部语料。

| 文件 | 用途 |
|---|---|
| `zh-sample.docx` | 10 段 898 字，标题 18pt 居中、正文 10.5pt，A4；覆盖断行、禁则、中西文混排、分页点 |
| `zh-10p.docx` | 由 `zh-sample` 段落重复拼接成的 10 页文档，用于测 10 页档位的耗时与体积 |
| `src/` | `zh-sample.docx` 的 XML 源，改字后用 `Compress-Archive` 打包改名为 `.docx` 即可重建 |

`zh-sample.pdf` 与 `zh-10p.pdf` 是当前版本的输出，可作为回归基准。

