<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**在單一原生執行檔內完成確定性的 `.docx` → `.pdf` 轉換。**

純 Rust 排版引擎、TrueType/CFF 子集化器與 PDF 1.7 寫出器，不依賴 Office、LibreOffice 或瀏覽器執行環境。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-828.5%20KiB-blue)](#實測數據) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | **繁體中文** | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[功能範圍](#功能範圍) · [架構](#架構) · [快速開始](#快速開始) · [實測數據](#實測數據) · [分頁模型](#分頁模型) · [已知差異](#已知差異)

</div>

---

Ream 以 **848,384 B（828.5 KiB）** 的單一精簡二進位檔將 `.docx` 轉換為 PDF 1.7。容器解析、樣式層疊、字型解析、排版、子集化與 PDF 寫出皆位於 `ream-core`，僅連結 **4 個直接依賴**（`zip` 僅啟用 `deflate`、`quick-xml`、`ttf-parser`、`miniz_oxide`；正常依賴樹共 16 個外部 crate）。全工作區 `unsafe_code = "forbid"`，搭配 `BTreeSet`/`BTreeMap` 有序迭代，相同輸入與相同字型檔重複轉換會產生逐位元組相同的 PDF。

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

左：Word `ExportAsFixedFormat` 匯出的參照 PDF。右：不傳 `--font`、使用預設字型解析的 Ream 發布執行檔。兩頁的非空白字元完全一致，`zh-10p` 全部 14 頁頁數一致。

## 功能範圍

| 範圍 | 支援內容 |
|---|---|
| 文件結構 | 多節文件，每節獨立的頁面尺寸、頁邊界與方向（`sectPr`）；`docDefaults` 以及沿 `basedOn` 繼承的段落、字元與表格樣式。 |
| 字元樣式 | 字級、`w:color`（`auto` 截斷樣式顏色繼承）、粗體、斜體、`w:caps`、底線與刪除線，涵蓋拉丁、CJK 與多文字 run。顏色套用至字形填滿、合成粗體描邊與裝飾線；有真粗/斜體字型檔時優先使用，缺少時回退 PDF 描邊與斜切。 |
| 文字排印與文字系統 | 按字元分槽選擇中西文字型、`rFonts` 與 `theme1.xml` `fontScheme`（含 `themeFontLang` 腳本字型）、東亞避頭點禁則、`autoSpaceDE`/`autoSpaceDN` 的 1/4 em 中西文間距。 |
| 表格 | 表格樣式 `pPr` 間距級聯、依 `tblLook` 選取的 `tblStylePr` 條件字元格式與儲存格底紋（`wholeTable`、列/欄條帶、首尾列與首尾欄、四角儲存格），以及 `gridSpan`、`vMerge`、含 `nil` 的逐邊 `tcBorders`、`tcMar`/`tblCellMar`、`trHeight`（`atLeast`/`exact`）、`cantSplit` 與 `tblHeader` 跨頁重複標題列。表格 `tblInd` 定位依 `settings.xml` 的 `compatibilityMode` 區分基準（15 及以後相對外框，14 及更早相對首格文字），並支援 `w:tblPr/w:jc` 水平對齊（`left`、`center`、`right`）。 |
| 清單與編號 | `word/numbering.xml` 的 `abstractNum`/`num` 層級、`lvlOverride` 合併、`w:numPr` 標籤範本、縮排與 `suff` 分隔符；支援 `decimal`、`decimalZero`、大小寫 `Letter`、大小寫 `Roman` 與 `ordinal` 格式。 |
| 間距與分頁 | `w:spacing` `auto`/`atLeast`/`exact`、`docGrid`（`type="lines"`）格線對齊、寡行控制、`w:keepNext` 與 `w:keepLines` 分頁、同頁相鄰段落 `max(after, before)`、左/中/右/左右對齊、定位點與導前字元。 |
| 頁首頁尾與欄位 | 預設、首頁、奇偶頁頁首頁尾（`titlePg`、`evenAndOddHeaders`），排在參照頁底部的註腳，以及 `PAGE`、`NUMPAGES`、`PAGEREF` 欄位。 |
| 影像 | JPEG 不經解碼直接以 DCTDecode 嵌入；8 位元非交錯 PNG（RGB/RGBA）解碼後嵌入。 |
| PDF 輸出 | PDF 1.7，FlateDecode 壓縮內容流，每個實際繪製的字型面產生獨立 Type0 CID 子集（`glyf` 輪廓，CFF 轉 TrueType 二次曲線），寫入 PostScript `BaseFont` 名稱與 6 字母子集前綴，附 URI 與錨點連結註釋。 |

**明確不支援的範圍：** VBA 巨集、加密文件套件、修訂標記原樣呈現、OMML 數學公式排版、浮動圖案與文字環繞、EMF/WMF/GIF 影像、雙向文字重排以及阿拉伯文／印度文複雜整形。

`w:hyperlink` 會在文字矩形上產生 URI 連結註釋；錨點連結（`w:anchor` 與目錄書籤）連結到書籤所在頁面。

## 架構

轉換沿 `ream-core/src` 內一條直線流水線推進，字型載入由 `lib.rs` 統一編排，排版過程不呼叫任何作業系統圖形介面。

![Ream conversion pipeline](../assets/architecture.svg)

| 模組 | 職責 |
|---|---|
| `container.rs` · `xml.rs` | 透過 `zip`（僅 deflate 功能）讀取 ZIP 條目，基於 `quick-xml` 的 XML 走訪輔助函式。 |
| `doc.rs` | 將內文、表格、頁首頁尾與註腳 XML 解析為 run、段落、列與節結構。 |
| `styles.rs` · `theme.rs` | 樣式級聯（`basedOn` 繼承鏈、`docDefaults`、`tblStyle` 的 `pPr`/`rPr` 與 `tblStylePr` 條件層）及依文字類別解析 `theme1.xml` 字型方案。 |
| `model.rs` | 解析器、排版引擎與 PDF 寫出器共享的記憶體文件結構。 |
| `numbering.rs` | 解析 `word/numbering.xml` 清單編號：層級查找、`lvlOverride` 合併、計數器狀態、標籤範本、數字格式與段落縮排。 |
| `font.rs` | 別名表、按需建立的系統字型索引、`rFonts` 回退、`themeFontLang` 腳本查詢，以及各字型面的度量（`em_height`、`ascent`、`descender`、`line_gap`）。 |
| `layout.rs` | 斷行、避頭點禁則、網格吸附、行距與左右對齊、分頁、表格、註腳、定位點、前導符與基線定位。 |
| `subset.rs` | TrueType `glyf` 子集化與誤差 1/500 em 的 CFF 三次曲線轉二次曲線，輸出純 TrueType 輪廓。 |
| `image.rs` · `pdf.rs` | JPEG/PNG 偵測與解碼、PDF 1.7 物件圖、內容串流、Type0 CID 字型嵌入與連結註釋。 |

### 設計不變量

- **按需兩遍排版**：先跑一遍排版收集書籤頁碼，僅在存在 `PAGEREF` 參照時才執行第二遍排版。
- **確定性迭代順序**：字型名稱、字元集與已用字形 ID 均經 `BTreeSet`/`BTreeMap` 排序；18/18 手工樣本連續兩次轉換的 PDF SHA-256 完全一致。
- **精簡可稽核的依賴面**：4 個直接依賴；`zip` 關閉 `default-features` 且僅啟用 `deflate`；全工作區禁止 `unsafe_code`。

## 快速開始

### 建置

需要 Rust stable（edition 2021）。在儲存庫根目錄執行：

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

發行設定啟用 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 與 `panic="abort"`。Windows 下專案路徑含非 ASCII 字元會導致 lld 連結失敗，請在不入庫的 `.cargo/config.toml` 中將 `target-dir` 設為純 ASCII 目錄。

### 命令列

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| 選項 | 說明 |
|---|---|
| `--font <path>` | 基礎字型檔案（`.ttf`、`.ttc`、`.otf`）。優先順序：`--font` > 環境變數 `REAM_FONT` > 平台候選清單。 |
| `--size <pt>` | 文件未宣告字級時的預設字級，預設為 `10.5` pt。 |
| `--single` | 強制所有字元使用同一字型，用於與 Word 做字形級對照。 |

平台候選字型檔依以下順序檢查：Windows 為 DengXian / Microsoft YaHei / SimSun / SimHei，macOS 為 PingFang / Hiragino Sans GB / Arial Unicode，Linux 為 Noto Sans CJK / WenQuanYi Micro Hei / WenQuanYi Zen Hei。`parse` 只輸出結構統計（段落、表格、run、字元、字型名稱、字級、顏色），不寫出 PDF。

單次執行的原始輸出範例（每個指令列印一行含產物計數與各階段毫秒耗時的統計；下方為方便閱讀折行，逐次耗時會波動，中位數見實測數據一節）：

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=10
  font=91444 bytes pdf=92223 bytes  load=181.2ms(scan=6.3,read=117.1) parse=9.9ms layout=41.7ms
  subset=4.2ms write=22.6ms total=265.5ms
```

### 作為 Rust 函式庫呼叫

`ream-core` 直接公開 `convert` 與 `parse_file`。`font_path` 傳入任意有效的 `.ttf`、`.ttc` 或 `.otf` 路徑即可；其餘字型依文件宣告與系統字型目錄解析。

```toml
[dependencies]
ream-core = { path = "path/to/ream/crates/ream-core" }
```

```rust
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stats = ream_core::convert(
        Path::new("input.docx"),
        Path::new("output.pdf"),
        Path::new("C:/Windows/Fonts/msyh.ttc"), // base font file (.ttf, .ttc or .otf)
        10.5,                                  // default font size (pt)
        false,                                 // single_font: force one face for every character
    )?;
    println!("{} pages, {} bytes", stats.pages, stats.pdf_bytes);
    Ok(())
}
```

## 實測數據

### 二進位檔、記憶體與產物大小

| 指標 | 實測值 | 測量口徑 |
|---|---|---|
| 精簡後的發布二進位檔 | 848,384 B (828.5 KiB) | Windows x86_64 上的 `cargo build --release`（`opt-level="z"`、LTO、`strip`） |
| 直接 / 外部常規依賴 crate 數 | 4 / 16 | `cargo tree -p ream-core --edges normal`（不含 `ream-core` 本身） |
| 峰值常駐記憶體（`zh-10p`） | 145.9 MB | `zh-10p` 在 4 次預熱與 10 次實測間的最大 `PeakWorkingSetSize`（預設字型，含預先載入的粗斜體變體字型面） |
| 程序牆鐘耗時（18 份手工樣本） | 195.3–264.5 ms | 各樣本在 4 次預熱後 10 次執行的行程牆鐘時間中位數（含行程建立與結束） |
| 產物 `pdf` / 原始 `docx` 位元組比（中位數 / 整體） | 0.47 / 0.63 | 115 份有效語料的 `pdf/docx` 位元組比（中位數與總比值）；單檔最大比值 4.80 |

### 分階段耗時

| 樣本 | 頁數 / 字形數 | 字型載入(讀檔) ms | 解析 ms | 排版 ms | 子集化 ms | 寫出 ms | 總計 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 173.8 (112.8) | 9.4 | 10.7 | 3 | 23.1 | **232.4** |
| `zh-toc` | 7 / 5,600 | 165.1 (17.2) | 3.2 | 3.3 | 0.7 | 5.3 | **184.3** |
| `zh-sections` | 5 / 2,349 | 175.5 (116.2) | 9.2 | 0.95 | 0.5 | 2.6 | **195.9** |
| `zh-table` | 2 / 1,067 | 170.8 (112.1) | 9.2 | 1 | 0.85 | 3.5 | **192.2** |
| `zh-sample` | 1 / 898 | 156.4 (10.0) | 0.6 | 0.45 | 2.95 | 9.8 | **174.9** |

Windows 下預設字型解析（不帶 `--font`）於 4 次預熱後 10 次實測的中位數。字型載入占主要耗時：`load` 包含字型索引與字型面檔案讀取，括號內為純磁碟讀取時間。14 頁的 `zh-10p` 純排版（layout）耗時為 10.7 ms。`total` 為引擎內部總耗時，還包含未單列的字型涵蓋掃描與字元字槽解析時間。

### Word 一致性與語料穩健性

| 測試集 | 結果 |
|---|---|
| 手工回歸集（18 份附 Word 參照 PDF 的樣本） | 18/18 頁數與 Word 一致；逐頁非空白字元重合率均值 **100.00%**（18/18 份樣本每一頁皆達 100.00%） |
| 公開語料集（128 份 Apache POI / ClusterFuzz 檔案） | **115** 份轉出有效 PDF（`pdf-fail=0`，0 次 panic）；**13** 個 ClusterFuzz 畸形封存檔在 ZIP EOCD/CDFH 解析階段被拒絕；單檔平均引擎耗時 **162.1 ms** |
| 附 Word 參照 PDF 的語料子集（15 份） | **15/15** 頁數與 Word 一致；文件字元重合率均值 **99.08%**（`55966` 為 90.98%，源於 Word GUI 對第二個 `w:showingPlcHdr` 控制項的呈現方式，見已知差異） |
| `bug65649` (15 個 `sectPr`、21 張表) | **177/177** 頁；`ЛОКАЛЬНАЯ СМЕТА № 1–5` 起始頁與 Word 完全一致（第 22、35、53、70、78 頁），第 6 份落在第 87 頁（Word 為第 88 頁）；平均逐頁字元重合率 **95.28%** |
| 輸出確定性（PDF 的 SHA-256） | 預設字型下連續兩次產生的 SHA-256 逐位元組一致：**18/18** |

![Detail crops](../assets/detail-crops.png)

### 重現方式

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx out.pdf
```

