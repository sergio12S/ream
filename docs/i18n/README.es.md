<div align="center">

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | **Español** | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [Português (BR)](README.pt-BR.md)

# Ream

**Conversión determinista de `.docx` a `.pdf` en un único binario.**

Sin Office. Sin LibreOffice. Sin Chromium. Sin Skia. Sin Typst.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#licencia)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-dea584.svg)](https://doc.rust-lang.org/edition-guide/rust-2021/)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#compilación)
[![Runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen.svg)](#compilación)
[![Binary](https://img.shields.io/badge/binary-751%20KB-success.svg)](#mediciones)
[![Translations](https://img.shields.io/badge/translations-10-blueviolet.svg)](#traducciones)

[Índice](#índice) · [Compilación](#compilación) · [Uso](#uso) · [Fuentes](#fuentes) · [Mediciones](#mediciones) · [Diferencias conocidas](#diferencias-conocidas) · [Contribuir](#contribuir)

</div>

---

Ream renderiza `.docx` a PDF con un único binario estático. Incluye su propio lector de ZIP, analizador OOXML, divisor de líneas, subsetter de TrueType y escritor de PDF, de modo que el equipo no necesita Office, LibreOffice, Chromium, Skia ni Typst, y el binario de publicación permanece por debajo de 2 MB.

## Índice

- [Alcance](#alcance)
- [Compilación](#compilación)
- [Uso](#uso)
- [Fuentes](#fuentes)
- [Mediciones](#mediciones)
- [Modelo de paginación](#modelo-de-paginación)
- [Diferencias conocidas](#diferencias-conocidas)
- [Estructura del repositorio](#estructura-del-repositorio)
- [Traducciones](#traducciones)
- [Contribuir](#contribuir)
- [Licencia](#licencia)
- [Historial de estrellas](#historial-de-estrellas)
## Alcance

| Entrada | Salida |
|---|---|
| Paquetes `.docx` creados por Word, LibreOffice u otras herramientas OOXML | PDF 1.7, un CID font por cada estilo tipográfico usado, con subconjuntos de glifos incrustados |
| Documentos de hasta cientos de páginas con secciones, tablas, encabezados y pies | Texto, bordes, sombreado, imágenes en línea, encabezados y pies, campos de número de página |

Fuera de alcance por diseño: VBA, paquetes cifrados, marcas de revisión tal como aparecen, fórmulas `OMML` como gráfico, formas flotantes y ajuste de texto, imágenes EMF/WMF/GIF.

Los hipervínculos de `w:hyperlink` salen como anotaciones de enlace sobre el mismo rectángulo que el texto. Los enlaces con ancla (`w:anchor`) abren la página donde está el marcador.

## Compilación

```
cargo build --release
```

El binario queda en `target/release/ream` (`ream.exe` en Windows). El perfil release usa `opt-level="z"`, LTO, `codegen-units=1`, `strip` y `panic=abort`; el tamaño resultante es 769.024 B.

Rust stable, edition 2021. `scripts/cargo.ps1` restaura la ubicación de rustup y reenvía sus argumentos, para shells que no heredan el entorno del toolchain. En Windows, si la ruta del proyecto contiene caracteres no ASCII, hay que redirigir `target-dir` a una ruta ASCII o lld falla al enlazar; ese ajuste vive en un `.cargo/config.toml` local y no se versiona.

## Uso

```
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

`convert` acepta:

| Opción | Significado |
|---|---|
| `--font <path>` | Archivo de fuente (`.ttf`, `.ttc`, `.otf`). Por defecto usa los candidatos de la plataforma y luego `REAM_FONT` |
| `--size <pt>` | Tamaño usado cuando el documento no declara ninguno; 10,5 pt |
| `--single` | Una sola fuente para todos los caracteres, para comparar glifo a glifo contra Word |

`parse` informa recuentos de estructura sin escribir PDF. Ambos comandos imprimen una línea de estadísticas: páginas, líneas, glifos, tablas, imágenes, fuentes, bytes y tiempos por etapa.

## Fuentes

Los nombres de fuente provienen del documento: `rFonts` en `styles.xml` y luego el `fontScheme` de `theme1.xml` (`latin`, `ea`, `script="Hans"`, `"Hant"`, `"Jpan"`, `"Hang"`). El orden de resolución es la tabla de alias chinos (SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, Times, Arial, Calibri) y después un índice de directorios construido bajo demanda, que cuesta unos 6 ms en arranque en frío.

- Los caracteres CJK y latinos de un mismo run pueden usar estilos distintos: cada carácter se clasifica y ocupa su propia ranura, retrocediendo a la fuente secundaria y luego a la predeterminada cuando falta un glifo.
- Los caracteres que ninguna fuente elegida puede dibujar pasan a familias del sistema por escritura (hangul, tailandés, devanagari, hebreo, árabe, símbolos), cargadas a demanda. Las escrituras de derecha a izquierda y cursivas conservan el orden de caracteres del documento: nada se reordena ni se conforma.
- El texto han y las letras o dígitos latinos quedan separados por un cuarto de em a cada lado, según `autoSpaceDE` y `autoSpaceDN`; cada párrafo puede desactivarlo.
- Cuando `a:ea` del tema está vacío, la resolución de Asia oriental elige primero `<a:font script="...">` según `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `script="Hans"` solo queda como reserva para el chino. Si falta `MS Mincho`, se recurre a `MS Gothic`, con las mismas métricas y cobertura JIS.
- El `lineGap` de la fuente no entra en la altura: Word usa solo ascender y descender, así que una fuente que declara un gap (SimSun, Times) no crece.
- El texto han de un run que solo nombra una fuente latina se dibuja con la fuente han de la plataforma, y sus métricas fijan la altura.
- La altura de línea es `(ascender - descender) / upem` de la fuente del primer carácter, multiplicada por la constante de holgura de Word.
- Los contornos CFF (Noto CJK en Linux, PingFang en macOS) no tienen tabla `glyf`. El subsetter convierte curvas cúbicas en cuadráticas con tolerancia de 1/500 em y emite TrueType, así que un glifo de 72 pt sigue siendo suave al ampliarlo.
- Un archivo de fuente referenciado por varios nombres se carga una vez; cada estilo tipográfico se convierte en un CID font Type0 con su propio subconjunto.

## Mediciones

| Elemento | Objetivo | Actual |
|---|---|---|
| Binario de publicación | ≤ 2 MB | 769.024 B |
| 14 páginas, 12.572 glifos, 3 fuentes | ≤ 60 ms | 49,0 ms |
| 1 página, 291 glifos, 5 fuentes | — | 34,5 ms |
| 1 página, dos imágenes, 59 glifos | — | 28,6 ms |
| 2 páginas con encabezado y pie, 1.110 glifos | — | 18,4 ms |
| 1 página, logo en el encabezado, 312 glifos | — | 16,4 ms |
| 1 página, tabulaciones, 344 glifos | — | 28,1 ms |
| Memoria residente máxima | ≤ 30 MB | 23,5 MB |
| Salida, 14 páginas en chino, un estilo | ≤ 5× la entrada + 120 KB | 65.505 B desde 38.160 B |
| Recuento de páginas frente a Word (misma fuente con `--font`) | ≥ 90 % de coincidencia | 18/18 páginas coinciden; solapamiento medio de caracteres por página del 99,86 % (17/18 al 100,00 %) |
| Corpus, 128 documentos públicos | — | 115 convertidos, 13 rechazados por malformados, 55,5 ms de media |
| Número de páginas del corpus (15 documentos con PDF de referencia de Word) | — | 15/15 coinciden con Word |

Medido con `python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual --font C:\Windows\Fonts\msyh.ttc` (sin `--single`), comparando multiconjuntos de caracteres no blancos página a página (Sørensen–Dice). Sin `--font` (resolución integrada de fuentes) los resultados en esta máquina son idénticos: 18/18 páginas y 99,86 % de solapamiento medio.

Los tiempos cubren carga de fuentes, análisis, composición, subsetting y escritura, sin creación de proceso. El arranque en frío mide 50–70 ms en la máquina de desarrollo, dominado por el escaneo de seguridad del binario, y se informa aparte.

## Modelo de paginación

La altura de línea depende solo de las métricas de la fuente y de `w:spacing`.

| Regla | Valor |
|---|---|
| Sencillo | 1,1499 em para métricas tipo Times, 1,298 × métricas CJK, multiplicado por el tamaño de fuente |
| Múltiple (`auto`) | espaciado sencillo × factor |
| Mínimo (`atLeast`) | el mayor entre el valor en puntos y el espaciado sencillo |
| Exacto (`exact`) | el valor en puntos |

`docGrid` con `type="lines"` redondea la línea al siguiente múltiplo entero de `linePitch`. Un interlineado múltiplo queda entre dos candidatos, la cuadrícula multiplicada por el factor y la altura escalada redondeada hacia arriba, y Word se queda con el menor. Medido contra Word: 11 pt de SimSun en 18 pt avanza 18 pt, 27 pt con 1,5 y 36 pt con doble; 10,5 pt de Microsoft YaHei en 15,55 pt ocupa dos cuadrículas con cualquiera de los tres factores. `exact` y `atLeast` anulan la cuadrícula.

Cada línea toma la altura de la fuente más grande que contiene, así que una línea solo latina es más baja que una línea CJK del mismo párrafo. El control de viudas y huérfanas mantiene dos líneas del párrafo a cada lado de un salto de página.

Los párrafos contiguos en la misma página se separan por max(después del anterior, antes del siguiente) en vez de su suma; el espacio anterior se descarta cuando el párrafo pasa de forma natural a una página nueva.

Las filas de tabla se dividen en el pie de página según el espacio restante; las filas con `trHeight` `exact` o con `cantSplit` se mueven enteras, salvo que la fila sea más alta que la página.

Dentro de las celdas, el interlineado sigue las mismas reglas de `w:spacing`. `tcBorders` fija anchos por borde, incluido `nil`, y el texto se ajusta dentro de las caras internas de los bordes izquierdo y derecho. Las fusiones verticales de varias filas (`w:vMerge`) comparten las alturas de fila del grupo y omiten las líneas horizontales internas entre las filas fusionadas. El `pPr` del estilo de tabla (`tblStyle` o estilo de tabla predeterminado) sobrepone su interlineado al de `docDefaults`, salvo que el párrafo o su estilo de párrafo definan `w:line`. Los puntos guía (`w:leader="dot"`) se sitúan en una cuadrícula anclada al origen de página con paso igual al avance del punto redondeado a twips; cada casilla termina antes del texto alineado. En las celdas de tabla, la línea base de cada línea centra verticalmente la caja de fuente a espacio simple (`(font_lh + ascent - descent) / 2`) en lugar de tomar el ascenso del primer carácter.

## Diferencias conocidas

| Área | Estado |
|---|---|
| `bug65649` (16 secciones, 21 tablas) | el número de páginas coincide con Word (177); el título de la sección 6 queda en la página 87 en lugar de la 88 de Word |
| Notas al pie dentro de tablas | las referencias de nota al pie en celdas no se unen aún al área de notas de la página; 5 de 6 en `bug65649` coinciden en página con Word |
| `cantSplit` | las filas quedan enteras; el corpus contiene 5 filas de este tipo |
| Posición vertical de tabla | El paso de fila en `zh-table` coincide con Word (18,49 frente a 18,48 pt) y la línea base de `行1` queda 2,64 pt por encima de Word (288,53 frente a 291,17), pero diferencias de ~0,5 pt de altura en filas previas empujan la fila 24 a la página siguiente (97,53 % de solapamiento por página) |
| Ancho de columnas de tabla | 1–10 pt de diferencia con los anchos resueltos por Word |
| Línea base del encabezado | 0,2–2,6 pt por debajo de la de Word |
| Marcas de agua y formas en encabezados | omitidas |
| Texto bidireccional, conformado complejo | los caracteres conservan el orden del documento; el árabe y las escrituras índicas no se unen ni se reordenan |

## Estructura del repositorio

| Ruta | Contenido |
|---|---|
| `crates/ream-core` | Contenedor ZIP, análisis OOXML, composición, subsetting, escritura de PDF |
| `crates/ream-cli` | Frontal de línea de comandos `ream` |
| `samples/manual` | Muestras escritas a mano con PDF de referencia de Word |
| `samples/corpus` | Corpus público de Apache POI, obtenido con `python scripts/fetch-corpus.py`, no versionado |
| `scripts` | Scripts de regresión, comparación y diagnóstico |
| `docs` | Línea base de viabilidad, mediciones por ronda, notas de diseño |
| `docs/i18n` | Traducciones del README y de los documentos de política, un archivo por idioma |
| `docs/evidence` | Imágenes renderizadas a las que remiten las mediciones |

## Traducciones

[English](README.md) · [简体中文](docs/i18n/README.zh-CN.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [Русский](docs/i18n/README.ru.md) · [Português (BR)](docs/i18n/README.pt-BR.md)

## Contribuir

Consulta [CONTRIBUTING.md](../../CONTRIBUTING.md). Los informes de seguridad siguen [SECURITY.md](../../SECURITY.md). Los cambios se listan en [CHANGELOG.md](../../CHANGELOG.md).

## Licencia

MIT OR Apache-2.0, a elección. Textos completos en `LICENSE-MIT` y `LICENSE-APACHE`.

## Historial de estrellas

[![Historial de estrellas](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://star-history.com/#tanlei888/ream&Date)

