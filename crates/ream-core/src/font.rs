use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ttf_parser::Face;

/// Font files larger than this are read per call instead of held for the process lifetime.
const MAX_CACHED_FONT_BYTES: u64 = 256 * 1024 * 1024;

type SharedBytes = Arc<OnceLock<Option<Arc<[u8]>>>>;

fn font_byte_cache() -> &'static Mutex<HashMap<PathBuf, SharedBytes>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, SharedBytes>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn byte_slot(path: &Path) -> Option<SharedBytes> {
    let cache = font_byte_cache();
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = guard.get(path) {
        return Some(slot.clone());
    }
    // Oversized files are read per call rather than retained for the process lifetime.
    let oversize = std::fs::metadata(path)
        .map(|m| m.len() > MAX_CACHED_FONT_BYTES)
        .unwrap_or(false);
    if oversize {
        return None;
    }
    let slot: SharedBytes = Arc::new(OnceLock::new());
    guard.insert(path.to_path_buf(), slot.clone());
    Some(slot)
}

/// Return a font buffer already loaded into the process cache without blocking or touching disk.
fn peek_font_arc(path: &Path) -> Option<Arc<[u8]>> {
    let cache = font_byte_cache();
    let slot = {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(path).cloned()
    }?;
    slot.get().and_then(|b| b.clone())
}

/// Read a font file once per process into a shared buffer; concurrent misses on one path share one read.
fn read_font_arc(path: &Path) -> Option<Arc<[u8]>> {
    let Some(slot) = byte_slot(path) else {
        let data = std::fs::read(path).ok()?;
        return Some(Arc::from(data));
    };
    slot.get_or_init(|| std::fs::read(path).ok().map(Arc::from))
        .clone()
}

/// A font file plus the sub-font index inside a TTC.
pub struct Slot {
    pub data: Arc<[u8]>,
    pub index: u32,
    /// Normalized file stem, used to locate bold and italic siblings.
    pub stem: String,
    /// File path and sub-font index; deduplicates one file referenced by several names.
    pub key: String,
}

/// Resolve font names to files; slot 0 is always the default font.
pub struct FontSet {
    slots: Vec<Slot>,
    by_name: HashMap<String, usize>,
    /// Maps `(base slot, bold, italic)` to a verified sibling face when one exists on disk.
    styled: HashMap<(usize, bool, bool), usize>,
    /// SimSun slot standing in for MS Mincho outlines when `msmincho` is absent on the machine.
    msmincho_sub: Option<usize>,
    /// MS Gothic slot used only for JIS character coverage checks on a substituted MS Mincho.
    msmincho_cov: Option<usize>,
    /// Font directories. A file-name hit comes first; only a miss builds the directory index.
    dirs: Vec<PathBuf>,
}

