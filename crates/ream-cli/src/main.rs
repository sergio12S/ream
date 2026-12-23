use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ream_core::Stats;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
usage:
  ream parse <file.docx>...
  ream convert <input.docx> <output.pdf> [--font <path>] [--size <pt>] [--single]
  ream --help | --version

options:
  --font <path>  Font file, ttf, ttc or otf. When omitted, platform candidates are
                 tried and REAM_FONT is honoured
  --size <pt>    Size used when the document declares none; defaults to 10.5
  --single       Use one font for every character, for glyph-level comparison with Word";

const DEFAULT_PT: f32 = 10.5;

/// Default font candidates in per-platform order of common East Asian fonts. Layout
/// picks fonts per character slot, so candidates only need Han and Latin coverage.
const FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simsun.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("parse") => parse_cmd(&args[1..]),
        Some("convert") => convert_cmd(&args[1..]),
        Some("-h") | Some("--help") if args.len() == 1 => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("-V") | Some("--version") if args.len() == 1 => {
            println!("ream {VERSION}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Font precedence: `--font`, then `REAM_FONT`, then platform candidates.
fn resolve_font(explicit: Option<&str>) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        let path = Path::new(p);
        return if path.is_file() {
            Ok(path.to_path_buf())
        } else {
            Err(format!("font file not found: {p}"))
        };
    }
    if let Some(v) = std::env::var_os("REAM_FONT") {
        let path = PathBuf::from(v);
        return if path.is_file() {
            Ok(path)
        } else {
            Err(format!(
                "REAM_FONT points at a missing file: {}",
                path.display()
            ))
        };
    }
    FONT_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .ok_or_else(|| {
            "no usable font found: pass --font <ttf|ttc|otf> or set REAM_FONT".to_string()
        })
}

fn help_requested(args: &[String]) -> bool {
    args.iter().any(|a| a == "-h" || a == "--help")
}

fn parse_cmd(files: &[String]) -> ExitCode {
    if help_requested(files) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if files.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }

    let mut total = Stats::default();
    let mut failures = 0usize;
    let mut elapsed = std::time::Duration::ZERO;

    for f in files {
        let t0 = std::time::Instant::now();
        match ream_core::parse_file(Path::new(f)) {
            Ok(parsed) => {
                let st = Stats::of(&parsed.doc);
                let name = Path::new(f)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                println!(
                    "{:<40} paras={:<5} tblParas={:<4} tbl={:<3} rows={:<4} cells={:<4} runs={:<5} chars={:<6} fonts={:<2} sizes={:<2} colors={:<2} pg={:.0}x{:.0}",
                    name,
                    st.paragraphs,
                    st.table_paragraphs,
                    st.tables,
                    st.rows,
                    st.cells,
                    st.runs,
                    st.chars,
                    st.fonts.len(),
                    st.sizes.len(),
                    st.colors.len(),
                    parsed.doc.page.width,
                    parsed.doc.page.height
                );
                total.merge(&st);
            }
            Err(e) => {
                failures += 1;
                println!("{:<40} ERR {}", f, e);
            }
        }
        elapsed += t0.elapsed();
    }

    let ok = files.len() - failures;
    println!(
        "\nfiles={} ok={} fail={}  paras={} chars={} tbl={} rows={} cells={} runs={}",
        files.len(),
        ok,
        failures,
        total.paragraphs,
        total.chars,
        total.tables,
        total.rows,
        total.cells,
        total.runs
    );
    println!(
        "distinct: fonts={:?} sizes={:?} colors={} styles={}",
        total.fonts,
        total.sizes,
        total.colors.len(),
        total.styles_used.len()
    );
    println!("elapsed={:.0} ms", elapsed.as_secs_f64() * 1000.0);

    if failures > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn convert_cmd(args: &[String]) -> ExitCode {
    if help_requested(args) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let mut positional = Vec::new();
    let mut font: Option<String> = None;
    let mut size = DEFAULT_PT;
    let mut single = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--font" => {
                i += 1;
                if i < args.len() {
                    font = Some(args[i].clone());
                }
            }
            "--size" => {
                i += 1;
                if i < args.len() {
                    if let Ok(v) = args[i].parse::<f32>() {
                        size = v;
                    }
                }
            }
            "--single" => single = true,
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    if positional.len() != 2 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let font = match resolve_font(font.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("convert: {e}");
            return ExitCode::from(1);
        }
    };

    let t0 = std::time::Instant::now();
    match ream_core::convert(
        Path::new(&positional[0]),
        Path::new(&positional[1]),
        &font,
        size,
        single,
    ) {
        Ok(st) => {
            println!(
                "pages={} lines={} glyphs={} tables={} skippedTables={} images={} skippedImages={} fonts={} font={} bytes pdf={} bytes  load={:.1}ms(scan={:.1},read={:.1}) parse={:.1}ms layout={:.1}ms subset={:.1}ms write={:.1}ms total={:.1}ms",
                st.pages,
                st.lines,
                st.glyphs,
                st.tables,
                st.skipped_tables,
                st.images,
                st.skipped_images,
                st.fonts,
                st.font_bytes,
                st.pdf_bytes,
                st.font_load_ms,
                st.font_scan_ms,
                st.font_read_ms,
                st.parse_ms,
                st.layout_ms,
                st.subset_ms,
                st.write_ms,
                t0.elapsed().as_secs_f64() * 1000.0
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("convert: {}", e);
            ExitCode::from(1)
        }
    }
}
