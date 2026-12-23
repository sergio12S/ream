<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**在單一原生執行檔內完成確定性的 `.docx` → `.pdf` 轉換。**

純 Rust 排版引擎、TrueType/CFF 子集化器與 PDF 1.7 寫出器，不依賴 Office、LibreOffice 或瀏覽器執行環境。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#實測數據) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | **繁體中文** | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[功能範圍](#功能範圍) · [架構](#架構) · [快速開始](#快速開始) · [實測數據](#實測數據) · [分頁模型](#分頁模型) · [已知差異](#已知差異)

</div>

---

Ream 以 **769,024 B（751 KiB）** 的精簡發布二進位檔將 `.docx` 渲染為 PDF 1.7。排版、斷行、字型解析、子集化與 PDF 寫出全部位於 `ream-core` 內，僅直接依賴 **4 個 crate**（僅啟用 deflate 的 `zip`、`quick-xml`、`ttf-parser`、`miniz_oxide`），一般依賴樹合計 `16` 個 crate。整個 workspace 設定 `unsafe_code = "forbid"`，在輸入與字型檔案相同時重複轉換可得到位元組完全一致的 PDF。

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

左：Word `ExportAsFixedFormat` 匯出的參照 PDF。右：不傳 `--font`、使用預設字型解析的 Ream 發布執行檔。兩頁的非空白字元完全一致，`zh-10p` 全部 14 頁頁數一致。

## 功能範圍

| 範圍 | 支援內容 |
|---|---|
| 文件結構 | 多節文件，每節獨立的頁面尺寸、頁邊界與方向（`sectPr`）；`docDefaults` 以及沿 `basedOn` 繼承的段落、字元與表格樣式。 |
| 字元樣式 | 拉丁、中日韓與多文字混排下的字級、顏色、粗體、斜體、底線與刪除線。 |
| 文字排印與文字系統 | 按字元分槽選擇中西文字型、`rFonts` 與 `theme1.xml` `fontScheme`（含 `themeFontLang` 腳本字型）、東亞避頭點禁則、`autoSpaceDE`/`autoSpaceDN` 的 1/4 em 中西文間距。 |
| 表格 | `tblStyle` 與預設表格樣式繼承、`gridSpan`、`vMerge`、逐邊 `tcBorders`（含 `nil`）、`tcMar`/`tblCellMar`、儲存格底色、`trHeight`（`atLeast`/`exact`）、`cantSplit` 與 `tblHeader` 跨頁重複表頭。 |
| 間距與分頁 | `w:spacing` 的 `auto`/`atLeast`/`exact`、`docGrid`（`type="lines"`）網格吸附、孤行控制、相鄰段落 `max(after, before)` 間距、左/中/右/左右對齊、定位點與點前導符。 |
| 頁首頁尾與欄位 | 預設、首頁、奇偶頁頁首頁尾（`titlePg`、`evenAndOddHeaders`），排在參照頁底部的註腳，以及 `PAGE`、`NUMPAGES`、`PAGEREF` 欄位。 |
| 影像 | JPEG 不經解碼直接以 DCTDecode 嵌入；8 位元非交錯 PNG（RGB/RGBA）解碼後嵌入。 |
| PDF 輸出 | PDF 1.7，每個嵌入字型對應一個含 `glyf` 子集的 Type0 CID 字型（CFF 輪廓轉換為 TrueType 二次曲線），FlateDecode 串流。 |

**明確不支援的範圍：** VBA 巨集、加密文件套件、修訂標記原樣呈現、OMML 數學公式排版、浮動圖案與文字環繞、EMF/WMF/GIF 影像、雙向文字重排以及阿拉伯文／印度文複雜整形。

`w:hyperlink` 會在文字矩形上產生 URI 連結註釋；錨點連結（`w:anchor` 與目錄書籤）連結到書籤所在頁面。

## 架構

轉換沿 `ream-core/src` 內一條直線流水線推進，字型載入由 `lib.rs` 統一編排，排版過程不呼叫任何作業系統圖形介面。

![Ream conversion pipeline](../assets/architecture.svg)

