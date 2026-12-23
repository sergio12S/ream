<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**단일 네이티브 바이너리로 `.docx`를 결정론적으로 `.pdf`로 변환한다.**

순수 Rust 레이아웃 엔진, TrueType/CFF 서브셋터, PDF 1.7 라이터 — Office, LibreOffice, 브라우저 런타임이 필요 없다.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#측정값) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | **한국어**<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[지원 범위](#지원-범위) · [아키텍처](#아키텍처) · [빠른 시작](#빠른-시작) · [측정값](#측정값) · [페이지 분할](#페이지-분할-모델) · [알려진 차이](#알려진-차이)

</div>

---

Ream은 **769,024 B(751 KiB)** 크기의 스트립된 릴리스 바이너리 하나로 `.docx`를 PDF 1.7로 렌더링한다. 레이아웃, 줄 나눔, 글꼴 해석, 서브셋팅, PDF 출력은 모두 `ream-core`에 있으며 직접 의존하는 크레이트는 deflate만 활성화한 `zip`, `quick-xml`, `ttf-parser`, `miniz_oxide` **4개**이고 일반 의존 트리 전체로도 `16`개 크레이트뿐이다. 워크스페이스 전체에 `unsafe_code = "forbid"`가 적용되며, 같은 입력과 같은 글꼴 파일로 반복 변환하면 바이트 단위로 동일한 PDF가 생성된다.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

왼쪽은 Word `ExportAsFixedFormat`으로 낸 기준 PDF이고, 오른쪽은 `--font` 없이 기본 글꼴 해석을 사용한 Ream 릴리스 바이너리다. 두 페이지의 비공백 문자가 같으며 `zh-10p`는 14페이지 전부 페이지 수가 일치한다.

## 지원 범위

| 영역 | 지원 내용 |
|---|---|
| 문서 구조 | `sectPr`로 섹션별 용지 크기·여백·방향 변경, `docDefaults` 및 `basedOn`을 따라 상속되는 단락·글자·표 스타일. |
| 글자 스타일 | 라틴·CJK·다국어 혼용에서 글자 크기, 색상, 굵게, 기울임, 밑줄, 취소선. |
| 타이포그래피와 문자 체계 | 글자별 CJK/라틴 슬롯 선택, `rFonts`와 `theme1.xml` `fontScheme`(`themeFontLang` 스크립트 글꼴 포함), 동아시아 금칙 규칙, `autoSpaceDE`/`autoSpaceDN`의 1/4 em 자동 간격. |
| 표 | `tblStyle`과 기본 표 스타일 상속, `gridSpan`, `vMerge`, 변별 `tcBorders`(`nil` 포함), `tcMar`/`tblCellMar`, 셀 음영, `trHeight`(`atLeast`/`exact`), `cantSplit`, `tblHeader` 머리글 행 반복. |
| 간격과 페이지 나눔 | `w:spacing`의 `auto`/`atLeast`/`exact`, `docGrid`(`type="lines"`) 그리드 스냅, 고아·과부 행 제어, 인접 단락 간 `max(after, before)` 간격, 왼쪽/가울데/오른쪽/양쪽 정렬, 탭과 점 리더. |
| 머리글·바닥글과 필드 | 기본·첫 페이지·짝수/홀수 페이지 머리글과 바닥글(`titlePg`, `evenAndOddHeaders`), 참조 페이지 하단에 배치되는 각주, `PAGE`·`NUMPAGES`·`PAGEREF` 필드. |
| 이미지 | JPEG는 디코딩하지 않고 DCTDecode로 바로 임베드하며, 8비트 비인터레이스 PNG(RGB/RGBA)는 디코딩해 임베드한다. |
| PDF 출력 | PDF 1.7. 임베드된 글꼴 면(face)마다 `glyf` 서브셋을 가진 Type0 CID 글꼴 하나를 만들고(CFF 윤곽선은 TrueType 2차 곡선으로 변환) FlateDecode 스트림을 쓴다. |

**설계상 지원하지 않는 범위:** VBA 매크로, 암호화된 패키지, 변경 추적 마크의 있는 그대로 렌더링, OMML 수식 조판, 부동 도형과 텍스트 줄바꿈, EMF/WMF/GIF 이미지, 양방향 텍스트 재배열 및 아랍어·인도 문자 복합 셰이핑.

`w:hyperlink`은 텍스트 사각형 위에 URI 링크 주석을 만들고, 앵커 링크(`w:anchor`와 목차 북마크)는 북마크가 있는 페이지로 연결한다.

## 아키텍처

