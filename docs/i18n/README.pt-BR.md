<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Conversão determinística de `.docx` para `.pdf` em um único binário nativo.**

Motor de diagramação em Rust puro, subconjuntador TrueType/CFF e gerador PDF 1.7 — sem Office, LibreOffice ou navegador.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-828.5%20KiB-blue)](#medições) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | **Português (BR)**

[Recursos](#recursos) · [Arquitetura](#arquitetura) · [Início rápido](#início-rápido) · [Medições](#medições) · [Paginação](#modelo-de-paginação) · [Lacunas conhecidas](#lacunas-conhecidas)

</div>

---

O Ream converte `.docx` em PDF 1.7 a partir de um único binário reduzido de **848,384 B (828.5 KiB)**. Leitura do contêiner, cascata de estilos, resolução de fontes, layout, subsetting e gravação PDF ficam em `ream-core`, que usa **4 crates diretos** (`zip` apenas com `deflate`, `quick-xml`, `ttf-parser` e `miniz_oxide`; 16 crates externos na árvore normal de dependências). Com `unsafe_code = "forbid"` em todo o workspace e iteração ordenada (`BTreeSet`/`BTreeMap`), conversões repetidas da mesma entrada com as mesmas fontes geram PDFs byte a byte idênticos.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

À esquerda: PDF de referência exportado pelo Word (`ExportAsFixedFormat`). À direita: binário de release do Ream com resolução de fontes padrão (sem `--font`). As duas páginas têm os mesmos caracteres não vazios, e a contagem de páginas bate nas 14 páginas de `zh-10p`.

## Recursos

| Área | Suporte |
|---|---|
| Estrutura | Várias seções com tamanho, margens e orientação próprios (`sectPr`); `docDefaults` e herança de estilos de parágrafo, caractere e tabela por `basedOn`. |
| Estilo de caracteres | Tamanho, `w:color` (`auto` interrompe a herança de cor do estilo), negrito, itálico, `w:caps`, sublinhado e tachado em runs latinos, CJK e multiescrita. A cor é emitida no preenchimento dos glifos, no contorno do negrito sintético e nas linhas decorativas; usa faces reais de negrito/itálico quando disponíveis e contorno e cisalhamento PDF quando ausentes. |
| Tipografia e escritas | Seleção de slot CJK/latino por caractere, `rFonts` e `fontScheme` do `theme1.xml` com fontes de script `themeFontLang`, regras kinsoku de quebra, espaço de 1/4 de em via `autoSpaceDE`/`autoSpaceDN`. |
| Tabelas | Cascata de espaçamento `pPr` do estilo de tabela, formatação condicional de caracteres e sombreamento de célula de `tblStylePr` conforme `tblLook` (`wholeTable`, bandas de linhas/colunas, primeira/última linha e coluna, células de canto), `gridSpan`, `vMerge`, `tcBorders` por borda incluindo `nil`, `tcMar`/`tblCellMar`, `trHeight` (`atLeast`/`exact`), `cantSplit` e repetição de cabeçalho `tblHeader`. A posição de `tblInd` da tabela segue `compatibilityMode` de `settings.xml` (deslocamento da borda no modo 15 ou superior, do texto da primeira célula até o modo 14), com alinhamento horizontal `w:tblPr/w:jc` (`left`, `center`, `right`). |
| Listas e numeração | Níveis `abstractNum`/`num` de `word/numbering.xml`, mesclagem `lvlOverride`, modelos de rótulo `w:numPr`, recuos e separadores `suff`; formatos `decimal`, `decimalZero`, `Letter` maiúsc./minúsc., `Roman` maiúsc./minúsc. e `ordinal`. |
| Espaçamento e quebras | `w:spacing` `auto`/`atLeast`/`exact`, encaixe em `docGrid` (`type="lines"`), controle de viúvas e órfãs, quebras `w:keepNext` e `w:keepLines`, `max(after, before)` entre parágrafos adjacentes na página, alinhamento à esquerda/centralizado/à direita/justificado, tabulações e líderes de pontos. |
| Cabeçalhos, rodapés e campos | Cabeçalhos e rodapés padrão, da primeira página e de páginas pares/ímpares (`titlePg`, `evenAndOddHeaders`), notas de rodapé no fim da página de referência e campos `PAGE`, `NUMPAGES` e `PAGEREF`. |
| Imagens | JPEG embutido direto em DCTDecode sem decodificar; PNG de 8 bits não entrelaçado (RGB/RGBA) decodificado e embutido. |
| Saída PDF | PDF 1.7 com fluxos FlateDecode, um subconjunto Type0 CID por face que desenha glifos (contornos `glyf` e CFF convertido para curvas quadráticas TrueType) com nome `BaseFont` PostScript e prefixo de subconjunto de 6 letras, além de anotações de links URI e de âncora. |

**Fora de escopo por decisão de projeto:** macros VBA, pacotes criptografados, renderização literal de controle de alterações, composição matemática OMML, formas flutuantes e quebra de texto ao redor, imagens EMF/WMF/GIF, reordenação bidirecional e conformação complexa de árabe ou escritas indianas.

`w:hyperlink` gera anotações de link URI sobre o retângulo do texto; links de âncora (`w:anchor` e favoritos do sumário) apontam para a página que contém o favorito.

## Arquitetura

A conversão segue um pipeline linear em `ream-core/src`; `lib.rs` orquestra o carregamento das fontes e a diagramação não chama nenhuma API gráfica do sistema operacional.

![Ream conversion pipeline](../assets/architecture.svg)

| Módulo | Responsabilidade |
|---|---|
| `container.rs` · `xml.rs` | Leitura de entradas ZIP via `zip` (apenas recurso deflate) e auxiliares de percurso XML sobre `quick-xml`. |
| `doc.rs` | Análise do corpo, tabelas, cabeçalhos/rodapés e notas em runs, parágrafos, linhas e seções. |
| `styles.rs` · `theme.rs` | Cascata de estilos (cadeias `basedOn`, `docDefaults`, `pPr`/`rPr` de `tblStyle` e camadas condicionais `tblStylePr`) e resolução do esquema de fontes `theme1.xml` por sistema de escrita. |
| `model.rs` | Estruturas de documento em memória compartilhadas pelo parser, motor de diagramação e escritor PDF. |
| `numbering.rs` | Numeração de listas a partir de `word/numbering.xml`: busca de nível, mesclagem `lvlOverride`, estado dos contadores, modelos de rótulo, formatos numéricos e recuos de parágrafo. |
| `font.rs` | Tabela de aliases, índice sob demanda do diretório de fontes, fallback de `rFonts`, busca por `themeFontLang` e métricas por face (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Quebra de linha, kinsoku, ajuste à grade, entrelinhas e justificação, paginação, tabelas, notas de rodapé, tabulações, líderes e posição das linhas de base. |
| `subset.rs` | Subconjuntização de `glyf` TrueType e conversão de curvas cúbicas CFF em quadráticas com tolerância de 1/500 de em, emitindo contornos TrueType. |
| `image.rs` · `pdf.rs` | Detecção e decodificação de JPEG/PNG, grafo de objetos PDF 1.7, fluxos de conteúdo, incorporação Type0 CID e anotações de link. |

### Invariantes de projeto

- **Duas passagens condicionais**: a primeira passagem coleta as páginas dos favoritos, e a segunda só roda quando existem referências `PAGEREF`.
- **Ordem de iteração determinística**: nomes de fontes, conjuntos de caracteres e IDs de glifos usados passam por `BTreeSet`/`BTreeMap`; 18/18 amostras manuais geraram o mesmo SHA-256 em duas execuções seguidas.
- **Superfície de dependências pequena e auditável**: 4 crates diretos, `zip` com `default-features = false` e só `deflate`, `unsafe_code` proibido em todo o workspace.

## Início rápido

### Compilação

Requer Rust stable (edition 2021). Na raiz do repositório:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

O perfil de release define `opt-level="z"`, LTO, `codegen-units=1`, `strip` e `panic="abort"`. No Windows, caminhos de projeto com caracteres não ASCII quebram a linkagem do lld; configure `target-dir` para um diretório ASCII num `.cargo/config.toml` não versionado.

### CLI

```sh
ream convert input.docx output.pdf
ream parse input.docx
ream --help
ream --version
```

| Opção | Significado |
|---|---|
| `--font <path>` | Arquivo de fonte base (`.ttf`, `.ttc`, `.otf`). Precedência: `--font` > variável de ambiente `REAM_FONT` > lista de candidatos da plataforma. |
| `--size <pt>` | Tamanho usado quando o documento não declara nenhum; padrão `10.5` pt. |
| `--single` | Usa uma única fonte para todos os caracteres, para comparação glifo a glifo com o Word. |

Os arquivos candidatos da plataforma são verificados nesta ordem: DengXian / Microsoft YaHei / SimSun / SimHei no Windows, PingFang / Hiragino Sans GB / Arial Unicode no macOS e Noto Sans CJK / WenQuanYi Micro Hei / WenQuanYi Zen Hei no Linux. `parse` imprime contagens estruturais (parágrafos, tabelas, runs, caracteres, nomes de fontes, tamanhos, cores) sem gravar PDF.

Exemplo de saída de uma única execução (cada comando imprime uma linha com contagens e tempos por etapa em ms; quebrada abaixo para leitura, os tempos variam entre execuções e as medianas estão em Medições):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=10
  font=91444 bytes pdf=92223 bytes  load=181.2ms(scan=6.3,read=117.1) parse=9.9ms layout=41.7ms
  subset=4.2ms write=22.6ms total=265.5ms
```

### Uso como biblioteca

`ream-core` expõe diretamente `convert` e `parse_file`. Passe um caminho válido para qualquer `.ttf`, `.ttc` ou `.otf` em `font_path`; as demais fontes são resolvidas a partir do documento e dos diretórios do sistema.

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

## Medições

### Binário, memória e tamanho de saída

| Métrica | Medido | Método |
|---|---|---|
| Binário de release reduzido | 848,384 B (828.5 KiB) | `cargo build --release` no Windows x86_64 (`opt-level="z"`, LTO, `strip`) |
| Crates normais diretos / externos | 4 / 16 | `cargo tree -p ream-core --edges normal` (excluindo o próprio `ream-core`) |
| Pico de memória residente (`zh-10p`) | 145.9 MB | Máximo de `PeakWorkingSetSize` ao longo de 4 execuções de aquecimento e 10 medidas em `zh-10p`, fontes padrão; inclui faces bold/itálico pré-carregadas |
| Tempo de relógio do processo (18 amostras manuais) | 195.3–264.5 ms | Mediana do tempo real de processo por amostra em 10 execuções após 4 de aquecimento, incluindo criação e saída do processo |
| Razão de bytes `pdf` / `docx` (mediana / total) | 0.47 / 0.63 | Razão de bytes `pdf/docx` sobre os 115 arquivos válidos do corpus (mediana e total); razão máxima por arquivo 4.80 |

### Tempos por etapa

| Amostra | Páginas / glifos | Carga (leit.), ms | Parse, ms | Diagram., ms | Subconj., ms | Escrita, ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 173.8 (112.8) | 9.4 | 10.7 | 3 | 23.1 | **232.4** |
| `zh-toc` | 7 / 5,600 | 165.1 (17.2) | 3.2 | 3.3 | 0.7 | 5.3 | **184.3** |
| `zh-sections` | 5 / 2,349 | 175.5 (116.2) | 9.2 | 0.95 | 0.5 | 2.6 | **195.9** |
| `zh-table` | 2 / 1,067 | 170.8 (112.1) | 9.2 | 1 | 0.85 | 3.5 | **192.2** |
| `zh-sample` | 1 / 898 | 156.4 (10.0) | 0.6 | 0.45 | 2.95 | 9.8 | **174.9** |

Mediana de 10 execuções medidas após 4 de aquecimento no Windows com resolução padrão de fontes (sem `--font`). O carregamento das fontes domina o tempo: `load` inclui a leitura do índice de fontes e dos arquivos de face, e os parênteses mostram só a leitura de disco. O layout puro do `zh-10p` (14 páginas) leva 10.7 ms. `total` é o tempo total do motor e inclui também a cobertura de fontes e a resolução de slots de caracteres não listados em colunas próprias.

### Fidelidade ao Word e corpus

| Conjunto | Resultado |
|---|---|
| Conjunto manual (18 amostras com PDF de referência do Word) | 18/18 contagens de páginas iguais às do Word; sobreposição média por página de caracteres não brancos **100.00%** (18/18 documentos com 100.00% em todas as páginas) |
| Corpus público (128 arquivos Apache POI / ClusterFuzz) | **115** convertidos para PDFs válidos (`pdf-fail=0`, zero pânicos); **13** arquivos ClusterFuzz malformados rejeitados na análise de EOCD/CDFH do ZIP; **162.1 ms** de tempo médio de motor por arquivo |
| Subconjunto do corpus com PDF do Word (15 documentos) | **15/15** contagens de páginas iguais às do Word; sobreposição média de caracteres por documento **99.08%** (`55966` fica em 90.98% devido à forma como a interface do Word desenha o segundo controle `w:showingPlcHdr`; ver Known gaps) |
| `bug65649` (15 `sectPr`, 21 tabelas) | **177/177** páginas; `ЛОКАЛЬНАЯ СМЕТА № 1–5` começam nas páginas exatas do Word (22, 35, 53, 70, 78) e a n.º 6 começa na página 87 (Word: 88); sobreposição média por página **95.28%** |
| Determinismo da saída (SHA-256 do PDF) | **18/18** com o mesmo SHA-256 em duas execuções consecutivas com fontes padrão |

![Detail crops](../assets/detail-crops.png)

### Como reproduzir os números

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release --all
cargo build --release
target/release/ream convert samples/manual/zh-10p.docx out.pdf
```

Compile com `cargo build --release` e execute `target/release/ream` (`target/release/ream.exe` no Windows). A sobreposição de caracteres é o coeficiente de Sørensen–Dice entre os multiconjuntos de caracteres não brancos extraídos de cada página do PDF do Ream e da página correspondente dos PDFs de referência do Word versionados em `samples/word-ref/manual/`. A paridade de páginas exige contagem igual nas 18 amostras com referência (`zh-scripts.docx` não tem PDF de referência porque shaping complexo de árabe e escritas indiás está fora do escopo). Os tempos são medianas de 10 execuções após 4 de aquecimento do binário de release. O corpus público não versionado está listado em `samples/corpus.txt` (nomes de `apache/poi` `test-data/document`, branch `trunk`, baixáveis para `samples/corpus/`); os 15 PDFs locais de referência do Word em `samples/word-ref/corpus/` são opcionais. O comportamento de cada amostra está em `samples/README.md`.

## Fontes

As fontes são resolvidas caractere por caractere, e não por documento ou por run.

1. **Declaração do documento**: `w:rFonts` do run, herdado pela cadeia `rStyle`/`pStyle` e `docDefaults`, e depois o `fontScheme` do `theme1.xml` (`latin`, `ea` e `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Idioma de script do tema**: quando `a:ea` está vazio, `<a:font script="...">` é escolhido por `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` só é fallback para chinês.
3. **Do nome ao arquivo e às variantes**: aliases chineses e latinos (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri…) mapeiam primeiro para nomes-base de arquivo, e um índice de diretório construído sob demanda varre as pastas de fontes do sistema. Os arquivos bold, itálico e bold-itálico (nomes `bd`/`b`/`bold`, `i`/`it`/`italic`, `bi`/`z`/`bolditalic`, verificados por flags OS/2 e head) são pré-carregados junto com as faces base.
4. **Cobertura de glifos e fallback por escrita**: caracteres ausentes da face escolhida caem para a fonte secundária, depois para as fontes Han da plataforma (Microsoft YaHei e SimSun no Windows) e então para fontes por escrita carregadas sob demanda (hangul, tailandês, devanágari, hebraico, árabe, símbolos). Sem `msmincho.ttc`, `MS Mincho` usa MS Gothic apenas como árbitro de cobertura: kanji cobertos são desenhados com contornos serif de SimSun, enquanto hanzi simplificados fora do repertório do MS Gothic vão direto para Microsoft YaHei.

- Hanzi e letras/dígitos latinos no mesmo run podem usar faces diferentes, contribuindo cada uma com suas métricas; um run de hanzi que só nomeia uma fonte latina é desenhado com a fonte han da plataforma e usa suas métricas para a altura da linha.
- Insere-se um quarto de em de cada lado entre hanzi e caracteres latinos conforme `autoSpaceDE` e `autoSpaceDN`; o parágrafo pode desativar isso.
- O `lineGap` declarado pela fonte fica fora da entrelinha de faces CJK (`base_lh = em_height × 1.298`); faces latinas usam `em_height + line_gap` (cerca de `1.15` em em Times).
- Contornos CFF (Noto CJK no Linux, PingFang no macOS) não têm tabela `glyf`; ao gerar subconjuntos, curvas cúbicas viram quadráticas com tolerância de 1/500 de em, mantendo o subconjunto em TrueType puro e nítido em ampliações grandes.
- Contornos reais bold, itálico e bold-itálico avançam pelas próprias métricas e sem flags sintéticas. Uma face sem variante real recai em preenchimento mais contorno PDF (`2 Tr`, largura de linha `size/35` pt) para negrito e cisalhamento de matriz de texto de 0.21 para itálico. Dicionários de fonte só são emitidos para faces que desenharam glifos, com nome `BaseFont` PostScript e prefixo determinístico de subconjunto de 6 letras.

## Modelo de paginação

A altura da linha depende apenas das métricas da fonte e de `w:spacing`, sem depender de superfície gráfica.

| Regra | Fórmula |
|---|---|
| Simples (`auto` 1.0) | `base_lh` por face: faces CJK `1.298 × (ascender − descender) / upem`, faces latinas `(ascender − descender + lineGap) / upem` |
| Múltipla (`auto` fator `m`) | `min(snap(f) × m, snap(f × m))` com `f = base_lh × size` (equivale a `f × m` sem `docGrid`) |
| Mínima (`atLeast`) | `max(pontos, linha simples)` em pt; sobrepõe `docGrid` |
| Exata (`exact`) | `pontos` em pt; sobrepõe `docGrid` |

- **Fonte mais alta da linha**: a altura natural da linha pega o maior `size × base_lh` entre seus glifos, logo linhas só latinas num parágrafo CJK ficam mais baixas. Parágrafos vazios pegam o tamanho da marca de parágrafo (`w:pPr/w:rPr`).
- **`docGrid` (`type="lines"`)**: `snap` arredonda para cima até o próximo múltiplo inteiro de `linePitch`. Numa grade de 18 pt com SimSun de 11 pt, simples, 1.5 e duplo avançam 18, 27 e 36 pt; Microsoft YaHei de 10.5 pt numa grade de 15.55 pt ocupa dois passos (31.1 pt) nos três fatores. Um `docGrid` com `linePitch` mas sem `w:type` não prende à grade.
- **Quebras de página**: o controle de viúvas e órfãs mantém pelo menos duas linhas de cada lado da quebra. `w:keepLines` move o parágrafo que cabe numa página inteiro para a página seguinte; `w:keepNext` une a última linha do parágrafo à primeira do bloco seguinte, com previsão de quebra de cadeia quando o próximo parágrafo, por suas próprias regras de `keepNext` ou viúvas, não colocaria nenhuma linha na página atual (verificação par a par evita que documentos com `keepNext` em quase todos os parágrafos se esvaziem em cascata). Na mesma página, parágrafos adjacentes se separam por `max(prev.after, next.before)`.
- **Fluxo de tabelas**: sem `cantSplit` ou `trHeight` `exact`, as linhas dividem-se no fim da página em fronteiras de linhas inteiras dentro do espaço restante após o preenchimento superior/inferior da célula (a linha inteira vai para a página seguinte, salvo se for mais alta que uma página). Se o primeiro trecho de uma linha na página não comportar pelo menos uma linha em cada célula que ainda tem linhas, o trecho inteiro passa para a página seguinte em vez de cortar a primeira faixa de linhas; se uma linha for mais alta que toda a área de texto, ainda assim avança uma linha por célula pendente a cada passagem para que a paginação sempre termine. As primeiras linhas `tblHeader` repetem-se em cada página. `before`/`after` e espaçamento entre linhas do `pPr` do estilo de tabela substituem `docDefaults`, salvo se o parágrafo ou seu `pStyle` declarar a mesma propriedade, e o `after` do último parágrafo da célula soma-se à altura da linha.
- **Tabulações e linhas de base**: `w:leader="dot"` coloca pontos em uma grade ancorada na origem da página `x=0` com passo `round(advance × 20) / 20` pt, posicionando cada ponto que termina antes do alvo. Fora de `docGrid`, o espaçamento `auto` coloca a linha de base a `ascent + (font_lh − ascent − descent) / 2` abaixo do topo da caixa de linha, de modo que o espaçamento múltiplo extra fica suspenso abaixo da linha de base; sob `docGrid` (`type="lines"`) a caixa em fica centralizada na altura de linha ajustada. As linhas de base das células de tabela ficam a `max((font_lh + ascent − descent) / 2, ascent)` abaixo do topo da caixa de linha.

## Lacunas conhecidas

| Área | Estado |
|---|---|
| Posição das seções em `bug65649` | O total de páginas corresponde ao Word (177 páginas) e as seções 1–5 começam nas páginas do Word (22, 35, 53, 70, 78), mas a seção 6 (`ЛОКАЛЬНАЯ СМЕТА № 6`) começa na página 87 em vez da página 88 do Word (sobreposição média por página 95.28%). |
| Notas de rodapé em tabelas | Referências de notas de rodapé dentro de células de tabela não entram na área de notas de rodapé da página. |
| Controles de conteúdo com texto de espaço reservado (`w:sdt`) | Controles com `w:showingPlcHdr` desenham seus runs `sdtContent` armazenados. Em `55966`, a exportação PDF da interface do Word repete o texto do primeiro controle dentro do segundo (que contém `<w:br/>` e não tem o estilo `PlaceholderText`) e omite a quebra de linha em vez de desenhar a segunda linha armazenada (correspondência de 1/1 página, sobreposição de 90.98%). |
| Larguras de coluna | Em tabelas manuais de largura fixa (`zh-table`, `zh-table2`), as bordas verticais ficam a menos de 0.15 pt do Word; o posicionamento de `tblInd` por modo de compatibilidade e `w:jc` deixa as bordas de `bug65649` página 100 a 0.18–0.33 pt do Word e as bordas externas de tabelas centralizadas a até 0.12 pt. O ajuste automático ao conteúdo (`tblLayout="auto"`) não é modelado: as colunas vêm de `tblGrid` e `tcW`, ou de uma divisão igual de `tblW` (ou da largura do corpo) sem `tblGrid`. |
| Linha de base do rodapé | Nas amostras de referência com cabeçalho e rodapé, as linhas de base dos rodapés diferem do Word em 0.64–0.83 pt (diferença de y a partir do topo da página, Ream menos Word: `zh-header` +0.64 pt, `zh-sections` +0.81 pt, `zh-first-even` −0.78 pt); as de `zh-toc` diferem em 0.08–0.16 pt. |
| Marcas d'água e formas em cabeçalhos | Ignorados em vez de desenhados. |
| Texto bidirecional e conformação complexa | Os caracteres mantêm a ordem do documento; texto em árabe e escrita indiana não é unido nem reordenado. |
| `vMerge` dividido entre páginas | Fatias de `vMerge` atravessando quebra são colocadas pelo espaço restante, sem layout específico de continuação. |
| Início do corpo abaixo de cabeçalhos baixos | Quando `pgMar.top` de uma seção cai dentro da extensão vertical do cabeçalho, o Word empurra a primeira linha do corpo para baixo do cabeçalho, enquanto o Ream começa em `pgMar.top` (`zh-sections` página 3, `pgMar.top` 40 pt, linha de base do cabeçalho 49.20 pt: primeira linha de base do corpo no Word 67.22 pt, no Ream 53.18 pt). |

## Contribuir

Configuração de build, regeneração de amostras, regras de código (comentários e saída CLI em inglês, sem `unsafe`) e verificações de CI estão em [CONTRIBUTING.md](../../CONTRIBUTING.md).

Relatos de segurança seguem [SECURITY.md](../../SECURITY.md), conduta da comunidade segue [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md), e mudanças publicadas e não publicadas estão listadas em [CHANGELOG.md](../../CHANGELOG.md).

O comportamento isolado por cada amostra manual `.docx` está descrito em [samples/README.md](../../samples/README.md).

## Licença

Licenciado sob MIT ou Apache-2.0, à sua escolha. Textos integrais: [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