/// Map from Chinese font names to font file stems. The third field is the index inside a TTC.
const ALIASES: &[(&str, &str, u32)] = &[
    ("宋体", "simsun", 0),
    ("新宋体", "simsun", 1),
    ("中易宋体", "simsun", 0),
    ("黑体", "simhei", 0),
    ("中易黑体", "simhei", 0),
    ("楷体", "simkai", 0),
    ("楷体_gb2312", "simkai", 0),
    ("仿宋", "simfang", 0),
    ("仿宋_gb2312", "simfang", 0),
    ("微软雅黑", "msyh", 0),
    ("微软雅黑light", "msyhl", 0),
    ("等线", "deng", 0),
    ("等线light", "dengl", 0),
    ("华文细黑", "stxihei", 0),
    ("华文中宋", "stzhongs", 0),
    ("方正舒体", "fzstk", 0),
    ("方正姚体", "fzytk", 0),
    ("simhei", "simhei", 0),
    ("simsun", "simsun", 0),
    ("kaiti", "simkai", 0),
    ("fangsong", "simfang", 0),
    ("simkai", "simkai", 0),
    ("simfang", "simfang", 0),
    ("microsoftyahei", "msyh", 0),
    ("dengxian", "deng", 0),
    ("stxihei", "stxihei", 0),
    ("stzhongs", "stzhongs", 0),
    ("timesnewroman", "times", 0),
    ("arial", "arial", 0),
    ("calibri", "calibri", 0),
    ("cambria", "cambria", 0),
    ("__ream_native_math__", "cambria", 1),
    ("georgia", "georgia", 0),
    ("verdana", "verdana", 0),
    ("tahoma", "tahoma", 0),
    ("consolas", "consola", 0),
    ("segoeui", "segoeui", 0),
    ("couriernew", "cour", 0),
    ("msmincho", "msmincho", 0),
    ("ＭＳ 明朝", "msmincho", 0),
    ("msgothic", "msgothic", 0),
    ("ＭＳ ゴシック", "msgothic", 0),
    ("Segoe UI Symbol", "seguisym", 0),
    ("Symbol", "symbol", 0),
    ("Wingdings", "wingding", 0),
    ("Wingdings 2", "wingdng2", 0),
    ("Wingdings 3", "wingdng3", 0),
];

/// Windows legacy symbol cmaps are not Unicode cmaps. Use their glyph index
/// only for an explicitly named legacy symbol run, retaining the Unicode
/// text independently for PDF ToUnicode and selection.
pub(crate) fn symbol_cmap_gid(face: &Face<'_>, code: char) -> Option<ttf_parser::GlyphId> {
    face.tables().cmap?.subtables.into_iter().find_map(|s| {
        if s.platform_id == ttf_parser::PlatformId::Windows && s.encoding_id == 0 {
            s.glyph_index(code as u32).filter(|g| g.0 != 0)
        } else {
            None
        }
    })
}

/// Script faces that Word prefers over the run's secondary East Asian face when the primary face
/// lacks the glyph: symbol/dingbat code points use the platform symbol face (Segoe UI Symbol on
/// Windows) and Thai text uses Leelawadee UI, matching Word's script fallback table.
pub(crate) fn script_fallback_stems(c: char) -> &'static [&'static str] {
    match c as u32 {
        0x2600..=0x27BF => &["seguisym", "notosanssymbols"],
        0x0E00..=0x0E7F => &["leelawui", "leelawad", "thonburi", "notosanthai"],
        _ => &[],
    }
}

/// Families tried in order for characters no loaded face covers, script by script. Windows,
/// macOS and Linux names share one list; a name that resolves to no file is skipped.
const FALLBACKS: &[&str] = &[
    "malgun",
    "applesdgothicneo",
    "notosanskr",
    "leelawui",
    "leelawad",
    "thonburi",
    "notosanthai",
    "nirmala",
    "kohinoor",
    "notosansdevanagari",
    "segoeui",
    "seguivar",
    "notosansarabic",
    "notosanshebrew",
    "micross",
    "tahoma",
    "seguisym",
    "notosanssymbols",
    "arialuni",
    "arialunicode",
    "notosans",
];

/// Normalize a font name: drop spaces, hyphens, underscores and quotes, then lower-case.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_' | '\'' | '"'))
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Alternatives for common Latin document fonts absent on a host. The caller always tries the
/// canonical original stem first. Conventional original regular filenames precede substitutes.
/// Metric-compatible family substitutes are preferred to unrelated default CJK outlines.
fn latin_font_fallback_stems(stem: &str) -> &'static [&'static str] {
    match stem {
        "cambria" => &[
            "cambriaregular",
            "cambria400regular",
            "liberationserifregular",
        ],
        "calibri" => &[
            "calibriregular",
            "calibri400regular",
            "carlitoregular",
            "carlito400regular",
            "carlito",
        ],
        "arial" => &["arialregular", "arial400regular", "liberationsansregular"],
        "times" => &[
            "timesregular",
            "timesnewroman",
            "timesnewromanregular",
            "timesnewroman400regular",
            "liberationserifregular",
        ],
        "cour" => &[
            "courregular",
            "couriernew",
            "couriernewregular",
            "couriernew400regular",
            "liberationmonoregular",
        ],
        _ => &[],
    }
}

