<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**単一のネイティブバイナリで決定的に `.docx` を `.pdf` へ変換する。**

純 Rust のレイアウトエンジン、TrueType/CFF サブセット化、PDF 1.7 ライター。Office、LibreOffice、ブラウザ実行環境は不要。

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#計測値) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | **日本語** | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[対応範囲](#対応範囲) · [アーキテクチャ](#アーキテクチャ) · [クイックスタート](#クイックスタート) · [計測値](#計測値) · [ページ分割](#ページ分割モデル) · [既知の差](#既知の差)

</div>

---

Ream は **769,024 B（751 KiB）** のストリップ済みリリースバイナリで `.docx` を PDF 1.7 にレンダリングする。レイアウト、行分割、フォント解決、サブセット化、PDF 出力はすべて `ream-core` にあり、直接依存は **4 つのクレート**（deflate のみ有効な `zip`、`quick-xml`、`ttf-parser`、`miniz_oxide`）、通常依存ツリー全体で `16` クレートにとどまる。ワークスペース全体で `unsafe_code = "forbid"` が設定されており、同じ入力とフォントファイルで繰り返し変換するとバイト単位で同一の PDF が生成される。

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

左：Word の `ExportAsFixedFormat` で書き出した参照 PDF。右：`--font` を指定しないデフォルトのフォント解決による Ream リリースバイナリ。両ページの非空白文字は一致し、`zh-10p` は全 14 ページでページ数が一致する。

## 対応範囲

| 項目 | 対応内容 |
|---|---|
| 文書構造 | `sectPr` によるセクションごとの用紙サイズ・余白・向きの変更、`docDefaults` および `basedOn` に沿った段落・文字・表スタイルの継承。 |
| 文字スタイル | ラテン・CJK・多文字種の混植におけるフォントサイズ、色、太字、斜体、下線、取り消し線。 |
| 組版と文字体系 | 文字ごとの CJK/ラテンスロット選択、`rFonts` と `theme1.xml` `fontScheme`（`themeFontLang` のスクリプトフォントを含む）、約物禁則、`autoSpaceDE`/`autoSpaceDN` の 1/4 em 自動字間調整。 |
| 表 | `tblStyle` と既定の表スタイルの継承、`gridSpan`、`vMerge`、辺ごとの `tcBorders`（`nil` 含む）、`tcMar`/`tblCellMar`、セルの網掛け、`trHeight`（`atLeast`/`exact`）、`cantSplit`、`tblHeader` の繰り返し見出し行。 |
| 間隔と改ページ | `w:spacing` の `auto`/`atLeast`/`exact`、`docGrid`（`type="lines"`）のグリッドスナップ、孤行制御（widow/orphan）、隣接段落の `max(after, before)` 間隔、左・中央・右・両端揃え、タブとドットリーダー。 |
| ヘッダー・フッターとフィールド | 既定・最初のページ・偶数/奇数ページのヘッダーとフッター（`titlePg`、`evenAndOddHeaders`）、参照ページ下部への脚注配置、`PAGE`・`NUMPAGES`・`PAGEREF` フィールド。 |
| 画像 | JPEG は DCTDecode でデコードせずそのまま埋め込み。8 ビット非インターレース PNG（RGB/RGBA）はデコードして埋め込み。 |
| PDF 出力 | PDF 1.7。埋め込みフォント面ごとに `glyf` サブセットを持つ Type0 CID フォントを 1 つ生成し（CFF アウトラインは TrueType 二次曲線へ変換）、FlateDecode ストリームを出力。 |

**設計上の対象外：** VBA マクロ、暗号化パッケージ、変更履歴マークのそのままの描画、OMML 数式組版、フローティング図形と文字の回り込み、EMF/WMF/GIF 画像、双方向テキストの並べ替えおよびアラビア語・インド系文字の複雑なシェーピング。

`w:hyperlink` は文字の矩形上に URI リンク注釈を生成する。`w:anchor` や目次のブックマークリンクはブックマークがあるページへ遷移する。

## アーキテクチャ

