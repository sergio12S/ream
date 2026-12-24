pub mod container;
pub mod doc;
pub mod font;
pub mod image;
pub mod layout;
pub mod model;
pub mod numbering;
pub mod pdf;
pub mod styles;
pub mod subset;
pub mod theme;

/// Families that carry Han glyphs, so a document naming one needs no fallback face.
fn is_han_family(name: &str) -> bool {
    const HAN: [&str; 24] = [
        "宋体",
        "SimSun",
        "新宋体",
        "NSimSun",
        "黑体",
        "SimHei",
        "楷体",
        "KaiTi",
        "楷体_GB2312",
        "仿宋",
        "FangSong",
        "仿宋_GB2312",
        "等线",
        "DengXian",
        "微软雅黑",
        "Microsoft YaHei",
        "MS Mincho",
        "ＭＳ 明朝",
        "MS Gothic",
        "ＭＳ ゴシック",
        "Yu Mincho",
        "Yu Gothic",
        "Meiryo",
        "Malgun Gothic",
    ];
    HAN.iter().any(|h| name.eq_ignore_ascii_case(h))
}

/// A document whose East Asian language is not Chinese ignores the theme's `Hans` mapping.
fn east_asian_is_chinese(styles: &str) -> bool {
    let tag = "w:eastAsia=\"";
    match styles.find(tag) {
        Some(i) => {
            let rest = &styles[i + tag.len()..];
            match rest.find('"') {
                Some(j) => {
                    let lang = &rest[..j];
                    lang.is_empty() || lang.starts_with("zh")
                }
                None => true,
            }
        }
        None => true,
    }
}
pub mod xml;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use quick_xml::events::Event;

pub use model::*;

pub struct Parsed {
    pub doc: Doc,
    pub styles: styles::StyleTable,
    pub theme: theme::Theme,
    pub media: Vec<image::Media>,
}

/// Collect image relationships from `document.xml.rels` as (relationship id, package path).
struct Rels {
    paths: HashMap<String, String>,
    links: HashMap<String, String>,
    images: Vec<(String, String)>,
}

fn images_from_rels(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut r = xml::reader(xml);
    while let Ok(ev) = r.read_event() {
        let e = match ev {
            Event::Eof => break,
            Event::Empty(e) | Event::Start(e) => e,
            _ => continue,
        };
        if e.local_name().as_ref() != b"Relationship" {
            continue;
        }
        let ty = xml::attr(&e, b"Type").unwrap_or_default();
        let target = xml::attr(&e, b"Target").unwrap_or_default();
        let id = xml::attr(&e, b"Id").unwrap_or_default();
        if !ty.ends_with("/image") || id.is_empty() || target.is_empty() {
            continue;
        }
        let path = match target.strip_prefix('/') {
            Some(rest) => rest.to_string(),
            None => format!("word/{target}"),
        };
        out.push((id, path));
    }
    out
}

fn read_rels(c: &mut container::Container) -> Rels {
    let mut paths: HashMap<String, String> = HashMap::new();
    let mut links: HashMap<String, String> = HashMap::new();
    let mut images: Vec<(String, String)> = Vec::new();
    let rels = match c.read("word/_rels/document.xml.rels") {
        Some(Ok(s)) => s,
        _ => {
            return Rels {
                paths,
                links,
                images,
            }
        }
    };
    images = images_from_rels(&rels);
    let mut r = xml::reader(&rels);
    while let Ok(ev) = r.read_event() {
        let e = match ev {
            Event::Eof => break,
            Event::Empty(e) | Event::Start(e) => e,
            _ => continue,
        };
        if e.local_name().as_ref() != b"Relationship" {
            continue;
        }
        let target = xml::attr(&e, b"Target").unwrap_or_default();
        let id = xml::attr(&e, b"Id").unwrap_or_default();
        if id.is_empty() || target.is_empty() {
            continue;
        }
        // External hyperlink targets are URIs, not package parts.
        let ty = xml::attr(&e, b"Type").unwrap_or_default();
        if ty.ends_with("/hyperlink") {
            links.insert(id, target);
            continue;
        }
        let path = match target.strip_prefix('/') {
            Some(rest) => rest.to_string(),
            None => format!("word/{target}"),
        };
        paths.insert(id.clone(), path.clone());
    }
    Rels {
        paths,
        links,
        images,
    }
}