先執行 `cargo build --release`，再執行 `target/release/ream`（Windows 為 `target/release/ream.exe`）。字元重合率是以 Sørensen–Dice 係數比較 Ream PDF 某頁非空白字元多重集與 `samples/word-ref/manual/` 內對應 Word 參照 PDF 頁面的非空白字元多重集。頁數一致性要求 18 份帶參照的手寫樣本頁數全部相等（`zh-scripts.docx` 無參照 PDF，因阿拉伯文與印度文複雜 shaping 不在範圍內）。耗時數據為發行二進位檔預熱 4 次後實測 10 次的中位數。不入庫的公開語料檔名清單見 `samples/corpus.txt`（來自 `apache/poi` 儲存庫 `test-data/document`，`trunk` 分支，可下載至 `samples/corpus/`）；`samples/word-ref/corpus/` 內 15 份本機 Word 參照 PDF 為選用目錄。各樣本驗證的行為見 `samples/README.md`。

## 字型

字型按字元逐一解析，而不是整份文件或整個 run 共用一個字型。

1. **文件宣告**：run 上的 `w:rFonts`，沿 `rStyle`/`pStyle` 鏈與 `docDefaults` 繼承，再回退到 `theme1.xml` `fontScheme`（`latin`、`ea` 與 `<a:font script="Hans|Hant|Jpan|Hang">`）。
2. **佈景腳本語言**：當 `a:ea` 為空時，依 `w:themeFontLang` 的 `w:eastAsia` 選取 `<a:font script="...">`（`ja` → `Jpan`，`ko` → `Hang`，`zh-TW`/`zh-HK`/`zh-MO` → `Hant`，`zh` → `Hans`）；僅中文回退使用 `Hans`。
3. **字型名稱對應檔案與變體**：中文與西文別名（`宋體`、`微軟正黑體`、`ＭＳ 明朝`、Times、Arial、Calibri 等）先對應到檔名主幹，再由惰性建立目錄索引掃描系統字型目錄。粗體、斜體、粗斜體檔案（`bd`/`b`/`bold`、`i`/`it`/`italic`、`bi`/`z`/`bolditalic` 命名，並以 OS/2 與 head 表旗標驗證）隨主字型一併預先載入。
4. **字形涵蓋與文字回退**：所選字型面缺少的字元依序回退到次要字型、平台漢字字型（Windows 為微軟正黑體與宋體），再回退到依需求載入的文字專用字型（諺文、泰文、梵文天城體、希伯來文、阿拉伯文、符號）。系統未安裝 `msmincho.ttc` 時，`MS Mincho` 僅以 MS Gothic 作涵蓋判定：涵蓋內的漢字以宋體襯線輪廓繪製，超出 MS Gothic 字庫範圍的簡體專屬漢字直接採用微軟正黑體（Microsoft YaHei）。