/// Candidate file stems for a bold, italic or bold-italic sibling of `stem`, in priority order.
fn variant_stems(stem: &str, bold: bool, italic: bool) -> Vec<String> {
    if !bold && !italic {
        return vec![stem.to_string()];
    }
    let mut out: Vec<String> = match (bold, italic) {
        (true, false) => vec![
            format!("{stem}bd"),
            format!("{stem}b"),
            format!("{stem}bold"),
        ],
        (false, true) => vec![
            format!("{stem}i"),
            format!("{stem}it"),
            format!("{stem}italic"),
        ],
        (true, true) => vec![
            format!("{stem}bi"),
            format!("{stem}z"),
            format!("{stem}bdi"),
            format!("{stem}bolditalic"),
        ],
        (false, false) => Vec::new(),
    };
    // File stems like `NotoSansCJK-Regular` carry `Regular`; replace it with the style suffix.
    if let Some(prefix) = stem.strip_suffix("regular") {
        let extra: Vec<String> = match (bold, italic) {
            (true, false) => vec![format!("{prefix}bold"), format!("{prefix}bd")],
            (false, true) => vec![format!("{prefix}italic"), format!("{prefix}i")],
            (true, true) => vec![format!("{prefix}bolditalic"), format!("{prefix}bi")],
            (false, false) => Vec::new(),
        };
        for e in extra {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    // Some open-font distributions encode the numeric weight in the actual file stem.
    // Carlito_400Regular has Carlito_700Bold / Carlito_400Regular_Italic siblings.
    if let Some(prefix) = stem.strip_suffix("400regular") {
        let extra = match (bold, italic) {
            (true, false) => format!("{prefix}700bold"),
            (false, true) => format!("{prefix}400regularitalic"),
            (true, true) => format!("{prefix}700bolditalic"),
            (false, false) => unreachable!(),
        };
        out.push(extra);
    }
    out
}

fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(root) = std::env::var("SystemRoot") {
            v.push(PathBuf::from(format!("{}\\Fonts", root)));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            v.push(Path::new(&local).join("Microsoft\\Windows\\Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        v.push(PathBuf::from("/System/Library/Fonts"));
        v.push(PathBuf::from("/Library/Fonts"));
        if let Ok(home) = std::env::var("HOME") {
            v.push(Path::new(&home).join("Library/Fonts"));
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        v.push(PathBuf::from("/usr/share/fonts"));
        v.push(PathBuf::from("/usr/local/share/fonts"));
        if let Ok(home) = std::env::var("HOME") {
            v.push(Path::new(&home).join(".fonts"));
            v.push(Path::new(&home).join(".local/share/fonts"));
        }
    }
    v
}

fn scan(dir: &Path, out: &mut HashMap<String, PathBuf>, depth: usize) {
    if depth > 4 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan(&path, out, depth + 1);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "ttf" | "ttc" | "otf") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            out.entry(normalize(stem)).or_insert(path);
        }
    }
}

impl FontSet {
    pub fn new(default: &Path) -> Option<FontSet> {
        let data = read_font_arc(default)?;
        let mut by_name = HashMap::new();
        let mut stem = String::new();
        if let Some(s) = default.file_stem().and_then(|s| s.to_str()) {
            stem = normalize(s);
            by_name.insert(stem.clone(), 0);
        }
        Some(FontSet {
            slots: vec![Slot {
                data,
                index: 0,
                stem,
                key: format!("#{}", default.display()),
            }],
            by_name,
            styled: HashMap::new(),
            msmincho_sub: None,
            msmincho_cov: None,
            dirs: font_dirs(),
        })
    }

    /// Find a path by font-file stem: try known extensions first, then build the directory index.
    fn lookup(&mut self, stem: &str) -> Option<PathBuf> {
        self.lookup_stem(stem)
            .or_else(|| {
                latin_font_fallback_stems(stem)
                    .iter()
                    .find_map(|s| self.lookup_stem(s))
            })
            .or_else(|| {
                // MS Mincho is optional on Windows; fall back to a serif Mincho or Song face, not a gothic face.
                if stem == "msmincho" {
                    self.lookup_stem("yumin")
                        .or_else(|| self.lookup_stem("simsun"))
                } else {
                    None
                }
            })
    }

    fn lookup_stem(&mut self, stem: &str) -> Option<PathBuf> {
        type StemSlot = Arc<OnceLock<Option<PathBuf>>>;
        fn stem_cache() -> &'static Mutex<HashMap<String, StemSlot>> {
            static CACHE: OnceLock<Mutex<HashMap<String, StemSlot>>> = OnceLock::new();
            CACHE.get_or_init(|| Mutex::new(HashMap::new()))
        }
        fn dir_index(dirs: &[PathBuf]) -> &'static HashMap<String, PathBuf> {
            static INDEX: OnceLock<HashMap<String, PathBuf>> = OnceLock::new();
            INDEX.get_or_init(|| {
                let mut idx = HashMap::new();
                for d in dirs {
                    scan(d, &mut idx, 0);
                }
                idx
            })
        }

        let slot = {
            let mut guard = stem_cache().lock().unwrap_or_else(|e| e.into_inner());
            guard
                .entry(stem.to_string())
                .or_insert_with(|| Arc::new(OnceLock::new()))
                .clone()
        };
        slot.get_or_init(|| {
            for d in &self.dirs {
                for ext in ["ttf", "ttc", "otf", "TTF", "TTC", "OTF"] {
                    let p = d.join(format!("{}.{}", stem, ext));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            dir_index(&self.dirs).get(stem).cloned()
        })
        .clone()
    }

    /// Resolve font names in bulk with parallel reads. Names missing from the index use the default font.
    pub fn prefetch(&mut self, names: &[String]) {
        let mut todo: Vec<(String, u32, Option<PathBuf>)> = Vec::new();
        for name in names {
            let key = normalize(name);
            if key.is_empty() || self.by_name.contains_key(&key) {
                continue;
            }
            let (stem, index) = match ALIASES
                .iter()
                .find(|a| a.0 == name || normalize(a.0) == key)
            {
                Some(a) => (a.1.to_string(), a.2),
                None => (key.clone(), 0),
            };
            todo.push((key, index, self.lookup(&stem)));
        }
        if todo.is_empty() {
            return;
        }
        let mut data: Vec<Option<(PathBuf, Arc<[u8]>)>> = vec![None; todo.len()];
        let mut cold: Vec<(usize, PathBuf)> = Vec::new();
        for (i, (_, _, p)) in todo.iter().enumerate() {
            let Some(p) = p else { continue };
            if let Some(buf) = peek_font_arc(p) {
                data[i] = Some((p.clone(), buf));
            } else {
                cold.push((i, p.clone()));
            }
        }
        if !cold.is_empty() {
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for (i, p) in cold {
                    handles.push(s.spawn(move || {
                        let bytes = read_font_arc(&p).map(|b| (p, b));
                        (i, bytes)
                    }));
                }
                for h in handles {
                    if let Ok((i, bytes)) = h.join() {
                        data[i] = bytes;
                    }
                }
            });
        }
        let mut by_file: HashMap<String, usize> = self
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| (s.key.clone(), i))
            .collect();
        for ((key, index, _), bytes) in todo.into_iter().zip(data) {
            let slot = match bytes {
                Some((path, b)) if ttf_parser::Face::parse(&b, index).is_ok() => {
                    let fkey = format!("{}#{}", path.display(), index);
                    match by_file.get(&fkey) {
                        Some(i) => *i,
                        None => {
                            self.slots.push(Slot {
                                data: b,
                                index,
                                stem: normalize(
                                    path.file_stem().and_then(|s| s.to_str()).unwrap_or(&key),
                                ),
                                key: fkey.clone(),
                            });
                            let i = self.slots.len() - 1;
                            by_file.insert(fkey, i);
                            i
                        }
                    }
                }
                _ => 0,
            };
            self.by_name.insert(key.clone(), slot);
            if matches!(key.as_str(), "msmincho" | "ｍｓ明朝" | "ms明朝")
                && self.slots[slot].stem == "simsun"
            {
                self.msmincho_sub = Some(slot);
            }
        }
    }

    /// Slot for a font name; unresolved names use the default font.
    pub fn resolve(&mut self, name: &str) -> usize {
        let key = normalize(name);
        if key.is_empty() {
            return 0;
        }
        if let Some(s) = self.by_name.get(&key) {
            return *s;
        }
        let (stem, index) = match ALIASES
            .iter()
            .find(|a| a.0 == name || normalize(a.0) == key)
        {
            Some(a) => (a.1.to_string(), a.2),
            None => (key.clone(), 0),
        };
        let slot = match self
            .lookup(&stem)
            .and_then(|p| read_font_arc(&p).map(|b| (p, b)))
        {
            Some((path, data)) if ttf_parser::Face::parse(&data, index).is_ok() => {
                let fkey = format!("{}#{}", path.display(), index);
                let stem = normalize(path.file_stem().and_then(|s| s.to_str()).unwrap_or(&key));
                match self.slots.iter().position(|s| s.key == fkey) {
                    Some(i) => i,
                    None => {
                        self.slots.push(Slot {
                            data,
                            index,
                            stem: stem.clone(),
                            key: fkey,
                        });
                        self.slots.len() - 1
                    }
                }
            }
            _ => 0,
        };
        // Record failures too, so a bad name costs one read, not one per run.
        self.by_name.insert(key.clone(), slot);
        if matches!(key.as_str(), "msmincho" | "ｍｓ明朝" | "ms明朝")
            && self.slots[slot].stem == "simsun"
        {
            self.msmincho_sub = Some(slot);
        }
        slot
    }

    /// Load MS Gothic once as a coverage reference for a substituted MS Mincho, so characters
    /// outside JIS kanji still fall back to the platform Han face instead of filling with Songti.
    pub fn finish_font_setup(&mut self) {
        let Some(sub) = self.msmincho_sub else {
            return;
        };
        let Some(path) = self.lookup_stem("msgothic") else {
            return;
        };
        let fkey = format!("{}#0", path.display());
        let slot = self.slots.iter().position(|s| s.key == fkey).or_else(|| {
            let data = read_font_arc(&path)?;
            ttf_parser::Face::parse(&data, 0).ok()?;
            self.slots.push(Slot {
                data,
                index: 0,
                stem: "msgothic".to_string(),
                key: fkey,
            });
            Some(self.slots.len() - 1)
        });
        self.msmincho_cov = slot.filter(|&s| s != sub);
    }

    /// Returns `(simsun slot, JIS coverage slot)` when MS Mincho is replaced by SimSun outlines.
    pub fn msmincho_substitution(&self) -> Option<(usize, usize)> {
        self.msmincho_sub.zip(self.msmincho_cov)
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn data(&self, slot: usize) -> &[u8] {
        &self.slots[slot].data
    }

    pub fn face(&self, slot: usize) -> Option<Face<'_>> {
        let s = self.slots.get(slot)?;
        Face::parse(&s.data, s.index).ok()
    }

    /// Faces of all loaded fonts, fetched once and reused during layout.
    pub fn faces(&self) -> Vec<Option<Face<'_>>> {
        (0..self.slots.len()).map(|i| self.face(i)).collect()
    }

    /// Load whatever system faces are needed so that every requested character has a glyph,
    /// and drop the characters from `needed` as they gain coverage.
    pub fn cover(&mut self, needed: &mut std::collections::BTreeSet<char>) {
        let all: Vec<char> = needed.iter().copied().collect();
        for i in 0..self.slots.len() {
            if needed.is_empty() {
                break;
            }
            if let Some(f) = self.face(i) {
                needed.retain(|c| f.glyph_index(*c).is_none());
            }
        }
        for stem in FALLBACKS {
            if needed.is_empty() {
                break;
            }
            let path = match self.lookup(stem) {
                Some(p) => p,
                None => continue,
            };
            let key = format!("{}#0", path.display());
            if let Some(i) = self.slots.iter().position(|s| s.key == key) {
                if let Some(f) = self.face(i) {
                    needed.retain(|c| f.glyph_index(*c).is_none());
                }
                continue;
            }
            let Some(data) = read_font_arc(&path) else {
                continue;
            };
            // A face that draws none of the missing characters is read and discarded,
            // so a document of one unsupported script costs one pass, not nine slots.
            let covers: Vec<char> = match ttf_parser::Face::parse(&data, 0) {
                Ok(f) => needed
                    .iter()
                    .copied()
                    .filter(|c| f.glyph_index(*c).is_some())
                    .collect(),
                Err(_) => continue,
            };
            if covers.is_empty() {
                continue;
            }
            self.slots.push(Slot {
                data,
                index: 0,
                stem: path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(normalize)
                    .unwrap_or_else(|| stem.to_string()),
                key,
            });
            for c in covers {
                needed.remove(&c);
            }
        }
        // Word routes missing glyphs in symbol/dingbat ranges (or Thai) through a fixed script face
        // even when another loaded face happens to cover the code point, so make the preferred
        // face available whenever the document contains such characters.
        let mut want: Vec<(String, PathBuf)> = Vec::new();
        for &c in &all {
            for &stem in script_fallback_stems(c) {
                if self.slot_with_stem(stem).is_some() || want.iter().any(|(s, _)| s == stem) {
                    break;
                }
                if let Some(path) = self.lookup(stem) {
                    want.push((stem.to_string(), path));
                    break;
                }
            }
        }
        for (stem, path) in want {
            if let Some(data) = read_font_arc(&path) {
                if ttf_parser::Face::parse(&data, 0).is_ok() {
                    self.slots.push(Slot {
                        data,
                        index: 0,
                        stem,
                        key: format!("{}#0", path.display()),
                    });
                }
            }
        }
    }

    /// Slot index of a loaded face with the given normalized file stem, if present.
    pub fn slot_with_stem(&self, stem: &str) -> Option<usize> {
        self.slots.iter().position(|s| s.stem == stem)
    }

    /// Normalized file stems of all loaded faces, in slot order.
    pub fn stems(&self) -> Vec<String> {
        self.slots.iter().map(|s| s.stem.clone()).collect()
    }

    /// Verified bold, italic and bold-italic sibling slots for `(base slot, bold, italic)`.
    pub fn variants(&self) -> &HashMap<(usize, bool, bool), usize> {
        &self.styled
    }

    /// Load real sibling bold/italic faces so `w:b` and `w:i` use outlines instead of strokes or shear.
    /// A candidate is accepted only when its `OS/2` and `post` tables confirm the requested style,
    /// which rejects non-bold extended-charset files that merely share a stem prefix.
    pub fn prefetch_variants(&mut self, names: &[String]) {
        let mut bases: Vec<usize> = Vec::new();
        for n in names {
            let b = self.resolve(n);
            if !bases.contains(&b) {
                bases.push(b);
            }
        }
        // Include fallback faces already loaded by `cover` (for example a platform Han face).
        for b in 0..self.slots.len() {
            if !bases.contains(&b) {
                bases.push(b);
            }
        }

        // One entry per (base, style): candidate paths in priority order.
        let mut want: Vec<(usize, bool, bool, Vec<PathBuf>)> = Vec::new();
        for b in bases {
            let stem = self.slots[b].stem.clone();
            for (bold, italic) in [(true, false), (false, true), (true, true)] {
                let paths: Vec<PathBuf> = variant_stems(&stem, bold, italic)
                    .iter()
                    .filter_map(|cs| self.lookup_stem(cs))
                    .collect();
                if !paths.is_empty() {
                    want.push((b, bold, italic, paths));
                }
            }
        }
        if want.is_empty() {
            return;
        }

        let mut uniq: Vec<PathBuf> = Vec::new();
        for (_, _, _, paths) in &want {
            for p in paths {
                if !uniq.contains(p) {
                    uniq.push(p.clone());
                }
            }
        }
        let mut data: Vec<Option<Arc<[u8]>>> = vec![None; uniq.len()];
        let mut cold: Vec<(usize, PathBuf)> = Vec::new();
        for (i, p) in uniq.iter().enumerate() {
            if let Some(buf) = peek_font_arc(p) {
                data[i] = Some(buf);
            } else {
                cold.push((i, p.clone()));
            }
        }
        if !cold.is_empty() {
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for (i, p) in cold {
                    handles.push(s.spawn(move || (i, read_font_arc(&p))));
                }
                for h in handles {
                    if let Ok((i, bytes)) = h.join() {
                        data[i] = bytes;
                    }
                }
            });
        }
        let index_of: HashMap<&Path, usize> = uniq
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_path(), i))
            .collect();

        let mut by_file: HashMap<String, usize> = self
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| (s.key.clone(), i))
            .collect();
        for (b, bold, italic, paths) in want {
            if self.slots.len() >= 250 {
                break;
            }
            let slot = paths.iter().find_map(|p| {
                let bytes = data.get(*index_of.get(p.as_path())?)?;
                let raw = bytes.as_ref()?;
                let fkey = format!("{}#0", p.display());
                if let Some(&i) = by_file.get(&fkey) {
                    let ok = self
                        .face(i)
                        .map(|f| f.is_bold() == bold && f.is_italic() == italic);
                    return if ok == Some(true) { Some(i) } else { None };
                }
                let face = ttf_parser::Face::parse(raw, 0).ok()?;
                if face.is_bold() != bold || face.is_italic() != italic {
                    return None;
                }
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(normalize)
                    .unwrap_or_default();
                let i = self.slots.len();
                self.slots.push(Slot {
                    data: raw.clone(),
                    index: 0,
                    stem,
                    key: fkey.clone(),
                });
                by_file.insert(fkey, i);
                Some(i)
            });
            if let Some(slot) = slot {
                self.styled.insert((b, bold, italic), slot);
            }
        }
    }
}