| 模組 | 職責 |
|---|---|
| `container.rs` · `xml.rs` | 透過 `zip`（僅 deflate 功能）讀取 ZIP 條目，基於 `quick-xml` 的 XML 走訪輔助函式。 |
| `doc.rs` | 將內文、表格、頁首頁尾與註腳 XML 解析為 run、段落、列與節結構。 |
| `styles.rs` · `theme.rs` | 樣式層疊（`basedOn` 鏈、`docDefaults`、`tblStyle`）與 `theme1.xml` 依文字腳本選定的字型方案解析。 |
| `model.rs` | 解析器、排版引擎與 PDF 寫出器共享的記憶體文件結構。 |
| `font.rs` | 別名表、按需建立的系統字型索引、`rFonts` 回退、`themeFontLang` 腳本查詢，以及各字型面的度量（`em_height`、`ascent`、`descender`、`line_gap`）。 |
| `layout.rs` | 斷行、避頭點禁則、網格吸附、行距與左右對齊、分頁、表格、註腳、定位點、前導符與基線定位。 |
| `subset.rs` | TrueType `glyf` 子集化與誤差 1/500 em 的 CFF 三次曲線轉二次曲線，輸出純 TrueType 輪廓。 |
| `image.rs` · `pdf.rs` | JPEG/PNG 偵測與解碼、PDF 1.7 物件圖、內容串流、Type0 CID 字型嵌入與連結註釋。 |

### 設計不變量

- **按需兩遍排版**：先跑一遍排版收集書籤頁碼，僅在存在 `PAGEREF` 參照時才執行第二遍排版。
- **確定性迭代順序**：字型名稱、字元集與已用字形 ID 均經 `BTreeSet`/`BTreeMap` 排序；18/18 手工樣本連續兩次轉換的 PDF SHA-256 完全一致。
- **精簡可稽核的依賴面**： 4 個直接依賴 crate；`zip` 關閉 `default-features` 且僅開啟 `deflate`；全 workspace 禁用 `unsafe_code`。

## 快速開始

### 建置

需要 Rust stable（edition 2021）。在儲存庫根目錄執行：

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

發布配置啟用 `opt-level="z"`、LTO、`codegen-units=1`、`strip` 與 `panic="abort"`，產物為 769,024 B。`scripts/cargo.ps1` 用於在未繼承 `RUSTUP_HOME` 的 shell 中恢復 rustup 環境並轉發參數。Windows 下若專案路徑包含非 ASCII 字元會導致 lld 連結失敗，可在未追蹤的 `.cargo/config.toml` 中將 `target-dir` 指向純 ASCII 目錄。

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

平台候選順序：Windows 為 DengXian / Microsoft YaHei / SimSun / SimHei，macOS 為 PingFang / Hiragino Sans GB，Linux 為 Noto Sans CJK / WenQuanYi。`parse` 僅輸出結構統計（段落、表格、run、字元數、字型名稱、字級、顏色），不寫出 PDF。

兩個子命令都會印出一行包含輸出規模與各階段毫秒耗時的統計資訊（下方為一次實際執行，原單行統計輸出為便於閱讀在此折行，中位數見實測數據）：

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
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
| 精簡後的發布二進位檔 | 769,024 B (751.0 KiB) | `opt-level="z"` 標準發布配置（`cargo build --release`） |
| 一般依賴 crate 數 | 4 / 16 | `cargo tree -p ream-core --edges normal` 統計（直接依賴 / 總數） |
| 峰值常駐記憶體（`zh-10p`） | 53.4 MB | 預設字型下執行 14 次，透過 `GetProcessMemoryInfo` 讀取的最大 `PeakWorkingSetSize` |
| 程序牆鐘耗時（18 份手工樣本） | 57.8–184.4 ms | 每份樣本執行 10 次取中位數，含程序建立與結束 |
| 產物 `pdf` / 原始 `docx` 位元組比（中位數 / 整體） | 0.48 / 0.60 | 115 份成功轉換的語料文件（單份比值最大 4.80） |

### 分階段耗時

| 樣本 | 頁數 / 字形數 | 字型載入(讀檔) ms | 解析 ms | 排版 ms | 子集化 ms | 寫出 ms | 總計 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Windows 預設字型解析（不傳 `--font`）下暖身 4 次後取 10 次中位數。字型載入時間主要來自從磁碟讀取 TTF/TTC 合集（括號內為其中純讀檔耗時）；14 頁的 `zh-10p` 純排版耗時僅 6.55 ms。