- 同一 run 內的漢字與拉丁字母/數字可使用不同字型面並各自計入度量；只宣告西文字型的漢字 run 使用平台漢字字型繪製，並以該字型度量決定行高。
- 漢字與拉丁字母/數字相鄰時依 `autoSpaceDE` 與 `autoSpaceDN` 兩側各插入四分之一全形間距，段落可關閉此行為。
- CJK 字型面的單倍行高不計 `lineGap`（`base_lh = em_height × 1.298`）；西文字型面使用 `em_height + line_gap`（Times 約為 `1.15` em）。
- CFF 輪廓字型（Linux 的 Noto CJK、macOS 的 PingFang）沒有 `glyf` 表；子集化時將三次曲線按 1/500 em 誤差轉為二次曲線，嵌入結果維持純 TrueType，高倍放大依然平滑。
- 真粗體、真斜體與粗斜體輪廓依自身字寬前進，且不帶合成旗標。缺少對應真變體的字型面回退為 PDF 填充加描邊（`2 Tr`，線寬 `size/35` pt）模擬粗體、0.21 文字矩陣斜切模擬斜體。只為實際繪製過字元的槽位產生字型字典，並寫入 PostScript `BaseFont` 名稱與確定性 6 字母子集前綴。

## 分頁模型

行高只由字型度量與 `w:spacing` 決定，不依賴任何圖形輸出表面。