변환은 `ream-core/src`의 일직선 파이프라인으로 진행되며, 글꼴 로딩은 `lib.rs`가 통괄한다. 레이아웃은 OS 그래픽 API를 전혀 호출하지 않는다.

![Ream conversion pipeline](../assets/architecture.svg)

| 모듈 | 책임 |
|---|---|
| `container.rs` · `xml.rs` | `zip`(deflate 기능만 활성화)을 통한 ZIP 항목 읽기와 `quick-xml` 기반 XML 순회 헬퍼. |
| `doc.rs` | 본문, 표, 머리글·바닥글, 각주 XML을 run, 단락, 행, 섹션으로 파싱. |
| `styles.rs` · `theme.rs` | 스타일 캐스케이드(`basedOn` 체인, `docDefaults`, `tblStyle`)와 `theme1.xml`의 스크립트별 글꼴 스킴 해석. |
| `model.rs` | 파서, 레이아웃 엔진, PDF 라이터가 공유하는 메모리상 문서 구조. |
| `font.rs` | 별칭 테이블, 지연 생성되는 글꼴 디렉터리 인덱스, `rFonts` 폴리백, `themeFontLang` 스크립트 조회, 글꼴 면(face)별 `Metrics`(`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | 줄 나눔, 금칙 규칙, 그리드 스냅, 줄 간격과 양쪽 정렬, 페이지 분할, 표, 각주, 탭, 리더, 기준선 배치. |
| `subset.rs` | TrueType `glyf` 서브셋팅과 1/500 em 허용 오차의 CFF 3차 곡선→2차 곡선 변환(출력은 TrueType 윤곽선). |
| `image.rs` · `pdf.rs` | JPEG/PNG 판별과 디코딩, PDF 1.7 객체 그래프, 콘텐츠 스트림, Type0 CID 글꼴 임베딩과 링크 주석. |

### 설계 불변 조건

- **조걸부 2패스 레이아웃**: 첫 패스에서 북마크 페이지를 수집하고, `PAGEREF` 참조가 있을 때만 두 번째 레이아웃을 수행한다.
- **결정론적 반복 순서**: 글꼴 이름, 문자 집합, 사용된 글리프 ID를 모두 `BTreeSet`/`BTreeMap`에 넣어 순서를 고정한다. 18/18 수기 샘플에서 두 번 연속 실행한 PDF의 SHA-256이 일치했다.
- **작고 감사 가능한 의존 표면**: 직접 의존성 4개. `zip`은 `default-features = false`에서 `deflate`만 활성화하고 `unsafe_code`는 워크스페이스 전역 금지.

## 빠른 시작

### 빌드

Rust stable(edition 2021)이 필요하다. 저장소 루트에서 실행한다:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

릴리스 프로필은 `opt-level="z"`, LTO, `codegen-units=1`, `strip`, `panic="abort"`를 설정하며 결과 크기는 769,024 B다. `scripts/cargo.ps1`은 `RUSTUP_HOME`을 상속하지 않는 셸에서 rustup 환경을 복원하고 인자를 전달한다. Windows에서 프로젝트 경로에 ASCII가 아닌 문자가 있으면 lld 링크가 실패하므로, git에 추적되지 않는 `.cargo/config.toml`에서 `target-dir`을 ASCII 경로로 지정한다.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| 옵션 | 의미 |
|---|---|
| `--font <path>` | 기본 글꼴 파일(`.ttf`, `.ttc`, `.otf`). 우선순위는 `--font` > `REAM_FONT` 환경 변수 > OS별 후보 목록 순이다. |
| `--size <pt>` | 문서에 크기가 지정되지 않았을 때 쓰는 크기이며 기본값은 `10.5` pt다. |
| `--single` | 모든 글자를 하나의 글꼴로 그린다(Word와 글리프 단위로 비교할 때 사용). |

OS별 후보 순서는 Windows가 DengXian / Microsoft YaHei / SimSun / SimHei, macOS가 PingFang / Hiragino Sans GB, Linux가 Noto Sans CJK / WenQuanYi다. `parse`는 PDF를 쓰지 않고 구조 통계(단락, 표, run, 문자 수, 글꼴 이름, 크기, 색상)만 출력한다.

두 서브커맨드 모두 출력 규모와 단계별 소요 시간(ms)을 한 줄 통계로 출력한다 (1회 실행 결과이며 원래 한 줄짜리 통계 출력을 보기 좋게 줄 바꿈했음. 중앙값은 측정값 절 참고):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### 라이브러리로 사용

`ream-core`는 `convert`와 `parse_file`을 직접 공개한다. `font_path`에 유효한 `.ttf`, `.ttc`, `.otf` 경로를 넘기면 나머지 글꼴은 문서 선언과 시스템 글꼴 디렉터리에서 해석된다.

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

## 측정값

### 바이너리, 메모리, 출력 크기

| 항목 | 실측값 | 측정 기준 |
|---|---|---|
| 스트립된 릴리스 바이너리 | 769,024 B (751.0 KiB) | `opt-level="z"` 표준 릴리스 프로필(`cargo build --release`) |
| 일반 의존 크레이트 수(직접 / 전체) | 4 / 16 | `cargo tree -p ream-core --edges normal` 집계 |
| 최대 상주 메모리(`zh-10p`) | 53.4 MB | 기본 글꼴로 14회 실행하여 `GetProcessMemoryInfo`로 읽은 최대 `PeakWorkingSetSize` |
| 프로세스 실제 경과 시간(수기 18개 샘플) | 57.8–184.4 ms | 샘플별 10회 실행 중앙값(프로세스 생성과 종료 포함) |
| 출력 `pdf` / 입력 `docx` 바이트 비율(중앙값 / 전체 합계) | 0.48 / 0.60 | 변환에 성공한 115개 코퍼스 문서(개별 최대 비율 4.80) |

### 단계별 소요 시간

| 샘플 | 페이지 / 글리프 | 글꼴 로딩(I/O) ms | 파싱 ms | 레이아웃 ms | 서브셋 ms | 쓰기 ms | 합계 ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Windows, 기본 글꼴 해석(`--font` 생략)에서 워밍업 4회 후 10회 실행의 중앙값이다. 글꼴 로딩 시간은 대부분 TTF/TTC 컬렉션을 디스크에서 읽는 데 쓰이며(괄호 안은 순수 파일 읽기 시간), 14페이지 `zh-10p`의 레이아웃 자체는 6.55 ms에 그친다.

### Word와의 일치도와 코퍼스

| 테스트 세트 | 결과 |
|---|---|
| 수기 회귀 스위트(Word 기준 PDF가 있는 18개) | 페이지 수 **18/18**이 Word와 일치. 페이지별 비공백 문자 멀티셋 평균 일치율 **99.86%**(17/18개가 100.00%, `zh-table`은 97.53%) |
| 공개 코퍼스(Apache POI / ClusterFuzz 128개 파일) | **115**개가 유효한 PDF로 변환(`pdf-fail=0`), **13**개의 손상된 ZIP이 EOCD/CDFH 파싱 단계에서 거부, **panic 0건**, 평균 내부 처리 시간 **51.8 ms** (캐시 준비 후 3회 실행 중앙값) |
| Word 기준 PDF가 있는 코퍼스 하위 집합(15개) | 페이지 수 **15/15**가 Word와 일치 |
| `bug65649`(16개 섹션, 표 21개) | 총 **177**페이지로 Word와 일치. 6번 섹션 제목은 87페이지(Word는 88페이지)에 놓임 |
| 출력 결정론(PDF의 SHA-256) | 두 번 연속 실행에서 **18/18**이 바이트 단위로 동일 |

![Detail crops](../assets/detail-crops.png)

### 재현 방법

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py`는 git에 추적된 `samples/word-ref/manual/`의 PDF와 페이지별 비공백 문자 멀티셋(Sørensen–Dice)을 비교한다. `REAM_EXE`가 설정되지 않으면 `target/release/ream`을 찾는다. 이 머신에서는 기본 글꼴 해석과 `--font C:\Windows\Fonts\msyh.ttc`의 결과가 같다(페이지 18/18 일치, 평균 일치율 99.86%). 공개 코퍼스는 git 추적 대상이 아니므로 `python scripts/fetch-corpus.py`로 받은 뒤 `python scripts/corpus-convert.py`(역시 `REAM_EXE` 사용)를 실행하면 코퍼스 행을 재현할 수 있다. 샘플별 검증 항목은 `samples/README.md`에 있다.

## 글꼴

글꼴은 문서나 run 단위가 아니라 글자별로 해석된다.

1. **문서 선언**: run의 `w:rFonts`를 시작으로 `rStyle`/`pStyle` 체인과 `docDefaults`에서 상속받고, 이후 `theme1.xml`의 `fontScheme`(`latin`, `ea`, `<a:font script="Hans|Hant|Jpan|Hang">`)으로 넘어간다.
2. **테마 스크립트 언어**: `a:ea`가 비어 있으면 `w:themeFontLang`의 `w:eastAsia`에 따라 `<a:font script="...">`를 고른다(`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`). `Hans`는 중국어 폴리백에만 적용된다.
3. **글꼴 이름에서 파일로**: 중·영·한 별칭 테이블(`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri 등)로 파일 stem을 먼저 찾고, 없으면 지연 생성된 시스템 글꼴 인덱스를 조회한다(첫 스캔 약 6 ms).
4. **글리프 커버리지 폴리백**: 선택한 글꼴에 없는 글리프는 두 번째 글꼴로 넘어가고, 한자는 Microsoft YaHei와 SimSun으로 폴리백한다(`MS Mincho`가 설치돼 있지 않으면 `MS Gothic`). 나머지 문자 체계는 필요할 때 글꼴을 로딩한다(한글 음절, 태국어, 데바나가리, 히브리어, 아랍어, 기호).

- 같은 run의 한자와 라틴 문자·숫자는 서로 다른 글꼴 면을 쓸 수 있고 각자의 메트릭이 계산에 반영된다. 라틴 전용 글꼴이 지정된 run의 한자는 플랫폼 한자 글꼴로 그려지며 그 메트릭이 줄 높이를 정한다.
- `autoSpaceDE`와 `autoSpaceDN`에 따라 한자와 라틴 문자·숫자 사이 양쪽에 각각 1/4 em 간격을 넣으며, 단락별로 끌 수 있다.
- 글꼴이 선언한 `lineGap`은 CJK 글꼴의 줄 높이에서 제외한다(`base_lh = em_height × 1.298`). 라틴 글꼴은 `em_height + line_gap`을 쓴다(Times 계열에서 약 `1.15` em).
- CFF 윤곽선 글꼴(Linux의 Noto CJK, macOS의 PingFang)에는 `glyf` 테이블이 없다. 서브셋팅 시 3차 곡선을 1/500 em 허용 오차로 2차 곡선으로 바꾸므로, 임베드된 서브셋은 순수 TrueType 상태로 고배율 확대에서도 부드럽게 유지된다.
- 여러 이름으로 참조된 같은 글꼴 파일은 한 번만 로딩된다. 로딩된 글꼴 면(face)마다 Type0 CID 글꼴 하나를 임베드하고 실제 쓰인 글리프만 포함한다.

## 페이지 분할 모델

줄 높이는 글꼴 메트릭과 `w:spacing`만으로 계산되며 어떤 그래픽 표면에도 의존하지 않는다.

| 규칙 | 공식 |
|---|---|
| 단일(`auto` 1.0배) | 글꼴 면(face)별 `base_lh`: CJK 면은 `1.298 × (ascender − descender) / upem`, 라틴 면은 `(ascender − descender + lineGap) / upem` |
| 배수(`auto` `m`배) | `min(snap(f) × m, snap(f × m))` (`f = base_lh × size`이며, `docGrid`가 없으면 `snap`이 항등 함수가 되어 `f × m`과 같다) |
| 최소(`atLeast`) | `max(포인트 값, 단일 줄 높이)`(pt). `docGrid`를 무시하고 적용한다 |
| 정확히(`exact`) | `포인트 값`(pt). `docGrid`를 무시하고 적용한다 |

- **행 내 최대 글꼴 기준**: 한 줄의 자연 높이는 행 안 글리프들의 `size × base_lh` 최댓값을 따라가므로 CJK 단락 속 라틴 전용 줄은 더 짧아진다. 빈 단락의 크기는 단락 표시(`w:pPr/w:rPr`)에서 가져온다.
- **`docGrid`(`type="lines"`)**: `snap`은 다음 정수 배수 `linePitch`로 올림한다. 18 pt 그리드에서 11 pt SimSun의 단일·1.5배·2배 줄 간격은 각각 18, 27, 36 pt로 나아간다. 15.55 pt 그리드의 10.5 pt Microsoft YaHei는 세 배율 모두에서 2피치(31.1 pt)를 차지한다. `w:type` 없이 `linePitch`만 있는 `docGrid`는 스냅하지 않는다.
- **페이지 나눔 제어**: 고아·과부 행 제어는 페이지 경계 앞뒤로 최소 두 줄씩 남긴다. 같은 페이지의 인접 단락 간격은 `max(prev.after, next.before)`이며, 단락이 자연스럽게 다음 페이지로 넘어가면 `before`는 버려지고 페이지 경계에서 이월된 `after`는 초기화된다.
- **표의 페이지 넘김**: 페이지 하단 남은 공간으로 행을 쪼개되 `cantSplit`이나 `exact` `trHeight`가 있는 행은(페이지보다 높은 경우 제외) 통째로 다음 페이지로 옮긴다. 맨 앞의 연속된 `tblHeader` 행은 각 페이지에 반복된다. `tblStyle`의 `pPr` 줄 간격은 `docDefaults`를 재정의하고, 단락 자처이거나 `pStyle`이 `w:line`을 지정하면 그 값이 우선한다.
- **리더와 기준선**: `w:leader="dot"`은 페이지 원점 `x=0`에 고정된 그리드 위에 `round(advance × 20) / 20` pt 간격으로 찍히며 각 점은 목표 위치 앞에서 끝나도록 놓인다. 표 셀에서는 각 줄의 기준선이 줄 상자 상단에서 `max((font_lh + ascent − descent) / 2, ascent)` 아래에 놓인다.

## 알려진 차이

| 영역 | 현황 |
|---|---|
| `bug65649` 섹션 위치 | 총 페이지 수는 Word와 같지만(177페이지) 6번 섹션 제목이 Word의 88페이지가 아닌 87페이지에 놓인다. |
| 표 셀 안 각주 | 표 셀 안의 각주 참조가 페이지 하단 각주 영역에 연결되지 않는다. `bug65649`의 6개 각주 중 5개는 Word와 같은 페이지에 놓인다. |
| 표의 세로 위치(`zh-table`) | 행 피치는 Word와 비슷하고(18.49 대 18.48 pt) 1페이지 문자 일치율은 98.09%지만, 약 0.5 pt 줄 높이 차이가 쌓여 `行24`라고 적힌 행이 다음 페이지로 넘어간다(문서 전체 평균 일치율 97.53%). |
| 표 열 너비 | 일부 표의 해석된 열 너비가 Word와 1–10 pt 차이 난다. |
| 머리글 기준선 | 머리글 기준선이 Word보다 0.2–2.6 pt 낮다. |
| 워터마크와 머리글 도형 | 렌더링하지 않고 걸어넘는다. |
| 양방향 텍스트와 복합 셰이핑 | 글자는 문서가 준 순서 그대로 유지된다. 아랍어와 인도 문자의 결합·재배열은 수행하지 않는다. |
| 페이지를 가로지르는 세로 병합 셀 | 페이지를 가로질러 잘린 `vMerge` 조각은 남은 공간 기준으로 놓이며, 다음 페이지 전용 병합 셀 레이아웃은 아직 없다. |

## 저장소 구조

| 경로 | 내용 |
|---|---|
| `crates/ream-core` | 변환 엔진: ZIP/XML 파싱, 스타일·테마 모델, 글꼴, 레이아웃, 서브셋팅, PDF 작성기. |
| `crates/ream-cli` | `ream` CLI 프런트엔드(`convert`, `parse`). |
| `samples/manual` | 수기 `.docx` 픽스처(최상위 및 `latin/`). `src/`에 `zh-sample`의 XML 패키지 소스 포함. |
| `samples/word-ref/manual` | 수기 픽스처의 Word 참조 PDF(Git 추적 대상이라 Word 없이도 일치 검사 가능). |
| `samples/README.md` | 픽스처 색인, 검증 대상 동작과 코퍼스 구성 설명. |
| `samples/corpus` | Apache POI 공개 코퍼스(Git 추적 안 함. `python scripts/fetch-corpus.py`가 `samples/corpus.txt`로부터 받음). |
| `scripts` | `fetch-corpus.py`, `corpus-convert.py`, `paginate-compare.py`, `word-export.ps1`, `cargo.ps1` 도구 모음. |
| `docs/assets` | README에 넣은 SVG 다이어그램과 Word 비교 렌더링 이미지. |
| `docs/i18n` | README 번역본과 정책 문서·변경 이력의 중국어 간체 미러. |
| `.github/workflows` | `ci.yml`: 포맷 검사, Clippy, 릴리스 테스트, 빌드 및 2 MB 바이너리 크기 확인. |

## 기여하기

빌드 설정, 수기 샘플 추가 절차, 코딩 규칙(주석과 CLI 출력은 영어, `unsafe` 금지)과 CI 검사 항목은 [CONTRIBUTING.md](../../CONTRIBUTING.md)에 있다.

보안 문제 신고는 [SECURITY.md](../../SECURITY.md), 커뮤니티 행동 규범은 [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md), 릴리스 및 미릴리스 변경 내역은 [CHANGELOG.md](../../CHANGELOG.md)에 있다.

수기 샘플 각각이 검증하는 동작의 목록은 [samples/README.md](../../samples/README.md)에 정리돼 있다.

## 라이선스

MIT 또는 Apache-2.0 듀얼 라이선스이며 둘 중 하나를 선택할 수 있다. 전문은 다음 파일에 있다: [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
