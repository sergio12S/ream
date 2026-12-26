//! Strict static local SVG gradients as native PDF axial/radial shadings.
//! No href, external paint servers, transparency, or repeat patterns.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const MAX_GRADIENTS: usize = 128;
const MAX_STOPS: usize = 64;
const MAX_TOTAL_STOPS: usize = 2048;

#[derive(Clone)]
pub(super) enum Fill {
    Solid(u32),
    Gradient(String),
}
pub(super) fn local_id(s: &str) -> Option<&str> {
    (!s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')))
    .then_some(s)
}
pub(super) fn fill(s: &str) -> Option<Option<Fill>> {
    let s = s.trim();
    if let Some(v) = s.strip_prefix("url(").and_then(|v| v.strip_suffix(')')) {
        let v = v.trim();
        let v = if v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2
            || v.starts_with('"') && v.ends_with('"') && v.len() >= 2
        {
            &v[1..v.len() - 1]
        } else {
            v
        };
        Some(Some(Fill::Gradient(
            local_id(v.strip_prefix('#')?)?.to_owned(),
        )))
    } else {
        Some(color(s)?.map(Fill::Solid))
    }
}
fn fraction(s: &str) -> Option<f64> {
    if let Some(v) = s.trim().strip_suffix('%') {
        finite(num(v)? / 100.)
    } else {
        num(s)
    }
}

#[derive(Clone, Copy)]
struct Stop {
    offset: f64,
    color: u32,
}
#[derive(Clone, Copy)]
struct Knot {
    offset: f64,
    incoming: u32,
    outgoing: u32,
}

#[derive(Clone, Copy)]
enum Geometry {
    Linear([f64; 4]),
    Radial([f64; 6]),
}

impl Geometry {
    fn valid(&self) -> bool {
        match *self {
            Self::Linear(_) => true,
            Self::Radial([fx, fy, fr, cx, cy, r]) => {
                // Only strictly nested circles support SVG pad extension with
                // an unambiguous native PDF radial shading. Zero outer radius
                // degenerates to the last color. Outside/tangent foci remain
                // unsupported rather than silently moving the focus.
                if fr < 0. || r < 0. {
                    return false;
                }
                if r == 0. {
                    return fr == 0.;
                }
                let checks = |[fx, fy, fr, cx, cy, r]: [f64; 6]| (fx - cx).hypot(fy - cy) + fr < r;
                let coords = [fx, fy, fr, cx, cy, r];
                checks(coords)
                    && checks(coords.map(|v| (v * 1e10).round() / 1e10))
                    && (fr == 0. || (fr * 1e10).round() > 0.)
            }
        }
    }

    fn degenerate(&self) -> bool {
        match *self {
            Self::Linear([x1, y1, x2, y2]) => x1 == x2 && y1 == y2,
            Self::Radial([_, _, _, _, _, r]) => r == 0.,
        }
    }

    fn extent_ok(&self, m: Matrix) -> bool {
        match *self {
            Self::Linear([x1, y1, x2, y2]) => {
                normalized_point_ok(m, (x1, y1)) && normalized_point_ok(m, (x2, y2))
            }
            Self::Radial([_, _, _, cx, cy, r]) => {
                // The nested inner circle is contained in the outer circle.
                let x = m[0] * cx + m[2] * cy + m[4];
                let y = m[1] * cx + m[3] * cy + m[5];
                let rx = r * m[0].hypot(m[2]);
                let ry = r * m[1].hypot(m[3]);
                let ex = x.abs() + rx;
                let ey = y.abs() + ry;
                ex.is_finite()
                    && ey.is_finite()
                    && ex <= MAX_NORMALIZED_EXTENT
                    && ey <= MAX_NORMALIZED_EXTENT
            }
        }
    }
}

pub(super) struct Gradient {
    bbox: bool,
    geometry: Geometry,
    transform: Matrix,
    stops: Vec<Stop>,
    knots: Vec<Knot>,
}
impl Gradient {
    pub(super) fn new(
        mut attrs: Attrs,
        id: String,
        percent_viewport: Option<P>,
        radial: bool,
    ) -> Option<(String, Self)> {
        local_id(&id)?;
        let bbox = match attrs.remove("gradientUnits").as_deref() {
            None | Some("objectBoundingBox") => true,
            Some("userSpaceOnUse") => false,
            _ => return None,
        };
        if attrs.remove("spreadMethod").is_some_and(|v| v != "pad")
            || attrs
                .remove("color-interpolation")
                .is_some_and(|v| v != "sRGB")
        {
            return None;
        }
        let tf = match attrs.remove("gradientTransform") {
            Some(v) => transform(&v)?,
            None => ID,
        };
        if !valid_transform(tf) {
            return None;
        }
        let coordinate = |value: &str, axis: usize| {
            if bbox {
                fraction(value)
            } else if let Some(v) = value.trim().strip_suffix('%') {
                let size = percent_viewport?;
                let extent = match axis {
                    0 => size.0,
                    1 => size.1,
                    _ => size.0.hypot(size.1) / 2_f64.sqrt(),
                };
                finite(num(v)? / 100. * extent)
            } else {
                length(value)
            }
        };
        let mut read =
            |key: &str, default: &str| attrs.remove(key).unwrap_or_else(|| default.to_owned());
        let geometry = if radial {
            let cx = read("cx", "50%");
            let cy = read("cy", "50%");
            let fx = read("fx", &cx);
            let fy = read("fy", &cy);
            Geometry::Radial([
                coordinate(&fx, 0)?,
                coordinate(&fy, 1)?,
                coordinate(&read("fr", "0"), 2)?,
                coordinate(&cx, 0)?,
                coordinate(&cy, 1)?,
                coordinate(&read("r", "50%"), 2)?,
            ])
        } else {
            Geometry::Linear([
                coordinate(&read("x1", "0%"), 0)?,
                coordinate(&read("y1", "0%"), 1)?,
                coordinate(&read("x2", "100%"), 0)?,
                coordinate(&read("y2", "0%"), 1)?,
            ])
        };
        if !geometry.valid() {
            return None;
        }
        // All attributes must be consumed. In particular no href/xlink:href,
        // paint server inheritance, external references, or event handlers.
        if !attrs.is_empty() {
            return None;
        }
        Some((
            id,
            Self {
                bbox,
                geometry,
                transform: tf,
                stops: Vec::new(),
                knots: Vec::new(),
            },
        ))
    }
    pub(super) fn push_stop(&mut self, mut attrs: Attrs) -> Option<()> {
        if self.stops.len() >= MAX_STOPS {
            return None;
        }
        let offset = match attrs.remove("offset") {
            Some(v) => fraction(&v)?,
            None => 0.,
        };
        let mut col = attrs.remove("stop-color").unwrap_or_else(|| "black".into());
        let mut opacity = attrs.remove("stop-opacity").unwrap_or_else(|| "1".into());
        if let Some(s) = attrs.remove("style") {
            for decl in s.split(';').map(str::trim).filter(|d| !d.is_empty()) {
                let (k, v) = decl.split_once(':')?;
                match k.trim() {
                    "stop-color" => col = v.trim().to_owned(),
                    "stop-opacity" => opacity = v.trim().to_owned(),
                    _ => return None,
                }
            }
        }
        if !attrs.is_empty() || fraction(&opacity)? != 1. {
            return None;
        }
        let color = color(&col)??;
        let offset = offset
            .clamp(0., 1.)
            .max(self.stops.last().map_or(0., |s| s.offset));
        self.stops.push(Stop { offset, color });
        Some(())
    }
    fn finish(&mut self) -> Option<()> {
        let first = *self.stops.first()?;
        let last = *self.stops.last()?;
        if first.offset > 0. {
            self.knots.push(Knot {
                offset: 0.,
                incoming: first.color,
                outgoing: first.color,
            });
        }
        for stop in &self.stops {
            if let Some(k) = self.knots.last_mut() {
                if k.offset == stop.offset {
                    k.outgoing = stop.color;
                    continue;
                }
                // The emitted FunctionType3 Bounds must be strictly increasing
                // even after decimal serialization.
                if (k.offset * 1e10).round() >= (stop.offset * 1e10).round() {
                    return None;
                }
            }
            self.knots.push(Knot {
                offset: stop.offset,
                incoming: stop.color,
                outgoing: stop.color,
            });
        }
        if last.offset < 1. {
            if (last.offset * 1e10).round() >= 1e10 {
                return None;
            }
            self.knots.push(Knot {
                offset: 1.,
                incoming: last.color,
                outgoing: last.color,
            });
        }
        // Discontinuous endpoint groups with pad would require a separate mask
        // or external half-plane paint to preserve color outside the axis.
        let a = self.knots.first()?;
        let b = self.knots.last()?;
        if a.incoming != a.outgoing || b.incoming != b.outgoing {
            return None;
        }
        Some(())
    }
    fn solid(&self) -> Option<u32> {
        let last = self.stops.last()?.color;
        if self.geometry.degenerate() || self.stops.iter().all(|s| s.color == last) {
            Some(last)
        } else {
            None
        }
    }
    fn paint_matrix(&self, path: &str) -> Option<Option<Matrix>> {
        if !self.bbox {
            return Some(Some(self.transform));
        }
        let Some([l, t, r, b]) = path_bounds(path)? else {
            return Some(None);
        };
        if r <= l || b <= t {
            return Some(None);
        }
        Some(Some(mul(
            mul(translate(l, t), scale(r - l, b - t))?,
            self.transform,
        )?))
    }
    fn dictionary(&self, out: &mut String) -> Option<()> {
        match self.geometry {
            Geometry::Linear([x1, y1, x2, y2]) => {
                if (x1 * 1e10).round() == (x2 * 1e10).round()
                    && (y1 * 1e10).round() == (y2 * 1e10).round()
                {
                    return None;
                }
                write!(out,"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [{x1:.10} {y1:.10} {x2:.10} {y2:.10}] /Extend [true true] /Function ").ok()?;
            }
            Geometry::Radial([fx, fy, fr, cx, cy, r]) => {
                write!(out,"<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [{fx:.10} {fy:.10} {fr:.10} {cx:.10} {cy:.10} {r:.10}] /Extend [true true] /Function ").ok()?;
            }
        }
        let segments = self.knots.windows(2);
        if self.knots.len() == 2 {
            function2(out, self.knots[0].outgoing, self.knots[1].incoming)?;
        } else {
            out.push_str("<< /FunctionType 3 /Domain [0 1] /Functions [");
            for segment in segments {
                function2(out, segment[0].outgoing, segment[1].incoming)?;
                out.push(' ');
            }
            out.push_str("] /Bounds [");
            for k in self.knots.iter().skip(1).take(self.knots.len() - 2) {
                write!(out, "{:.10} ", k.offset).ok()?;
            }
            out.push_str("] /Encode [");
            for _ in 1..self.knots.len() {
                out.push_str("0 1 ");
            }
            out.push_str("] >>");
        }
        out.push_str(" >>");
        Some(())
    }
}
fn color_array(out: &mut String, c: u32) -> Option<()> {
    write!(
        out,
        "[{:.8} {:.8} {:.8}]",
        ((c >> 16) & 255) as f64 / 255.,
        ((c >> 8) & 255) as f64 / 255.,
        (c & 255) as f64 / 255.
    )
    .ok()
}
fn function2(out: &mut String, a: u32, b: u32) -> Option<()> {
    out.push_str("<< /FunctionType 2 /Domain [0 1] /C0 ");
    color_array(out, a)?;
    out.push_str(" /C1 ");
    color_array(out, b)?;
    out.push_str(" /N 1 >>");
    Some(())
}
#[derive(Default)]
pub(super) struct Table {
    ids: BTreeMap<String, usize>,
    gradients: Vec<Gradient>,
    used: BTreeSet<usize>,
    stops: usize,
}
impl Table {
    pub(super) fn insert(&mut self, id: String, mut gradient: Gradient) -> Option<()> {
        if self.gradients.len() >= MAX_GRADIENTS
            || self.ids.contains_key(&id)
            || gradient.stops.len() > MAX_TOTAL_STOPS.saturating_sub(self.stops)
        {
            return None;
        }
        gradient.finish()?;
        self.stops += gradient.stops.len();
        self.ids.insert(id, self.gradients.len());
        self.gradients.push(gradient);
        Some(())
    }
    pub(super) fn paint(
        &mut self,
        out: &mut String,
        style: &Style,
        id: &str,
        path: &str,
        m: Matrix,
    ) -> Option<()> {
        let index = *self.ids.get(id)?;
        let gradient = self.gradients.get(index)?;
        if !style.visible || !style.display || path.is_empty() {
            return Some(());
        }
        if !valid_transform(m) || !path_extent_ok(path, m) {
            return None;
        }
        let Some(gm) = gradient.paint_matrix(path)? else {
            // A zero-width/height objectBoundingBox paint is ignored; solid
            // stroke still renders normally.
            return style.paint_color(out, path, m, None);
        };
        if let Some(col) = gradient.solid() {
            return style.paint_color(out, path, m, Some(col));
        }
        let combined = mul(m, gm)?;
        if !valid_transform(gm)
            || !valid_transform(combined)
            || !gradient.geometry.extent_ok(combined)
        {
            return None;
        }
        // Shape clip is established in shape coordinates before switching to
        // the gradient's independent objectBoundingBox/userSpace transform.
        out.push_str("q\n");
        matrix(out, m);
        out.push_str(path);
        out.push_str(if style.even { "W* n\n" } else { "W n\n" });
        matrix(out, gm);
        writeln!(out, "/Sh{index} sh\nQ").ok()?;
        self.used.insert(index);
        // Gradient affects only fill; ordinary stroke stays in shape space.
        style.paint_color(out, path, m, None)
    }
    pub(super) fn resources(&self) -> Option<String> {
        if self.used.is_empty() {
            return Some(String::new());
        }
        let mut out = String::from("/Shading << ");
        for &i in &self.used {
            write!(out, "/Sh{i} ").ok()?;
            self.gradients.get(i)?.dictionary(&mut out)?;
            out.push(' ');
        }
        out.push_str(">> ");
        (out.len() <= MAX_STREAM).then_some(out)
    }
}

/// Exact axis-aligned bounding box of the emitted line/cubic geometry (not the
/// Bezier control polygon). SVG fill bounding box excludes stroke thickness.
pub(super) fn path_bounds(path: &str) -> Option<Option<[f64; 4]>> {
    let mut bbox: Option<[f64; 4]> = None;
    let mut add = |p: P| {
        if let Some(b) = &mut bbox {
            b[0] = b[0].min(p.0);
            b[1] = b[1].min(p.1);
            b[2] = b[2].max(p.0);
            b[3] = b[3].max(p.1);
        } else {
            bbox = Some([p.0, p.1, p.0, p.1]);
        }
    };
    let mut current = None;
    let mut start = None;
    let mut drawn = false;
    for line in path.lines() {
        if line == "h" {
            if drawn {
                add(current?);
                add(start?);
            }
            current = start;
            continue;
        }
        let (values, op) = line.rsplit_once(' ')?;
        let mut v = values.split_ascii_whitespace();
        let mut read = || {
            Some((
                v.next()?.parse::<f64>().ok()?,
                v.next()?.parse::<f64>().ok()?,
            ))
        };
        match op {
            "m" => {
                let p = read()?;
                current = Some(p);
                start = Some(p);
                drawn = false;
            }
            "l" => {
                let p = read()?;
                add(current?);
                add(p);
                current = Some(p);
                drawn = true;
            }
            "c" => {
                let a = current?;
                let b = read()?;
                let c = read()?;
                let d = read()?;
                add(a);
                add(d);
                for axis in 0..2 {
                    let (a0, b0, c0, d0) = if axis == 0 {
                        (a.0, b.0, c.0, d.0)
                    } else {
                        (a.1, b.1, c.1, d.1)
                    };
                    for t in extrema(a0, b0, c0, d0).into_iter().flatten() {
                        if t > 0. && t < 1. {
                            let ab = mix(a, b, t);
                            let bc = mix(b, c, t);
                            let cd = mix(c, d, t);
                            add(mix(mix(ab, bc, t), mix(bc, cd, t), t));
                        }
                    }
                }
                current = Some(d);
                drawn = true;
            }
            _ => return None,
        }
        if v.next().is_some() {
            return None;
        }
    }
    Some(bbox)
}
fn extrema(a: f64, b: f64, c: f64, d: f64) -> [Option<f64>; 2] {
    // Cubic derivative divided by 3: A*t²+B*t+C.
    let aa = -a + 3. * b - 3. * c + d;
    let bb = 2. * (a - 2. * b + c);
    let cc = b - a;
    if aa.abs() < 1e-12 {
        return [
            if bb.abs() > 1e-12 {
                Some(-cc / bb)
            } else {
                None
            },
            None,
        ];
    }
    let disc = bb * bb - 4. * aa * cc;
    if disc < 0. {
        return [None, None];
    }
    let q = -0.5 * (bb + disc.sqrt().copysign(bb));
    if q == 0. {
        return [Some(-bb / (2. * aa)), None];
    }
    [Some(q / aa), Some(cc / q)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cubic_bbox_uses_extrema_not_control_points() {
        let p = "0.0 0.0 m\n100.0 100.0 100.0 -100.0 0.0 0.0 c\nh\n";
        let [l, t, r, b] = path_bounds(p).unwrap().unwrap();
        assert_eq!(l, 0.);
        assert!((r - 75.).abs() < 1e-9);
        assert!((t + 28.867513459).abs() < 1e-8);
        assert!((b - 28.867513459).abs() < 1e-8);
    }
    #[test]
    fn stop_clamping_and_internal_hard_transition_stitching() {
        let (id, mut g) = Gradient::new(Attrs::new(), "test".into(), None, false).unwrap();
        for (at, col) in [
            ("-5%", "red"),
            (".5", "green"),
            (".5", "blue"),
            ("105%", "white"),
        ] {
            g.push_stop(Attrs::from([
                ("offset".into(), at.into()),
                ("stop-color".into(), col.into()),
            ]))
            .unwrap();
        }
        let mut table = Table::default();
        table.insert(id, g).unwrap();
        table.used.insert(0);
        let res = table.resources().unwrap();
        assert!(res.contains("/ShadingType 2"));
        assert!(res.contains("/FunctionType 3"));
        assert!(res.contains("/Bounds [0.5000000000 ]"));
        assert_eq!(res.matches("/FunctionType 2").count(), 2);
    }
}