変換は `ream-core/src` 内の一直線のパイプラインで進み、フォント読み込みは `lib.rs` が統括する。レイアウト処理は OS の描画 API を一切呼び出さない。

![Ream conversion pipeline](../assets/architecture.svg)

| モジュール | 責務 |
|---|---|
| `container.rs` · `xml.rs` | `zip`（deflate 機能のみ）による ZIP エントリ読み出しと、`quick-xml` ベースの XML 走査ヘルパー。 |
| `doc.rs` | 本文、表、ヘッダー・フッター、脚注の XML を run・段落・行・セクションに解析。 |
| `styles.rs` · `theme.rs` | スタイルのカスケード（`basedOn` チェーン、`docDefaults`、`tblStyle`）と `theme1.xml` のスクリプト別フォントスキーム解決。 |
| `model.rs` | パーサー、レイアウトエンジン、PDF ライターが共有するメモリ上の文書構造。 |
| `font.rs` | エイリアス表、遅延構築するフォントディレクトリ索引、`rFonts` フォールバック、`themeFontLang` スクリプト参照、フォント面ごとの `Metrics`（`em_height`、`ascent`、`descender`、`line_gap`）。 |
| `layout.rs` | 行分割、禁則処理、グリッドスナップ、行間と両端揃え、ページ分割、表、脚注、タブ、リーダー、ベースライン配置。 |
| `subset.rs` | TrueType `glyf` のサブセット化と、誤差 1/500 em での CFF 三次曲線から二次曲線への変換（TrueType アウトラインを出力）。 |
| `image.rs` · `pdf.rs` | JPEG/PNG の判定とデコード、PDF 1.7 オブジェクトグラフ、コンテンツストリーム、Type0 CID フォント埋め込み、リンク注釈。 |

### 設計上の不変条件

- **必要時のみの 2 パスレイアウト**：1 回目のレイアウトでブックマークのページ番号を集め、`PAGEREF` 参照が存在するときだけ 2 回目を実行する。
- **決定的な反復順序**：フォント名・文字集合・使用字形 ID は `BTreeSet`/`BTreeMap` を通す。手作りサンプル 18/18 件で 2 回連続実行の PDF の SHA-256 が一致した。
- **監査可能な小さな依存面**： 直接依存 4 クレート。`zip` は `default-features = false` で `deflate` のみ有効。`unsafe_code` はワークスペース全体で禁止。

## クイックスタート

### ビルド

Rust stable（edition 2021）が必要。リポジトリのルートで実行する：

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

リリースプロファイルは `opt-level="z"`、LTO、`codegen-units=1`、`strip`、`panic="abort"` を設定し、出力は 769,024 B になる。`scripts/cargo.ps1` は `RUSTUP_HOME` を引き継がないシェルで rustup 環境を復元して引数を転送する。Windows でプロジェクトパスに非 ASCII 文字が含まれると lld のリンクに失敗するため、git 管理外の `.cargo/config.toml` で `target-dir` を ASCII のパスに向ける。

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| オプション | 意味 |
|---|---|
| `--font <path>` | 基準フォントファイル（`.ttf`、`.ttc`、`.otf`）。優先順位は `--font` > 環境変数 `REAM_FONT` > OS 別の候補リスト。 |
| `--size <pt>` | 文書でサイズが指定されていない場合のフォントサイズ。既定は `10.5` pt。 |
| `--single` | 全文字を 1 つのフォントで描画する（Word とのグリフ単位の比較用）。 |

OS 別の候補順は、Windows が DengXian / Microsoft YaHei / SimSun / SimHei、macOS が PingFang / Hiragino Sans GB、Linux が Noto Sans CJK / WenQuanYi。`parse` は PDF を書き出さず、構造の集計（段落、表、run、文字数、フォント名、サイズ、色）のみを出力する。

どちらのサブコマンドも、出力の規模と各段階の所要時間（以下は 1 回の実行結果で、元の 1 行の統計出力を表示用に折り返している。中央値は計測値の節を参照）：

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### ライブラリとして使う

`ream-core` は `convert` と `parse_file` を直接公開している。`font_path` には有効な `.ttf`、`.ttc`、`.otf` のパスを渡す。追加のフォントは文書の指定とシステムのフォントディレクトリから解決される。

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