/// Read image relationships of a header or footer part, append media to the shared list, and return the part id map.
fn part_media(
    c: &mut container::Container,
    part: &str,
    media: &mut Vec<image::Media>,
) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    let base = part.rsplit('/').next().unwrap_or(part);
    let rels = format!("word/_rels/{base}.rels");
    let Some(Ok(xml)) = c.read(&rels) else {
        return map;
    };
    for (id, path) in images_from_rels(&xml) {
        let Some(bytes) = c.read_bytes(&path) else {
            continue;
        };
        let Some(kind) = image::Kind::detect(&bytes) else {
            continue;
        };
        map.insert(id, media.len());
        media.push(image::Media { kind, bytes });
    }
    map
}

fn load_media(
    c: &mut container::Container,
    images: Vec<(String, String)>,
) -> (HashMap<String, usize>, Vec<image::Media>) {
    let mut map = HashMap::new();
    let mut media: Vec<image::Media> = Vec::new();
    for (id, path) in images {
        let Some(bytes) = c.read_bytes(&path) else {
            continue;
        };
        let Some(kind) = image::Kind::detect(&bytes) else {
            continue;
        };
        map.insert(id, media.len());
        media.push(image::Media { kind, bytes });
    }
    (map, media)
}

pub fn parse_file(path: &Path) -> Result<Parsed, String> {
    let mut c = container::Container::open(path).map_err(|e| e.to_string())?;
    let dxml = match c.read("word/document.xml") {
        Some(Ok(s)) => s,
        Some(Err(e)) => return Err(e.to_string()),
        None => return Err("no word/document.xml".to_string()),
    };
    let mut theme = match c.read("word/theme/theme1.xml") {
        Some(Ok(s)) => theme::parse_theme(&s),
        _ => theme::Theme::default(),
    };
    let settings_xml = c.read("word/settings.xml").and_then(|r| r.ok());
    if let Some(x) = &settings_xml {
        let mut r = xml::reader(x);
        while let Ok(ev) = r.read_event() {
            let e = match ev {
                Event::Eof => break,
                Event::Empty(e) | Event::Start(e) => e,
                _ => continue,
            };
            if e.local_name().as_ref() == b"themeFontLang" {
                if let Some(lang) = xml::attr(&e, b"eastAsia") {
                    theme.lang_ea = Some(lang);
                }
            }
        }
    }
    let styles = match c.read("word/styles.xml") {
        Some(Ok(s)) => {
            theme.hans = east_asian_is_chinese(&s);
            styles::parse_styles(&s, &theme)
        }
        _ => styles::StyleTable::default(),
    };
    // Default tab interval: take `defaultTabStop` from `settings.xml`, else 720 twips.
    // `evenAndOddHeaders` lives in the same file, so this pass reads both.
    let (default_tab, even_odd, compat_mode, end_num) = match &settings_xml {
        Some(x) => {
            let mut r = xml::reader(x);
            let mut v = 36.0f32;
            let mut tab_done = false;
            let mut even = false;
            let mut compat = 14u32;
            let mut in_end_pr = false;
            let mut fmt_done = false;
            let mut start_done = false;
            let mut end_num = doc::EndnoteNum::default();
            while let Ok(ev) = r.read_event() {
                let is_start = matches!(ev, Event::Start(_));
                let e = match ev {
                    Event::End(e) if e.local_name().as_ref() == b"endnotePr" => {
                        in_end_pr = false;
                        continue;
                    }
                    Event::Eof => break,
                    Event::Empty(e) | Event::Start(e) => e,
                    _ => continue,
                };
                match e.local_name().as_ref() {
                    b"evenAndOddHeaders" => even = true,
                    b"endnotePr" => {
                        if is_start {
                            in_end_pr = true;
                        }
                    }
                    b"numFmt" if in_end_pr && !fmt_done => {
                        if let Some(f) = xml::attr(&e, b"val") {
                            end_num.fmt = f;
                        }
                        fmt_done = true;
                    }
                    b"numStart" if in_end_pr && !start_done => {
                        if let Some(n) = xml::attr(&e, b"val").and_then(|s| s.parse::<u32>().ok()) {
                            end_num.start = n;
                        }
                        start_done = true;
                    }
                    b"defaultTabStop" if !tab_done => {
                        if let Some(p) = xml::attr(&e, b"val").and_then(|s| s.parse::<f32>().ok()) {
                            v = p / 20.0;
                        }
                        tab_done = true;
                    }
                    b"compatSetting"
                        if xml::attr(&e, b"name").as_deref() == Some("compatibilityMode") =>
                    {
                        if let Some(m) = xml::attr(&e, b"val").and_then(|s| s.parse::<u32>().ok()) {
                            compat = m;
                        }
                    }
                    _ => {}
                }
            }
            (v, even, compat, end_num)
        }
        None => (36.0, false, 14, doc::EndnoteNum::default()),
    };

    let Rels {
        paths: rels_paths,
        links,
        images,
    } = read_rels(&mut c);
    let (media_map, mut media) = load_media(&mut c, images);
    let numbering = match c.read("word/numbering.xml") {
        Some(Ok(s)) => Some(numbering::parse_numbering(&s, &theme)),
        _ => None,
    };
    let mut doc = doc::parse_document_with_endnotes(
        &dxml, &styles, &theme, &media_map, &links, numbering, &end_num,
    );
    doc.default_tab = default_tab;
    doc.note_sep_size = styles
        .base_format()
        .size_hp
        .map(|v| v as f32 / 2.0)
        .unwrap_or(10.0);
    // Footnote text sits in its own part; numbers follow the order of first reference in the body.
    if !doc.note_order.is_empty() {
        if let Some(Ok(fx)) = c.read("word/footnotes.xml") {
            let numbers: HashMap<u32, u32> = doc
                .note_order
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, i as u32 + 1))
                .collect();
            doc.footnotes =
                doc::parse_footnotes(&fx, &styles, &theme, &media_map, &links, &numbers);
        }
    }
    // Document-end endnotes flow after the body with their own numbering sequence.
    if !doc.endnote_order.is_empty() {
        if let Some(Ok(ex)) = c.read("word/endnotes.xml") {
            let (sep, notes) = doc::parse_endnotes(
                &ex,
                &styles,
                &theme,
                &media_map,
                &links,
                &doc.endnote_order,
                &end_num,
            );
            doc.endnote_sep = sep;
            doc.endnotes = notes;
        }
    }

    // Resolve each section header/footer reference once into a part, then map slots to part indices.
    // `titlePg` and `evenAndOddHeaders` decide whether first and even apply; layout picks the slot.
    let mut part_of: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for is_head in [true, false] {
        let refs: Vec<String> = doc
            .sections
            .iter()
            .flat_map(|s| {
                let r = if is_head {
                    &s.header_refs
                } else {
                    &s.footer_refs
                };
                r.iter().map(|(_, id)| id.clone()).collect::<Vec<_>>()
            })
            .collect();
        for rid in refs {
            if part_of.contains_key(&rid) {
                continue;
            }
            let Some(part) = rels_paths.get(&rid).cloned() else {
                continue;
            };
            let Some(Ok(x)) = c.read(&part) else { continue };
            let pmap = part_media(&mut c, &part, &mut media);
            let d = Box::new(doc::parse_document_with_links(
                &x, &styles, &theme, &pmap, &links,
            ));
            let idx = if is_head {
                doc.headers.len()
            } else {
                doc.footers.len()
            };
            if is_head {
                doc.headers.push(d);
            } else {
                doc.footers.push(d);
            }
            part_of.insert(rid, idx);
        }
    }
    for sec in doc.sections.iter_mut() {
        for (kind, rid) in sec.header_refs.iter() {
            let slot = match kind.as_str() {
                "first" => 1,
                "even" => 2,
                _ => 0,
            };
            if let Some(&idx) = part_of.get(rid) {
                if sec.header_slot[slot].is_none() {
                    sec.header_slot[slot] = Some(idx);
                }
            }
        }
        for (kind, rid) in sec.footer_refs.iter() {
            let slot = match kind.as_str() {
                "first" => 1,
                "even" => 2,
                _ => 0,
            };
            if let Some(&idx) = part_of.get(rid) {
                if sec.footer_slot[slot].is_none() {
                    sec.footer_slot[slot] = Some(idx);
                }
            }
        }
    }
    doc.even_odd = even_odd;
    doc.compat_mode = compat_mode;

    Ok(Parsed {
        doc,
        styles,
        theme,
        media,
    })
}

