//! Native static subset of Enhanced Metafiles (MS-EMF).
//! Parse record sizes and object handles, never replay a file through GDI.
//! Unknown, external, raster, text, EMF+ and escape records reject the complete form.
use super::svg::{
    cubic, finite, matrix, mul, normalized_point_ok, point, rgb, scale, stroke_extent_ok,
    translate, valid_transform, Matrix, P,
};
use std::{cell::Cell, fmt::Write, rc::Rc};
#[path = "emf_path.rs"]
mod path_bracket;
use path_bracket::{Clip, Slot as PathSlot};

#[path = "wmf.rs"]
mod wmf;
pub(crate) use wmf::form as wmf_form;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_STREAM: usize = 4 * 1024 * 1024;
const MAX_RECORDS: usize = 32_768;
const MAX_HANDLES: usize = 4096;
const MAX_POINTS: usize = 32768;
const MAX_SAVE: usize = 32;
// PDF dash patterns can expand tiny input paths into millions of outline
// segments. Count a conservative control-polygon upper bound per Form.
const MAX_DASH_SEGMENTS: usize = 1_000_000;
const ID: Matrix = [1., 0., 0., 1., 0., 0.];

#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn bytes(self, p: usize, n: usize) -> Option<&'a [u8]> {
        self.0.get(p..p.checked_add(n)?)
    }
    fn u16(self, p: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(p, 2)?.try_into().ok()?))
    }
    fn i16(self, p: usize) -> Option<i16> {
        Some(i16::from_le_bytes(self.bytes(p, 2)?.try_into().ok()?))
    }
    fn u32(self, p: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(p, 4)?.try_into().ok()?))
    }
    fn i32(self, p: usize) -> Option<i32> {
        Some(i32::from_le_bytes(self.bytes(p, 4)?.try_into().ok()?))
    }
    fn f32(self, p: usize) -> Option<f64> {
        finite(f32::from_bits(self.u32(p)?) as f64)
    }
    fn n(self, p: usize) -> Option<f64> {
        finite(self.i32(p)? as f64)
    }
    fn p(self, p: usize) -> Option<P> {
        Some((self.n(p)?, self.n(p + 4)?))
    }
    fn ps(self, p: usize) -> Option<P> {
        Some((self.i16(p)? as f64, self.i16(p + 2)? as f64))
    }
    fn rect(self, p: usize) -> Option<[f64; 4]> {
        Some([self.n(p)?, self.n(p + 4)?, self.n(p + 8)?, self.n(p + 12)?])
    }
    fn mat(self, p: usize) -> Option<Matrix> {
        Some([
            self.f32(p)?,
            self.f32(p + 4)?,
            self.f32(p + 8)?,
            self.f32(p + 12)?,
            self.f32(p + 16)?,
            self.f32(p + 20)?,
        ])
    }
    fn size(self, n: usize) -> Option<()> {
        (self.0.len() == n).then_some(())
    }
}
fn color(raw: u32) -> Option<u32> {
    // ColorRef ordinary RGB only; palette-index and special system colors need
    // a playback palette, not an invented RGB interpretation.
    if raw >> 24 != 0 {
        return None;
    }
    Some(((raw & 255) << 16) | (raw & 0xff00) | ((raw >> 16) & 255))
}
fn apply(m: Matrix, p: P) -> Option<P> {
    Some((
        finite(m[0] * p.0 + m[2] * p.1 + m[4])?,
        finite(m[1] * p.0 + m[3] * p.1 + m[5])?,
    ))
}
#[derive(Clone, Copy, Debug)]
struct Dash {
    values: [f64; 16],
    len: u8,
}
impl Dash {
    const SOLID: Self = Self {
        values: [0.; 16],
        len: 0,
    };
    fn new(v: &[f64]) -> Option<Self> {
        if v.len() > 16
            || v.is_empty()
            || v.iter().any(|n| !n.is_finite() || *n < 0.)
            || v.iter().sum::<f64>() <= 0.
        {
            return None;
        }
        let mut d = Self::SOLID;
        d.values[..v.len()].copy_from_slice(v);
        d.len = v.len() as u8;
        Some(d)
    }
    fn legacy(style: u32) -> Option<Self> {
        // Measured Word PDF export of actual CreatePen cosmetic styles.
        match style {
            0 | 5 => Some(Self::SOLID),
            1 => Self::new(&[2., 2.]),
            2 => Self::new(&[0., 2.]),
            3 => Self::new(&[2., 2., 0., 2.]),
            4 => Self::new(&[2., 2., 0., 2., 0., 2.]),
            _ => None,
        }
    }
    fn write(self, out: &mut String) -> Option<()> {
        if self.len == 0 {
            return Some(());
        }
        out.push('[');
        for n in &self.values[..self.len as usize] {
            write!(out, "{n:.8} ").ok()?;
        }
        out.push_str("] 0 d\n");
        Some(())
    }
}
#[derive(Clone, Copy, Debug)]
struct Pen {
    color: Option<u32>,
    width: f64,
    cap: u8,
    join: u8,
    dash: Dash,
}
const BLACK_PEN: Pen = Pen {
    color: Some(0),
    width: 0.,
    cap: 1,
    join: 1,
    dash: Dash::SOLID,
};
#[derive(Clone, Copy)]
enum Obj {
    Pen(Pen),
    Brush(Option<u32>),
}
fn stock(id: u32) -> Option<Obj> {
    let b = match id {
        0 => Some(0xffffff),
        1 => Some(0xc0c0c0),
        2 => Some(0x808080),
        3 => Some(0x404040),
        4 => Some(0),
        5 => None,
        6 => {
            return Some(Obj::Pen(Pen {
                color: Some(0xffffff),
                ..BLACK_PEN
            }))
        }
        7 => return Some(Obj::Pen(BLACK_PEN)),
        8 => {
            return Some(Obj::Pen(Pen {
                color: None,
                ..BLACK_PEN
            }))
        }
        _ => return None,
    };
    Some(Obj::Brush(b))
}
#[derive(Clone)]
struct Dc {
    pen: Pen,
    brush: Option<u32>,
    pen_id: u32,
    brush_id: u32,
    current: P,
    mode: u32,
    win_org: P,
    view_org: P,
    win_ext: P,
    view_ext: P,
    world: Matrix,
    even: bool,
    miter: f64,
    clips: Vec<Clip>,
    // SaveDC/RestoreDC and temporary paint styles must not replenish this budget.
    dash_used: Rc<Cell<usize>>,
}
impl Default for Dc {
    fn default() -> Self {
        Self {
            pen: BLACK_PEN,
            brush: Some(0xffffff),
            pen_id: 0x80000007,
            brush_id: 0x80000000,
            current: (0., 0.),
            mode: 1,
            win_org: (0., 0.),
            view_org: (0., 0.),
            win_ext: (1., 1.),
            view_ext: (1., 1.),
            world: ID,
            even: true,
            miter: 10.,
            clips: Vec::new(),
            dash_used: Rc::new(Cell::new(0)),
        }
    }
}
impl Dc {
    fn matrix(&self, px_mm: P) -> Option<Matrix> {
        let s = match self.mode {
            1 => (1., 1.), // MM_TEXT
            // physical coordinate systems: page y grows upward
            2 => (px_mm.0 / 10., -px_mm.1 / 10.), // LOMETRIC, 0.1mm
            3 => (px_mm.0 / 100., -px_mm.1 / 100.),
            4 => (px_mm.0 * 0.254, -px_mm.1 * 0.254), // LOENGLISH, hundredths inch
            5 => (px_mm.0 * 0.0254, -px_mm.1 * 0.0254),
            6 => (px_mm.0 * 25.4 / 1440., -px_mm.1 * 25.4 / 1440.),
            // isotropic GDI changes extents on individual calls; reject until that
            // device-dependent ordering is supported.
            8 => (
                self.view_ext.0 / self.win_ext.0,
                self.view_ext.1 / self.win_ext.1,
            ),
            _ => return None,
        };
        if s.0 == 0. || s.1 == 0. {
            return None;
        }
        mul(
            translate(self.view_org.0, self.view_org.1),
            mul(
                scale(s.0, s.1),
                mul(translate(-self.win_org.0, -self.win_org.1), self.world)?,
            )?,
        )
    }
    fn selected(&self, id: u32) -> bool {
        self.pen_id == id || self.brush_id == id
    }
}