## 計測値

### バイナリ、メモリ、出力サイズ

| 項目 | 実測値 | 測定条件 |
|---|---|---|
| ストリップ済みリリースバイナリ | 769,024 B (751.0 KiB) | `opt-level="z"` 標準リリースプロファイル（`cargo build --release`） |
| 通常依存クレート数（直接 / 合計） | 4 / 16 | `cargo tree -p ream-core --edges normal` の集計 |
| ピーク常駐メモリ（`zh-10p`） | 53.4 MB | デフォルトフォントで 14 回実行し、`GetProcessMemoryInfo` で読んだ最大 `PeakWorkingSetSize` |
| プロセスの壁時計時間（手作り 18 サンプル） | 57.8–184.4 ms | サンプルごとに 10 回実行した中央値（プロセス生成と終了を含む） |
| 出力 `pdf` / 入力 `docx` のバイト比（中央値 / 合計） | 0.48 / 0.60 | 変換に成功した 115 件のコーパス文書（個別の最大比 4.80） |

### 段階別の所要時間

| サンプル | ページ / グリフ | 読込(ファイルI/O) ms | 解析 ms | レイアウト ms | サブセット ms | 書出 ms | 合計 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Windows・デフォルトのフォント解決（`--font` なし）で、4 回のウォームアップ後の 10 回の中央値。フォント読み込みは主に TTF/TTC コレクションのディスク読み出しに費やされており（括弧内が純粋な読み出し時間）、14 ページの `zh-10p` のレイアウト自体は 6.55 ms である。

### Word との一致度とコーパス

| 対象セット | 結果 |
|---|---|
| 手作り回帰スイート（Word 参照 PDF 付き 18 件） | ページ数 **18/18** が Word と一致。ページごとの非空白文字多重集合の平均一致度 **99.86%**（17/18 件が 100.00%、`zh-table` が 97.53%） |
| 公開コーパス（Apache POI / ClusterFuzz 計 128 件） | **115** 件が有効な PDF へ変換（`pdf-fail=0`）。**13** 件の破損 ZIP が EOCD/CDFH 解析時に拒否。**panic 0 件**。平均内部処理時間 **51.8 ms**（ウォームキャッシュ下 3 回実行の中央値） |
| Word 参照 PDF 付きのコーパス部分集合（15 件） | ページ数 **15/15** が Word と一致 |
| `bug65649`（16 セクション、21 表） | 総ページ数 **177** が Word と一致。第 6 セクションの見出しは 87 ページ（Word は 88 ページ） |
| 出力の再現性（PDF の SHA-256） | 2 回連続の実行で **18/18** がバイト単位で一致 |

![Detail crops](../assets/detail-crops.png)

