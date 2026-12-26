//! Local use of a single primitive definition; no recursive expansion,
//! external resources, symbol viewports, or source-tree group cloning.
use super::*;
const MAX_TEMPLATES: usize = 256;
const MAX_INSTANCES: usize = 4096;

pub(super) fn primitive(n: &str) -> bool {
    matches!(
        n,
        "path" | "rect" | "circle" | "ellipse" | "line" | "polygon" | "polyline"
    )
}

/// Parse only local fragment references. A primitive has no viewport so
/// width/height do not change its geometry (Word commonly writes 100%).
pub(super) fn reference(a: &mut Attrs, xlink_declared: bool) -> Option<(String, Matrix)> {
    let href = match (a.remove("href"), a.remove("xlink:href")) {
        (Some(v), None) => v,
        (None, Some(v)) if xlink_declared => v,
        _ => return None,
    };
    let id = svg_gradient::local_id(href.trim().strip_prefix('#')?)?.to_owned();
    for key in ["width", "height"] {
        if let Some(v) = a.remove(key) {
            let n = if let Some(p) = v.trim().strip_suffix('%') {
                num(p)?
            } else {
                length(&v)?
            };
            if n < 0. {
                return None;
            }
        }
    }
    let x = attr_len(a, "x", 0.)?;
    let y = attr_len(a, "y", 0.)?;
    Some((id, translate(x, y)))
}

pub(super) struct Template {
    path: String,
    matrix: Matrix,
    attrs: Attrs,
    bytes: usize,
}
impl Template {
    pub(super) fn new(n: &str, mut a: Attrs) -> Option<Self> {
        if !primitive(n) {
            return None;
        }
        let matrix = match a.remove("transform") {
            Some(v) => transform(&v)?,
            None => ID,
        };
        if !valid_transform(matrix) {
            return None;
        }
        let path = shape(n, &mut a)?;
        if path.len() > MAX_STREAM {
            return None;
        }
        // Validate all remaining direct presentation declarations now, but
        // do not materialize defaults: the shadow element inherits from use.
        let mut check = a.clone();
        if Style::default().read(&mut check)?.is_some() || !check.is_empty() {
            return None;
        }
        let mut bytes = path.len();
        for (k, v) in &a {
            bytes = bytes.checked_add(k.len())?.checked_add(v.len())?;
        }
        if bytes > MAX_STREAM {
            return None;
        }
        Some(Self {
            path,
            matrix,
            attrs: a,
            bytes,
        })
    }
}
#[derive(Default)]
pub(super) struct Table {
    templates: BTreeMap<String, Template>,
    bytes: usize,
    instances: usize,
    expanded_bytes: usize,
}
impl Table {
    pub(super) fn insert(&mut self, id: String, t: Template) -> Option<()> {
        svg_gradient::local_id(&id)?;
        let len = t.bytes;
        if self.templates.len() >= MAX_TEMPLATES
            || self.templates.contains_key(&id)
            || len > MAX_STREAM.saturating_sub(self.bytes)
        {
            return None;
        }
        self.bytes += len;
        self.templates.insert(id, t);
        Some(())
    }

    pub(super) fn queue(&mut self) -> Option<()> {
        if self.instances >= MAX_INSTANCES {
            return None;
        }
        self.instances += 1;
        Some(())
    }

    pub(super) fn instantiate(
        &mut self,
        id: &str,
        style: &mut Style,
        m: &mut Matrix,
    ) -> Option<&str> {
        let t = self.templates.get(id)?;
        if t.bytes > MAX_STREAM.saturating_sub(self.expanded_bytes) {
            return None;
        }
        self.expanded_bytes += t.bytes;
        let display = style.display;
        style.display = true;
        let mut a = t.attrs.clone();
        if style.read(&mut a)?.is_some() || !a.is_empty() {
            return None;
        }
        style.display &= display;
        *m = mul(*m, t.matrix)?;
        Some(&t.path)
    }
}