#[derive(Clone, Copy)]
enum Cmd {
    Move(P),
    Line(P),
    Cubic(P, P, P),
    Close,
}
fn poly(points: &[P], closed: bool) -> Option<Vec<Cmd>> {
    let (start, tail) = points.split_first()?;
    let mut out = Vec::with_capacity(points.len() + usize::from(closed));
    out.push(Cmd::Move(*start));
    out.extend(tail.iter().copied().map(Cmd::Line));
    if closed {
        out.push(Cmd::Close);
    }
    Some(out)
}
fn bezier(points: &[P]) -> Option<Vec<Cmd>> {
    let (start, tail) = points.split_first()?;
    let (triples, rest) = tail.as_chunks::<3>();
    if triples.is_empty() || !rest.is_empty() {
        return None;
    }
    let mut out = vec![Cmd::Move(*start)];
    out.extend(triples.iter().map(|t| Cmd::Cubic(t[0], t[1], t[2])));
    Some(out)
}
fn rectangle([l, t, r, b]: [f64; 4], diameter: P) -> Option<Vec<Cmd>> {
    if r <= l || b <= t {
        return None;
    }
    let rx = (diameter.0 / 2.).abs().min((r - l) / 2.);
    let ry = (diameter.1 / 2.).abs().min((b - t) / 2.);
    if rx == 0. || ry == 0. {
        return poly(&[(l, t), (r, t), (r, b), (l, b)], true);
    }
    let k = 0.5522847498307936;
    Some(vec![
        Cmd::Move((l + rx, t)),
        Cmd::Line((r - rx, t)),
        Cmd::Cubic((r - rx + k * rx, t), (r, t + ry - k * ry), (r, t + ry)),
        Cmd::Line((r, b - ry)),
        Cmd::Cubic((r, b - ry + k * ry), (r - rx + k * rx, b), (r - rx, b)),
        Cmd::Line((l + rx, b)),
        Cmd::Cubic((l + rx - k * rx, b), (l, b - ry + k * ry), (l, b - ry)),
        Cmd::Line((l, t + ry)),
        Cmd::Cubic((l, t + ry - k * ry), (l + rx - k * rx, t), (l + rx, t)),
        Cmd::Close,
    ])
}
fn ellipse([l, t, r, b]: [f64; 4]) -> Option<Vec<Cmd>> {
    let (rx, ry) = ((r - l) / 2., (b - t) / 2.);
    if rx <= 0. || ry <= 0. {
        return None;
    }
    let (x, y) = (l + rx, t + ry);
    let k = 0.5522847498307936;
    Some(vec![
        Cmd::Move((r, y)),
        Cmd::Cubic((r, y + ry * k), (x + rx * k, b), (x, b)),
        Cmd::Cubic((x - rx * k, b), (l, y + ry * k), (l, y)),
        Cmd::Cubic((l, y - ry * k), (x - rx * k, t), (x, t)),
        Cmd::Cubic((x + rx * k, t), (r, y - ry * k), (r, y)),
        Cmd::Close,
    ])
}
fn emit(out: &mut String, path: &[Cmd], map: Matrix) -> Option<()> {
    for c in path {
        match *c {
            Cmd::Move(p) => point(out, apply(map, p)?, "m")?,
            Cmd::Line(p) => point(out, apply(map, p)?, "l")?,
            Cmd::Cubic(a, b, c) => cubic(out, apply(map, a)?, apply(map, b)?, apply(map, c)?)?,
            Cmd::Close => out.push_str("h\n"),
        }
    }
    Some(())
}
/// EMR_EXTCREATEPEN without a DIB. Only solid/null or explicitly defined
/// positive geometric userstyle dash lengths; other preset/pattern styles stay
/// unsupported until their distinct rendering semantics are verified.
fn extended_pen(b: Bytes<'_>) -> Option<Pen> {
    if b.0.len() < 52 || b.u32(16)? != 0 || b.u32(24)? != 0 {
        return None;
    }
    let style = b.u32(28)?;
    let width = b.u32(32)? as f64;
    if width > 1e7 || style & !0x1ff0f != 0 {
        return None;
    }
    // 0x10000 geometric; 0x00000 cosmetic. Userstyle restricted to geometric.
    let geometric = style & 0x10000 != 0;
    let base = style & 15;
    let cap = match (style >> 8) & 15 {
        0 => 1,
        1 => 2,
        2 => 0,
        _ => return None,
    };
    let join = match (style >> 12) & 15 {
        0 => 1,
        1 => 2,
        2 => 0,
        _ => return None,
    };
    let n = b.u32(48)? as usize;
    // Windows adds an unused zero style-entry DWORD at the end of this record.
    if n > 16 || !(b.0.len() == 52 + 4 * n || b.0.len() == 56 + 4 * n && b.u32(52 + 4 * n)? == 0) {
        return None;
    }
    if !matches!(b.u32(36)?, 0 | 1) {
        return None;
    }
    let col = if base == 5 || b.u32(36)? == 1 {
        None
    } else {
        Some(color(b.u32(40)?)?)
    };
    let dash = match base {
        0 | 5 if n == 0 => Dash::SOLID,
        7 if geometric && n > 0 => {
            let values = (0..n)
                .map(|i| b.u32(52 + 4 * i).map(f64::from))
                .collect::<Option<Vec<_>>>()?;
            if values.iter().any(|v| *v <= 0. || *v > 1e7) {
                return None;
            }
            Dash::new(&values)?
        }
        _ => return None,
    };
    if geometric && width == 0. || !geometric && width > 1. {
        return None;
    }
    Some(Pen {
        color: col,
        width: if geometric { width } else { 0. },
        cap,
        join,
        dash,
    })
}

