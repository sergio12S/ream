<div align="center">

<img src="../assets/logo.svg" width="112" alt="Ream logo">

# Ream

**Conversão determinística de `.docx` para `.pdf` em um único binário nativo.**

Motor de diagramação em Rust puro, subconjuntador TrueType/CFF e gerador PDF 1.7 — sem Office, LibreOffice ou navegador.

[![CI](https://github.com/tanlei888/ream/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tanlei888/ream/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](../../LICENSE-MIT) [![Binary size](https://img.shields.io/badge/binary-751%20KiB-blue)](#medições) [![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange?logo=rust)](https://www.rust-lang.org/) [![Unsafe code](https://img.shields.io/badge/unsafe-forbidden-success)](../../Cargo.toml)

[English](../../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md) | [한국어](README.ko.md)<br>
[Español](README.es.md) | [Français](README.fr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | **Português (BR)**

[Recursos](#recursos) · [Arquitetura](#arquitetura) · [Início rápido](#início-rápido) · [Medições](#medições) · [Paginação](#modelo-de-paginação) · [Lacunas conhecidas](#lacunas-conhecidas)

</div>

---

O Ream converte `.docx` em PDF 1.7 a partir de um binário de release reduzido de **769,024 B (751 KiB)**. Diagramação, quebra de linha, resolução de fontes, geração de subconjuntos e escrita PDF ficam em `ream-core`, que liga **4 crates diretos** (`zip` apenas com deflate, `quick-xml`, `ttf-parser`, `miniz_oxide`) e `16` crates no total em sua árvore normal de dependências. Todo o workspace impõe `unsafe_code = "forbid"`, e conversões repetidas do mesmo arquivo com as mesmas fontes geram PDFs idênticos byte a byte.

![Word vs Ream on page 1 of zh-10p](../assets/preview-word-vs-ream.png)

À esquerda: PDF de referência exportado pelo Word (`ExportAsFixedFormat`). À direita: binário de release do Ream com resolução de fontes padrão (sem `--font`). As duas páginas têm os mesmos caracteres não vazios, e a contagem de páginas bate nas 14 páginas de `zh-10p`.

## Recursos

| Área | Suporte |
|---|---|
| Estrutura | Várias seções com tamanho, margens e orientação próprios (`sectPr`); `docDefaults` e herança de estilos de parágrafo, caractere e tabela por `basedOn`. |
| Estilo de caracteres | Tamanho, cor, negrito, itálico, sublinhado e tachado em textos latinos, CJK e multiescrita. |
| Tipografia e escritas | Seleção de slot CJK/latino por caractere, `rFonts` e `fontScheme` do `theme1.xml` com fontes de script `themeFontLang`, regras kinsoku de quebra, espaço de 1/4 de em via `autoSpaceDE`/`autoSpaceDN`. |
| Tabelas | Herança de `tblStyle` e do estilo de tabela padrão, `gridSpan`, `vMerge`, `tcBorders` por borda (incluindo `nil`), `tcMar`/`tblCellMar`, sombreamento de célula, `trHeight` (`atLeast`/`exact`), `cantSplit` e repetição de cabeçalho `tblHeader`. |
| Espaçamento e quebras | `w:spacing` `auto`/`atLeast`/`exact`, ajuste à grade `docGrid` (`type="lines"`), controle de viúvas e órfãs, espaço `max(after, before)` entre parágrafos, alinhamento à esquerda/centro/direita/justificado, tabulações e líderes de pontos. |
| Cabeçalhos, rodapés e campos | Cabeçalhos e rodapés padrão, da primeira página e de páginas pares/ímpares (`titlePg`, `evenAndOddHeaders`), notas de rodapé no fim da página de referência e campos `PAGE`, `NUMPAGES` e `PAGEREF`. |
| Imagens | JPEG embutido direto em DCTDecode sem decodificar; PNG de 8 bits não entrelaçado (RGB/RGBA) decodificado e embutido. |
| Saída PDF | PDF 1.7, uma fonte Type0 CID por face embutida com subconjuntos `glyf` (contornos CFF convertidos para quadráticas TrueType) e fluxos FlateDecode. |

**Fora de escopo por decisão de projeto:** macros VBA, pacotes criptografados, renderização literal de controle de alterações, composição matemática OMML, formas flutuantes e quebra de texto ao redor, imagens EMF/WMF/GIF, reordenação bidirecional e conformação complexa de árabe ou escritas indianas.

`w:hyperlink` gera anotações de link URI sobre o retângulo do texto; links de âncora (`w:anchor` e favoritos do sumário) apontam para a página que contém o favorito.

## Arquitetura

A conversão segue um pipeline linear em `ream-core/src`; `lib.rs` orquestra o carregamento das fontes e a diagramação não chama nenhuma API gráfica do sistema operacional.

![Ream conversion pipeline](../assets/architecture.svg)

| Módulo | Responsabilidade |
|---|---|
| `container.rs` · `xml.rs` | Leitura de entradas ZIP via `zip` (apenas recurso deflate) e auxiliares de percurso XML sobre `quick-xml`. |
| `doc.rs` | Análise do corpo, tabelas, cabeçalhos/rodapés e notas em runs, parágrafos, linhas e seções. |
| `styles.rs` · `theme.rs` | Cascata de estilos (cadeias `basedOn`, `docDefaults`, `tblStyle`) e resolução do `fontScheme` do `theme1.xml` por script. |
| `model.rs` | Estruturas de documento em memória compartilhadas pelo parser, motor de diagramação e escritor PDF. |
| `font.rs` | Tabela de aliases, índice sob demanda do diretório de fontes, fallback de `rFonts`, busca por `themeFontLang` e métricas por face (`em_height`, `ascent`, `descender`, `line_gap`). |
| `layout.rs` | Quebra de linha, kinsoku, ajuste à grade, entrelinhas e justificação, paginação, tabelas, notas de rodapé, tabulações, líderes e posição das linhas de base. |
| `subset.rs` | Subconjuntização de `glyf` TrueType e conversão de curvas cúbicas CFF em quadráticas com tolerância de 1/500 de em, emitindo contornos TrueType. |
| `image.rs` · `pdf.rs` | Detecção e decodificação de JPEG/PNG, grafo de objetos PDF 1.7, fluxos de conteúdo, incorporação Type0 CID e anotações de link. |

### Invariantes de projeto

- **Duas passagens condicionais**: a primeira passagem coleta as páginas dos favoritos, e a segunda só roda quando existem referências `PAGEREF`.
- **Ordem de iteração determinística**: nomes de fontes, conjuntos de caracteres e IDs de glifos usados passam por `BTreeSet`/`BTreeMap`; 18/18 amostras manuais geraram o mesmo SHA-256 em duas execuções seguidas.
- **Superfície de dependências pequena**: 4 crates diretos; `zip` com `default-features = false` e apenas `deflate` ativado; `unsafe_code` proibido em todo o workspace.

## Início rápido

### Compilação

Requer Rust stable (edition 2021). Na raiz do repositório:

```sh
cargo build --release
# target/release/ream (.exe on Windows)
```

O perfil de release usa `opt-level="z"`, LTO, `codegen-units=1`, `strip` e `panic="abort"` e produz 769,024 B. `scripts/cargo.ps1` restaura o ambiente rustup e repassa argumentos para shells que não herdam `RUSTUP_HOME`. No Windows, um caminho de projeto com caracteres não ASCII faz o lld falhar na linkagem; aponte `target-dir` para uma pasta ASCII em um `.cargo/config.toml` não rastreado.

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

Os candidatos da plataforma são testados na ordem: DengXian / Microsoft YaHei / SimSun / SimHei no Windows, PingFang / Hiragino Sans GB no macOS e Noto Sans CJK / WenQuanYi no Linux. `parse` imprime contagens de estrutura (parágrafos, tabelas, runs, caracteres, nomes de fonte, tamanhos, cores) sem gravar PDF.

Os dois subcomandos imprimem uma linha de estatísticas com as medidas da saída e os tempos por etapa em milissegundos (uma execução real; a saída de linha única foi quebrada aqui para leitura; medianas em Medições):

```text
$ ream convert samples/manual/zh-10p.docx out.pdf
pages=14 lines=392 glyphs=12572 tables=0 skippedTables=0 images=0 skippedImages=0 fonts=4
  font=69660 bytes pdf=85554 bytes  load=105.3ms(scan=6.1,read=99.2) parse=14.4ms layout=7.4ms
  subset=2.2ms write=22.5ms total=154.5ms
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
| Binário de release reduzido | 769,024 B (751.0 KiB) | Perfil padrão `opt-level="z"` (`cargo build --release`) |
| Dependências crate normais (diretas / total) | 4 / 16 | Contagem de `cargo tree -p ream-core --edges normal` |
| Pico de memória residente (`zh-10p`) | 53.4 MB | Máximo `PeakWorkingSetSize` via `GetProcessMemoryInfo` em 14 execuções, fontes padrão |
| Tempo de relógio do processo (18 amostras manuais) | 57.8–184.4 ms | Mediana de 10 execuções por amostra, incluindo criação e encerramento do processo |
| Razão de bytes `pdf` / `docx` (mediana / total) | 0.48 / 0.60 | 115 documentos do corpus convertidos (maior razão individual: 4.80) |

### Tempos por etapa

| Amostra | Páginas / glifos | Carga (leit.), ms | Parse, ms | Diagram., ms | Subconj., ms | Escrita, ms | Total, ms |
|---|---|---|---|---|---|---|---|
| `zh-10p` | 14 / 12,572 | 106.8 (100.2) | 12.9 | 6.55 | 2.4 | 22.2 | **156.1** |
| `zh-toc` | 7 / 5,600 | 22.9 (16.9) | 3.1 | 2.8 | 0.7 | 5.5 | **39.2** |
| `zh-sections` | 5 / 2,349 | 113.2 (106.3) | 14.3 | 0.95 | 0.4 | 3.4 | **134.7** |
| `zh-table` | 2 / 1,067 | 108.8 (102.5) | 12.6 | 0.9 | 0.8 | 3.6 | **129.5** |
| `zh-sample` | 1 / 898 | 17.1 (10.6) | 0.6 | 0.3 | 2.9 | 9.2 | **33.2** |

Mediana de 10 execuções após 4 de aquecimento no Windows com resolução de fontes padrão (sem `--font`). O carregamento de fontes é dominado pela leitura de coleções TTF/TTC do disco (entre parênteses o tempo líquido de leitura); diagramar as 14 páginas de `zh-10p` leva só 6.55 ms.

### Fidelidade ao Word e corpus

| Conjunto | Resultado |
|---|---|
| Conjunto manual (18 amostras com PDF de referência do Word) | **18/18** contagens de páginas iguais às do Word; sobreposição média por página dos multiconjuntos de caracteres não vazios **99.86%** (17/18 em 100.00 %, `zh-table` em 97.53 %) |
| Corpus público (128 arquivos Apache POI / ClusterFuzz) | **115** convertidos em PDFs válidos (`pdf-fail=0`); **13** arquivos ZIP corrompidos rejeitados ao analisar EOCD/CDFH; **0** pânicos; tempo interno médio de **51.8 ms** (mediana de 3 execuções com cache quente) |
| Subconjunto do corpus com PDF do Word (15 documentos) | **15/15** contagens de páginas iguais às do Word |
| `bug65649` (16 seções, 21 tabelas) | **177** páginas, igual ao Word; título da seção 6 na página 87 (Word: 88) |
| Determinismo da saída (SHA-256 do PDF) | **18/18** idênticos byte a byte em duas execuções consecutivas |

![Detail crops](../assets/detail-crops.png)

### Como reproduzir os números

```sh
cargo build --release
python scripts/paginate-compare.py samples/manual --ref samples/word-ref/manual
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

`paginate-compare.py` compara página a página os multiconjuntos de caracteres não vazios (Sørensen–Dice) com os PDFs rastreados em `samples/word-ref/manual/` e procura o binário em `target/release/ream` a menos que `REAM_EXE` esteja definido. Nesta máquina a resolução padrão de fontes coincide com `--font C:\Windows\Fonts\msyh.ttc` (18/18 páginas, 99.86% de média). O corpus não é rastreado: baixe-o com `python scripts/fetch-corpus.py` e rode `python scripts/corpus-convert.py` (também lê `REAM_EXE`) para reproduzir as linhas do corpus. O que cada amostra testa está em `samples/README.md`.

## Fontes

As fontes são resolvidas caractere por caractere, e não por documento ou por run.

1. **Declaração do documento**: `w:rFonts` do run, herdado pela cadeia `rStyle`/`pStyle` e `docDefaults`, e depois o `fontScheme` do `theme1.xml` (`latin`, `ea` e `<a:font script="Hans|Hant|Jpan|Hang">`).
2. **Idioma de script do tema**: quando `a:ea` está vazio, `<a:font script="...">` é escolhido por `w:themeFontLang` `w:eastAsia` (`ja` → `Jpan`, `ko` → `Hang`, `zh-TW`/`zh-HK`/`zh-MO` → `Hant`, `zh` → `Hans`); `Hans` só é fallback para chinês.
3. **Do nome ao arquivo**: primeiro a tabela de aliases chineses/latinos (`宋体`, `微软雅黑`, `ＭＳ 明朝`, Times, Arial, Calibri…), depois um índice sob demanda dos diretórios do sistema (~6 ms na primeira varredura).
4. **Fallback por cobertura de glifos**: glifos ausentes passam para a fonte secundária e, para hanzi, para Microsoft YaHei e SimSun (`MS Mincho` recorre a `MS Gothic` se ausente); outras escritas carregam fontes sob demanda (hangul, tailandês, devanagari, hebraico, árabe, símbolos).

- Hanzi e letras/dígitos latinos no mesmo run podem usar faces diferentes, contribuindo cada uma com suas métricas; um run de hanzi que só nomeia uma fonte latina é desenhado com a fonte han da plataforma e usa suas métricas para a altura da linha.
- Insere-se um quarto de em de cada lado entre hanzi e caracteres latinos conforme `autoSpaceDE` e `autoSpaceDN`; o parágrafo pode desativar isso.
- O `lineGap` declarado pela fonte fica fora da entrelinha de faces CJK (`base_lh = em_height × 1.298`); faces latinas usam `em_height + line_gap` (cerca de `1.15` em em Times).
- Contornos CFF (Noto CJK no Linux, PingFang no macOS) não têm tabela `glyf`; ao gerar subconjuntos, curvas cúbicas viram quadráticas com tolerância de 1/500 de em, mantendo o subconjunto em TrueType puro e nítido em ampliações grandes.
- Um arquivo de fonte citado por vários nomes é carregado uma vez só; cada face carregada é embutida como uma Type0 CID contendo apenas seus glifos usados.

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
- **Quebras de página**: controle de viúvas e órfãs mantém pelo menos duas linhas de cada lado da quebra. Parágrafos vizinhos na mesma página se separam por `max(prev.after, next.before)`; `before` é descartado quando o parágrafo flui naturalmente para a nova página e `after` adiado zera na quebra.
- **Fluxo de tabelas**: linhas se dividem conforme o espaço restante no rodapé, salvo `cantSplit` ou `exact` `trHeight` (mudam inteiras a menos que sejam mais altas que a página). Linhas iniciais `tblHeader` se repetem em cada página. A entrelinha do `pPr` de `tblStyle` sobrepõe `docDefaults`, salvo se o parágrafo ou seu `pStyle` definir `w:line`.
- **Líderes e linhas de base**: `w:leader="dot"` anda numa grade ancorada na origem da página `x=0` com passo `round(advance × 20) / 20` pt, e cada ponto termina antes do alvo. Em células de tabela, a linha de base fica a `max((font_lh + ascent − descent) / 2, ascent)` abaixo do topo da caixa de linha.

## Lacunas conhecidas

| Área | Estado |
|---|---|
| Posição das seções em `bug65649` | O total de páginas bate com o Word (177), mas o título da seção 6 cai na página 87 em vez da página 88 do Word. |
| Notas de rodapé em tabelas | Chamadas de nota em células não são ligadas à área de notas da página; 5 de 6 notas em `bug65649` caem nas páginas do Word. |
| Posição vertical de tabelas (`zh-table`) | O passo da linha é próximo do Word (18.49 contra 18.48 pt) e a página 1 bate em 98.09 %, mas diferenças acumuladas de ~0.5 pt empurram a linha rotulada `行24` para a página seguinte (média de 97.53 % no documento). |
| Larguras de coluna | Larguras resolvidas de algumas tabelas diferem do Word em 1–10 pt. |
| Linha de base do cabeçalho | Linhas de base de cabeçalho ficam 0.2–2.6 pt abaixo das do Word. |
| Marcas d'água e formas em cabeçalhos | Ignorados em vez de desenhados. |
| Texto bidirecional e conformação complexa | Os caracteres mantêm a ordem do documento; texto em árabe e escrita indiana não é unido nem reordenado. |
| `vMerge` dividido entre páginas | Fatias de `vMerge` atravessando quebra são colocadas pelo espaço restante, sem layout específico de continuação. |

## Estrutura do repositório

| Caminho | Conteúdo |
|---|---|
| `crates/ream-core` | Motor de conversão: leitura ZIP/XML, estilos e temas, resolução de fontes, layout, subsetting e saída PDF. |
| `crates/ream-cli` | Frontend CLI `ream` (`convert`, `parse`). |
| `samples/manual` | Amostras `.docx` manuais (raiz e `latin/`), com fonte XML do pacote `zh-sample` em `src/`. |
| `samples/word-ref/manual` | PDFs de referência do Word para as amostras (versionados para comparar sem Word). |
| `samples/README.md` | Índice das amostras, comportamentos testados e composição do corpus. |
| `samples/corpus` | Corpus público do Apache POI (não versionado; baixado por `python scripts/fetch-corpus.py` de `samples/corpus.txt`). |
| `scripts` | Download e verificação do corpus, comparação de sobreposição, exportação PDF pelo Word e wrapper do `cargo`. |
| `docs/assets` | Diagramas SVG e renderizações de comparação com o Word no README. |
| `docs/i18n` | Traduções do README e versões em chinês simplificado das políticas e do changelog. |
| `.github/workflows` | `ci.yml`: formatação, Clippy, testes em release, build e limite de 2 MB no binário. |

## Contribuir

Leia [CONTRIBUTING.md](../../CONTRIBUTING.md) para configuração de build, como adicionar amostras manuais, regras de código (comentários e CLI em inglês, sem `unsafe`) e CI.

Relatos de segurança seguem [SECURITY.md](../../SECURITY.md), conduta da comunidade segue [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md), e mudanças publicadas ou em andamento estão em [CHANGELOG.md](../../CHANGELOG.md).

O comportamento isolado por cada amostra manual está descrito em [samples/README.md](../../samples/README.md).

## Licença

Licenciado sob MIT ou Apache-2.0, à sua escolha. Textos integrais: [LICENSE-MIT](../../LICENSE-MIT) · [LICENSE-APACHE](../../LICENSE-APACHE)<br>
Copyright (c) 2026 Tan Lei

## Star history

<div align="center">

[![Star history](https://api.star-history.com/svg?repos=tanlei888/ream&type=Date)](https://github.com/tanlei888/ream/stargazers)

</div>