#[derive(Debug, Default, Clone)]
pub struct ConvStats {
    pub pages: usize,
    pub lines: usize,
    pub glyphs: usize,
    pub tables: usize,
    pub skipped_tables: usize,
    pub images: usize,
    pub skipped_images: usize,
    /// Fonts actually loaded, default included.
    pub fonts: usize,
    pub pdf_bytes: usize,
    pub font_bytes: usize,
    pub font_load_ms: f64,
    pub font_scan_ms: f64,
    pub font_read_ms: f64,
    pub font_cover_ms: f64,
    pub subset_ms: f64,
    pub parse_ms: f64,
    pub layout_ms: f64,
    pub write_ms: f64,
}

fn collect_fonts(doc: &Doc, defaults: &Format, out: &mut BTreeSet<String>) {
    let mut take = |f: &Format| {
        if let Some(n) = &f.font_ea {
            out.insert(n.clone());
        }
        if let Some(n) = &f.font_ascii {
            out.insert(n.clone());
        }
    };
    take(defaults);
    for p in doc.paragraphs() {
        for r in &p.runs {
            take(&r.format);
        }
    }
    for t in doc.tables() {
        for row in &t.row_items {
            for cell in &row.cells {
                for p in &cell.paras {
                    for r in &p.runs {
                        take(&r.format);
                    }
                }
            }
        }
    }
    for h in doc.headers.iter().chain(doc.footers.iter()) {
        for p in h.paragraphs() {
            for r in &p.runs {
                take(&r.format);
            }
        }
    }
    for blocks in doc.footnotes.values() {
        for b in blocks {
            let Block::Para(p) = b else { continue };
            for r in &p.runs {
                take(&r.format);
            }
        }
    }
}