fn reserve_dash_segments(dc: &Dc, path: &[Cmd], map: Matrix) -> Option<()> {
    let dash = dc.pen.dash;
    if dash.len == 0 {
        return Some(());
    }
    let cycle = dash.values[..dash.len as usize].iter().sum::<f64>();
    if !cycle.is_finite() || cycle <= 0. {
        return None;
    }
    let mut length = 0.;
    let mut subpaths = 0usize;
    let mut current = None;
    let mut start = None;
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    for c in path {
        match *c {
            Cmd::Move(p) => {
                let p = apply(map, p)?;
                current = Some(p);
                start = Some(p);
                subpaths += 1;
            }
            Cmd::Line(p) => {
                let p = apply(map, p)?;
                length += dist(current?, p);
                current = Some(p);
            }
            Cmd::Cubic(a, b, e) => {
                let (a, b, e) = (apply(map, a)?, apply(map, b)?, apply(map, e)?);
                length += dist(current?, a) + dist(a, b) + dist(b, e);
                current = Some(e);
            }
            Cmd::Close => {
                length += dist(current?, start?);
                current = start;
            }
        }
    }
    // A phase can restart at every Move. The control polygon overestimates
    // cubic arc length, preventing a renderer-expansion bypass via Beziers.
    let segments = ((length / cycle).ceil() + subpaths as f64) * f64::from(dash.len);
    let consumed = dc.dash_used.get();
    if !segments.is_finite()
        || segments < 0.
        || segments > MAX_DASH_SEGMENTS.saturating_sub(consumed) as f64
    {
        return None;
    }
    dc.dash_used.set(consumed + segments as usize);
    Some(())
}

fn paint(
    out: &mut String,
    dc: &Dc,
    norm: Matrix,
    px_mm: P,
    path: &[Cmd],
    fill: bool,
) -> Option<()> {
    let world = dc.matrix(px_mm)?;
    let m = mul(norm, world)?;
    if !valid_transform(m) {
        return None;
    }
    let check = |p: P| normalized_point_ok(m, p);
    if !path.iter().all(|c| match *c {
        Cmd::Move(p) | Cmd::Line(p) => check(p),
        Cmd::Cubic(a, b, c) => check(a) && check(b) && check(c),
        Cmd::Close => true,
    }) {
        return None;
    }
    let fill = dc.brush.filter(|_| fill);
    let stroke = dc.pen.color;
    if fill.is_none() && stroke.is_none() {
        return Some(());
    }
    // A width-zero cosmetic pen is one recording-device pixel independent of the
    // logical/world transforms. Paint its transformed outline separately.
    let cosmetic = stroke.is_some() && dc.pen.width == 0.;
    if stroke.is_some() {
        let (width, pen_map, dash_map) = if cosmetic {
            (1., norm, world)
        } else {
            (dc.pen.width, m, ID)
        };
        if !valid_transform(pen_map) || !stroke_extent_ok(pen_map, width, dc.pen.join, dc.miter) {
            return None;
        }
        reserve_dash_segments(dc, path, dash_map)?;
    }
    let clipped = path_bracket::emit_clips(out, dc, norm)?;
    if !cosmetic || fill.is_some() {
        out.push_str("q\n");
        matrix(out, m);
        if let Some(c) = fill {
            rgb(out, c, false);
        }
        if let Some(c) = stroke.filter(|_| !cosmetic) {
            rgb(out, c, true);
            writeln!(
                out,
                "{:.8} w {} J {} j {} M",
                dc.pen.width, dc.pen.cap, dc.pen.join, dc.miter
            )
            .ok()?;
            dc.pen.dash.write(out)?;
        }
        emit(out, path, ID)?;
        out.push_str(
            match (fill.is_some(), stroke.is_some() && !cosmetic, dc.even) {
                (true, true, true) => "B*\n",
                (true, true, false) => "B\n",
                (true, false, true) => "f*\n",
                (true, false, false) => "f\n",
                (false, true, _) => "S\n",
                _ => "n\n",
            },
        );
        out.push_str("Q\n");
    }
    if cosmetic {
        out.push_str("q\n");
        matrix(out, norm);
        rgb(out, stroke?, true);
        writeln!(out, "1 w {} J {} j {} M", dc.pen.cap, dc.pen.join, dc.miter).ok()?;
        dc.pen.dash.write(out)?;
        emit(out, path, world)?;
        out.push_str("S\nQ\n");
    }
    if clipped {
        out.push_str("Q\n");
    }
    (out.len() <= MAX_STREAM).then_some(())
}