### Word 一致性與語料穩健性

| 測試集 | 結果 |
|---|---|
| 手工回歸集（18 份附 Word 參照 PDF 的樣本） | 頁數 **18/18** 與 Word 一致；逐頁非空白字元多重集平均重合率 **99.86%**（17/18 為 100.00%，`zh-table` 為 97.53%） |
| 公開語料集（128 份 Apache POI / ClusterFuzz 檔案） | **115** 份產生有效 PDF（`pdf-fail=0`）；**13** 份畸形壓縮套件在 ZIP EOCD/CDFH 解析階段被拒絕；**0** 次 panic；引擎平均內部耗時 **51.8 ms**（3 次熱快取執行中位數） |
| 附 Word 參照 PDF 的語料子集（15 份） | 頁數 **15/15** 與 Word 一致 |
| `bug65649`（16 節、21 張表） | 總頁數 **177** 與 Word 一致；第 6 節標題落在第 87 頁（Word 在第 88 頁） |
| 輸出確定性（PDF 的 SHA-256） | 連續兩次執行 **18/18** 位元組完全一致 |

![Detail crops](../assets/detail-crops.png)

### 重現方式

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` 以逐頁非空白字元多重集（Sørensen–Dice）對照儲存庫內已追蹤的 `samples/word-ref/manual/` PDF；未設定 `REAM_EXE` 時預設尋找 `target/release/ream`。本機上預設字型解析與 `--font C:\Windows\Fonts\msyh.ttc` 結果相同（18/18 頁數一致、平均重合率 99.86%）。公開語料不入庫，先用 `python scripts/fetch-corpus.py` 下載，再執行 `python scripts/corpus-convert.py`（同樣讀取 `REAM_EXE`）即可重現語料列。每份樣本的涵蓋範圍見 `samples/README.md`。

## 字型

字型按字元逐一解析，而不是整份文件或整個 run 共用一個字型。

1. **文件宣告**：run 上的 `w:rFonts`，沿 `rStyle`/`pStyle` 鏈與 `docDefaults` 繼承，再回退到 `theme1.xml` `fontScheme`（`latin`、`ea` 與 `<a:font script="Hans|Hant|Jpan|Hang">`）。
2. **佈景腳本語言**：當 `a:ea` 為空時，依 `w:themeFontLang` 的 `w:eastAsia` 選取 `<a:font script="...">`（`ja` → `Jpan`，`ko` → `Hang`，`zh-TW`/`zh-HK`/`zh-MO` → `Hant`，`zh` → `Hans`）；僅中文回退使用 `Hans`。
3. **字型名稱對應檔案**：先查中英文別名表（`宋體`、`微软雅黑`（微軟雅黑）、`ＭＳ 明朝`、Times、Arial、Calibri 等），再查按需建立的系統字型索引（首次掃描約 6 ms）。
4. **字形覆蓋回退**：所選字型缺字形時回退到次字型，漢字再回退 Microsoft YaHei 與 SimSun（未安裝 `MS Mincho` 時回退 `MS Gothic`），其餘文字系統按需載入對應字型（諺文、泰文、天城文、希伯來文、阿拉伯文、符號）。

- 同一 run 內的漢字與拉丁字母/數字可使用不同字型面並各自計入度量；只宣告西文字型的漢字 run 使用平台漢字字型繪製，並以該字型度量決定行高。
- 漢字與拉丁字母/數字相鄰時依 `autoSpaceDE` 與 `autoSpaceDN` 兩側各插入四分之一全形間距，段落可關閉此行為。
- CJK 字型面的單倍行高不計 `lineGap`（`base_lh = em_height × 1.298`）；西文字型面使用 `em_height + line_gap`（Times 約為 `1.15` em）。
- CFF 輪廓字型（Linux 的 Noto CJK、macOS 的 PingFang）沒有 `glyf` 表；子集化時將三次曲線按 1/500 em 誤差轉為二次曲線，嵌入結果維持純 TrueType，高倍放大依然平滑。
- 同一字型檔被多個名稱參照時只載入一次；每個已載入字型面作為一個 Type0 CID 字型嵌入，僅包含實際用到的字形。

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
- **分頁控制**：孤行控制確保跨頁兩側各至少保留兩行。同頁相鄰段落間距取 `max(prev.after, next.before)`；段落自然流入新頁時捨棄 `before`，分頁處清空延遲結算的 `after`。
- **表格跨頁**：頁底剩餘空間不足時按列切分，除非列設了 `cantSplit` 或 `exact` `trHeight`（此類列整體移至下一頁，除非列高大於整頁）。開頭連續的 `tblHeader` 列在每頁重複。`tblStyle` 的 `pPr` 行距覆蓋 `docDefaults`，段落自身或其 `pStyle` 設定 `w:line` 時優先。
- **前導符與基線**：`w:leader="dot"` 在錨定於頁面原點 `x=0` 的網格上取點，步距為 `round(advance × 20) / 20` pt，每個點的末端不超過目標位置。表格儲存格內每行基線位於行框頂部下方 `max((font_lh + ascent − descent) / 2, ascent)` 處。

## 已知差異

| 範圍 | 現狀 |
|---|---|
| `bug65649` 章節落頁 | 總頁數與 Word 一致（177 頁），但第 6 節標題落在第 87 頁而非 Word 的第 88 頁。 |
| 表格儲存格內註腳 | 儲存格內的註腳參照尚未接入頁面底部註腳區；`bug65649` 中 6 條註腳有 5 條與 Word 同頁。 |
| 表格縱向位置（`zh-table`） | 列距與 Word 接近（18.49 對 18.48 pt），第 1 頁字元重合率 98.09%，但前行累計約 0.5 pt 行高微差使標註為 `行24` 的一列跨頁到下一頁（整份平均重合率 97.53%）。 |
| 表格欄寬 | 部分表格的解析欄寬與 Word 相差 1–10 pt。 |
| 頁首基線 | 頁首基線比 Word 低 0.2–2.6 pt。 |
| 浮水印與頁首圖案 | 直接略過，不繪製。 |
| 雙向文字與複雜整形 | 字元保持文件原始順序；阿拉伯文與印度文字母不做連寫與重排。 |
| 跨頁垂直合併儲存格 | 跨頁切片的 `vMerge` 依剩餘空間排布，尚未使用專門的續頁合併儲存格版面。 |

## 儲存庫結構

| 路徑 | 內容 |
|---|---|
| `crates/ream-core` | 轉換引擎：ZIP/XML 解析、樣式與主題模型、字型、排版、子集化與 PDF 寫出器。 |
| `crates/ream-cli` | `ream` 命令列前端（`convert`、`parse`）。 |
| `samples/manual` | 手寫 `.docx` 樣本（頂層與 `latin/`），`src/` 內附 `zh-sample` 的 XML 套件來源。 |
| `samples/word-ref/manual` | 手寫樣本對應的 Word 參照 PDF（已納入版控，無 Word 環境也可執行一致性比較）。 |
| `samples/README.md` | 樣本索引、各自行為說明與語料組成。 |
| `samples/corpus` | Apache POI 公開語料（不納入版控；由 `python scripts/fetch-corpus.py` 依 `samples/corpus.txt` 下載）。 |
| `scripts` | 語料下載與轉換驗證、頁面重合度比較、Word PDF 匯出與 `cargo` 包裝腳本。 |
| `docs/assets` | README 內嵌的 SVG 圖與 Word 對照渲染圖。 |
| `docs/i18n` | README 譯本，以及政策文件與更新紀錄的簡體中文鏡像。 |
| `.github/workflows` | `ci.yml`：格式檢查、Clippy、發布測試、建置與 2 MB 二進位大小檢查。 |

## 參與貢獻

請先閱讀 [CONTRIBUTING.md](../../CONTRIBUTING.md) 了解建置設定、新增手寫樣本流程、編碼規範（註解與 CLI 輸出統一英文、禁用 `unsafe`）與 CI 檢查項目。

安全問題回報流程見 [SECURITY.md](../../SECURITY.md)，社群行為規範見 [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md)，版本與未發布變更紀錄見 [CHANGELOG.md](../../CHANGELOG.md)。

各手工樣本分別驗證的行為索引見 [samples/README.md](../../samples/README.md)。

## 授權條款

採用 MIT 或 Apache-2.0 雙授權條款，可任選其一。完整條文見： [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