| 規則 | 公式 |
|---|---|
| 單倍（`auto` 1.0 倍） | 各字型的 `base_lh`：CJK 面 `1.298 × (ascender − descender) / upem`，西文面 `(ascender − descender + lineGap) / upem` |
| 多倍（`auto` `m` 倍） | `min(snap(f) × m, snap(f × m))`，其中 `f = base_lh × size`（無 `docGrid` 時 `snap` 為恆等，結果即 `f × m`） |
| 最小值（`atLeast`） | `max(點數, 單倍行高)`（單位 pt），覆蓋 `docGrid` |
| 固定值（`exact`） | `點數`（單位 pt），覆蓋 `docGrid` |

- **每行取最高字型**：一行自然高度取行內所有字形 `size × base_lh` 的最大值，因此中文段落中的純西文行會較矮。空段落字級取自段落標記（`w:pPr/w:rPr`）。
- **`docGrid`（`type="lines"`）**：`snap` 向上吸附至整數倍 `linePitch`。18 pt 網格下 11 pt 宋體的單倍、1.5 倍、雙倍行距分別前進 18、27、36 pt；15.55 pt 網格下 10.5 pt 微軟雅黑在這三檔下皆占 2 個網格（31.1 pt）。只寫 `linePitch` 而省略 `w:type` 的 `docGrid` 不吸附。
- **分頁規則**：寡行控制確保斷頁兩側至少各保留兩行。`w:keepLines` 將單頁可容納的整段移到下一頁；`w:keepNext` 將段落末行與下一區塊首行綁定，並做鏈式斷頁預測：若下一段因自身 `keepNext`/寡行規則在目前頁一行也放不下，則把目前段一併下移；預測僅在整體換頁確實能改善落位時觸發，避免整篇標了 `keepNext` 的文件被逐頁推空。同頁相鄰段落間距取 `max(prev.after, next.before)`。
- **表格分頁**：未設定 `cantSplit` 或 `exact` `trHeight` 的列，在扣除儲存格上下內距後的剩餘空間內以完整文字行邊界拆分（除非整列高度超過一頁，否則放不下的列整列移到下一頁）。若某列在目前頁的首個分段無法讓每個仍有文字行的儲存格各放下至少一行，該分段移至下一頁，避免切斷第一行帶；當單行高度超過整個版心高度時，每次仍強制推進每個未完成儲存格一行，以保證排版過程必然終止。前置 `tblHeader` 列在每頁重複。表格樣式的 `pPr` `before`/`after` 與行距覆寫 `docDefaults`，除非段落或其 `pStyle` 明確宣告同名屬性；儲存格末段的 `after` 計入列高。
- **前導符與基線**：`w:leader="dot"` 在錨定於頁面原點 `x=0` 的網格上取點，步距為 `round(advance × 20) / 20` pt，每個點的末端不超過目標位置。非 `docGrid` 下 `auto` 行距的基線位於行盒頂部下方 `ascent + (font_lh − ascent − descent) / 2` 處，使倍數行距多出的間距掛在基線下方；`docGrid`（`type="lines"`）下字框在吸附後的行高內置中。表格儲存格基線位於行盒頂部下方 `max((font_lh + ascent − descent) / 2, ascent)` 處。

