//! Bounded static SVG subset compiled into a unit-square PDF Form XObject.
//! Reject unsupported semantics atomically; never fetch or interpret external data.
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use std::collections::{BTreeMap, BTreeSet};
#[path = "svg_clip.rs"]
mod svg_clip;
#[path = "svg_gradient.rs"]
mod svg_gradient;
#[path = "svg_use.rs"]
mod svg_use;
use std::fmt::Write;
use svg_gradient::{Fill, Gradient, Table as Gradients};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_ELEMENTS: usize = 8192;
const MAX_STREAM: usize = 4 * 1024 * 1024;
const LIMIT: f64 = 1.0e7;
// Guard the *composed* geometry in the Form's unit-square coordinate system,
// not only the input coefficients. A small document must not manufacture
// PDF paths or stroke outlines many millions of page widths across.
pub(super) const MAX_NORMALIZED_EXTENT: f64 = 1.0e4;
pub(super) type Matrix = [f64; 6];
const ID: Matrix = [1., 0., 0., 1., 0., 0.];
type Attrs = BTreeMap<String, String>;
pub(super) type P = (f64, f64);

pub(super) fn finite(n: f64) -> Option<f64> {
    (n.is_finite() && n.abs() <= LIMIT).then_some(n)
}
fn num(s: &str) -> Option<f64> {
    finite(s.trim().parse().ok()?)
}
pub(super) fn mul(a: Matrix, b: Matrix) -> Option<Matrix> {
    let [a0, a1, a2, a3, a4, a5] = a;
    let [b0, b1, b2, b3, b4, b5] = b;
    let m = [
        a0 * b0 + a2 * b1,
        a1 * b0 + a3 * b1,
        a0 * b2 + a2 * b3,
        a1 * b2 + a3 * b3,
        a0 * b4 + a2 * b5 + a4,
        a1 * b4 + a3 * b5 + a5,
    ];
    m.iter().all(|v| finite(*v).is_some()).then_some(m)
}
pub(super) fn translate(x: f64, y: f64) -> Matrix {
    [1., 0., 0., 1., x, y]
}
pub(super) fn scale(x: f64, y: f64) -> Matrix {
    [x, 0., 0., y, 0., 0.]
}

struct Scan<'a>(&'a [u8]);
impl<'a> Scan<'a> {
    fn new(s: &'a str) -> Self {
        Self(s.as_bytes())
    }
    fn trim(&mut self) {
        let i = self
            .0
            .iter()
            .position(|c| !c.is_ascii_whitespace() && *c != b',')
            .unwrap_or(self.0.len());
        self.0 = &self.0[i..];
    }
    fn peek(&mut self) -> Option<u8> {
        self.trim();
        self.0.first().copied()
    }
    fn take(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.0 = &self.0[1..];
        Some(c)
    }
    fn number(&mut self) -> Option<f64> {
        self.trim();
        let b = self.0;
        let mut i = 0;
        if matches!(b.first(), Some(b'+' | b'-')) {
            i += 1;
        }
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let mut any = i > start;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let start = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            any |= i > start;
        }
        if !any {
            return None;
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1;
            }
            let start = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            if i == start {
                return None;
            }
        }
        let n = num(std::str::from_utf8(&b[..i]).ok()?)?;
        self.0 = &b[i..];
        Some(n)
    }
    fn point(&mut self) -> Option<P> {
        Some((self.number()?, self.number()?))
    }
    fn flag(&mut self) -> Option<bool> {
        match self.take()? {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}
fn nums(s: &str, max: usize) -> Option<Vec<f64>> {
    let mut sc = Scan::new(s);
    let mut out = Vec::new();
    while sc.peek().is_some() {
        if out.len() == max {
            return None;
        }
        out.push(sc.number()?);
    }
    Some(out)
}

fn transform(mut s: &str) -> Option<Matrix> {
    let mut m = ID;
    let mut count = 0;
    loop {
        s = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if s.is_empty() {
            return Some(m);
        }
        count += 1;
        if count > 32 {
            return None;
        }
        let (name, rest) = s.split_once('(')?;
        let (val, rest) = rest.split_once(')')?;
        let v = nums(val, 6)?;
        let t = match (name.trim(), v.as_slice()) {
            ("matrix", &[a, b, c, d, e, f]) => [a, b, c, d, e, f],
            ("translate", &[x]) => translate(x, 0.),
            ("translate", &[x, y]) => translate(x, y),
            ("scale", &[x]) => scale(x, x),
            ("scale", &[x, y]) => scale(x, y),
            ("rotate", &[a]) | ("rotate", &[a, _, _]) => {
                let (s, c) = a.to_radians().sin_cos();
                let r = [c, s, -s, c, 0., 0.];
                if v.len() == 3 {
                    mul(mul(translate(v[1], v[2]), r)?, translate(-v[1], -v[2]))?
                } else {
                    r
                }
            }
            ("skewX", &[a]) => [1., 0., finite(a.to_radians().tan())?, 1., 0., 0.],
            ("skewY", &[a]) => [1., finite(a.to_radians().tan())?, 0., 1., 0., 0.],
            _ => return None,
        };
        m = mul(m, t)?;
        s = rest;
    }
}
/// The PDF matrix is emitted with ten decimal places; check both mathematical
/// and serialized invertibility so a tiny valid number cannot become a zero axis.
pub(super) fn valid_transform(m: Matrix) -> bool {
    let determinant = |v: Matrix| v[0] * v[3] - v[1] * v[2];
    let rounded = m.map(|v| (v * 1e10).round() / 1e10);
    [determinant(m), determinant(rounded)]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() >= 1e-18)
}
pub(super) fn normalized_point_ok(m: Matrix, p: P) -> bool {
    let x = m[0] * p.0 + m[2] * p.1 + m[4];
    let y = m[1] * p.0 + m[3] * p.1 + m[5];
    [x, y]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_NORMALIZED_EXTENT)
}
pub(super) fn stroke_extent_ok(m: Matrix, width: f64, join: u8, miter: f64) -> bool {
    // PDF's eight-decimal width formatting must not turn a positive stroke
    // into a width-zero hairline. Bound the affine outline, including miter
    // extension, using the larger row norm.
    let scale = m[0].hypot(m[2]).max(m[1].hypot(m[3]));
    let factor = if join == 0 { miter } else { 1. };
    let extent = width * scale * factor;
    width >= 1e-8 && extent.is_finite() && extent <= MAX_NORMALIZED_EXTENT
}
pub(super) fn matrix(out: &mut String, m: Matrix) {
    let [a, b, c, d, e, f] = m;
    writeln!(out, "{a:.10} {b:.10} {c:.10} {d:.10} {e:.10} {f:.10} cm").unwrap();
}
fn attrs(e: &BytesStart<'_>) -> Option<Attrs> {
    let mut a = Attrs::new();
    for item in e.attributes() {
        let item = item.ok()?;
        let n = std::str::from_utf8(item.key.as_ref()).ok()?;
        let v = std::str::from_utf8(&item.value).ok()?;
        // The supported subset needs no entity expansion, namespaces or dynamic references.
        if v.contains('&') || v.contains('<') || v.contains('\0') {
            return None;
        }
        if a.insert(n.to_owned(), v.to_owned()).is_some() || a.len() > 64 {
            return None;
        }
    }
    Some(a)
}
fn color(s: &str) -> Option<Option<u32>> {
    let s = s.trim().to_ascii_lowercase();
    if s == "none" {
        return Some(None);
    }
    let c = if let Some(v) = s.strip_prefix('#') {
        match v.len() {
            3 => {
                if !v.is_ascii() {
                    return None;
                }
                let d = |i| u32::from_str_radix(&v[i..i + 1], 16).ok().map(|x| x * 17);
                (d(0)? << 16) | (d(1)? << 8) | d(2)?
            }
            6 => u32::from_str_radix(v, 16).ok()?,
            _ => return None,
        }
    } else if let Some(v) = s.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let v = nums(v, 3)?;
        if v.len() != 3 || v.iter().any(|x| *x < 0. || *x > 255.) {
            return None;
        }
        ((v[0].round() as u32) << 16) | ((v[1].round() as u32) << 8) | (v[2].round() as u32)
    } else {
        match s.as_str() {
            "black" => 0,
            "white" => 0xffffff,
            "red" => 0xff0000,
            "lime" => 0x00ff00,
            "blue" => 0x0000ff,
            "green" => 0x008000,
            "yellow" => 0xffff00,
            "aqua" | "cyan" => 0x00ffff,
            "fuchsia" | "magenta" => 0xff00ff,
            "gray" | "grey" => 0x808080,
            "silver" => 0xc0c0c0,
            "maroon" => 0x800000,
            "purple" => 0x800080,
            "olive" => 0x808000,
            "navy" => 0x000080,
            "teal" => 0x008080,
            "orange" => 0xffa500,
            _ => return None,
        }
    };
    Some(Some(c))
}
pub(super) fn rgb(out: &mut String, c: u32, stroke: bool) {
    let op = if stroke { "RG" } else { "rg" };
    writeln!(
        out,
        "{:.6} {:.6} {:.6} {op}",
        ((c >> 16) & 255) as f64 / 255.,
        ((c >> 8) & 255) as f64 / 255.,
        (c & 255) as f64 / 255.
    )
    .unwrap();
}

