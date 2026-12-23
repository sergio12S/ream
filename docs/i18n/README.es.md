<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Conversión determinista de `.docx` a `.pdf` en un único binario nativo.**

Motor de composición en Rust puro, subconjuntador TrueType/CFF y generador PDF 1.7: sin Office, LibreOffice ni navegador.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#mediciones) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
**Español** | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

[Funciones](#alcance) · [Arquitectura](#arquitectura) · [Inicio rápido](#inicio-rápido) · [Mediciones](#mediciones) · [Paginación](#modelo-de-paginación) · [Limitaciones](#diferencias-conocidas)

</div>

---

Ream convierte `.docx` a PDF 1.7 con un binario de lanzamiento reducido a **769,024 B (751 KiB)**. La composición, los saltos de línea, la resolución de fuentes, la subconjuntación y la escritura PDF residen en `ream-core`, que enlaza **4 crates directos** (`zip` solo con deflate, `quick-xml`, `ttf-parser`, `miniz_oxide`) y `16` en total en su árbol de dependencias normal. El workspace fija `unsafe_code = "forbid"` y conversiones repetidas con el mismo documento y las mismas fuentes producen PDF idénticos byte a byte.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

Izquierda: PDF de referencia exportado por Word (`ExportAsFixedFormat`). Derecha: binario de lanzamiento de Ream con resolución de fuentes predeterminada (sin `--font`). Ambas páginas contienen los mismos caracteres no vacíos; el número de páginas coincide en las 14 páginas de `zh-10p`.

## Alcance

| Área | Soporte |
|---|---|
| Estructura | Varias secciones con tamaño, márgenes y orientación de página propios (`sectPr`); `docDefaults` y herencia de estilos de párrafo, carácter y tabla a lo largo de `basedOn`. |
| Estilo de caracteres | Tamaño, color, negrita, cursiva, subrayado y tachado para texto latino, CJK y de escrituras múltiples. |
| Tipografía y escrituras | Selección por carácter de fuente CJK/latina, `rFonts` y `fontScheme` de `theme1.xml` con fuentes de script `themeFontLang`, reglas kinsoku de salto de línea y espaciado de 1/4 em `autoSpaceDE`/`autoSpaceDN`. |
| Tablas | Herencia de `tblStyle` y estilo de tabla predeterminado, `gridSpan`, `vMerge`, `tcBorders` por borde (incluido `nil`), `tcMar`/`tblCellMar`, sombreado de celda, `trHeight` (`atLeast`/`exact`), `cantSplit` y repetición de filas de encabezado `tblHeader`. |
| Espaciado y saltos | `w:spacing` `auto`/`atLeast`/`exact`, ajuste a retícula `docGrid` (`type="lines"`), control de líneas viudas y huérfanas, separación `max(after, before)` entre párrafos, alineación izquierda/centrada/derecha/justificada, tabulaciones y líderes de puntos. |
| Encabezados, pies y campos | Encabezados y pies predeterminados, de primera página y pares/impares (`titlePg`, `evenAndOddHeaders`), notas al pie al final de la página de referencia y campos `PAGE`, `NUMPAGES` y `PAGEREF`. |
| Imágenes | JPEG incrustado directamente con DCTDecode sin decodificarlo; PNG de 8 bits no entrelazado (RGB/RGBA) decodificado e incrustado. |
| Salida PDF | PDF 1.7, una fuente Type0 CID por cada fuente incrustada con subconjuntos `glyf` (contornos CFF convertidos a curvas cuadráticas TrueType) y flujos FlateDecode. |

**Fuera de alcance por diseño:** macros VBA, paquetes cifrados, renderizado literal de control de cambios, composición matemática OMML, formas flotantes y ajuste de texto, imágenes EMF/WMF/GIF, reordenamiento bidireccional y conformación compleja de escritura árabe o índica.

Los elementos `w:hyperlink` generan anotaciones de enlace URI sobre el rectángulo del texto; los enlaces internos (`w:anchor` y marcadores del índice) apuntan a la página que contiene el marcador.

## Arquitectura

La conversión sigue una canalización lineal en `ream-core/src`; `lib.rs` coordina la carga de fuentes y la fase de composición no llama a ninguna API gráfica del sistema operativo.

![Ream conversion pipeline](../assets/architecture.svg)

| Módulo | Responsabilidad |
|---|---|
| `container.rs` · `xml.rs` | Lectura de entradas ZIP con `zip` (solo la función deflate) y auxiliares de recorrido XML sobre `quick-xml`. |
| `doc.rs` | Parseo del cuerpo, tablas, encabezados/pies y notas al pie a estructuras de runs, párrafos, filas y secciones. |
| `styles.rs` · `theme.rs` | Cascada de estilos (cadenas `basedOn`, `docDefaults`, `tblStyle`) y resolución del esquema de fuentes de `theme1.xml` por script. |
| `model.rs` | Estructuras en memoria compartidas por el parser, el motor de composición y el escritor PDF. |
| `font.rs` | Tabla de alias, índice perezoso del directorio de fuentes, retorno de `rFonts`, consulta por `themeFontLang` y métricas por fuente (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | División de líneas, kinsoku, ajuste a retícula, espaciado y justificación, paginación, tablas, notas al pie, tabulaciones, líderes y líneas base. |
| `subset.rs` | Subconjuntación de `glyf` TrueType y conversión de curvas cúbicas CFF a cuadráticas con tolerancia de 1/500 em, emitiendo contornos TrueType. |
| `image.rs` · `pdf.rs` | Detección y decodificación de JPEG/PNG, grafo de objetos PDF 1.7, flujos de contenido, incrustación Type0 CID y anotaciones de enlace. |

### Invariantes de diseño

- **Doble pasada condicional**: la primera pasada recoge las páginas de los marcadores y la segunda solo se ejecuta si hay referencias `PAGEREF`.
- **Orden de iteración determinista**: nombres de fuentes, conjuntos de caracteres e IDs de glifos usados pasan por `BTreeSet`/`BTreeMap`; 18/18 muestras manuales dieron el mismo SHA-256 en dos ejecuciones consecutivas.
- **Superficie de dependencias pequeña**: 4 crates directos; `zip` con `default-features = false` y solo `deflate` activado; `unsafe_code` prohibido en todo el workspace.

## Inicio rápido

### Compilación

Requiere Rust stable (edition 2021). Desde la raíz del repositorio:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

El perfil de lanzamiento usa `opt-level="z"`, LTO, `codegen-units=1`, `strip` y `panic="abort"`, y produce 769,024 B. `scripts/cargo.ps1` restaura el entorno de rustup y reenvía los argumentos en shells que no heredan `RUSTUP_HOME`. En Windows, una ruta de proyecto con caracteres no ASCII hace fallar el enlazado de lld; defina `target-dir` a una carpeta ASCII en un `.cargo/config.toml` no rastreado.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| Opción | Descripción |
|---|---|
| `--font <path>` | Archivo de fuente base (`.ttf`, `.ttc`, `.otf`). Precedencia: `--font` > variable de entorno `REAM_FONT` > lista de candidatos de la plataforma. |
| `--size <pt>` | Tamaño usado cuando el documento no declara ninguno; por defecto `10.5` pt. |
| `--single` | Usa una sola fuente para todos los caracteres, para comparación glifo a glifo contra Word. |

Los candidatos de plataforma se prueban en orden: DengXian / Microsoft YaHei / SimSun / SimHei en Windows, PingFang / Hiragino Sans GB en macOS y Noto Sans CJK / WenQuanYi en Linux. `parse` imprime recuentos de estructura (párrafos, tablas, runs, caracteres, nombres de fuente, tamaños, colores) sin escribir PDF.

Ambos subcomandos imprimen una línea de estadísticas con métricas de salida y tiempos por etapa en milisegundos (una ejecución real; la salida de una sola línea se ajusta aquí por legibilidad; medianas en Mediciones):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
```

### Uso como biblioteca

`ream-core` expone directamente `convert` y `parse_file`. Pase cualquier ruta válida a un `.ttf`, `.ttc` u `.otf` como `font_path`; las demás fuentes se resuelven desde el documento y los directorios del sistema.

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

## Mediciones

### Binario, memoria y tamaño de salida

| Métrica | Medido | Método |
|---|---|---|
| Binario de lanzamiento | 769,024 B (751.0 KiB) | Perfil estándar `opt-level="z"` (`cargo build --release`) |
| Dependencias crate normales (directas / totales) | 4 / 16 | Recuento de `cargo tree -p ream-core --edges normal` |
| Pico de memoria residente (`zh-10p`) | 53.4 MB | Máximo `PeakWorkingSetSize` con `GetProcessMemoryInfo` en 14 ejecuciones, fuentes por defecto |
| Tiempo de reloj del proceso (18 muestras manuales) | 57.8–184.4 ms | Mediana de 10 ejecuciones por muestra, incluyendo creación y salida del proceso |
| Proporción de bytes `pdf` / `docx` (mediana / total) | 0.48 / 0.60 | 115 documentos del corpus convertidos (proporción máxima por archivo: 4.80) |

### Tiempos por etapa

| Muestra | Páginas / glifos | Carga (lect.), ms | Parseo, ms | Composic., ms | Subconj., ms | Escrit., ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Mediana de 10 ejecuciones tras 4 de calentamiento en Windows con resolución de fuentes por defecto (sin `--font`). La carga de fuentes está dominada por la lectura de colecciones TTF/TTC desde disco (en paréntesis el tiempo neto de lectura); componer las 14 páginas de `zh-10p` lleva solo 6.55 ms.

### Fidelidad respecto a Word y corpus

| Conjunto | Resultado |
|---|---|
| Conjunto manual (18 muestras con PDF de referencia de Word) | **18/18** recuentos de páginas iguales a Word; solapamiento medio por página de multiconjuntos de caracteres no vacíos **99.86%** (17/18 al 100.00 %, `zh-table` al 97.53 %) |
| Corpus público (128 archivos de Apache POI / ClusterFuzz) | **115** convertidos a PDF válidos (`pdf-fail=0`); **13** archivos ZIP dañados rechazados al analizar EOCD/CDFH; **0** pánicos; media interna de **51.8 ms** (mediana de 3 ejecuciones con caché caliente) |
| Subconjunto del corpus con PDF de Word (15 documentos) | **15/15** recuentos de páginas iguales a Word |
| `bug65649` (16 secciones, 21 tablas) | **177** páginas, igual que Word; el encabezado de la sección 6 cae en la página 87 (Word: 88) |
| Determinismo de salida (SHA-256 del PDF) | **18/18** idénticos byte a byte en dos ejecuciones seguidas |

![Detail crops](../assets/detail-crops.png)

### Cómo reproducir las cifras

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` compara página a página los multiconjuntos de caracteres no vacíos (Sørensen–Dice) frente a los PDF rastreados en `samples/word-ref/manual/`, y busca el binario en `target/release/ream` salvo que se defina `REAM_EXE`. En esta máquina la resolución de fuentes predeterminada coincide con `--font C:\Windows\Fonts\msyh.ttc` (18/18 páginas, 99.86% medio). El corpus no se rastrea: descárguelo con `python scripts/fetch-corpus.py` y ejecute `python scripts/corpus-convert.py` (también respeta `REAM_EXE`) para reproducir las filas del corpus. Qué prueba cada muestra se detalla en `samples/README.md`.

## Fuentes

Las fuentes se resuelven carácter a carácter, no por documento ni por bloque de texto.

1. **Declaración del documento**: `w:rFonts` del run, heredado por su cadena `rStyle`/`pStyle` y `docDefaults`, y luego el `fontScheme` de `theme1.xml` (`latin`, `ea` y `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Idioma de script del tema**: cuando `a:ea` está vacío, se elige `<a:font script="...">` según `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` solo se usa como retorno para chino.
3. **De nombre a archivo**: primero la tabla de alias chinos/latinos (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri, …) y después un índice perezoso de los directorios del sistema (~6 ms en el primer barrido).
4. **Retorno por cobertura de glifos**: los glifos ausentes pasan a la fuente secundaria, y para hanzi a Microsoft YaHei y SimSun (`MS Mincho` recurre a `MS Gothic` si no está instalada); otros sistemas de escritura cargan fuentes bajo demanda (hangul, tailandés, devanagari, hebreo, árabe, símbolos).

- Los hanzi y las letras/dígitos latinos del mismo run pueden usar fuentes distintas y aportar sus propias métricas; un run de hanzi que solo nombra una fuente latina dibuja los hanzi con la fuente CJK de la plataforma y usa sus métricas para la altura de línea.
- Se inserta un cuarto de em a ambos lados entre hanzi y caracteres latinos según `autoSpaceDE` y `autoSpaceDN`; cada párrafo puede desactivarlo.
- El `lineGap` no entra en la altura de línea de las fuentes CJK (`base_lh = em_height × 1.298`); las fuentes latinas usan `em_height + line_gap` (~`1.15` em en Times).
- Los contornos CFF (Noto CJK en Linux, PingFang en macOS) no tienen tabla `glyf`; al subconjuntar, las curvas cúbicas se convierten en cuadráticas con tolerancia de 1/500 em para que el subconjunto siga siendo TrueType puro.
- Un archivo de fuente referenciado con varios nombres se carga una sola vez; cada fuente se incrusta como una Type0 CID que contiene solo los glifos usados.

## Modelo de paginación

La altura de línea se calcula solo a partir de las métricas de la fuente y `w:spacing`, sin depender de una superficie gráfica.

| Regla | Fórmula |
|---|---|
| Simple (`auto` 1.0) | `base_lh` por fuente: caras CJK `1.298 × (ascender − descender) / upem`, caras latinas `(ascender − descender + lineGap) / upem` |
| Múltiple (`auto` factor `m`) | `min(snap(f) × m, snap(f × m))` donde `f = base_lh × size` (equivale a `f × m` sin `docGrid`) |
| Al menos (`atLeast`) | `max(puntos, línea simple)` en pt; ignora `docGrid` |
| Exacto (`exact`) | `puntos` en pt; ignora `docGrid` |

- **Fuente más alta de la línea**: la altura natural toma el mayor `size × base_lh` entre los glifos de la línea, por lo que las líneas solo latinas dentro de un párrafo CJK son más bajas. Los párrafos vacíos toman el tamaño de la marca de párrafo (`w:pPr/w:rPr`).
- **`docGrid` (`type="lines"`)**: `snap` redondea al siguiente `linePitch` entero. Con retícula de 18 pt y SimSun de 11 pt, interlineado simple, 1.5 y doble avanzan 18, 27 y 36 pt; Microsoft YaHei de 10.5 pt en retícula de 15.55 pt ocupa dos pasos (31.1 pt) en los tres casos. Un `docGrid` con `linePitch` pero sin `w:type` no ajusta.
- **Saltos de página**: el control de viudas y huérfanas mantiene al menos dos líneas a cada lado del salto. Entre párrafos contiguos de la misma página se aplica `max(prev.after, next.before)`; `before` se descarta al pasar de forma natural a la página siguiente y el `after` diferido se reinicia en el salto.
- **Flujo de tablas**: las filas se dividen según el espacio restante salvo `cantSplit` o `exact` `trHeight` (se mueven enteras salvo que superen una página). Las filas iniciales `tblHeader` se repiten en cada página. El interlineado del `pPr` de `tblStyle` anula `docDefaults`, salvo que el párrafo o su `pStyle` fijen `w:line`.
- **Líderes y líneas base**: `w:leader="dot"` usa una retícula anclada en el origen de página `x=0` con paso `round(advance × 20) / 20` pt, situando cada punto de modo que termine antes del destino. En celdas de tabla, la línea base cae a `max((font_lh + ascent − descent) / 2, ascent)` bajo el borde superior de la caja de línea.

## Diferencias conocidas

| Área | Estado |
|---|---|
| Ubicación de secciones en `bug65649` | El total de páginas coincide con Word (177), pero el encabezado de la sección 6 queda en la página 87 en lugar de la 88 de Word. |
| Notas al pie dentro de tablas | Las referencias a notas dentro de celdas no se adjuntan al área de notas al pie de la página; 5 de 6 notas de `bug65649` coinciden con Word. |
| Posición vertical de tablas (`zh-table`) | El paso de línea es próximo a Word (18.49 frente a 18.48 pt) y la página 1 coincide al 98.09 %, pero diferencias acumuladas de ~0.5 pt empujan la fila etiquetada `行24` a la página siguiente (media global del 97.53 %). |
| Anchuras de columna | Algunas anchuras resueltas difieren de Word entre 1 y 10 pt. |
| Línea base de encabezado | Las líneas base de encabezado quedan 0.2–2.6 pt por debajo de Word. |
| Marcas de agua y formas en encabezados | Se omiten en lugar de dibujarse. |
| Texto bidireccional y conformación compleja | Los caracteres conservan el orden del documento; el texto árabe e índico no se une ni se reordena. |
| `vMerge` dividido entre páginas | Las porciones de `vMerge` entre páginas se colocan según el espacio restante, sin un diseño específico de continuación. |

## Estructura del repositorio

| Ruta | Contenido |
|---|---|
| `crates/ream-core` | Motor de conversión: análisis ZIP/XML, modelo de estilos y tema, fuentes, maquetación, subconjuntos y escritor PDF. |
| `crates/ream-cli` | Interfaz CLI de `ream` (`convert`, `parse`). |
| `samples/manual` | Muestras `.docx` manuales (raíz y `latin/`), con el origen XML de `zh-sample` en `src/`. |
| `samples/word-ref/manual` | PDF de referencia de Word para las muestras (versionados para comparar sin Word). |
| `samples/README.md` | Índice de muestras, comportamientos comprobados y composición del corpus. |
| `samples/corpus` | Corpus público de Apache POI (sin versionar; se descarga con `python scripts/fetch-corpus.py` desde `samples/corpus.txt`). |
| `scripts` | Descarga y verificación del corpus, comparación de solapamiento, exportación PDF desde Word y wrapper de `cargo`. |
| `docs/assets` | Diagramas SVG e imágenes comparativas con Word incluidas en el README. |
| `docs/i18n` | Traducciones del README y copias en chino simplificado de políticas y cambios. |
| `.github/workflows` | `ci.yml`: formato, Clippy, pruebas en release, compilación y límite de 2 MB del binario. |

## Contribuir

Consulte [CONTRIBUTING.md](../../CONTRIBUTING.md) para la compilación, cómo añadir muestras manuales, reglas de código (comentarios y CLI en inglés, sin `unsafe`) y CI.

Los reportes de seguridad siguen [SECURITY.md](../../SECURITY.md), la conducta de la comunidad sigue [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md) y los cambios publicados o pendientes se listan en [CHANGELOG.md](../../CHANGELOG.md).

El comportamiento aislado por cada muestra manual está en [samples/README.md](../../samples/README.md).

## Licencia

Distribuido bajo doble licencia MIT o Apache-2.0, a elección del usuario. Textos completos: [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