/// Font metrics needed for layout, as ratios of em.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub upem: f32,
    pub ascent: f32,
    /// Signed descent, usually negative.
    pub descender: f32,
    pub line_gap: f32,
}

impl Metrics {
    pub fn of(face: &Face<'_>) -> Metrics {
        let upem = face.units_per_em() as f32;
        Metrics {
            upem,
            ascent: face.ascender() as f32 / upem,
            descender: face.descender() as f32 / upem,
            line_gap: face.line_gap() as f32 / upem,
        }
    }

    /// Height the font occupies; single spacing is 1.298 x this. The line gap stays out:
    /// Word spaces a line by ascender plus descender, and SimSun declares a gap that Word ignores.
    pub fn em_height(&self) -> f32 {
        self.ascent - self.descender
    }
}

#[cfg(test)]
mod tests {
    use super::{latin_font_fallback_stems, normalize, variant_stems};

    #[test]
    fn normalizes_separators_and_case() {
        assert_eq!(normalize("Times New Roman"), "timesnewroman");
        assert_eq!(normalize("NotoSansCJK-Regular"), "notosanscjkregular");
    }

    #[test]
    fn variant_stems_covers_windows_and_regular_suffixed_files() {
        assert_eq!(
            variant_stems("cambria", true, true),
            vec!["cambriabi", "cambriaz", "cambriabdi", "cambriabolditalic"]
        );
        let bold = variant_stems("notosanscjkregular", true, false);
        assert!(bold.contains(&"notosanscjkregularbd".to_string()));
        assert!(bold.contains(&"notosanscjkbold".to_string()));
        let italic = variant_stems("notoserifregular", false, true);
        assert!(italic.contains(&"notoserifitalic".to_string()));
    }