fn collect_chars(doc: &Doc, out: &mut BTreeSet<char>) {
    let mut take = |p: &Paragraph| {
        for r in &p.runs {
            out.extend(r.text.chars().filter(|c| !is_layout_mark(*c)));
        }
    };
    for p in doc.paragraphs() {
        take(p);
    }
    for t in doc.tables() {
        for row in &t.row_items {
            for cell in &row.cells {
                for p in &cell.paras {
                    take(p);
                }
            }
        }
    }
    for h in doc.headers.iter().chain(doc.footers.iter()) {
        for p in h.paragraphs() {
            take(p);
        }
    }
    for blocks in doc.footnotes.values() {
        for b in blocks {
            if let Block::Para(p) = b {
                take(p);
            }
        }
    }
}

/// Control and format characters take no glyph; asking a font for them only costs a lookup.
fn is_layout_mark(c: char) -> bool {
    matches!(c,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
        || c.is_control()
}

pub fn convert(
    input: &Path,
    output: &Path,
    font_path: &Path,
    default_pt: f32,
    single_font: bool,
) -> Result<ConvStats, String> {
    let mut st = ConvStats::default();

    let t0 = std::time::Instant::now();
    let parsed = parse_file(input)?;
    st.parse_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let mut names = BTreeSet::new();
    let mut chars = BTreeSet::new();
    if !single_font {
        collect_fonts(&parsed.doc, &parsed.styles.defaults, &mut names);
        collect_chars(&parsed.doc, &mut chars);
        // Han text under faces that cannot draw it lands on the platform Han face, so load one
        // unless the document itself names a Han family.
        if chars.iter().any(|&c| crate::layout::is_cjk(c)) {
            if !names.iter().any(|n| is_han_family(n)) {
                names.insert("宋体".to_string());
            }
            // Preferred platform face for Han glyphs missing from a named CJK font.
            names.insert("Microsoft YaHei".to_string());
        }
    }
    let tf = std::time::Instant::now();
    let mut set = font::FontSet::new(font_path)
        .ok_or_else(|| format!("cannot load font: {}", font_path.display()))?;
    st.font_scan_ms = tf.elapsed().as_secs_f64() * 1000.0;
    let list: Vec<String> = names.iter().cloned().collect();
    let tr = std::time::Instant::now();
    set.prefetch(&list);
    st.font_read_ms = tr.elapsed().as_secs_f64() * 1000.0;

    let tc = std::time::Instant::now();
    if !single_font {
        set.cover(&mut chars);
    }
    st.font_cover_ms = tc.elapsed().as_secs_f64() * 1000.0;

    let mut map = std::collections::HashMap::new();
    for n in &names {
        let slot = set.resolve(n);
        map.insert(n.clone(), slot);
    }
    if !single_font {
        set.prefetch_variants(&list);
        set.finish_font_setup();
    }
    st.fonts = set.len();
    st.font_load_ms = tf.elapsed().as_secs_f64() * 1000.0;

    let t1 = std::time::Instant::now();
    // Bodies can carry `PAGEREF` fields, whose page number follows from the finished layout:
    // lay out once to learn where bookmarks land, then repeat with the numbers in place.
    let empty = std::collections::HashMap::new();
    let (first, first_stats) = layout::layout(&parsed.doc, &set, &map, default_pt, &empty);
    let pages_of: std::collections::HashMap<Box<str>, u32> =
        first.anchors.iter().map(|(n, p)| (n.clone(), *p)).collect();
    let (layout, lstat) = if pages_of.is_empty() {
        (first, first_stats)
    } else {
        layout::layout(&parsed.doc, &set, &map, default_pt, &pages_of)
    };
    st.layout_ms = t1.elapsed().as_secs_f64() * 1000.0;
    st.pages = lstat.pages;
    st.lines = lstat.lines;
    st.glyphs = lstat.glyphs;
    st.tables = lstat.tables;
    st.skipped_tables = lstat.skipped_tables;
    st.images = lstat.images;
    st.skipped_images = lstat.skipped_images;

    let t2 = std::time::Instant::now();
    let mut used: Vec<BTreeSet<u16>> = vec![BTreeSet::new(); set.len()];
    for page in &layout.pages {
        for line in &page.lines {
            for g in &line.glyphs {
                if let Some(u) = used.get_mut(g.slot as usize) {
                    u.insert(g.gid);
                }
            }
        }
    }
    let mut subsets: Vec<pdf::Subset> = Vec::with_capacity(set.len());
    for (k, gids) in used.iter().enumerate() {
        let out = match set.face(k) {
            Some(face) => subset::subset(&face, face.units_per_em(), gids),
            None => (Vec::new(), BTreeMap::new()),
        };
        st.font_bytes += out.0.len();
        subsets.push(out);
    }
    st.subset_ms = t2.elapsed().as_secs_f64() * 1000.0;

    let t3 = std::time::Instant::now();
    st.pdf_bytes = pdf::write_pdf(&layout, &set, &subsets, &parsed.media, output)
        .map_err(|e| e.to_string())?;
    st.write_ms = t3.elapsed().as_secs_f64() * 1000.0;

    Ok(st)
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub paragraphs: usize,
    pub table_paragraphs: usize,
    pub empty_paragraphs: usize,
    pub tables: usize,
    pub rows: usize,
    pub cells: usize,
    pub runs: usize,
    pub chars: usize,
    pub fonts: BTreeSet<String>,
    pub sizes: BTreeSet<u16>,
    pub colors: BTreeSet<u32>,
    pub styles_used: BTreeSet<String>,
}

impl Stats {
    pub fn of(doc: &Doc) -> Stats {
        let mut s = Stats::default();
        for p in doc.paragraphs() {
            s.paragraphs += 1;
            if p.in_table {
                s.table_paragraphs += 1;
            }
            if p.text_len() == 0 {
                s.empty_paragraphs += 1;
            }
            s.chars += p.text_len();
            if let Some(id) = &p.style_id {
                s.styles_used.insert(id.clone());
            }
            for r in &p.runs {
                s.runs += 1;
                if let Some(f) = &r.format.font_ea {
                    s.fonts.insert(f.clone());
                }
                if let Some(f) = &r.format.font_ascii {
                    s.fonts.insert(f.clone());
                }
                if let Some(sz) = r.format.size_hp {
                    s.sizes.insert(sz);
                }
                if let Some(c) = r.format.color {
                    s.colors.insert(c);
                }
            }
        }
        for t in doc.tables() {
            s.tables += 1;
            s.rows += t.rows;
            s.cells += t.cells;
        }
        s
    }

    pub fn merge(&mut self, o: &Stats) {
        self.paragraphs += o.paragraphs;
        self.table_paragraphs += o.table_paragraphs;
        self.empty_paragraphs += o.empty_paragraphs;
        self.tables += o.tables;
        self.rows += o.rows;
        self.cells += o.cells;
        self.runs += o.runs;
        self.chars += o.chars;
        self.fonts.extend(o.fonts.iter().cloned());
        self.sizes.extend(o.sizes.iter().copied());
        self.colors.extend(o.colors.iter().copied());
        self.styles_used.extend(o.styles_used.iter().cloned());
    }
}