struct Header {
    size: usize,
    records: usize,
    handles: usize,
    norm: Matrix,
    px_mm: P,
}
fn header(b: Bytes<'_>) -> Option<Header> {
    if b.u32(0)? != 1 {
        return None;
    }
    let size = b.u32(4)? as usize;
    if size < 88
        || !size.is_multiple_of(4)
        || size > b.0.len()
        || b.u32(40)? != 0x464d4520
        || b.u32(44)? != 0x10000
    {
        return None;
    }
    if b.u32(48)? as usize != b.0.len() {
        return None;
    }
    let records = b.u32(52)? as usize;
    let handles = b.u16(56)? as usize;
    if !(2..=MAX_RECORDS).contains(&records)
        || !(1..=MAX_HANDLES).contains(&handles)
        || b.u32(68)? != 0
    {
        return None;
    }
    let description = b.u32(60)? as usize;
    let off = b.u32(64)? as usize;
    let fixed = if description > 0 {
        if off < 88
            || !off.is_multiple_of(4)
            || off.checked_add(description.checked_mul(2)?)? > size
        {
            return None;
        }
        off
    } else {
        size
    };
    if fixed >= 100 && (b.u32(88)? != 0 || b.u32(92)? != 0 || b.u32(96)? != 0) {
        return None;
    }
    let (dx, dy) = b.p(72)?;
    let (mx, my) = if fixed >= 108 && (b.i32(100)? > 0 && b.i32(104)? > 0) {
        (b.n(100)? / 1000., b.n(104)? / 1000.)
    } else {
        b.p(80)?
    };
    if dx <= 0. || dy <= 0. || mx <= 0. || my <= 0. {
        return None;
    }
    let px_mm = (dx / mx, dy / my);
    let [l, t, r, bot] = b.rect(24)?;
    if r <= l || bot <= t {
        return None;
    }
    let (x, y) = (l * px_mm.0 / 100., t * px_mm.1 / 100.);
    let (w, h) = ((r - l) * px_mm.0 / 100., (bot - t) * px_mm.1 / 100.);
    if w < 1e-3 || h < 1e-3 {
        return None;
    }
    let norm = mul(
        translate(0., 1.),
        mul(scale(1. / w, -1. / h), translate(-x, -y))?,
    )?;
    Some(Header {
        size,
        records,
        handles,
        norm,
        px_mm,
    })
}
fn points(b: Bytes<'_>, short: bool) -> Option<Vec<P>> {
    let n = b.u32(24)? as usize;
    let stride = if short { 4 } else { 8 };
    if n > MAX_POINTS || b.0.len() != 28 + n.checked_mul(stride)? {
        return None;
    }
    (0..n)
        .map(|i| {
            let p = 28 + i * stride;
            if short {
                b.ps(p)
            } else {
                b.p(p)
            }
        })
        .collect()
}
fn poly_groups(b: Bytes<'_>, short: bool, closed: bool) -> Option<Vec<Cmd>> {
    let groups = b.u32(24)? as usize;
    let n = b.u32(28)? as usize;
    if groups == 0 || groups > MAX_POINTS || n > MAX_POINTS {
        return None;
    }
    let start = 32 + 4 * groups;
    let stride = if short { 4 } else { 8 };
    if b.0.len() != start + n.checked_mul(stride)? {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    for g in 0..groups {
        let count = b.u32(32 + 4 * g)? as usize;
        if count < 2 || count > n - i {
            return None;
        }
        let pts = (i..i + count)
            .map(|j| {
                if short {
                    b.ps(start + stride * j)
                } else {
                    b.p(start + stride * j)
                }
            })
            .collect::<Option<Vec<_>>>()?;
        out.extend(poly(&pts, closed)?);
        i += count;
    }
    (i == n).then_some(out)
}
/// A SetWinMetaFileBits conversion can preserve the equivalent legacy WMF in
/// the first public comment. Win32 specifies that the normal EMF drawing
/// records are authoritative; never parse or replay the embedded alternate.
/// [MS-EMF] 2.3.3.4.4 and Win32 GdiComment, GDICOMMENT_WINDOWS_METAFILE.
fn legacy_wmf_comment(b: Bytes<'_>, whole: &[u8]) -> Option<()> {
    let data = b.u32(8)? as usize;
    let end = 12usize.checked_add(data)?;
    let padded = end.checked_add(3)? & !3;
    if data < 24
        || b.0.len() != padded
        || b.u32(12)? != 0x43494447
        || b.u32(16)? != 0x80000001
        || !matches!(b.u16(20)?, 0x100 | 0x300)
        || b.u16(22)? != 0
        || b.u32(28)? != 0
    {
        return None;
    }
    let embedded = b.u32(32)? as usize;
    if embedded < 18 || !embedded.is_multiple_of(2) || embedded != data.checked_sub(24)? {
        return None;
    }
    // Additive 32-bit checksum specified for the enclosing enhanced metafile.
    // This is integrity/format validation, not proof of trust. The legacy
    // bytes remain opaque and are never passed to any decoder.
    let (words, tail) = whole.as_chunks::<4>();
    if !tail.is_empty()
        || words.iter().fold(0u32, |sum, word| {
            sum.wrapping_add(u32::from_le_bytes(*word))
        }) != 0
    {
        return None;
    }
    Some(())
}
fn valid_text_alignment(flags: u32) -> bool {
    flags & !0x11f == 0 && matches!(flags & 6, 0 | 2 | 6) && matches!(flags & 0x18, 0 | 8 | 0x18)
}

pub(crate) fn form(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let h = header(Bytes(bytes))?;
    let mut cursor = h.size;
    let mut records = 1;
    let mut out = String::new();
    let mut dc = Dc::default();
    let mut bracket = PathSlot::default();
    let mut stack: Vec<Dc> = Vec::new();
    let mut objects = vec![None; h.handles];
    let mut eof = false;
    let mut legacy = false;
    let mut terminal_cleanup = false;
    while cursor < bytes.len() {
        records += 1;
        if records > h.records {
            return None;
        }
        let tail = Bytes(bytes.get(cursor..)?);
        let ty = tail.u32(0)?;
        let size = tail.u32(4)? as usize;
        if size < 8 || !size.is_multiple_of(4) {
            return None;
        }
        let b = Bytes(tail.bytes(0, size)?);
        cursor += size;
        // Some exporters delete the still-selected pen or brush as final
        // housekeeping. We do not infer subsequent GDI selection state; only
        // a terminal delete chain and EOF are accepted after this transition.
        if terminal_cleanup && !matches!(ty, 40 | 14) {
            return None;
        }
        match ty {
            14 => {
                // EMR_EOF, no palette or private payload
                b.size(20)?;
                if b.u32(8)? != 0 || b.u32(16)? != 20 || cursor != bytes.len() {
                    return None;
                }
                eof = true;
                break;
            }
            17 => {
                b.size(12)?;
                dc.mode = b.u32(8)?;
                if !matches!(dc.mode, 1..=6 | 8) {
                    return None;
                }
            }
            9 | 11 => {
                b.size(16)?;
                // Window/viewport extents affect only anisotropic/isotropic modes.
                if dc.mode == 8 {
                    let p = b.p(8)?;
                    if p.0 == 0. || p.1 == 0. {
                        return None;
                    }
                    if ty == 9 {
                        dc.win_ext = p;
                    } else {
                        dc.view_ext = p;
                    }
                }
            }
            10 | 12 => {
                b.size(16)?;
                let p = b.p(8)?;
                if ty == 10 {
                    dc.win_org = p;
                } else {
                    dc.view_org = p;
                }
            }
            31 | 32 => {
                // Scale viewport/window extent, respectively.
                b.size(24)?;
                if dc.mode == 8 {
                    let (xn, xd, yn, yd) = (b.n(8)?, b.n(12)?, b.n(16)?, b.n(20)?);
                    if xd == 0. || yd == 0. {
                        return None;
                    }
                    let p = if ty == 31 {
                        &mut dc.view_ext
                    } else {
                        &mut dc.win_ext
                    };
                    *p = (
                        finite((p.0 * xn / xd).round())?,
                        finite((p.1 * yn / yd).round())?,
                    );
                    if p.0 == 0. || p.1 == 0. {
                        return None;
                    }
                }
            }
            18 => {
                b.size(12)?;
                if !matches!(b.u32(8)?, 1 | 2) {
                    return None;
                }
            } // transparent/opaque irrelevant for solids
            19 => {
                b.size(12)?;
                dc.even = match b.u32(8)? {
                    1 => true,
                    2 => false,
                    _ => return None,
                };
            }
            20 => {
                b.size(12)?;
                if b.u32(8)? != 13 {
                    return None;
                }
            } // only copy pen raster operation
            13 => {
                b.size(16)?;
            } // brush origin: solid brushes only
            22 => {
                b.size(12)?;
                if !valid_text_alignment(b.u32(8)?) {
                    return None;
                }
            } // text drawing remains unsupported, so alignment has no effect
            24 | 25 => {
                b.size(12)?;
                color(b.u32(8)?)?;
            } // text/background color unused by supported draw ops
            27 => {
                b.size(16)?;
                dc.current = b.p(8)?;
                if bracket.recording() {
                    bracket.append(&[Cmd::Move(dc.current)], dc.matrix(h.px_mm)?, false)?;
                }
            }
            30 => {
                b.size(24)?;
                if bracket.recording() {
                    return None;
                }
                let map = dc.matrix(h.px_mm)?;
                path_bracket::intersect_rect(&mut dc, b.rect(8)?, map)?;
                path_bracket::saved_clip_budget(&dc, &stack)?;
            }
            33 => {
                b.size(8)?;
                if stack.len() >= MAX_SAVE || bracket.recording() {
                    return None;
                }
                stack.push(dc.clone());
            }
            34 => {
                b.size(12)?;
                if bracket.recording() {
                    return None;
                }
                let n = b.i32(8)?;
                if n >= 0 {
                    return None;
                }
                let n = n.unsigned_abs() as usize;
                let at = stack.len().checked_sub(n)?;
                dc = stack.get(at)?.clone();
                stack.truncate(at);
            }
            35 => {
                b.size(32)?;
                dc.world = b.mat(8)?;
            }
            36 => {
                b.size(36)?;
                let m = b.mat(8)?;
                dc.world = match b.u32(32)? {
                    1 => ID,
                    // XFORM uses GDI's row-vector multiplication terminology;
                    // the shared PDF matrix helper composes column vectors.
                    2 => mul(dc.world, m)?,
                    3 => mul(m, dc.world)?,
                    4 => m,
                    _ => return None,
                };
            }
            37 => {
                b.size(12)?;
                let id = b.u32(8)?;
                let o = if id & 0x80000000 != 0 {
                    stock(id & 0x7fffffff)?
                } else {
                    objects.get(id as usize)?.as_ref().copied()?
                };
                match o {
                    Obj::Pen(p) => {
                        dc.pen = p;
                        dc.pen_id = id;
                    }
                    Obj::Brush(c) => {
                        dc.brush = c;
                        dc.brush_id = id;
                    }
                }
            }
            38 => {
                // CreatePen: solid or null. Width-zero is a cosmetic pixel.
                b.size(28)?;
                let id = b.u32(8)? as usize;
                let width = b.n(16)?;
                if id == 0 || width < 0. || b.i32(20)? != 0 {
                    return None;
                }
                let slot = objects.get_mut(id)?;
                if slot.is_some() {
                    return None;
                }
                let style = b.u32(12)?;
                let dash = Dash::legacy(style)?;
                let col = if style == 5 {
                    None
                } else {
                    Some(color(b.u32(24)?)?)
                };
                // Width >1 with a legacy dash is not a reliably dashed pen.
                if dash.len > 0 && width > 1. {
                    return None;
                }
                *slot = Some(Obj::Pen(Pen {
                    color: col,
                    width: if dash.len > 0 { 0. } else { width },
                    join: if dash.len > 0 { 0 } else { BLACK_PEN.join },
                    dash,
                    ..BLACK_PEN
                }));
            }
            39 => {
                // CreateBrushIndirect: solid or null.
                b.size(24)?;
                let id = b.u32(8)? as usize;
                if id == 0 {
                    return None;
                }
                let slot = objects.get_mut(id)?;
                if slot.is_some() {
                    return None;
                }
                let col = match b.u32(12)? {
                    0 => Some(color(b.u32(16)?)?),
                    1 => None,
                    _ => return None,
                };
                *slot = Some(Obj::Brush(col));
            }
            40 => {
                b.size(12)?;
                let id = b.u32(8)?;
                if id == 0 || id & 0x80000000 != 0 || stack.iter().any(|s| s.selected(id)) {
                    return None;
                }
                if dc.selected(id) {
                    if !stack.is_empty() || bracket.recording() {
                        return None;
                    }
                    terminal_cleanup = true;
                }
                objects.get_mut(id as usize)?.take()?;
            }
            42..=44 => {
                b.size(if ty == 44 { 32 } else { 24 })?;
                let box_ = b.rect(8)?;
                let p = match ty {
                    42 => ellipse(box_)?,
                    43 => rectangle(box_, (0., 0.))?,
                    _ => rectangle(box_, b.p(24)?)?,
                };
                path_bracket::submit(&mut out, &dc, &h, &mut bracket, &p, true, false)?;
            }
            48 => {
                b.size(12)?;
                // Only default palette; every supported drawing color is
                // literal RGB, not an indexed or palette-relative value.
                if b.u32(8)? != 0x8000000f {
                    return None;
                }
            }
            54 => {
                b.size(16)?;
                let p = b.p(8)?;
                path_bracket::submit(
                    &mut out,
                    &dc,
                    &h,
                    &mut bracket,
                    &[Cmd::Move(dc.current), Cmd::Line(p)],
                    false,
                    true,
                )?;
                dc.current = p;
            }
            58 => {
                b.size(12)?;
                let m = b.f32(8)?;
                if m < 1. {
                    return None;
                }
                dc.miter = m;
            }
            59 => {
                b.size(8)?;
                bracket.begin(dc.matrix(h.px_mm)?)?;
            }
            60 => {
                b.size(8)?;
                bracket.end(dc.matrix(h.px_mm)?)?;
            }
            61 => {
                b.size(8)?;
                bracket.close(dc.matrix(h.px_mm)?)?;
            }
            62..=64 => {
                b.size(24)?;
                let (m, mut path) = bracket.take()?;
                // Path device position and current pen transforms need separate
                // handling if changed between construction and painting.
                if m != dc.matrix(h.px_mm)? {
                    return None;
                }
                let mut style = dc.clone();
                if ty == 62 {
                    style.pen.color = None;
                }
                if ty == 63 {
                    path = path_bracket::close_figures(path)?;
                }
                if !path.is_empty() {
                    paint(&mut out, &style, h.norm, h.px_mm, &path, ty != 64)?;
                }
            }
            67 => {
                b.size(12)?;
                let (map, path) = bracket.take()?;
                let even = dc.even;
                path_bracket::add_clip(&mut dc, path, map, even, b.u32(8)?)?;
                path_bracket::saved_clip_budget(&dc, &stack)?;
            }
            68 => {
                b.size(8)?;
                bracket.abort();
            }
            70 => {
                if records != 2 || legacy {
                    return None;
                }
                legacy_wmf_comment(b, bytes)?;
                legacy = true;
            }
            75 => {
                if bracket.recording() {
                    return None;
                }
                let map = dc.matrix(h.px_mm)?;
                path_bracket::region(&mut dc, b, map)?;
                path_bracket::saved_clip_budget(&dc, &stack)?;
            }
            95 => {
                let id = b.u32(8)? as usize;
                if id == 0 {
                    return None;
                }
                let slot = objects.get_mut(id)?;
                if slot.is_some() {
                    return None;
                }
                *slot = Some(Obj::Pen(extended_pen(b)?));
            }
            2..=6 | 85..=89 => {
                let short = ty >= 85;
                let code = if short { ty - 83 } else { ty };
                let mut pts = points(b, short)?;
                let to = matches!(code, 5 | 6);
                if to {
                    pts.insert(0, dc.current);
                }
                if pts.len() < 2 {
                    return None;
                }
                let closed = code == 3;
                let path = if matches!(code, 2 | 5) {
                    bezier(&pts)?
                } else {
                    poly(&pts, closed)?
                };
                path_bracket::submit(&mut out, &dc, &h, &mut bracket, &path, closed, to)?;
                if to {
                    dc.current = *pts.last()?;
                }
            }
            7 | 8 | 90 | 91 => {
                let closed = matches!(ty, 8 | 91);
                let path = poly_groups(b, ty >= 90, closed)?;
                path_bracket::submit(&mut out, &dc, &h, &mut bracket, &path, closed, false)?;
            }
            _ => return None,
        }
    }
    if !eof
        || records != h.records
        || !stack.is_empty()
        || bracket.recording()
        || legacy && out.is_empty()
    {
        return None;
    }
    Some(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(typ: u32, p: &[i32]) -> Vec<u8> {
        let mut out = typ.to_le_bytes().to_vec();
        out.extend_from_slice(&(8 + 4 * p.len() as u32).to_le_bytes());
        for n in p {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out
    }
    fn metafile(records: Vec<Vec<u8>>) -> Vec<u8> {
        let end = record(14, &[0, 16, 20]);
        let n = records.len() + 2;
        let len = 88 + end.len() + records.iter().map(Vec::len).sum::<usize>();
        let mut h = record(
            1,
            &[
                0, 0, 100, 50, 0, 0, 1000, 500, 0x464d4520, 0x10000, len as i32, n as i32, 4, 0, 0,
                0, 1000, 1000, 100, 100,
            ],
        );
        assert_eq!(h.len(), 88);
        for r in records {
            h.extend_from_slice(&r);
        }
        h.extend_from_slice(&end);
        h
    }
    // Opaque alternate data is intentionally arbitrary; the parser may
    // inspect its enclosing lengths/checksum, but must not interpret it.
    fn legacy_record() -> Vec<u8> {
        record(
            70,
            &[
                44,
                0x43494447,
                0x80000001u32 as i32,
                0x300,
                0,
                0,
                20,
                1,
                2,
                3,
                4,
                5,
            ],
        )
    }
    fn seal_legacy(v: &mut [u8]) {
        let at = 88 + 24;
        v[at..at + 4].fill(0);
        let sum = v
            .as_chunks::<4>()
            .0
            .iter()
            .fold(0u32, |s, w| s.wrapping_add(u32::from_le_bytes(*w)));
        v[at..at + 4].copy_from_slice(&0u32.wrapping_sub(sum).to_le_bytes());
    }
    #[test]
    fn legacy_wmf_metadata_and_unused_default_state_preserve_emf_geometry() {
        let draw = record(43, &[10, 10, 90, 40]);
        let baseline = metafile(vec![draw.clone()]);
        let mut alternate = metafile(vec![
            legacy_record(),
            record(22, &[0x18]),
            record(48, &[0x8000000fu32 as i32]),
            draw,
        ]);
        seal_legacy(&mut alternate);
        assert_eq!(form(&alternate), form(&baseline));
        let mut bad = alternate.clone();
        bad[88 + 36] ^= 1;
        assert!(form(&bad).is_none()); // checksum failure
        let mut bad = alternate.clone();
        bad[88 + 16..88 + 20].copy_from_slice(&0x80000004u32.to_le_bytes());
        seal_legacy(&mut bad);
        assert!(form(&bad).is_none()); // not legacy equivalent, no format guessing
        let mut bad = alternate;
        bad[88 + 32..88 + 36].copy_from_slice(&18u32.to_le_bytes());
        seal_legacy(&mut bad);
        assert!(form(&bad).is_none()); // inconsistent embedded length
        let mut empty = metafile(vec![legacy_record()]);
        seal_legacy(&mut empty);
        assert!(form(&empty).is_none()); // never substitute legacy contents
        let late = metafile(vec![record(43, &[10, 10, 90, 40]), legacy_record()]);
        assert!(form(&late).is_none()); // must be first record after header
        for r in [
            record(22, &[0x10]),
            record(48, &[1]),
            record(84, &[0]),
            record(70, &[4, 0x2b464d45]),
        ] {
            assert!(form(&metafile(vec![r])).is_none());
        }
    }
    #[test]
    fn selected_object_deletion_only_as_final_cleanup() {
        let draw = vec![
            record(38, &[1, 0, 3, 0, 0xff]),
            record(39, &[2, 0, 0xff00, 0]),
            record(37, &[1]),
            record(37, &[2]),
            record(43, &[10, 10, 90, 40]),
        ];
        let mut ordinary = draw.clone();
        ordinary.extend([
            record(37, &[0x80000007u32 as i32]),
            record(37, &[0x80000000u32 as i32]),
            record(40, &[1]),
            record(40, &[2]),
        ]);
        let mut terminal = draw.clone();
        terminal.extend([record(40, &[1]), record(40, &[2])]);
        let expected = form(&metafile(ordinary)).unwrap();
        assert_eq!(form(&metafile(terminal.clone())).unwrap(), expected);
        terminal.push(record(43, &[10, 10, 90, 40]));
        assert!(form(&metafile(terminal)).is_none());
        let mut saved = draw;
        saved.extend([record(33, &[]), record(40, &[1]), record(34, &[-1])]);
        assert!(form(&metafile(saved)).is_none());
        assert!(form(&metafile(vec![record(40, &[0x80000007u32 as i32])])).is_none());
    }
    #[test]
    fn records_object_table_and_normalized_frame() {
        let b = metafile(vec![
            record(38, &[1, 0, 3, 0, 0xff]),
            record(39, &[2, 0, 0xff00, 0]),
            record(37, &[1]),
            record(37, &[2]),
            record(43, &[10, 10, 90, 40]),
            record(27, &[10, 40]),
            record(54, &[90, 10]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert!(s.contains(
            "0.0100000000 0.0000000000 0.0000000000 -0.0200000000 0.0000000000 1.0000000000 cm"
        ));
        assert!(s.contains("0.000000 1.000000 0.000000 rg"));
        assert!(s.contains("1.000000 0.000000 0.000000 RG"));
        assert!(s.contains("3.00000000 w"));
        assert!(s.contains("B*\n"));
        assert!(s.contains("S\n"));
    }
    #[test]
    fn rejects_truncation_unknown_records_and_invalid_object_handles() {
        for v in [
            metafile(vec![record(70, &[0])]),
            metafile(vec![record(37, &[3])]),
            metafile(vec![record(37, &[9999])]),
            metafile(vec![record(38, &[0, 0, 3, 0, 0])]),
            metafile(vec![record(34, &[-1])]),
            metafile(vec![record(20, &[7])]),
            metafile(vec![record(17, &[7])]),
        ] {
            assert!(form(&v).is_none());
        }
        let good = metafile(vec![record(43, &[1, 2, 3, 4])]);
        for i in 0..good.len() {
            assert!(form(&good[..i]).is_none());
        }
        let mut bad = good;
        bad[92..96].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(form(&bad).is_none());
    }
    #[test]
    fn gdi_row_vector_left_and_right_multiply_order() {
        let make = |mode| {
            metafile(vec![
                record(
                    35,
                    &[
                        1f32.to_bits() as i32,
                        0,
                        0,
                        1f32.to_bits() as i32,
                        10f32.to_bits() as i32,
                        20f32.to_bits() as i32,
                    ],
                ),
                record(
                    36,
                    &[
                        2f32.to_bits() as i32,
                        0,
                        0,
                        3f32.to_bits() as i32,
                        0,
                        0,
                        mode,
                    ],
                ),
                record(27, &[0, 0]),
                record(54, &[1, 1]),
            ])
        };
        let left = String::from_utf8(form(&make(2)).unwrap()).unwrap();
        let right = String::from_utf8(form(&make(3)).unwrap()).unwrap();
        assert!(left.contains("10.00000000 20.00000000 m"));
        assert!(right.contains("20.00000000 60.00000000 m"));
    }
    #[test]
    fn anisotropic_mapping_world_and_cosmetic_width() {
        let b = metafile(vec![
            record(17, &[8]),
            record(9, &[100, 100]),
            record(11, &[50, 25]),
            record(12, &[10, 20]),
            record(33, &[]),
            record(
                35,
                &[
                    1f32.to_bits() as i32,
                    0,
                    0,
                    1f32.to_bits() as i32,
                    4f32.to_bits() as i32,
                    8f32.to_bits() as i32,
                ],
            ),
            record(27, &[0, 0]),
            record(54, &[20, 20]),
            record(34, &[-1]),
            record(54, &[30, 30]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert!(s.contains("12.00000000 22.00000000 m"));
        assert!(s.contains("22.00000000 27.00000000 l"));
        assert!(s.contains("10.00000000 20.00000000 m"));
        assert!(s.contains("25.00000000 27.50000000 l"));
        assert!(s.contains("1 w"));
    }
    #[test]
    fn bracket_accumulates_before_stroke_and_fill() {
        let b = metafile(vec![
            record(59, &[]),
            record(27, &[10, 10]),
            record(54, &[30, 10]),
            record(54, &[30, 30]),
            record(61, &[]),
            record(27, &[40, 10]),
            record(54, &[50, 30]),
            record(54, &[60, 10]),
            record(60, &[]),
            record(63, &[10, 10, 60, 30]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        // Default width-zero pen is separate from the fill. Only a single
        // paint operation for each fill/stroke occurs, with both figures closed.
        assert_eq!(s.matches("f*\n").count(), 1);
        assert_eq!(s.matches("S\n").count(), 1);
        assert_eq!(s.matches("h\n").count(), 4);
        assert!(s.contains(
            "10.00000000 10.00000000 m\n30.00000000 10.00000000 l\n30.00000000 30.00000000 l\nh\n"
        ));
    }
    #[test]
    fn native_path_clip_intersection_and_dc_restore() {
        let b = metafile(vec![
            record(33, &[]),
            record(59, &[]),
            record(42, &[10, 10, 40, 40]),
            record(60, &[]),
            record(67, &[5]),
            record(43, &[1, 1, 90, 49]),
            record(30, &[20, 20, 80, 40]),
            record(43, &[1, 1, 90, 49]),
            record(34, &[-1]),
            record(43, &[1, 1, 90, 49]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert_eq!(s.matches("W* n\n").count(), 2);
        assert_eq!(s.matches("W n\n").count(), 1);
        assert_eq!(s.matches("f*\n").count(), 3);
        assert_eq!(s.matches("q\n").count(), s.matches("Q\n").count());
    }
    #[test]
    fn native_rectangular_region_clip_and_reset() {
        let b = metafile(vec![
            record(75, &[48, 5, 32, 1, 1, 16, 10, 10, 30, 30, 10, 10, 30, 30]),
            record(43, &[1, 1, 90, 49]),
            record(75, &[0, 5]),
            record(43, &[1, 1, 90, 49]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert_eq!(s.matches("W n\n").count(), 1);
        assert_eq!(s.matches("f*\n").count(), 2);
    }
    #[test]
    fn calibrated_cosmetic_dash_and_explicit_geometric_userstyle() {
        let b = metafile(vec![
            record(38, &[1, 3, 1, 0, 0xff]),
            record(37, &[1]),
            record(27, &[1, 1]),
            record(54, &[50, 1]),
            record(
                95,
                &[2, 72, 0, 72, 0, 0x11207, 6, 0, 0xff00, 0, 4, 12, 8, 3, 8, 0],
            ),
            record(37, &[2]),
            record(27, &[1, 20]),
            record(54, &[50, 20]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert!(s.contains("1 w 1 J 0 j 10 M\n[2.00000000 2.00000000 0.00000000 2.00000000 ] 0 d"));
        assert!(s.contains(
            "6.00000000 w 0 J 2 j 10 M\n[12.00000000 8.00000000 3.00000000 8.00000000 ] 0 d"
        ));
    }
    #[test]
    fn unsupported_path_transform_boolean_clip_and_bitmap_pen_reject_atomically() {
        for b in [
            metafile(vec![record(59, &[])]),
            metafile(vec![record(59, &[]), record(66, &[])]),
            metafile(vec![
                record(59, &[]),
                record(43, &[1, 1, 90, 49]),
                record(60, &[]),
                record(67, &[3]),
            ]),
            metafile(vec![
                record(59, &[]),
                record(43, &[1, 1, 90, 49]),
                record(60, &[]),
                record(12, &[1, 1]),
                record(64, &[1, 1, 90, 49]),
            ]),
            metafile(vec![record(
                75,
                &[48, 5, 32, 1, 9999, 16, 10, 10, 30, 30, 10, 10, 30, 30],
            )]),
            metafile(vec![record(
                95,
                &[2, 72, 1, 72, 0, 0x11207, 6, 0, 0xff00, 0, 4, 12, 8, 3, 8, 0],
            )]),
        ] {
            assert!(form(&b).is_none());
        }
    }
    #[test]
    fn composed_gdi_stroke_miter_and_dash_expansion_are_bounded() {
        let wide = metafile(vec![
            record(38, &[1, 0, 10000000, 0, 0xff]),
            record(37, &[1]),
            record(27, &[10, 10]),
            record(54, &[90, 40]),
        ]);
        assert!(form(&wide).is_none());
        let miter = metafile(vec![
            record(95, &[1, 56, 0, 56, 0, 0x12000, 100, 0, 0xff, 0, 0, 0]),
            record(37, &[1]),
            record(58, &[10000000f32.to_bits() as i32]),
            record(43, &[10, 10, 90, 40]),
        ]);
        assert!(form(&miter).is_none());
        let mut dash = metafile(vec![
            record(38, &[1, 2, 1, 0, 0xff]),
            record(37, &[1]),
            record(27, &[0, 1]),
            record(54, &[10000000, 1]),
        ]);
        // Frame large enough to keep path coordinates within the normalized
        // vector limit, but cosmetic dot pattern would expand to 10M entries.
        dash[32..36].copy_from_slice(&1000000i32.to_le_bytes());
        assert!(form(&dash).is_none());
        let good = metafile(vec![
            record(38, &[1, 2, 1, 0, 0xff]),
            record(37, &[1]),
            record(27, &[10, 10]),
            record(54, &[90, 40]),
        ]);
        assert!(form(&good).is_some());
    }
    #[test]
    fn dash_budget_is_shared_across_saved_dc() {
        let mut dc = Dc::default();
        dc.pen.dash = Dash::legacy(2).unwrap();
        let saved = dc.clone();
        let path = [Cmd::Move((0., 0.)), Cmd::Line((600000., 0.))];
        assert!(reserve_dash_segments(&dc, &path, ID).is_some());
        assert!(reserve_dash_segments(&saved, &path, ID).is_none());
    }
}