## 已知差異

| 範圍 | 現狀 |
|---|---|
| `bug65649` 章節落頁 | 總頁數與 Word 一致（177 頁），第 1–5 節起始頁與 Word 完全相同（第 22、35、53、70、78 頁），但第 6 節（`ЛОКАЛЬНАЯ СМЕТА № 6`）落在第 87 頁而非 Word 的第 88 頁（平均逐頁字元重合率 95.28%）。 |
| 表格儲存格內註腳 | 表格儲存格內的註腳參照尚未接入頁面底部註腳區。 |
| 佔位內容控制項（`w:sdt`） | 帶 `w:showingPlcHdr` 的控制項依儲存的 `sdtContent` run 呈現。在 `55966` 上，Word GUI 匯出 PDF 時會在第二個控制項（含 `<w:br/>` 且無 `PlaceholderText` 字元樣式）內重複前一個控制項的文字並略去換行，而不繪製儲存的第二行文字（1/1 頁數一致，字元重合率 90.98%）。 |
| 表格欄寬 | 固定欄寬手寫表（`zh-table`、`zh-table2`）直向邊框與 Word 偏差不超過 0.15 pt；依相容模式處理的 `tblInd` 與 `w:jc` 對齊使 `bug65649` 第 100 頁邊框偏差為 0.18–0.33 pt、置中表外框偏差不超過 0.12 pt。尚未實作依內容自動調整欄寬（`tblLayout="auto"`）：欄寬取自 `tblGrid` 與 `tcW`，缺少 `tblGrid` 時在 `tblW`（或版心寬度）內等分。 |
| 頁尾基線 | 含頁首頁尾的參照樣本中，頁尾基線與 Word 相差 0.64–0.83 pt（距頁頂 y 差值 Ream 減 Word：`zh-header` +0.64 pt、`zh-sections` +0.81 pt、`zh-first-even` −0.78 pt）；`zh-toc` 頁尾相差 0.08–0.16 pt。 |
| 浮水印與頁首圖案 | 直接略過，不繪製。 |
| 雙向文字與複雜整形 | 字元保持文件原始順序；阿拉伯文與印度文字母不做連寫與重排。 |
| 跨頁垂直合併儲存格 | 跨頁切片的 `vMerge` 依剩餘空間排布，尚未使用專門的續頁合併儲存格版面。 |
| 過低頁首下方的正文起點 | 當節的上邊界 `pgMar.top` 落在頁首垂直範圍內時，Word 會將首行正文下推至頁首之下，Ream 則從 `pgMar.top` 起排（`zh-sections` 第 3 頁，`pgMar.top` 40 pt、頁首基線 49.20 pt：Word 首行正文基線 67.22 pt，Ream 53.18 pt）。 |

## 參與貢獻

建置設定、樣本重新產生規範、編碼約定（註解與 CLI 輸出統一英文、禁用 `unsafe`）與 CI 檢查項目見 [CONTRIBUTING.md](../../CONTRIBUTING.md)。

安全問題回報流程見 [SECURITY.md](../../SECURITY.md)，社群行為規範見 [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md)，已發行與未發行變更紀錄見 [CHANGELOG.md](../../CHANGELOG.md)。

每份手寫 `.docx` 樣本所單獨驗證的行為索引見 [samples/README.md](../../samples/README.md)。

## 授權條款

採用 MIT 或 Apache-2.0 雙授權條款，可任選其一。完整條文見： [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
