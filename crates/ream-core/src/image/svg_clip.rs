//! Bounded local single-geometry SVG clips. No use, nested clip definitions,
//! or multi-child union (a combined PDF path would not preserve SVG union).
use super::*;

const MAX_CLIPS: usize = 128;

#[derive(Clone)]
pub(super) struct Use {
    pub(super) id: String,
    pub(super) matrix: Matrix,
    pub(super) group: bool,
}
pub(super) fn reference(s: &str) -> Option<Option<String>> {
    if s.trim() == "none" {
        return Some(None);
    }
    match svg_gradient::fill(s)? {
        Some(Fill::Gradient(id)) => Some(Some(id)),
        _ => None,
    }
}
fn rule(s: &str) -> Option<bool> {
    match s.trim() {
        "nonzero" => Some(false),
        "evenodd" => Some(true),
        _ => None,
    }
}
fn read_rule(a: &mut Attrs, default: bool) -> Option<bool> {
    let mut even = match a.remove("clip-rule") {
        Some(s) => rule(&s)?,
        None => default,
    };
    if let Some(style) = a.remove("style") {
        for d in style.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, v) = d.split_once(':')?;
            if k.trim() != "clip-rule" {
                return None;
            }
            even = rule(v)?;
        }
    }
    Some(even)
}

pub(super) struct Clip {
    bbox: bool,
    matrix: Matrix,
    even: bool,
    path: Option<String>,
}
impl Clip {
    pub(super) fn new(mut a: Attrs) -> Option<Self> {
        let bbox = match a.remove("clipPathUnits").as_deref() {
            None | Some("userSpaceOnUse") => false,
            Some("objectBoundingBox") => true,
            _ => return None,
        };
        let matrix = match a.remove("transform") {
            Some(v) => transform(&v)?,
            None => ID,
        };
        let even = read_rule(&mut a, false)?;
        if !a.is_empty() || !valid_transform(matrix) {
            return None;
        }
        Some(Self {
            bbox,
            matrix,
            even,
            path: None,
        })
    }
    pub(super) fn shape(&mut self, n: &str, mut a: Attrs) -> Option<()> {
        if self.path.is_some() {
            return None;
        }
        self.even = read_rule(&mut a, self.even)?;
        if let Some(v) = a.remove("transform") {
            self.matrix = mul(self.matrix, transform(&v)?)?;
        }
        if !valid_transform(self.matrix) {
            return None;
        }
        // The existing geometry parser accepts absolute lengths in user space.
        // In bbox coordinates only unitless lengths are verified.
        if self.bbox
            && a.iter()
                .any(|(k, v)| !matches!(k.as_str(), "d" | "points") && num(v).is_none())
        {
            return None;
        }
        let p = shape(n, &mut a)?;
        if !a.is_empty() || p.len() > MAX_STREAM {
            return None;
        }
        self.path = Some(p);
        Some(())
    }
}
#[derive(Default)]
pub(super) struct Table {
    clips: BTreeMap<String, Clip>,
    bytes: usize,
}
impl Table {
    pub(super) fn insert(&mut self, id: String, clip: Clip) -> Option<()> {
        svg_gradient::local_id(&id)?;
        let len = clip.path.as_ref()?.len();
        if self.clips.len() >= MAX_CLIPS
            || self.clips.contains_key(&id)
            || len > MAX_STREAM.saturating_sub(self.bytes)
        {
            return None;
        }
        self.bytes += len;
        self.clips.insert(id, clip);
        Some(())
    }
    pub(super) fn validate(&self, id: &str, group: bool) -> Option<()> {
        let c = self.clips.get(id)?;
        if group && c.bbox {
            return None;
        }
        Some(())
    }
    pub(super) fn apply(&self, out: &mut String, uses: &[Use], target: &str) -> Option<()> {
        for u in uses {
            let c = self.clips.get(&u.id)?;
            let mut m = u.matrix;
            if c.bbox {
                if u.group {
                    return None;
                }
                let [l, t, r, b] = svg_gradient::path_bounds(target)??;
                // Degenerate bbox semantics need a separate verified path.
                if r <= l || b <= t {
                    return None;
                }
                m = mul(m, mul(translate(l, t), scale(r - l, b - t))?)?;
            }
            m = mul(m, c.matrix)?;
            if !valid_transform(m) {
                return None;
            }
            let p = c.path.as_ref()?;
            if p.is_empty() {
                // PDF W on an empty current path is ambiguous; a zero-area
                // closed line guarantees an empty clipping region instead.
                out.push_str("0 0 m\n0 0 l\nh\n");
            } else {
                transformed_path(out, p, m)?;
            }
            out.push_str(if c.even { "W* n\n" } else { "W n\n" });
            if out.len() > MAX_STREAM {
                return None;
            }
        }
        Some(())
    }
}
// Emit clip geometry directly in normalized Form coordinates. The original
// shape's independent CTM is unchanged for solid stroke/gradient painting.
fn transformed_path(out: &mut String, path: &str, m: Matrix) -> Option<()> {
    for line in path.lines() {
        if line == "h" {
            out.push_str("h\n");
            continue;
        }
        let (values, op) = line.rsplit_once(' ')?;
        let n = match op {
            "m" | "l" => 1,
            "c" => 3,
            _ => return None,
        };
        let mut v = values.split_ascii_whitespace();
        for _ in 0..n {
            let x = v.next()?.parse::<f64>().ok()?;
            let y = v.next()?.parse::<f64>().ok()?;
            if !normalized_point_ok(m, (x, y)) {
                return None;
            }
            let a = m[0] * x + m[2] * y + m[4];
            let b = m[1] * x + m[3] * y + m[5];
            write!(out, "{a:.10} {b:.10} ").ok()?;
        }
        if v.next().is_some() {
            return None;
        }
        writeln!(out, "{op}").ok()?;
        if out.len() > MAX_STREAM {
            return None;
        }
    }
    Some(())
}
