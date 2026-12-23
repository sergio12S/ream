use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ttf_parser::Face;

/// A font file plus the sub-font index inside a TTC.
pub struct Slot {
    pub data: Vec<u8>,
    pub index: u32,
    /// File path and sub-font index; deduplicates one file referenced by several names.
    pub key: String,
}

/// Resolve font names to files; slot 0 is always the default font.
pub struct FontSet {
    slots: Vec<Slot>,
    by_name: HashMap<String, usize>,
    /// Font directories. A file-name hit comes first; only a miss builds the directory index.
    dirs: Vec<PathBuf>,
    files: Option<HashMap<String, PathBuf>>,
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
];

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
        let data = std::fs::read(default).ok()?;
        let mut by_name = HashMap::new();
        if let Some(stem) = default.file_stem().and_then(|s| s.to_str()) {
            by_name.insert(normalize(stem), 0);
        }
        Some(FontSet {
            slots: vec![Slot {
                data,
                index: 0,
                key: format!("#{}", default.display()),
            }],
            by_name,
            dirs: font_dirs(),
            files: None,
        })
    }

    /// Find a path by font-file stem: try known extensions first, then build the directory index.
    fn lookup(&mut self, stem: &str) -> Option<PathBuf> {
        self.lookup_stem(stem).or_else(|| {
            // MS Mincho is optional on Windows; MS Gothic shares its JIS coverage and metrics.
            if stem == "msmincho" {
                self.lookup_stem("msgothic")
            } else {
                None
            }
        })
    }

    fn lookup_stem(&mut self, stem: &str) -> Option<PathBuf> {
        for d in &self.dirs {
            for ext in ["ttf", "ttc", "otf", "TTF", "TTC", "OTF"] {
                let p = d.join(format!("{}.{}", stem, ext));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        if self.files.is_none() {
            let mut idx = HashMap::new();
            for d in &self.dirs {
                scan(d, &mut idx, 0);
            }
            self.files = Some(idx);
        }
        self.files.as_ref().and_then(|m| m.get(stem).cloned())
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
        let mut data: Vec<Option<(PathBuf, Vec<u8>)>> = vec![None; todo.len()];
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for (i, (_, _, path)) in todo.iter().enumerate() {
                handles.push((
                    i,
                    s.spawn(move || {
                        path.as_ref()
                            .and_then(|p| std::fs::read(p).ok().map(|b| (p.clone(), b)))
                    }),
                ));
            }
            for (i, h) in handles {
                data[i] = h.join().unwrap_or(None);
            }
        });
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
            self.by_name.insert(key, slot);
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
            .and_then(|p| std::fs::read(p).ok().map(|b| (stem.clone(), b)))
        {
            Some((stem, data)) if ttf_parser::Face::parse(&data, index).is_ok() => {
                let fkey = format!("{}#{}", stem, index);
                match self.slots.iter().position(|s| s.key == fkey) {
                    Some(i) => i,
                    None => {
                        self.slots.push(Slot {
                            data,
                            index,
                            key: fkey,
                        });
                        self.slots.len() - 1
                    }
                }
            }
            _ => 0,
        };
        // Record failures too, so a bad name costs one read, not one per run.
        self.by_name.insert(key, slot);
        slot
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
        for i in 0..self.slots.len() {
            if needed.is_empty() {
                return;
            }
            if let Some(f) = self.face(i) {
                needed.retain(|c| f.glyph_index(*c).is_none());
            }
        }
        for stem in FALLBACKS {
            if needed.is_empty() {
                return;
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
            let data = match std::fs::read(&path) {
                Ok(d) => d,
                Err(_) => continue,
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
                key,
            });
            for c in covers {
                needed.remove(&c);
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