### 再現方法

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` はリポジトリに追跡されている `samples/word-ref/manual/` の PDF と、ページごとの非空白文字多重集合（Sørensen–Dice）を比較する。`REAM_EXE` が未設定なら `target/release/ream` を参照する。このマシンではデフォルトのフォント解決と `--font C:\Windows\Fonts\msyh.ttc` の結果が同じ（18/18 ページ一致、平均一致度 99.86%）である。公開コーパスは git 管理外のため、`python scripts/fetch-corpus.py` で取得してから `python scripts/corpus-convert.py`（同じく `REAM_EXE` を参照）を実行するとコーパスの行を再現できる。各サンプルの対象範囲は `samples/README.md` にある。

## フォント

フォントは文書や run 単位ではなく、文字ごとに解決される。

1. **文書の指定**：run の `w:rFonts` を起点に `rStyle`/`pStyle` チェーンと `docDefaults` から継承し、次に `theme1.xml` の `fontScheme`（`latin`、`ea`、`<a:font script="Hans|Hant|Jpan|Hang">`）へ回る。
2. **テーマのスクリプト言語**：`a:ea` が空の場合、`w:themeFontLang` の `w:eastAsia` に基づいて `<a:font script="...">` を選ぶ（`ja` → `Jpan`、`ko` → `Hang`、`zh-TW`/`zh-HK`/`zh-MO` → `Hant`、`zh` → `Hans`）。`Hans` は中国語のフォールバックに限定される。
3. **フォント名からファイルへ**：中日英のエイリアス表（`宋体`、`微软雅黑`、`ＭＳ 明朝`、Times、Arial、Calibri など）でファイル名の stem に変換し、なければ遅延構築したシステムフォント索引を引く（初回スキャン約 6 ms）。
4. **グリフ被覆によるフォールバック**：選択したフォントに無い字形は第 2 フォントへ回り、漢字は Microsoft YaHei と SimSun へ（`MS Mincho` が未インストールなら `MS Gothic`）フォールバックする。残りの文字体系は必要に応じてフォントを読み込む（ハングル、タイ文字、デーヴァナーガリー文字、ヘブライ文字、アラビア文字、記号）。

- 同じ run の漢字とラテン文字・数字は別のフォント面を使い、それぞれのメトリクスが計算に入る。ラテン用フォントだけが指定された run の漢字はプラットフォームの漢字フォントで描かれ、そのメトリクスが行高を決める。
- `autoSpaceDE` と `autoSpaceDN` に従い、漢字とラテン文字・数字の間に左右各 4 分の 1 em のスペースを挿入する（段落で無効化可能）。
- フォントが宣言する `lineGap` は CJK 面の行高に含めない（`base_lh = em_height × 1.298`）。ラテン面は `em_height + line_gap`（Times 系で約 `1.15` em）を使う。
- CFF アウトラインのフォント（Linux の Noto CJK、macOS の PingFang）には `glyf` テーブルがない。サブセット化時に三次曲線を 1/500 em の許容誤差で二次曲線へ変換するため、埋め込みデータは純粋な TrueType のまま拡大時も滑らかになる。
- 複数の名前で参照された同一フォントファイルは 1 回だけ読み込まれる。読み込まれたフォント面ごとに Type0 CID フォントを 1 つ埋め込み、使用されたグリフだけを含める。

## ページ分割モデル

行高はフォントのメトリクスと `w:spacing` だけで決まり、描画先のグラフィック面には依存しない。

| ルール | 式 |
|---|---|
| 単倍（`auto` 1.0 倍） | フォントごとの `base_lh`：CJK 面は `1.298 × (ascender − descender) / upem`、ラテン面は `(ascender − descender + lineGap) / upem` |
| 倍率指定（`auto` `m` 倍） | `min(snap(f) × m, snap(f × m))`（`f = base_lh × size`）。`docGrid` がなければ `snap` は恒等写像となり `f × m` に等しい |
| 最低値（`atLeast`） | `max(ポイント値, 単倍行高)`（pt）。`docGrid` を上書きする |
| 固定値（`exact`） | `ポイント値`（pt）。`docGrid` を上書きする |

- **行内の最大フォント基準**：行の自然な高さは行内グリフの `size × base_lh` の最大値を取るため、CJK 段落内のラテンのみの行は低くなる。空段落のサイズは段落マーク（`w:pPr/w:rPr`）から取る。
- **`docGrid`（`type="lines"`）**：`snap` は次の整数倍 `linePitch` へ切り上げる。18 pt グリッドで 11 pt SimSun の単倍・1.5 倍・2 倍行送りは 18、27、36 pt に進む。15.55 pt グリッドの 10.5 pt Microsoft YaHei は 3 つの係数すべてで 2 ピッチ（31.1 pt）進む。`linePitch` だけで `w:type` を省いた `docGrid` はスナップしない。
- **改ページ制御**：孤行制御（widow/orphan control）は改ページの前後に少なくとも 2 行ずつ残す。同じページの隣接段落の間隔は `max(prev.after, next.before)` となり、段落が自然に次ページへ流れたとき `before` は捨てられ、改ページで繰り越した `after` はリセットされる。
- **表の改ページ**：ページ下端の残りスペースで行を分割する。ただし `cantSplit` や `exact` の `trHeight` がある行は（ページより高い場合を除き）丸ごと次ページへ送られる。先頭の連続した `tblHeader` 行は各ページに繰り返される。`tblStyle` の `pPr` 行間は `docDefaults` を上書きし、段落自身またはその `pStyle` が `w:line` を持つ場合はそちらが優先される。
- **リーダーとベースライン**：`w:leader="dot"` はページ原点 `x=0` を基準とするグリッド上に `round(advance × 20) / 20` pt の間隔で打たれ、各ドットは目標位置の手前で終わるよう配置される。表のセル内では各行のベースラインが行ボックス上端から `max((font_lh + ascent − descent) / 2, ascent)` の位置に置かれる。

## 既知の差

| 項目 | 状況 |
|---|---|
| `bug65649` の見出し位置 | 総ページ数は Word と一致する（177）が、第 6 セクションの見出しが Word の 88 ページではなく 87 ページに入る。 |
| 表のセル内の脚注 | セル内の脚注参照がページ下部の脚注領域に接続されていない。`bug65649` の 6 件中 5 件は Word と同じページに来る。 |
| 表の縦位置（`zh-table`） | 行ピッチは Word に近く（18.49 対 18.48 pt）、1 ページ目の文字一致度は 98.09% だが、約 0.5 pt の行高差が累積して `行24` と書かれた行がページを跨ぐ（文書全体の平均一致度 97.53%）。 |
| 表の列幅 | 一部の表で解決された列幅が Word と 1–10 pt ずれる。 |
| ヘッダーのベースライン | ヘッダーのベースラインが Word より 0.2–2.6 pt 低い。 |
| 透かしとヘッダー内の図形 | 描画せずスキップする。 |
| 双方向テキストと複雑なシェーピング | 文字は文書内の順序のまま保たれる。アラビア文字やインド系文字の連結・並べ替えは行わない。 |
| ページを跨ぐ縦結合セル | ページを跨る `vMerge` の切片は残りスペースに基づいて配置されており、継続ページ専用の結合セル配置は未対応。 |

## リポジトリ構成

| パス | 内容 |
|---|---|
| `crates/ream-core` | 変換エンジン：ZIP/XML 解析、スタイルとテーマモデル、フォント、レイアウト、サブセット化、PDF ライター。 |
| `crates/ream-cli` | `ream` CLI フロントエンド（`convert`、`parse`）。 |
| `samples/manual` | 手作り `.docx` フィクスチャ（トップレベルと `latin/`）。`src/` に `zh-sample` の XML パッケージソースを収録。 |
| `samples/word-ref/manual` | 手作りフィクスチャの Word 参照 PDF（Git 管理されているため Word なしで照合できる）。 |
| `samples/README.md` | フィクスチャ一覧、検証対象の挙動、コーパスの構成説明。 |
| `samples/corpus` | Apache POI 公開コーパス（Git 管理外。`python scripts/fetch-corpus.py` が `samples/corpus.txt` から取得）。 |
| `scripts` | コーパス取得と変換検証、ページ一致度比較、Word PDF 書き出し、`cargo` ラッパースクリプト。 |
| `docs/assets` | README 内の SVG 図と Word との比較レンダリング画像。 |
| `docs/i18n` | README の訳と、ポリシー文書・変更履歴の簡体字中国語ミラー。 |
| `.github/workflows` | `ci.yml`：フォーマット、Clippy、リリーステスト、ビルド、2 MB バイナリサイズ確認。 |

## コントリビュート

まず [CONTRIBUTING.md](../../CONTRIBUTING.md) を参照。ビルド構成、手作りサンプルの追加手順、コーディング規約（コメントと CLI 出力は英語、`unsafe` 禁止）と CI の確認項目がある。

セキュリティ報告は [SECURITY.md](../../SECURITY.md)、コミュニティ行動規範は [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md)、リリース済みと未リリースの変更は [CHANGELOG.md](../../CHANGELOG.md) にまとめてある。

各手作りサンプルが個別に検証する動作の一覧は [samples/README.md](../../samples/README.md) にある。

## ライセンス

MIT または Apache-2.0 のデュアルライセンス（いずれか選択可能）。全文は次のファイルにある： [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
