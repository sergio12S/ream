<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | **한국어** | [Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**단일 바이너리로 `.docx`를 `.pdf`로 결정적으로 변환한다.**

Office도, LibreOffice도, Chromium도, Skia도, Typst도 필요 없다.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#라이선스)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#빌드)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#빌드)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#측정값)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#번역)

[목차](#목차) · [빌드](#빌드) · [사용법](#사용법) · [폰트](#폰트) · [측정값](#측정값) · [알려진 차이](#알려진-차이) · [기여](#기여)

</div>

---

Ream은 단일 정적 바이너리로 `.docx`를 PDF로 렌더링한다. ZIP 읽기, OOXML 파싱, 줄 나눔, TrueType 서브셋 생성, PDF 작성을 모두 내장하므로 호스트에 Office, LibreOffice, Chromium, Skia, Typst를 설치할 필요가 없고 릴리스 바이너리는 2 MB 미만이다.

## 목차

- [범위](#범위)
- [빌드](#빌드)
- [사용법](#사용법)
- [폰트](#폰트)
- [측정값](#측정값)
- [페이지 나눔 규칙](#페이지-나눔-규칙)
- [알려진 차이](#알려진-차이)
- [저장소 구조](#저장소-구조)
- [번역](#번역)
- [기여](#기여)
- [라이선스](#라이선스)
- [스타 기록](#스타-기록)
## 범위

| 입력 | 출력 |
|---|---|
| Word, LibreOffice 또는 다른 OOXML 도구가 만든 `.docx` 패키지 | PDF 1.7, 실제 사용한 서체마다 CID 폰트 하나, 글리프 서브셋 내장 |
| 구역, 표, 머리글/바닥글을 포함한 수백 페이지 문서 | 텍스트, 테두리, 음영, 인라인 이미지, 머리글/바닥글, 페이지 번호 필드 |

설계상 제외: VBA, 암호화 패키지, 변경 내용 표시를 그대로 렌더링, `OMML` 수식의 도형화, 떠 있는 도형과 텍스트 둘러싸기, EMF/WMF/GIF 이미지.

`w:hyperlink` 하이퍼링크는 같은 글자 범위를 덮는 링크 주석으로 출력한다.

## 빌드

```
cargo build --release
```

산출물은 `target/release/ream`(Windows는 `ream.exe`). 릴리스 프로파일은 `opt-level="z"`, LTO, `codegen-units=1`, `strip`, `panic=abort`를 사용하며 크기는 769,024 B.

Rust stable, edition 2021. `scripts/cargo.ps1`은 rustup 위치를 복원하고 인자를 전달한다. 툴체인 환경을 상속하지 않는 셸용이다. Windows에서 프로젝트 경로에 비 ASCII 문자가 있으면 `target-dir`을 ASCII 경로로 지정해야 한다. 그렇지 않으면 lld 링크가 실패한다. 이 설정은 로컬 `.cargo/config.toml`에 두며 추적하지 않는다.

## 사용법

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` 옵션:

| 옵션 | 의미 |
|---|---|
| `--font <path>` | 폰트 파일(`.ttf`, `.ttc`, `.otf`). 기본값은 플랫폼 후보, 그다음 `REAM_FONT` |
| `--size <pt>` | 문서가 크기를 지정하지 않을 때 쓰는 값, 10.5 pt |
| `--single` | 모든 문자를 한 서체로 조판, Word와 글리프 단위 비교용 |

`parse`는 PDF를 쓰지 않고 구조 개수만 보고한다. 두 명령 모두 통계 한 줄을 출력한다: 페이지, 줄, 글리프, 표, 이미지, 폰트, 바이트, 단계별 소요 시간.

## 폰트

폰트 이름은 문서에서 가져온다. 먼저 `styles.xml`의 `rFonts`, 다음 `theme1.xml`의 `fontScheme`(`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). 해석 순서는 중국어 폰트 별칭표(SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri), 이어서 필요할 때 만드는 디렉터리 인덱스이며 콜드 스타트에서 약 6 ms.

- 같은 run 안의 CJK와 라틴 문자가 서로 다른 서체를 쓸 수 있다. 문자마다 분류해 각자의 슬롯에 배치하고, 글리프가 없으면 보조 폰트, 그다음 기본 폰트로 물러난다.
- 선택한 글꼴이 그릴 수 없는 문자는 문자 체계별 시스템 글꼴(한글, 태국어, 데바나가리, 히브리어, 아랍어, 기호)로 실행 시 대체한다. 오른쪽에서 왼쪽으로 쓰는 문자와 필기체는 문서의 문자 순서를 유지하며 재배열이나 형태 결합을 하지 않는다.
- 한자와 라틴 문자·숫자 경계에는 `autoSpaceDE`와 `autoSpaceDN`에 따라 양쪽 0.25 em 간격이 들어가고, 문단별로 끌 수 있다.
- 테마의 `a:ea`가 비어 있으면 동아시아 글꼴 해석은 `w:themeFontLang`의 `w:eastAsia`에 따라 `<a:font script="...">`를 먼저 고른다(`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`). `script="Hans"`는 중국어 폴리백으로만 적용된다. `MS Mincho`가 없으면 지표와 JIS 글리프 범위가 같은 `MS Gothic`으로 대체한다.
- 줄 높이는 어센더와 디센더만으로 정해지고 `lineGap`은 넣지 않는다. 갭을 선언한 글꼴(SimSun, Times)도 높아지지 않는다.
- 라틴 글꼴만 지정한 run의 한자는 플랫폼 한자 글꼴로 그려지고, 줄 높이도 그 글꼴 메트릭으로 정해진다.
- 줄 높이는 첫 문자 폰트의 `(ascender - descender) / upem`에 Word의 여유 상수를 곱한 값.
- CFF 윤곽(Linux의 Noto CJK, macOS의 PingFang)에는 `glyf` 표가 없다. 서브셋 생성은 1/500 em 허용 오차로 3차 곡선을 2차로 바꿔 TrueType으로 출력하므로 72 pt 글리프도 확대 시 매끄럽다.
- 여러 이름이 참조하는 폰트 파일은 한 번만 읽고, 서체마다 Type0 CID 폰트 하나와 그 서브셋을 만든다.

## 측정값

| 항목 | 목표 | 현재 |
|---|---|---|
| 릴리스 바이너리 | ≤ 2 MB | 769,024 B |
| 14 페이지, 12,572 글리프, 폰트 3종 | ≤ 60 ms | 49.0 ms |
| 1 페이지, 291 글리프, 폰트 5종 | — | 34.5 ms |
| 1 페이지, 이미지 2장, 59 글리프 | — | 28.6 ms |
| 머리글/바닥글 포함 2 페이지, 1,110 글리프 | — | 18.4 ms |
| 1 페이지, 머리글 로고, 312 글리프 | — | 16.4 ms |
| 1 페이지, 탭 정지, 344 글리프 | — | 28.1 ms |
| 최대 상주 메모리 | ≤ 30 MB | 23.5 MB |
| 출력, 중국어 14 페이지, 단일 서체 | ≤ 입력의 5배 + 120 KB | 38,160 B → 65,505 B |
| Word에서 낸 PDF와 페이지 수 비교(`--font`로 동일 글꼴 지정) | 일치율 ≥ 90 % | 18/18 페이지 수 일치, 페이지별 비공백 문자 중복률 평균 99.86 %(17/18건 100.00%) |
| 코퍼스, 공개 문서 128건 | — | 115건 변환, 13건은 잘못된 파일로 거부, 평균 55.5 ms |
| 코퍼스 페이지 수(Word 참조 PDF 포함 15건) | — | 15/15 Word와 일치 |

측정은 `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc`(`--single` 없음)으로 하며, 비공백 문자 다중집합을 페이지별로 비교한다(Sørensen–Dice). `--font` 없이 내장 글꼴 해석을 쓸 때도 이 환경에서는 결과가 같다(페이지 수 18/18 일치, 중복률 평균 99.86 %).

소요 시간은 폰트 로딩, 파싱, 배치, 서브셋, 작성을 포함하며 프로세스 생성은 제외한다. 콜드 스타트는 개발 장비에서 50–70 ms로, 대부분 보안 소프트웨어의 바이너리 검사이며 따로 측정한다.

## 페이지 나눔 규칙

줄 높이는 폰트 메트릭과 `w:spacing`으로만 결정된다.

| 규칙 | 값 |
|---|---|
| 단일 | Times 계열 메트릭은 1.1499 em, 한자를 포함한 서체는 1.298 × 메트릭, 모두 글자 크기의 배수 |
| 배수(`auto`) | 단일 줄간격 × 배수 |
| 최소(`atLeast`) | 포인트 값과 단일 줄간격 중 큰 값 |
| 고정(`exact`) | 해당 포인트 값 |

`docGrid`의 `type="lines"`는 줄 높이를 `linePitch`의 정수 배로 올린다. 배수 지정은 두 후보, 배수를 곱한 격자와 배수 후 높이를 올린 값 중에서 Word가 작은 쪽을 쓴다. Word 실측: 18 pt 격자의 11 pt SimSun은 18 pt, 1.5배 27 pt, 2배 36 pt, 15.55 pt 격자의 10.5 pt Microsoft YaHei는 세 배수 모두 두 칸 31.1 pt. `exact`와 `atLeast`는 격자보다 우선한다.

행 높이는 그 행에서 가장 큰 글꼴을 기준으로 정하며, 같은 단락에서도 라틴 문자만 있는 행은 CJK 행보다 낮다. 고아·과부 줄 제어는 단락이 페이지를 넘어갈 때 양쪽에 각각 두 줄 이상을 남긴다.

같은 페이지에 인접한 문단 사이 간격은 합이 아니라 max(앞 문단 after, 뒷 문단 before)로 정해진다. 문단이 자연스럽게 다음 페이지로 넘어가면 앞 여백은 버린다.

표의 행은 페이지 하단의 남은 공간에서 나뉜다. `trHeight`가 `exact`이거나 `cantSplit`이 붙은 행은 행 단위로 다음 페이지로 넘어간다. 다만 행이 한 페이지보다 높으면 나눈다.

표 셀 안의 문단 줄 간격도 동일한 `w:spacing` 규칙을 따른다. `tcBorders`는 `nil`을 포함한 테두리별 너비를 지정하며, 텍스트는 좌우 테두리 안쪽 면 안에서 줄바꿈된다. 여러 행에 걸친 세로 병합(`w:vMerge`)은 그룹 전체의 행 높이를 공유하고 병합된 행 사이의 가로 구분선은 그리지 않는다. 표 스타일의 `pPr`(`tblStyle` 또는 기본 표 스타일) 줄 간격이 `docDefaults`를 덮어쓰며, 문단이나 문단 스타일이 `w:line`을 지정하면 그 값이 우선한다. 점 리더(`w:leader="dot"`)는 페이지 원점에 고정된 격자 위에 놓이며, 간격은 점 글리프 전진폭을 twip으로 반올림한 값이다. 각 점 슬롯은 정렬된 텍스트 시작점 앞에서 끝난다. 표 셀 안에서 각 줄의 기준선은 첫 글자의 ascent 대신 단일 행 글꼴 상자를 수직으로 중앙 정렬한 위치에 놓인다(`(font_lh + ascent - descent) / 2`).

## 알려진 차이

| 영역 | 상태 |
|---|---|
| `bug65649`(구역 16, 표 21) | 총 페이지 수는 Word와 일치(177쪽). 6번째 절 제목은 87쪽에 오고 Word는 88쪽 |
| 표 안 각주 | 셀 안 각주 참조가 아직 페이지 각주 영역에 연결되지 않음. `bug65649` 각주 6건 중 5건은 Word와 같은 쪽 |
| `cantSplit` | 행이 나뉘지 않는다. 코퍼스에 해당 행 5개 |
| 표 세로 위치 | `zh-table`은 행 간격이 Word와 일치하고(18.49 pt 대 18.48 pt) `行1` 기준선이 Word보다 2.64 pt 위에 있지만(288.53 대 291.17), 앞선 행들의 약 0.5 pt 높이 차이가 누적되어 24행이 다음 페이지로 밀려난다(페이지별 문자 중복률 97.53 %) |
| 표 열 너비 | Word 해석 너비와 1–10 pt 차이 |
| 머리글 기준선 | Word보다 0.2–2.6 pt 낮다 |
| 머리글 안의 워터마크, 도형 | 생략 |
| 양방향 텍스트, 복잡한 형태 | 문자는 문서가 준 순서를 유지한다. 아랍어와 인도계 문자는 연결이나 재배열을 하지 않는다 |

## 저장소 구조

| 경로 | 내용 |
|---|---|
| `crates/ream-core` | ZIP 컨테이너, OOXML 파싱, 배치, 서브셋, PDF 작성 |
| `crates/ream-cli` | `ream` 명령줄 프런트엔드 |
| `samples/manual` | 직접 작성한 표본과 Word 참조 PDF |
| `samples/corpus` | 공개 Apache POI 코퍼스. `python scripts/fetch-corpus.py`로 받으며 추적하지 않는다 |
| `scripts` | 회귀, 비교, 진단 스크립트 |
| `docs` | 실현 가능성 기준값, 라운드별 측정, 설계 메모 |
| `docs/i18n` | README 및 정책 문서의 언어별 번역 |
| `docs/evidence` | 측정값이 참조하는 렌더링 이미지 |

## 번역

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## 기여

[CONTRIBUTING.md](../../CONTRIBUTING.md)를 참고한다. 보안 신고는 [SECURITY.md](../../SECURITY.md)를 따른다. 변경 내역은 [CHANGELOG.md](../../CHANGELOG.md).

## 라이선스

MIT OR Apache-2.0, 둘 중 선택. 전문은 `LICENSE-MIT`와 `LICENSE-APACHE`.

## 스타 기록

[![스타 기록](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