    #[test]
    fn latin_alternatives_prioritize_original_regular_names() {
        for (name, original, fallback) in [
            ("cambria", "cambriaregular", "liberationserifregular"),
            ("calibri", "calibriregular", "carlitoregular"),
            ("arial", "arialregular", "liberationsansregular"),
            ("times", "timesregular", "liberationserifregular"),
            ("cour", "courregular", "liberationmonoregular"),
        ] {
            let stems = latin_font_fallback_stems(name);
            assert_eq!(stems.first(), Some(&original));
            assert!(stems.contains(&fallback));
        }
        assert!(latin_font_fallback_stems("simsun").is_empty());
        assert!(latin_font_fallback_stems("msmincho").is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn installed_latin_substitutes_are_resolved_with_real_styles() {
        use super::{FontSet, Path};
        let default = Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc");
        if !default.is_file() {
            return;
        }
        let mut set = FontSet::new(default).unwrap();
        for (family, canonical) in [
            ("Cambria", "cambria"),
            ("Calibri", "calibri"),
            ("Arial", "arial"),
            ("Times New Roman", "times"),
            ("Courier New", "cour"),
        ] {
            // Test exactly resolved file, canonical original before substitution, on any Linux font inventory.
            let expected = set.lookup_stem(canonical).or_else(|| {
                latin_font_fallback_stems(canonical)
                    .iter()
                    .find_map(|name| set.lookup_stem(name))
            });
            let Some(path) = expected else { continue };
            let slot = set.resolve(family);
            assert_ne!(slot, 0, "font exists: {family}");
            assert_eq!(set.slots[slot].key, format!("{}#0", path.display()));
            let mut prefetched = FontSet::new(default).unwrap();
            prefetched.prefetch(&[family.to_string()]);
            let pslot = prefetched.resolve(family);
            assert_eq!(prefetched.slots[pslot].key, set.slots[slot].key);
            set.prefetch_variants(&[family.to_string()]);
            for (bold, italic) in [(true, false), (false, true), (true, true)] {
                // Every available and valid sibling must be selected, rather than simulated.
                let matching_sibling = variant_stems(&set.slots[slot].stem.clone(), bold, italic)
                    .iter()
                    .filter_map(|name| set.lookup_stem(name))
                    .filter_map(|path| std::fs::read(path).ok())
                    .any(|data| {
                        ttf_parser::Face::parse(&data, 0)
                            .map(|face| face.is_bold() == bold && face.is_italic() == italic)
                            .unwrap_or(false)
                    });
                if matching_sibling {
                    let sibling = set.variants()[&(slot, bold, italic)];
                    let face = set.face(sibling).unwrap();
                    assert_eq!((face.is_bold(), face.is_italic()), (bold, italic));
                }
            }
        }
    }

    #[test]
    fn weighted_carlito_siblings_can_be_found() {
        assert!(variant_stems("carlito400regular", true, false).contains(&"carlito700bold".into()));
        assert!(variant_stems("carlito400regular", false, true)
            .contains(&"carlito400regularitalic".into()));
        assert!(
            variant_stems("carlito400regular", true, true).contains(&"carlito700bolditalic".into())
        );
    }
}