#[derive(Clone)]
struct Style {
    fill: Option<Fill>,
    stroke: Option<u32>,
    width: f64,
    even: bool,
    cap: u8,
    join: u8,
    miter: f64,
    visible: bool,
    display: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            fill: Some(Fill::Solid(0)),
            stroke: None,
            width: 1.,
            even: false,
            cap: 0,
            join: 0,
            miter: 4.,
            visible: true,
            display: true,
        }
    }
}
impl Style {
    fn prop(&mut self, k: &str, v: &str) -> Option<()> {
        let v = v.trim();
        match k {
            "fill" => self.fill = svg_gradient::fill(v)?,
            "stroke" => self.stroke = color(v)?,
            "stroke-width" => {
                self.width = length(v)?;
                if self.width < 0. {
                    return None;
                }
            }
            "fill-rule" => {
                self.even = match v {
                    "evenodd" => true,
                    "nonzero" => false,
                    _ => return None,
                }
            }
            "stroke-linecap" => {
                self.cap = match v {
                    "butt" => 0,
                    "round" => 1,
                    "square" => 2,
                    _ => return None,
                }
            }
            "stroke-linejoin" => {
                self.join = match v {
                    "miter" => 0,
                    "round" => 1,
                    "bevel" => 2,
                    _ => return None,
                }
            }
            "stroke-miterlimit" => {
                self.miter = num(v)?;
                if self.miter < 1. {
                    return None;
                }
            }
            "visibility" => {
                self.visible = match v {
                    "visible" => true,
                    "hidden" | "collapse" => false,
                    _ => return None,
                }
            }
            "display" => {
                self.display = match v {
                    "inline" | "block" => true,
                    "none" => false,
                    _ => return None,
                }
            }
            // Opacity != 1 needs compositing groups and separate graphics state.
            "opacity" | "stroke-opacity" | "fill-opacity" if num(v) == Some(1.) => {}
            _ => return None,
        }
        Some(())
    }
    fn read(&mut self, a: &mut Attrs) -> Option<Option<String>> {
        let mut clip = match a.remove("clip-path") {
            Some(v) => svg_clip::reference(&v)?,
            None => None,
        };
        for k in [
            "fill",
            "stroke",
            "stroke-width",
            "fill-rule",
            "stroke-linecap",
            "stroke-linejoin",
            "stroke-miterlimit",
            "visibility",
            "display",
            "opacity",
            "stroke-opacity",
            "fill-opacity",
        ] {
            if let Some(v) = a.remove(k) {
                self.prop(k, &v)?;
            }
        }
        if let Some(s) = a.remove("style") {
            for p in s.split(';').map(str::trim).filter(|x| !x.is_empty()) {
                let (k, v) = p.split_once(':')?;
                if k.trim() == "clip-path" {
                    clip = svg_clip::reference(v)?;
                } else {
                    self.prop(k.trim(), v)?;
                }
            }
        }
        Some(clip)
    }
    fn paint(&self, out: &mut String, path: &str, m: Matrix) -> Option<()> {
        let fill = match &self.fill {
            Some(Fill::Solid(c)) => Some(*c),
            None => None,
            Some(Fill::Gradient(_)) => return None,
        };
        self.paint_color(out, path, m, fill)
    }
    fn paint_color(
        &self,
        out: &mut String,
        path: &str,
        m: Matrix,
        fill: Option<u32>,
    ) -> Option<()> {
        if !self.visible || !self.display || path.is_empty() {
            return Some(());
        }
        let stroke = self.stroke.filter(|_| self.width > 0.);
        if fill.is_none() && stroke.is_none() {
            return Some(());
        }
        if !valid_transform(m)
            || !path_extent_ok(path, m)
            || stroke.is_some() && !stroke_extent_ok(m, self.width, self.join, self.miter)
        {
            return None;
        }
        out.push_str("q\n");
        matrix(out, m);
        if let Some(c) = fill {
            rgb(out, c, false);
        }
        if let Some(c) = stroke {
            rgb(out, c, true);
            writeln!(
                out,
                "{:.8} w {} J {} j {:.8} M",
                self.width, self.cap, self.join, self.miter
            )
            .unwrap();
        }
        out.push_str(path);
        out.push_str(match (fill, stroke, self.even) {
            (Some(_), Some(_), false) => "B\n",
            (Some(_), Some(_), true) => "B*\n",
            (Some(_), None, false) => "f\n",
            (Some(_), None, true) => "f*\n",
            (None, Some(_), _) => "S\n",
            _ => "n\n",
        });
        out.push_str("Q\n");
        Some(())
    }
}
/// Validate generated geometry operands after applying the full matrix. The
/// path contains only the ASCII m/l/c/h operations written by point/cubic;
/// check those serialized values to cover rounding as well as nested transforms.
fn path_extent_ok(path: &str, m: Matrix) -> bool {
    for line in path.lines() {
        if line == "h" {
            continue;
        }
        let Some((values, op)) = line.rsplit_once(' ') else {
            return false;
        };
        let expected = match op {
            "m" | "l" => 1,
            "c" => 3,
            _ => return false,
        };
        let mut v = values.split_ascii_whitespace();
        for _ in 0..expected {
            let Some(x) = v.next().and_then(|n| n.parse::<f64>().ok()) else {
                return false;
            };
            let Some(y) = v.next().and_then(|n| n.parse::<f64>().ok()) else {
                return false;
            };
            if !normalized_point_ok(m, (x, y)) {
                return false;
            }
        }
        if v.next().is_some() {
            return false;
        }
    }
    true
}
fn length(s: &str) -> Option<f64> {
    let s = s.trim();
    for (u, f) in [
        ("px", 1.),
        ("pt", 96. / 72.),
        ("pc", 16.),
        ("mm", 96. / 25.4),
        ("cm", 96. / 2.54),
        ("in", 96.),
    ] {
        if let Some(v) = s.strip_suffix(u) {
            return finite(num(v)? * f);
        }
    }
    num(s)
}
fn attr_len(a: &mut Attrs, k: &str, default: f64) -> Option<f64> {
    match a.remove(k) {
        Some(v) => length(&v),
        None => Some(default),
    }
}
pub(super) fn point(out: &mut String, p: P, op: &str) -> Option<()> {
    let (x, y) = p;
    writeln!(out, "{:.8} {:.8} {op}", finite(x)?, finite(y)?).ok()
}
pub(super) fn cubic(out: &mut String, a: P, b: P, c: P) -> Option<()> {
    writeln!(
        out,
        "{:.8} {:.8} {:.8} {:.8} {:.8} {:.8} c",
        finite(a.0)?,
        finite(a.1)?,
        finite(b.0)?,
        finite(b.1)?,
        finite(c.0)?,
        finite(c.1)?
    )
    .ok()
}
fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn mix(a: P, b: P, t: f64) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
fn quadratic(out: &mut String, p: P, c: P, e: P) -> Option<()> {
    cubic(out, mix(p, c, 2. / 3.), mix(e, c, 2. / 3.), e)
}
/// SVG endpoint to center conversion, split into at most four cubic
/// Beziers. The same quarter-ellipse approximation used for circle/ellipse.
fn arc(out: &mut String, p: P, q: P, radii: P, angle: f64, flags: (bool, bool)) -> Option<()> {
    if p == q {
        return Some(());
    }
    let (mut rx, mut ry) = (radii.0.abs(), radii.1.abs());
    let (large, sweep) = flags;
    if rx == 0. || ry == 0. {
        return point(out, q, "l");
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let dx = (p.0 - q.0) / 2.;
    let dy = (p.1 - q.1) / 2.;
    let x = cos * dx + sin * dy;
    let y = -sin * dx + cos * dy;
    let lambda = (x / rx).powi(2) + (y / ry).powi(2);
    if !lambda.is_finite() {
        return None;
    }
    if lambda > 1. {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    if finite(rx).is_none() || finite(ry).is_none() {
        return None;
    }
    let denom = (x / rx).powi(2) + (y / ry).powi(2);
    if !denom.is_finite() || denom <= 0. {
        return None;
    }
    let factor = ((1. - denom).max(0.) / denom).sqrt() * if large == sweep { -1. } else { 1. };
    let cx0 = factor * rx * y / ry;
    let cy0 = -factor * ry * x / rx;
    let cx = (p.0 + q.0) / 2. + cos * cx0 - sin * cy0;
    let cy = (p.1 + q.1) / 2. + sin * cx0 + cos * cy0;
    let u = ((x - cx0) / rx, (y - cy0) / ry);
    let v = ((-x - cx0) / rx, (-y - cy0) / ry);
    let start = u.1.atan2(u.0);
    let mut delta = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1);
    let tau = std::f64::consts::TAU;
    if sweep && delta < 0. {
        delta += tau;
    }
    if !sweep && delta > 0. {
        delta -= tau;
    }
    let n = (delta.abs() / std::f64::consts::FRAC_PI_2)
        .ceil()
        .clamp(1., 4.) as usize;
    let dt = delta / n as f64;
    let xy = |u: f64, v: f64| {
        (
            cx + cos * rx * u - sin * ry * v,
            cy + sin * rx * u + cos * ry * v,
        )
    };
    for i in 0..n {
        let a = start + dt * i as f64;
        let b = a + dt;
        let (sa, ca) = a.sin_cos();
        let (sb, cb) = b.sin_cos();
        let k = 4. / 3. * (dt / 4.).tan();
        let e = if i + 1 == n { q } else { xy(cb, sb) };
        cubic(
            out,
            xy(ca - k * sa, sa + k * ca),
            xy(cb + k * sb, sb - k * cb),
            e,
        )?;
    }
    Some(())
}
fn path(s: &str) -> Option<String> {
    let mut sc = Scan::new(s);
    let mut out = String::new();
    let mut p = (0., 0.);
    let mut sub_start = p;
    let mut cmd = b' ';
    let mut last = b' ';
    let mut ctrl = p;
    let mut count = 0;
    while let Some(ch) = sc.peek() {
        if ch.is_ascii_alphabetic() {
            cmd = sc.take()?;
        }
        count += 1;
        if count > 32768 || out.len() > MAX_STREAM {
            return None;
        }
        let relative = cmd.is_ascii_lowercase();
        let op = cmd.to_ascii_uppercase();
        let local = |q| if relative { add(p, q) } else { q };
        if count == 1 && op != b'M' {
            return None;
        }
        match op {
            b'M' => {
                p = local(sc.point()?);
                sub_start = p;
                point(&mut out, p, "m")?;
                cmd = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                p = local(sc.point()?);
                point(&mut out, p, "l")?;
            }
            b'H' => {
                let x = sc.number()?;
                p.0 = if relative { p.0 + x } else { x };
                point(&mut out, p, "l")?;
            }
            b'V' => {
                let y = sc.number()?;
                p.1 = if relative { p.1 + y } else { y };
                point(&mut out, p, "l")?;
            }
            b'C' => {
                let a = local(sc.point()?);
                let b = local(sc.point()?);
                let e = local(sc.point()?);
                cubic(&mut out, a, b, e)?;
                ctrl = b;
                p = e;
            }
            b'S' => {
                let a = if matches!(last, b'C' | b'S') {
                    add(p, sub(p, ctrl))
                } else {
                    p
                };
                let b = local(sc.point()?);
                let e = local(sc.point()?);
                cubic(&mut out, a, b, e)?;
                ctrl = b;
                p = e;
            }
            b'Q' => {
                let a = local(sc.point()?);
                let e = local(sc.point()?);
                quadratic(&mut out, p, a, e)?;
                ctrl = a;
                p = e;
            }
            b'T' => {
                let a = if matches!(last, b'Q' | b'T') {
                    add(p, sub(p, ctrl))
                } else {
                    p
                };
                let e = local(sc.point()?);
                quadratic(&mut out, p, a, e)?;
                ctrl = a;
                p = e;
            }
            b'A' => {
                let rx = sc.number()?;
                let ry = sc.number()?;
                let angle = sc.number()?;
                let large = sc.flag()?;
                let sweep = sc.flag()?;
                let e = local(sc.point()?);
                arc(&mut out, p, e, (rx, ry), angle, (large, sweep))?;
                p = e;
            }
            b'Z' => {
                p = sub_start;
                out.push_str("h\n");
                cmd = b' ';
            }
            _ => return None,
        }
        last = op;
    }
    Some(out)
}
fn ellipse(out: &mut String, x: f64, y: f64, rx: f64, ry: f64) -> Option<()> {
    if rx < 0. || ry < 0. {
        return None;
    }
    if rx == 0. || ry == 0. {
        return Some(());
    }
    let k = 0.5522847498307936;
    point(out, (x + rx, y), "m")?;
    cubic(out, (x + rx, y + k * ry), (x + k * rx, y + ry), (x, y + ry))?;
    cubic(out, (x - k * rx, y + ry), (x - rx, y + k * ry), (x - rx, y))?;
    cubic(out, (x - rx, y - k * ry), (x - k * rx, y - ry), (x, y - ry))?;
    cubic(out, (x + k * rx, y - ry), (x + rx, y - k * ry), (x + rx, y))?;
    out.push_str("h\n");
    Some(())
}
fn shape(name: &str, a: &mut Attrs) -> Option<String> {
    let mut s = String::new();
    match name {
        "path" => return path(&a.remove("d").unwrap_or_default()),
        "rect" => {
            let x = attr_len(a, "x", 0.)?;
            let y = attr_len(a, "y", 0.)?;
            let w = attr_len(a, "width", 0.)?;
            let h = attr_len(a, "height", 0.)?;
            let rx = match a.remove("rx") {
                Some(v) => Some(length(&v)?),
                None => None,
            };
            let ry = match a.remove("ry") {
                Some(v) => Some(length(&v)?),
                None => None,
            };
            if w < 0. || h < 0. || rx.is_some_and(|r| r < 0.) || ry.is_some_and(|r| r < 0.) {
                return None;
            }
            if w == 0. || h == 0. {
                return Some(s);
            }
            let (rx, ry) = (
                rx.or(ry).unwrap_or(0.).min(w / 2.),
                ry.or(rx).unwrap_or(0.).min(h / 2.),
            );
            let r = x + w;
            let b = y + h;
            if rx == 0. || ry == 0. {
                point(&mut s, (x, y), "m")?;
                point(&mut s, (r, y), "l")?;
                point(&mut s, (r, b), "l")?;
                point(&mut s, (x, b), "l")?;
            } else {
                let k = 0.5522847498307936;
                point(&mut s, (x + rx, y), "m")?;
                point(&mut s, (r - rx, y), "l")?;
                cubic(
                    &mut s,
                    (r - rx + k * rx, y),
                    (r, y + ry - k * ry),
                    (r, y + ry),
                )?;
                point(&mut s, (r, b - ry), "l")?;
                cubic(
                    &mut s,
                    (r, b - ry + k * ry),
                    (r - rx + k * rx, b),
                    (r - rx, b),
                )?;
                point(&mut s, (x + rx, b), "l")?;
                cubic(
                    &mut s,
                    (x + rx - k * rx, b),
                    (x, b - ry + k * ry),
                    (x, b - ry),
                )?;
                point(&mut s, (x, y + ry), "l")?;
                cubic(
                    &mut s,
                    (x, y + ry - k * ry),
                    (x + rx - k * rx, y),
                    (x + rx, y),
                )?;
            }
            s.push_str("h\n");
        }
        "circle" | "ellipse" => {
            let x = attr_len(a, "cx", 0.)?;
            let y = attr_len(a, "cy", 0.)?;
            let (rx, ry) = if name == "circle" {
                let r = attr_len(a, "r", 0.)?;
                (r, r)
            } else {
                (attr_len(a, "rx", 0.)?, attr_len(a, "ry", 0.)?)
            };
            ellipse(&mut s, x, y, rx, ry)?;
        }
        "line" => {
            let x = attr_len(a, "x1", 0.)?;
            let y = attr_len(a, "y1", 0.)?;
            let x2 = attr_len(a, "x2", 0.)?;
            let y2 = attr_len(a, "y2", 0.)?;
            point(&mut s, (x, y), "m")?;
            point(&mut s, (x2, y2), "l")?;
        }
        "polyline" | "polygon" => {
            let v = nums(&a.remove("points").unwrap_or_default(), 65536)?;
            if v.len() % 2 != 0 {
                return None;
            }
            for (i, p) in v.as_chunks::<2>().0.iter().enumerate() {
                point(&mut s, (p[0], p[1]), if i == 0 { "m" } else { "l" })?;
            }
            if name == "polygon" && !v.is_empty() {
                s.push_str("h\n");
            }
        }
        _ => return None,
    }
    Some(s)
}
// User-space percent gradients are supported for the straightforward viewport
// coordinate cases; ambiguous letterboxed/nonzero-origin viewBox percentages
// remain strict unsupported until independently verified.
fn viewport(a: &mut Attrs) -> Option<(Matrix, Option<P>)> {
    let view = if let Some(v) = a.remove("viewBox") {
        let v = nums(&v, 4)?;
        let [x, y, w, h]: [f64; 4] = v.try_into().ok()?;
        if w <= 0. || h <= 0. {
            return None;
        }
        Some((x, y, w, h))
    } else {
        None
    };
    let w = attr_len(a, "width", view.map_or(300., |v| v.2))?;
    let h = attr_len(a, "height", view.map_or(150., |v| v.3))?;
    if w <= 0. || h <= 0. {
        return None;
    }
    let par = a
        .remove("preserveAspectRatio")
        .unwrap_or_else(|| "xMidYMid meet".into());
    let base = mul(translate(0., 1.), scale(1. / w, -1. / h))?;
    let Some((x, y, vw, vh)) = view else {
        return Some((base, Some((w, h))));
    };
    let v = if par == "none" {
        mul(scale(w / vw, h / vh), translate(-x, -y))?
    } else {
        let mut p = par.split_whitespace();
        let a = p.next()?;
        let s = match p.next().unwrap_or("meet") {
            "meet" => (w / vw).min(h / vh),
            "slice" => (w / vw).max(h / vh),
            _ => return None,
        };
        if p.next().is_some() {
            return None;
        }
        let align = match a {
            "xMinYMin" => (0., 0.),
            "xMidYMin" => (0.5, 0.),
            "xMaxYMin" => (1., 0.),
            "xMinYMid" => (0., 0.5),
            "xMidYMid" => (0.5, 0.5),
            "xMaxYMid" => (1., 0.5),
            "xMinYMax" => (0., 1.),
            "xMidYMax" => (0.5, 1.),
            "xMaxYMax" => (1., 1.),
            _ => return None,
        };
        mul(
            translate((w - vw * s) * align.0, (h - vh * s) * align.1),
            mul(scale(s, s), translate(-x, -y))?,
        )?
    };
    let m = mul(base, v)?;
    // PDF's decimal matrix coefficients must not round a nonzero axis to zero.
    if m[0].abs() < 1e-9 || m[3].abs() < 1e-9 {
        return None;
    }
    let same_ratio = (w / vw - h / vh).abs() <= 1e-10 * (w / vw).max(h / vh);
    let percent = if x == 0. && y == 0. && (par == "none" || same_ratio) {
        Some((vw, vh))
    } else {
        None
    };
    Some((m, percent))
}

#[derive(Clone)]
struct Frame {
    name: String,
    style: Style,
    matrix: Matrix,
    clips: Vec<svg_clip::Use>,
}
/// Check the narrow XML declaration grammar using checked attributes. The
/// source has already been decoded as UTF-8, so conflicting encodings fail.
/// XML declarations may occur only as the first event after a single BOM.
fn declaration(raw: &[u8], ascii: bool) -> Option<()> {
    let text = std::str::from_utf8(raw).ok()?;
    if !text.starts_with("xml") {
        return None;
    }
    let start = BytesStart::from_content(text, 3);
    let mut state = 0;
    for item in start.attributes() {
        let item = item.ok()?;
        let value = item.value.as_ref();
        state = match (state, item.key.as_ref()) {
            (0, b"version") if matches!(value, b"1.0" | b"1.1") => 1,
            (1, b"encoding")
                if value.eq_ignore_ascii_case(b"UTF-8")
                    || ascii && value.eq_ignore_ascii_case(b"US-ASCII") =>
            {
                2
            }
            (1 | 2, b"standalone") if matches!(value, b"yes" | b"no") => 3,
            _ => return None,
        };
    }
    (state != 0).then_some(())
}
pub(crate) struct Form {
    pub(crate) stream: Vec<u8>,
    pub(crate) resources: String,
}
struct PendingPaint {
    before: String,
    path: String,
    style: Style,
    matrix: Matrix,
    reference: Option<String>,
    clips: Vec<svg_clip::Use>,
}
// Compiles only the supported subset. All failures discard the complete scene.
pub(crate) fn form(bytes: &[u8]) -> Option<Form> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    let input = std::str::from_utf8(bytes).ok()?;
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.starts_with('\u{feff}') {
        return None;
    }
    if input.chars().any(|c| {
        (c < ' ' && !matches!(c, '\t' | '\r' | '\n')) || matches!(c, '\u{fffe}' | '\u{ffff}')
    }) {
        return None;
    }
    let mut xml = Reader::from_str(input);
    xml.config_mut().check_end_names = true;
    xml.config_mut().check_comments = true;
    let mut stack: Vec<Frame> = Vec::new();
    let mut out = String::new();
    let mut gradients = Gradients::default();
    let mut gradient: Option<(String, Gradient)> = None;
    let mut ids = BTreeSet::new();
    let mut clips = svg_clip::Table::default();
    let mut clip: Option<(String, svg_clip::Clip)> = None;
    let mut clip_uses = BTreeSet::new();
    let mut templates = svg_use::Table::default();
    let mut xlink_declared = false;
    let mut percent_viewport = None;
    let mut pending: Vec<PendingPaint> = Vec::new();
    let mut queued_bytes = 0usize;
    let mut root = false;
    let mut elements = 0;
    let mut first = true;
    loop {
        let event = xml.read_event().ok()?;
        let initial = first;
        first = false;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                elements += 1;
                if elements > MAX_ELEMENTS || stack.len() >= MAX_DEPTH {
                    return None;
                }
                let q = e.name();
                let n = std::str::from_utf8(q.as_ref()).ok()?;
                let mut a = attrs(&e)?;
                let id = a.remove("id");
                if let Some(ref id) = id {
                    if !ids.insert(id.clone()) {
                        return None;
                    }
                }
                let (mut style, mut m, mut active_clips) = if stack.is_empty() {
                    if root || n != "svg" {
                        return None;
                    }
                    root = true;
                    if let Some(ns) = a.remove("xmlns") {
                        if ns != "http://www.w3.org/2000/svg" {
                            return None;
                        }
                    }
                    if let Some(ns) = a.remove("xmlns:xlink") {
                        if ns != "http://www.w3.org/1999/xlink" {
                            return None;
                        }
                        xlink_declared = true;
                    }
                    if let Some(overflow) = a.remove("overflow") {
                        // The Form BBox clips its content to the SVG viewport.
                        if !matches!(overflow.as_str(), "hidden" | "clip") {
                            return None;
                        }
                    }
                    if let Some(v) = a.remove("version") {
                        if !matches!(v.as_str(), "1.0" | "1.1" | "2.0") {
                            return None;
                        }
                    }
                    let (m, percent) = viewport(&mut a)?;
                    percent_viewport = percent;
                    (Style::default(), m, Vec::new())
                } else {
                    let p = stack.last()?;
                    let parent = p.name.as_str();
                    if parent == "clipPath" {
                        clip.as_mut()?.1.shape(n, a)?;
                        if !empty {
                            stack.push(Frame {
                                name: n.into(),
                                style: p.style.clone(),
                                matrix: p.matrix,
                                clips: Vec::new(),
                            });
                        }
                        continue;
                    }
                    if clip.is_some() {
                        return None; // no child elements inside a clip shape
                    }
                    if n == "clipPath" && matches!(parent, "defs" | "svg") {
                        if empty || !p.style.visible || !p.style.display {
                            return None;
                        }
                        clip = Some((id?, svg_clip::Clip::new(a)?));
                        stack.push(Frame {
                            name: n.into(),
                            style: p.style.clone(),
                            matrix: p.matrix,
                            clips: Vec::new(),
                        });
                        continue;
                    }
                    // Definitions are nonpainting. Only local linear/radial gradients
                    // and stop elements are accepted, never inheritance/links.
                    if matches!(parent, "linearGradient" | "radialGradient") {
                        if n != "stop" {
                            return None;
                        }
                        gradient.as_mut()?.1.push_stop(a)?;
                        if !empty {
                            stack.push(Frame {
                                name: n.into(),
                                style: p.style.clone(),
                                matrix: p.matrix,
                                clips: Vec::new(),
                            });
                        }
                        continue;
                    }
                    if parent == "stop" {
                        return None;
                    }
                    if matches!(n, "linearGradient" | "radialGradient")
                        && matches!(parent, "defs" | "svg" | "g")
                    {
                        if empty || gradient.is_some() {
                            return None;
                        }
                        gradient = Some(Gradient::new(
                            a,
                            id?,
                            percent_viewport,
                            n == "radialGradient",
                        )?);
                        stack.push(Frame {
                            name: n.into(),
                            style: p.style.clone(),
                            matrix: p.matrix,
                            clips: Vec::new(),
                        });
                        continue;
                    }
                    if n == "defs" && matches!(parent, "svg" | "g") {
                        if !a.is_empty() {
                            return None;
                        }
                        if !empty {
                            stack.push(Frame {
                                name: n.into(),
                                style: p.style.clone(),
                                matrix: p.matrix,
                                clips: Vec::new(),
                            });
                        }
                        continue;
                    }
                    if parent == "defs" && svg_use::primitive(n) {
                        templates.insert(id?, svg_use::Template::new(n, a)?)?;
                        if !empty {
                            stack.push(Frame {
                                name: n.into(),
                                style: p.style.clone(),
                                matrix: p.matrix,
                                clips: Vec::new(),
                            });
                        }
                        continue;
                    }
                    if !matches!(parent, "svg" | "g") || n == "svg" {
                        return None;
                    }
                    (p.style.clone(), p.matrix, p.clips.clone())
                };
                let ancestor_display = style.display;
                style.display = true;
                let local_clip = style.read(&mut a)?;
                style.display &= ancestor_display;
                if let Some(t) = a.remove("transform") {
                    m = mul(m, transform(&t)?)?;
                }
                let group = matches!(n, "svg" | "g");
                if let Some(id) = local_clip {
                    if n == "use" {
                        return None;
                    } // unverified local use clip coordinate semantics
                    clip_uses.insert((id.clone(), group));
                    active_clips.push(svg_clip::Use {
                        id,
                        matrix: m,
                        group,
                    });
                }
                if n == "use" {
                    let (reference, offset) = svg_use::reference(&mut a, xlink_declared)?;
                    m = mul(m, offset)?;
                    templates.queue()?;
                    queued_bytes = queued_bytes
                        .checked_add(out.len())?
                        .checked_add(reference.len())?
                        .checked_add(64)?;
                    for u in &active_clips {
                        queued_bytes = queued_bytes.checked_add(u.id.len())?.checked_add(64)?;
                    }
                    pending.push(PendingPaint {
                        before: std::mem::take(&mut out),
                        path: String::new(),
                        style: style.clone(),
                        matrix: m,
                        reference: Some(reference),
                        clips: active_clips.clone(),
                    });
                } else if !group {
                    let p = shape(n, &mut a)?;
                    if matches!(&style.fill, Some(Fill::Gradient(_))) || !active_clips.is_empty() {
                        queued_bytes = queued_bytes.checked_add(out.len())?.checked_add(p.len())?;
                        for u in &active_clips {
                            queued_bytes = queued_bytes.checked_add(u.id.len())?.checked_add(64)?;
                        }
                        pending.push(PendingPaint {
                            before: std::mem::take(&mut out),
                            path: p,
                            style: style.clone(),
                            matrix: m,
                            reference: None,
                            clips: active_clips.clone(),
                        });
                    } else {
                        style.paint(&mut out, &p, m)?;
                    }
                }
                if !a.is_empty() || queued_bytes.checked_add(out.len())? > MAX_STREAM {
                    return None;
                }
                if !empty {
                    stack.push(Frame {
                        name: n.to_owned(),
                        style,
                        matrix: m,
                        clips: active_clips,
                    });
                }
            }
            Event::End(e) => {
                let f = stack.pop()?;
                if f.name.as_bytes() != e.name().as_ref() {
                    return None;
                }
                if f.name == "clipPath" {
                    let (id, c) = clip.take()?;
                    clips.insert(id, c)?;
                }
                if matches!(f.name.as_str(), "linearGradient" | "radialGradient") {
                    let (id, g) = gradient.take()?;
                    gradients.insert(id, g)?;
                }
            }
            Event::Text(t) => {
                if !t.as_ref().iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
            }
            Event::Comment(_) => {}
            Event::Decl(d) if initial => {
                declaration(&d, input.is_ascii())?;
            }
            Event::Eof => break,
            // Reject DTD, entities, processing instructions, CDATA and all executable/linked content.
            _ => return None,
        }
    }
    if !root || !stack.is_empty() || gradient.is_some() || clip.is_some() {
        return None;
    }
    for (id, group) in clip_uses {
        clips.validate(&id, group)?;
    }
    if !pending.is_empty() {
        let tail = std::mem::take(&mut out);
        for mut item in pending {
            out.push_str(&item.before);
            let path = if let Some(id) = item.reference.as_deref() {
                templates.instantiate(id, &mut item.style, &mut item.matrix)?
            } else {
                &item.path
            };
            if !item.clips.is_empty() {
                out.push_str("q\n");
                clips.apply(&mut out, &item.clips, path)?;
            }
            if let Some(Fill::Gradient(id)) = &item.style.fill {
                gradients.paint(&mut out, &item.style, id, path, item.matrix)?;
            } else {
                item.style.paint(&mut out, path, item.matrix)?;
            }
            if !item.clips.is_empty() {
                out.push_str("Q\n");
            }
            if out.len() > MAX_STREAM {
                return None;
            }
        }
        out.push_str(&tail);
    }
    let resources = gradients.resources()?;
    if out.len().checked_add(resources.len())? > MAX_STREAM {
        return None;
    }
    Some(Form {
        stream: out.into_bytes(),
        resources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vector_form_contains_normalized_paths_and_transforms() {
        let s=br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="10 20 100 50"><g transform="translate(10 20) rotate(90)" fill="#abc"><path d="M1 2 l3 4 h5 v6 q2 4 6 8 t3 4 z" fill-rule="evenodd"/><circle cx="10" cy="20" r="5" stroke="blue" stroke-width="2"/></g></svg>"##;
        let text = String::from_utf8(form(s).unwrap().stream).unwrap();
        let m = transform("translate(10 20) rotate(90)").unwrap();
        assert!((m[2] + 1.).abs() < 1e-10 && m[4] == 10. && m[5] == 20.);
        assert!(text.contains(" cm\n"));
        assert!(text.contains("0.666667 0.733333 0.800000 rg"));
        assert!(text.contains("f*\n"));
        assert!(text.contains("0.000000 0.000000 1.000000 RG"));
        assert!(text.contains("2.00000000 w 0 J 0 j"));
        assert!(text.contains(" c\n"));
    }
    #[test]
    fn rejects_unsafe_complex_and_malformed_atomically() {
        for x in [
            "<svg><script/></svg>",
            "<svg><image href='file:///secret'/></svg>",
            "<!DOCTYPE svg [<!ENTITY x SYSTEM 'file:///secret'>]><svg/>",
            "<svg><rect width='20' height='20' fill='url(http://example.test)'/></svg>",
            "<svg><rect width='20' height='20'/><text>lost</text></svg>",
            "<svg><g></svg>",
            "<svg/><svg/>",
            "<svg viewBox='0 0 0 0'/>",
            "<svg><rect width='NaN'/></svg>",
            "<svg><g opacity='.5'/></svg>",
            "<svg><rect clip-path='url(#clip)'/></svg>",
        ] {
            assert!(form(x.as_bytes()).is_none(), "{x}");
        }
        let deep = format!(
            "<svg>{}{}</svg>",
            "<g>".repeat(MAX_DEPTH),
            "</g>".repeat(MAX_DEPTH)
        );
        assert!(form(deep.as_bytes()).is_none());
    }
    #[test]
    fn arc_flags_and_quarter_circle() {
        let got = path("M10 0 A10 10 0 01 0 10").unwrap();
        assert_eq!(got,"10.00000000 0.00000000 m\n10.00000000 5.52284750 5.52284750 10.00000000 0.00000000 10.00000000 c\n");
        assert!(path("M10 0 A10 10 0 0 2 0 10").is_none());
    }
    #[test]
    fn viewport_meet_none_slice_and_nonzero_origin() {
        let mut attrs = Attrs::from([
            ("viewBox".into(), "10 20 100 100".into()),
            ("width".into(), "200".into()),
            ("height".into(), "100".into()),
        ]);
        let (m, _) = viewport(&mut attrs).unwrap();
        for (v, want) in m.into_iter().zip([0.005, 0., 0., -0.01, 0.2, 1.2]) {
            assert!((v - want).abs() < 1e-12, "{m:?}");
        }
        let mut attrs = Attrs::from([
            ("viewBox".into(), "0 0 100 100".into()),
            ("width".into(), "200".into()),
            ("height".into(), "100".into()),
            ("preserveAspectRatio".into(), "none".into()),
        ]);
        let (m, _) = viewport(&mut attrs).unwrap();
        assert_eq!(m, [0.01, 0., 0., -0.01, 0., 1.]);
    }
    #[test]
    fn composed_geometry_stroke_miter_and_subpixel_width_fail_safely() {
        for x in [
            r#"<svg width="1" height="1"><path d="M0 0 L1 1" transform="scale(10000000)" stroke="red" stroke-width="10000000"/></svg>"#,
            r#"<svg width="1" height="1"><path d="M0 0 L1 1" stroke="red" stroke-width="10000000"/></svg>"#,
            r#"<svg width="1" height="1"><path d="M0 0 L1 1 L0 1" stroke="red" stroke-miterlimit="10000000"/></svg>"#,
            r#"<svg width="100" height="100"><rect width="100" height="100" transform="scale(0)"/></svg>"#,
            r#"<svg width="100" height="100"><rect width="100" height="100" transform="scale(1e-10)"/></svg>"#,
            r#"<svg width="100" height="100"><path d="M0 0 L10 10" stroke="red" stroke-width="1e-12"/></svg>"#,
        ] {
            assert!(form(x.as_bytes()).is_none(), "{x}");
        }
        assert!(form(br#"<svg width="100" height="100"><g transform="rotate(90 50 50)"><rect width="100" height="100" stroke="blue" stroke-width="2"/></g></svg>"#).is_some());
    }
    #[test]
    fn malformed_xml_declarations_comments_and_ignored_attributes_reject() {
        for x in [
            r#"<?xml version="1.0"?><?xml version="1.0"?><svg/>"#,
            r#" <?xml version="1.0"?><svg/>"#,
            r#"<!--comment--><?xml version="1.0"?><svg/>"#,
            r#"<?xml version="1.0" encoding="UTF-16"?><svg/>"#,
            r#"<?xml version="1.0" version="1.1"?><svg/>"#,
            r#"<?xml version="1.0" extra="x"?><svg/>"#,
            r#"<?xml?><svg/>"#,
            r#"<svg><rect id="invalid<attribute" width="10" height="10"/></svg>"#,
            r#"<svg><!-- malformed -- comment --><rect width="10" height="10"/></svg>"#,
        ] {
            assert!(form(x.as_bytes()).is_none(), "{x}");
        }
        assert!(form("\u{feff}\u{feff}<svg/>".as_bytes()).is_none());
        assert!(form(br#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10"/></svg>"#).is_some());
    }
    #[test]
    fn local_gradient_forward_reference_native_shading_reuse_and_solid_stroke() {
        let f=form(br##"<svg width="200" height="100"><g fill="url(#ramp)" stroke="black" stroke-width="2"><rect x="10" y="5" width="80" height="50"/><circle cx="150" cy="50" r="30"/></g><defs><linearGradient id="ramp" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0" stop-color="red"/><stop offset=".4" stop-color="green"/><stop offset="1" stop-color="blue"/></linearGradient></defs></svg>"##).unwrap();
        let s = String::from_utf8(f.stream).unwrap();
        assert_eq!(s.matches("/Sh0 sh").count(), 2);
        assert_eq!(f.resources.matches("/ShadingType 2").count(), 1);
        assert_eq!(f.resources.matches("/FunctionType 2").count(), 2);
        assert!(f.resources.contains("/FunctionType 3"));
        assert_eq!(s.matches("W n\n").count(), 2);
        assert_eq!(s.matches("S\n").count(), 2);
        assert!(s.contains(
            "80.0000000000 0.0000000000 0.0000000000 50.0000000000 10.0000000000 5.0000000000 cm"
        ));
    }
    #[test]
    fn zero_bbox_ignores_fill_but_preserves_stroke_and_zero_axis_is_solid() {
        let f=form(br##"<svg width="200" height="100"><defs><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><line x1="10" y1="10" x2="100" y2="10" fill="url(#g)" stroke="red"/></svg>"##).unwrap();
        assert!(f.resources.is_empty());
        let s = String::from_utf8(f.stream).unwrap();
        assert!(s.contains("S\n"));
        assert!(!s.contains(" sh\n"));
        let f=form(br##"<svg width="200" height="100"><defs><linearGradient id="g" x1=".5" y1=".5" x2=".5" y2=".5"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##).unwrap();
        assert!(f.resources.is_empty());
        assert!(String::from_utf8(f.stream)
            .unwrap()
            .contains("0.000000 0.000000 1.000000 rg"));
    }
    #[test]
    fn local_use_forward_inheritance_target_style_and_transform_order() {
        let f=form(br##"<svg width="200" height="100" xmlns:xlink="http://www.w3.org/1999/xlink"><g fill="red" stroke="green"><use href="#plain" x="10" y="5" transform="scale(2)" width="100%"/><use xlink:href="#explicit" fill="red" stroke="white" x="50" y="20"/></g><defs><rect id="plain" transform="translate(3 4)" width="20" height="10"/><circle id="explicit" cx="10" cy="10" r="5" style="fill:blue;stroke:black;stroke-width:2"/></defs></svg>"##).unwrap();
        let p = String::from_utf8(f.stream).unwrap();
        assert_eq!(p.matches("B\n").count(), 2);
        assert_eq!(p.matches("1.000000 0.000000 0.000000 rg").count(), 1);
        assert_eq!(p.matches("0.000000 0.000000 1.000000 rg").count(), 1);
        assert!(p.contains("0.000000 0.000000 0.000000 RG"));
        assert!(p.contains(
            "0.0100000000 0.0000000000 0.0000000000 -0.0200000000 0.1300000000 0.8200000000 cm"
        ));
        assert!(f.resources.is_empty());
    }
    #[test]
    fn local_use_ancestor_clip_gradient_and_display_mask() {
        let f=form(br##"<svg width="100" height="100"><g fill="url(#g)" clip-path="url(#c)"><use href="#p" x="10" y="20"/><use href="#p" x="40" y="20" display="none"/></g><defs><rect id="p" width="20" height="20" display="inline"/><clipPath id="c"><rect width="80" height="80"/></clipPath><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs></svg>"##).unwrap();
        let p = String::from_utf8(f.stream).unwrap();
        assert_eq!(p.matches("/Sh0 sh").count(), 1);
        assert_eq!(f.resources.matches("/ShadingType 2").count(), 1);
        // Hidden use remains hidden even if referenced target explicitly
        // declares display:inline.
        assert_eq!(p.matches("W n\n").count(), 3);
    }
    #[test]
    fn local_use_unsafe_missing_recursive_or_unverified_semantics_reject() {
        for s in [
            r##"<svg><use href="#missing"/></svg>"##,
            r##"<svg><use href="https://example.invalid/a.svg#p"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1"/></defs><use xlink:href="#p"/></svg>"##,
            r##"<svg xmlns:xlink="http://www.w3.org/1999/xlink"><defs><rect id="p" width="1" height="1"/></defs><use href="#p" xlink:href="#p"/></svg>"##,
            r##"<svg><defs><use id="p" href="#p"/></defs><use href="#p"/></svg>"##,
            r##"<svg><defs><symbol id="p"><rect width="1" height="1"/></symbol></defs><use href="#p"/></svg>"##,
            r##"<svg><rect id="p" width="1" height="1"/><use href="#p"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1"/></defs><use href="#p" x="50%"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1"/></defs><use href="#p" width="-1"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1" clip-path="url(#c)"/></defs><use href="#p"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1"/></defs><use href="#p" clip-path="url(#c)"/></svg>"##,
            r##"<svg><defs><rect id="p" width="1" height="1"/></defs><use href="#p"><rect width="1" height="1"/></use></svg>"##,
        ] {
            assert!(form(s.as_bytes()).is_none(), "{s}");
        }
    }
    #[test]
    fn local_use_template_instance_and_style_expansion_limits() {
        let mut s = String::from("<svg><defs>");
        for i in 0..257 {
            write!(s, "<rect id='p{i}' width='1' height='1'/>").unwrap();
        }
        s.push_str("</defs></svg>");
        assert!(form(s.as_bytes()).is_none());
        let mut s = String::from("<svg><defs><rect id='p' width='1' height='1'/></defs>");
        for _ in 0..4097 {
            s.push_str("<use href='#p'/>");
        }
        s.push_str("</svg>");
        assert!(form(s.as_bytes()).is_none());
        let mut s = String::from("<svg><defs><rect id='p' width='1' height='1' style='");
        for _ in 0..3000 {
            s.push_str("fill:red;");
        }
        s.push_str("'/></defs>");
        for _ in 0..256 {
            s.push_str("<use href='#p'/>");
        }
        s.push_str("</svg>");
        assert!(s.len() < MAX_BYTES);
        assert!(form(s.as_bytes()).is_none());
    }
    #[test]
    fn local_clip_forward_nested_group_transform_and_stroke() {
        let f=form(br##"<svg width="200" height="100"><g transform="translate(20 0)" clip-path="url(#a)"><g style="clip-path:url(#b)" transform="translate(20 0)"><rect width="140" height="100" fill="red" stroke="blue"/></g><circle cx="40" cy="50" r="10"/></g><defs><clipPath id="a"><rect x="10" y="10" width="100" height="80"/></clipPath><clipPath id="b" transform="translate(5 0)"><path d="M0 0 H140 V100 H0 Z M40 25 H100 V75 H40 Z" clip-rule="evenodd"/></clipPath></defs></svg>"##).unwrap();
        let p = String::from_utf8(f.stream).unwrap();
        assert_eq!(p.matches("W n\n").count(), 2);
        assert_eq!(p.matches("W* n\n").count(), 1);
        assert!(p.contains("0.1500000000 0.9000000000 m"));
        assert!(p.contains("0.2250000000 1.0000000000 m"));
        assert!(p.contains("B\n"));
        assert_eq!(
            p.lines().filter(|s| *s == "q").count(),
            p.lines().filter(|s| *s == "Q").count()
        );
    }
    #[test]
    fn bbox_clip_uses_exact_curve_bounds_with_gradient_and_solid_stroke() {
        let f=form(br##"<svg width="200" height="100"><path d="M0 50 C100 150 100 -50 0 50 Z" fill="url(#g)" stroke="black" clip-path="url(#c)"/><defs><clipPath id="c" clipPathUnits="objectBoundingBox"><rect width="1" height="1"/></clipPath><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs></svg>"##).unwrap();
        let p = String::from_utf8(f.stream).unwrap();
        assert!(p.contains("0.3750000000")); // width 75 / viewport width 200
        assert!(p.contains("0.7886751346"));
        assert_eq!(p.matches("W n\n").count(), 2);
        assert!(p.contains("/Sh0 sh"));
        assert!(p.contains("S\n"));
    }
    #[test]
    fn clip_unsafe_or_unsupported_rejects_atomically() {
        for s in [
            r##"<svg><rect width="10" height="10" clip-path="url(#missing)"/></svg>"##,
            r##"<svg><rect width="10" height="10" clip-path="url(https://example.invalid/a.svg#c)"/></svg>"##,
            r##"<svg><defs><clipPath id="c"><rect width="1" height="1"/><circle r="1"/></clipPath></defs></svg>"##,
            r##"<svg><defs><clipPath id="c"><use href="#c"/></clipPath></defs></svg>"##,
            r##"<svg><defs><clipPath id="c"><rect width="1" height="1" clip-path="url(#c)"/></clipPath></defs></svg>"##,
            r##"<svg><defs><clipPath id="c" clipPathUnits="objectBoundingBox"><rect width="1" height="1"/></clipPath></defs><g clip-path="url(#c)"><rect width="1" height="1"/></g></svg>"##,
            r##"<svg><defs><clipPath id="c" clipPathUnits="objectBoundingBox"><rect width="1px" height="1"/></clipPath></defs></svg>"##,
            r##"<svg width="1" height="1"><defs><clipPath id="c"><rect width="1000000" height="1000000"/></clipPath></defs><rect width="1" height="1" clip-path="url(#c)"/></svg>"##,
            r##"<svg><g clip-path="url(#missing)"/></svg>"##,
        ] {
            assert!(form(s.as_bytes()).is_none(), "{s}");
        }
    }
    #[test]
    fn clip_definition_and_expansion_budgets_are_bounded() {
        let mut svg = String::from("<svg><defs>");
        for i in 0..129 {
            write!(
                svg,
                "<clipPath id='c{i}'><rect width='1' height='1'/></clipPath>"
            )
            .unwrap();
        }
        svg.push_str("</defs></svg>");
        assert!(form(svg.as_bytes()).is_none());
        let mut svg =
            String::from("<svg width='100' height='100'><defs><clipPath id='c'><path d='M0 0 ");
        for i in 0..2000 {
            write!(svg, "L{} {} ", i % 100, (i / 100) % 100).unwrap();
        }
        svg.push_str("Z'/></clipPath></defs><g clip-path='url(#c)'>");
        for _ in 0..128 {
            svg.push_str("<rect width='100' height='100'/>");
        }
        svg.push_str("</g></svg>");
        assert!(svg.len() < MAX_BYTES);
        assert!(form(svg.as_bytes()).is_none());
    }
    #[test]
    fn radial_center_focal_bbox_curve_and_independent_stroke() {
        let f=form(br##"<svg width="200" height="100"><path d="M0 50 C100 150 100 -50 0 50 Z" fill="url(#g)" stroke="black"/><defs><radialGradient id="g" cx=".6" cy=".5" fx=".45" fy=".4" r=".5" fr=".1" gradientTransform="translate(.1 .2)"><stop offset="0" stop-color="red"/><stop offset=".5" stop-color="green"/><stop offset="1" stop-color="blue"/></radialGradient></defs></svg>"##).unwrap();
        assert!(f.resources.contains("/ShadingType 3"));
        assert!(f.resources.contains("/Coords [0.4500000000 0.4000000000 0.1000000000 0.6000000000 0.5000000000 0.5000000000]"));
        let s = String::from_utf8(f.stream).unwrap();
        // Exact cubic extrema: width 75 (control polygon width 100).
        assert!(s.contains("75.0000000000 0.0000000000 0.0000000000 57.735026"));
        assert_eq!(s.matches("/Sh0 sh").count(), 1);
        assert_eq!(s.matches("S\n").count(), 1);
    }
    #[test]
    fn radial_user_space_percent_radius_uses_normalized_viewport_diagonal() {
        let f=form(br##"<svg width="200" height="100"><defs><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="25%" cy="75%" r="50%"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient></defs><rect width="200" height="100" fill="url(#g)"/></svg>"##).unwrap();
        assert!(f.resources.contains("/Coords [50.0000000000 75.0000000000 0.0000000000 50.0000000000 75.0000000000 79.0569415042]"));
    }
    #[test]
    fn radial_rejects_invalid_or_unbounded_geometry_and_links() {
        for extra in [
            "r='-1'",
            "fr='-.1'",
            "r='.000000000001'",
            "fx='2'",
            "fx='1'",
            "fr='.5'",
            "r='.5' fr='.1' fx='.9'",
            "gradientTransform='scale(100000)'",
            "spreadMethod='reflect'",
            "href='#other'",
            "xlink:href='#other'",
        ] {
            let svg = format!(
                r##"<svg width="100" height="100"><defs><radialGradient id="g" {extra}><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##
            );
            assert!(form(svg.as_bytes()).is_none(), "{extra}");
        }
        let f=form(br##"<svg width="100" height="100"><defs><radialGradient id="g" r="0"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##).unwrap();
        assert!(f.resources.is_empty());
        assert!(String::from_utf8(f.stream)
            .unwrap()
            .contains("0.000000 0.000000 1.000000 rg"));
    }
    #[test]
    fn unsafe_external_gradient_links_or_unsupported_paint_reject_atomically() {
        for s in [
            r##"<svg><defs><linearGradient id="g" href="#g"><stop offset="0"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##,
            r##"<svg><rect width="10" height="10" fill="url(https://example.invalid/g.svg#g)"/></svg>"##,
            r##"<svg><defs><linearGradient id="g"><stop offset="0"/></linearGradient><linearGradient id="g"><stop offset="0"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##,
            r##"<svg><rect id="g" width="10" height="10"/><defs><linearGradient id="g"><stop offset="0"/></linearGradient></defs></svg>"##,
            r##"<svg><defs><linearGradient id="g" spreadMethod="repeat"><stop offset="0"/></linearGradient></defs></svg>"##,
            r##"<svg><defs><radialGradient id="g" href="#other"><stop offset="0"/></radialGradient></defs></svg>"##,
            r##"<svg><defs><linearGradient id="g"><stop offset="0" stop-opacity=".5"/></linearGradient></defs></svg>"##,
            r##"<svg><rect width="10" height="10" fill="url(#missing)"/></svg>"##,
            r##"<svg><defs><linearGradient id="g"><stop offset="0"/></linearGradient></defs><rect width="10" height="10" stroke="url(#g)"/></svg>"##,
            r##"<svg><defs><linearGradient id="g" gradientTransform="scale(0)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##,
            r##"<svg><defs><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="0" stop-color="blue"/><stop offset="1" stop-color="green"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##,
        ] {
            assert!(form(s.as_bytes()).is_none(), "{s}");
        }
    }
}
