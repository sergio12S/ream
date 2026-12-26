//! Bounded classic DrawingML chart cache parser and native vector layout.
//! No spreadsheet formula evaluation, workbook execution, or external lookups.
use crate::{
    layout::{PageGraphic, PathCommand, ShapeGeometry},
    model::{Align, Format},
    theme::Theme,
};
use quick_xml::{events::Event, name::ResolveResult};
use std::collections::{BTreeMap, BTreeSet};
mod extended;
const C: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/chart";
const CX: &[u8] = b"http://schemas.microsoft.com/office/drawing/2014/chartex";
const A: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/main";
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_POINTS: usize = 1024;
const MAX_SERIES: usize = 32;
const MAX_TOTAL_POINTS: usize = 4096;
const MAX_TICKS: usize = 100;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ns {
    Chart,
    Extended,
    Draw,
    Other,
}
#[derive(Clone)]
struct Node {
    ns: Ns,
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<Node>,
}
impl Node {
    fn child(&self, ns: Ns, name: &str) -> Option<&Node> {
        self.children.iter().find(|n| n.ns == ns && n.name == name)
    }
    fn c(&self, name: &str) -> Option<&Node> {
        self.child(Ns::Chart, name)
    }
    fn a(&self, name: &str) -> Option<&Node> {
        self.child(Ns::Draw, name)
    }
    fn get(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).map(String::as_str)
    }
    fn val(&self, name: &str) -> Option<&str> {
        self.c(name)?.get("val")
    }
    fn on(&self, name: &str) -> bool {
        self.val(name)
            .is_some_and(|s| matches!(s, "1" | "true" | "on"))
    }
    fn descendants<'a>(&'a self, ns: Ns, name: &'a str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.ns == ns && c.name == name {
                out.push(c);
            }
            c.descendants(ns, name, out);
        }
    }
    fn first_desc(&self, ns: Ns, name: &str) -> Option<&Node> {
        self.children.iter().find_map(|n| {
            if n.ns == ns && n.name == name {
                Some(n)
            } else {
                n.first_desc(ns, name)
            }
        })
    }
}
fn tree(xml: &str) -> Option<Node> {
    if xml.len() > MAX_BYTES {
        return None;
    }
    let mut r = crate::xml::guarded_ns_reader(xml).ok()?;
    r.config_mut().trim_text(false);
    let mut stack: Vec<Node> = Vec::new();
    let mut root = None;
    let mut count = 0;
    loop {
        let (ns, ev) = r.read_resolved_event().ok()?;
        let namespace = match ns {
            ResolveResult::Bound(n) if n.as_ref() == C => Ns::Chart,
            ResolveResult::Bound(n) if n.as_ref() == CX => Ns::Extended,
            ResolveResult::Bound(n) if n.as_ref() == A => Ns::Draw,
            _ => Ns::Other,
        };
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                count += 1;
                if count > 30000 || stack.len() >= 64 {
                    return None;
                }
                let mut attrs = BTreeMap::new();
                for a in e.attributes() {
                    let a = a.ok()?;
                    let k = std::str::from_utf8(a.key.local_name().as_ref())
                        .ok()?
                        .to_string();
                    let v = quick_xml::escape::unescape(std::str::from_utf8(&a.value).ok()?)
                        .ok()?
                        .into_owned();
                    if v.len() > 8192 {
                        return None;
                    }
                    attrs.insert(k, v);
                }
                let node = Node {
                    ns: namespace,
                    name: std::str::from_utf8(e.local_name().as_ref()).ok()?.into(),
                    attrs,
                    text: String::new(),
                    children: Vec::new(),
                };
                if matches!(ev, Event::Start(_)) {
                    stack.push(node);
                } else if let Some(p) = stack.last_mut() {
                    p.children.push(node);
                } else if root.replace(node).is_some() {
                    return None;
                }
            }
            Event::End(_) => {
                let node = stack.pop()?;
                if let Some(p) = stack.last_mut() {
                    p.children.push(node);
                } else if root.replace(node).is_some() {
                    return None;
                }
            }
            Event::Text(t) => {
                if let Some(p) = stack.last_mut() {
                    let s = t.decode().ok()?;
                    if p.text.len() + s.len() > 8192 {
                        return None;
                    }
                    p.text.push_str(&s);
                } else if !t.as_ref().iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
            }
            Event::GeneralRef(t) => {
                let p = stack.last_mut()?;
                let raw = format!("&{};", t.decode().ok()?);
                let s = quick_xml::escape::unescape(&raw).ok()?;
                if p.text.len() + s.len() > 8192 {
                    return None;
                }
                p.text.push_str(&s);
            }
            Event::CData(t) => {
                let p = stack.last_mut()?;
                let s = std::str::from_utf8(t.as_ref()).ok()?;
                if p.text.len() + s.len() > 8192 {
                    return None;
                }
                p.text.push_str(s);
            }
            Event::DocType(_) => return None,
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return None;
    }
    root.filter(|r| matches!(r.ns, Ns::Chart | Ns::Extended) && r.name == "chartSpace")
}
fn number(s: &str) -> Option<f64> {
    let v = s.trim().parse::<f64>().ok()?;
    (v.is_finite() && v.abs() <= 1e15).then_some(v)
}
fn bounded_text(s: &str) -> Option<String> {
    (s.chars().count() <= 512).then(|| s.replace(['\n', '\r', '\t'], " "))
}
fn cache(n: &Node) -> Option<Vec<Option<String>>> {
    let cache = if matches!(
        n.name.as_str(),
        "strCache" | "numCache" | "strLit" | "numLit"
    ) {
        n
    } else {
        ["strLit", "numLit", "strCache", "numCache"]
            .into_iter()
            .find_map(|name| n.first_desc(Ns::Chart, name))?
    };
    let mut entries = BTreeMap::new();
    let declared = cache
        .val("ptCount")
        .map(|v| v.parse::<usize>().ok())
        .transpose_option()?;
    if declared.is_some_and(|n| n > MAX_POINTS) {
        return None;
    }
    for p in cache
        .children
        .iter()
        .filter(|n| n.ns == Ns::Chart && n.name == "pt")
    {
        let i = p.get("idx")?.parse::<usize>().ok()?;
        if i >= MAX_POINTS || declared.is_some_and(|d| i >= d) {
            return None;
        }
        let v = bounded_text(&p.c("v")?.text)?;
        if entries.insert(i, v).is_some() {
            return None;
        }
    }
    let len = declared.or_else(|| entries.last_key_value().map(|(i, _)| i + 1))?;
    if len == 0 {
        return None;
    }
    let mut out = vec![None; len];
    for (i, v) in entries {
        out[i] = (!v.is_empty()).then_some(v);
    }
    Some(out)
}
/// Unlike ordinary Option::flatten, malformed declared values must not become absent.
trait TransposeOption<T> {
    fn transpose_option(self) -> Option<Option<T>>;
}
impl<T> TransposeOption<T> for Option<Option<T>> {
    fn transpose_option(self) -> Option<Option<T>> {
        match self {
            None => Some(None),
            Some(x) => x.map(Some),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plot {
    Column,
    Bar,
    Line,
    Radar,
    Stock,
    Circular,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum RadarStyle {
    Line,
    Filled,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Clustered,
    Stacked,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Legend {
    Bottom,
    Top,
    Left,
    Right,
}
#[derive(Clone)]
struct Series {
    name: String,
    values: Vec<Option<f64>>,
    color: u32,
    line_width: f32,
    marker: Marker,
    marker_size: f32,
    smooth: bool,
    stock_marker: Option<StockPaint>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    None,
    Square,
    Diamond,
    Circle,
    Triangle,
    Dot,
}
#[derive(Clone)]
pub(crate) struct TextStyle {
    pub format: Format,
    pub size: f32,
}
#[derive(Clone)]
struct Axis {
    visible: bool,
    enabled: bool,
    line: Option<(u32, f32)>,
    label: TextStyle,
    reversed: bool,
    grid: Option<(u32, f32)>,
    grid_at_min: bool,
}
#[derive(Clone)]
struct CircularPoint {
    fraction: f64,
    color: Option<u32>,
    stroke: Option<(u32, f32)>,
    label: Option<String>,
    explosion: f32,
}
#[derive(Clone)]
struct CircularRing {
    points: Vec<CircularPoint>,
    label_style: TextStyle,
}
#[derive(Clone)]
struct Circular {
    angle: f64,
    hole: f32,
    rings: Vec<CircularRing>,
    legend_by_series: bool,
}
#[derive(Clone, Copy)]
struct StockPaint {
    fill: Option<u32>,
    stroke: Option<(u32, f32)>,
}
#[derive(Clone)]
struct Timeline {
    days: Vec<f64>,
    first: f64,
    last: f64,
    labels: Vec<(f64, String)>,
    step: f64,
}
impl Timeline {
    fn bands(&self) -> f32 {
        (self.last - self.first + 1.) as f32
    }
    fn fraction(&self, day: f64, reversed: bool) -> f32 {
        let p = ((day - self.first + 0.5) / (self.last - self.first + 1.)) as f32;
        if reversed {
            1. - p
        } else {
            p
        }
    }
}
#[derive(Clone)]
struct Stock {
    high_low: Option<(u32, f32)>,
    candles: Option<(StockPaint, StockPaint, f32)>,
    timeline: Option<Timeline>,
}
#[derive(Clone)]
pub(crate) struct Chart {
    plot: Plot,
    extended: Option<extended::Extended>,
    circular: Option<Circular>,
    radar: Option<RadarStyle>,
    stock: Option<Stock>,
    group: Group,
    series: Vec<Series>,
    categories: Vec<String>,
    title: Option<String>,
    title_style: TextStyle,
    legend: Option<Legend>,
    legend_style: TextStyle,
    category: Axis,
    value: Axis,
    min: f64,
    max: f64,
    ticks: Vec<(f64, String)>,
    gap: f32,
    overlap: f32,
    background: Option<u32>,
    outline: Option<(u32, f32)>,
    rounded: bool,
    plot_fill: Option<u32>,
    plot_outline: Option<(u32, f32)>,
    pub partial: bool,
}
fn color(n: &Node, theme: &Theme, partial: &mut bool) -> Option<u32> {
    let (base, trans) = if let Some(c) = n.a("srgbClr") {
        (u32::from_str_radix(c.get("val")?, 16).ok()?, c)
    } else {
        let c = n.a("schemeClr")?;
        (theme.scheme_color(c.get("val")?)?, c)
    };
    if base > 0xFFFFFF {
        return None;
    }
    // Unknown color transforms must not be advertised as fully supported.
    // Preserve the last known RGB/luminance instead of inventing a new color.
    if trans.children.iter().any(|c| {
        c.ns == Ns::Draw
            && !matches!(c.name.as_str(), "lumMod" | "lumOff")
            && !(c.name == "alpha" && c.get("val") == Some("100000"))
    }) {
        *partial = true;
    }
    // DrawingML luminance transforms operate on HSL, unlike tint/shade.
    let m = trans
        .a("lumMod")
        .map(|v| v.get("val").and_then(number))
        .transpose_option()?
        .unwrap_or(100000.)
        / 100000.;
    let o = trans
        .a("lumOff")
        .map(|v| v.get("val").and_then(number))
        .transpose_option()?
        .unwrap_or(0.)
        / 100000.;
    if !(0.0..=1.0).contains(&m) || !(0.0..=1.0).contains(&o) {
        return None;
    }
    if m == 1. && o == 0. {
        return Some(base);
    }
    let (h, s, l) = crate::doc::rgb_to_hsl(base);
    let c = crate::doc::hsl_to_rgb(h, s, (l * m as f32 + o as f32).clamp(0., 1.));
    Some(
        ((c[0] * 255.).round() as u32) << 16
            | ((c[1] * 255.).round() as u32) << 8
            | (c[2] * 255.).round() as u32,
    )
}
fn fill(n: Option<&Node>, theme: &Theme, default: Option<u32>, partial: &mut bool) -> Option<u32> {
    let Some(n) = n else { return default };
    if n.a("noFill").is_some() {
        return None;
    }
    if let Some(f) = n.a("solidFill") {
        if let Some(c) = color(f, theme, partial) {
            return Some(c);
        }
        *partial = true;
    } else if ["gradFill", "pattFill", "blipFill"]
        .into_iter()
        .any(|s| n.a(s).is_some())
    {
        *partial = true;
    }
    default
}
fn stroke(
    n: Option<&Node>,
    theme: &Theme,
    default: Option<(u32, f32)>,
    partial: &mut bool,
) -> Option<(u32, f32)> {
    let Some(l) = n.and_then(|n| n.a("ln")) else {
        return default;
    };
    if l.a("noFill").is_some() {
        return None;
    }
    if l.a("prstDash")
        .and_then(|n| n.get("val"))
        .is_some_and(|v| v != "solid")
    {
        *partial = true;
    }
    let c = fill(
        Some(l),
        theme,
        default.map(|d| d.0).or(Some(0x909090)),
        partial,
    )?;
    let width = l
        .get("w")
        .and_then(number)
        .map(|v| (v / 12700.).clamp(0., 20.) as f32)
        .unwrap_or(default.map_or(0.75, |d| d.1));
    (width > 0.).then_some((c, width))
}
fn style(
    n: Option<&Node>,
    default: &Format,
    default_size: f32,
    theme: &Theme,
    title: bool,
    partial: &mut bool,
) -> TextStyle {
    let mut format = default.clone();
    format.bold = None;
    format.italic = None;
    format.underline = None;
    format.strike = None;
    format.legacy_symbol = None;
    format.color = Some(0);
    if title && theme.minor.latin.is_empty() {
        format.font_ascii = Some("Arial".into());
    }
    let mut size = default_size;
    let props = n.and_then(|n| {
        n.first_desc(Ns::Draw, "defRPr")
            .or_else(|| n.first_desc(Ns::Draw, "rPr"))
    });
    if let Some(p) = props {
        if let Some(v) = p.get("sz").and_then(number) {
            if (400.0..=7200.).contains(&v) {
                size = v as f32 / 100.
            } else {
                *partial = true;
            }
        }
        for (k, dst) in [
            ("latin", &mut format.font_ascii),
            ("ea", &mut format.font_ea),
        ] {
            if let Some(v) = p.a(k).and_then(|r| r.get("typeface")) {
                let actual = match v {
                    "+mn-lt" => theme.latin_for("minorHAnsi"),
                    "+mj-lt" => theme.latin_for("majorHAnsi"),
                    "+mn-ea" => theme.east_asian_for("minorEastAsia"),
                    "+mj-ea" => theme.east_asian_for("majorEastAsia"),
                    _ => Some(v.to_string()),
                };
                if actual.is_some() {
                    *dst = actual;
                }
            }
        }
        if let Some(b) = p.get("b") {
            format.bold = Some(matches!(b, "1" | "true"));
        }
        if let Some(i) = p.get("i") {
            format.italic = Some(matches!(i, "1" | "true"));
        }
        format.color = fill(Some(p), theme, format.color, partial);
    }
    if let Some(rot) = n
        .and_then(|n| n.first_desc(Ns::Draw, "bodyPr"))
        .and_then(|p| p.get("rot"))
    {
        if !matches!(rot, "0" | "-60000000") {
            *partial = true;
        }
    }
    format.size_hp = Some((size * 2.).round() as u16);
    TextStyle { format, size }
}
fn axis(n: &Node, theme: &Theme, default: &Format, partial: &mut bool) -> Option<Axis> {
    let scaling = n.c("scaling")?;
    if scaling.c("logBase").is_some() {
        return None;
    }
    let reverse = match scaling.val("orientation").unwrap_or("minMax") {
        "minMax" => false,
        "maxMin" => true,
        _ => return None,
    };
    let visible = n.val("delete") == Some("0") || n.val("delete") == Some("false");
    if n.val("tickLblPos")
        .is_some_and(|v| v != "nextTo" && v != "none")
    {
        *partial = true;
    }
    if n.val("crosses").is_some_and(|v| v != "autoZero") || n.c("crossesAt").is_some() {
        *partial = true;
    }
    if ["majorTickMark", "minorTickMark"]
        .into_iter()
        .any(|k| n.val(k).is_some_and(|v| v != "none"))
    {
        *partial = true;
    }
    let line = stroke(
        n.c("spPr"),
        theme,
        if visible {
            Some((0x909090, 0.75))
        } else {
            None
        },
        partial,
    );
    let grid = n.c("majorGridlines").and_then(|g| {
        let default = if visible { (0xD0D0D0, 0.75) } else { (0, 0.5) };
        stroke(g.c("spPr"), theme, Some(default), partial)
    });
    Some(Axis {
        visible: visible && n.val("tickLblPos") != Some("none"),
        enabled: visible,
        line,
        label: style(n.c("txPr"), default, 10., theme, false, partial),
        reversed: reverse,
        grid: if n.on("delete") { None } else { grid },
        grid_at_min: !visible,
    })
}
fn nice_step(range: f64) -> Option<f64> {
    if !range.is_finite() || range <= 0. {
        return None;
    }
    let target = range / 5.;
    let pow = 10f64.powf(target.log10().floor());
    let f = target / pow;
    Some(
        (if f <= 1. {
            1.
        } else if f <= 2. {
            2.
        } else if f <= 5. {
            5.
        } else {
            10.
        }) * pow,
    )
}
fn ticks(min: f64, max: f64, step: f64, fmt: &str) -> Option<Vec<(f64, String)>> {
    if !min.is_finite()
        || !max.is_finite()
        || !step.is_finite()
        || max <= min
        || step <= 0.
        || ((max - min) / step) > MAX_TICKS as f64
    {
        return None;
    }
    let mut out = Vec::new();
    let decimals = if step < 1. {
        (-step.log10().floor()).clamp(0., 8.) as usize
    } else {
        0
    };
    for i in 0..=MAX_TICKS {
        let x = min + i as f64 * step;
        if x > max + step * 1e-6 {
            break;
        }
        let x = if x.abs() < step * 1e-8 { 0. } else { x };
        let text = match fmt {
            "0%" => format!("{:.0}%", x * 100.),
            "0.0%" => format!("{:.1}%", x * 100.),
            "0.00" => format!("{x:.2}"),
            "0.0" => format!("{x:.1}"),
            "0" => format!("{x:.0}"),
            _ => {
                let t = format!("{x:.decimals$}");
                if decimals > 0 {
                    t.trim_end_matches('0').trim_end_matches('.').to_string()
                } else {
                    t
                }
            }
        };
        out.push((x, text));
    }
    (!out.is_empty()).then_some(out)
}
/// Word uses the magnitude of each cached value for circular sectors, including
/// negative values. A zero has a legend entry but no area. Never invent caches.
fn parse_circular(
    plot: &Node,
    categories: &[String],
    series: &[Series],
    theme: &Theme,
    default: &Format,
    partial: &mut bool,
) -> Option<Circular> {
    let angle = plot
        .val("firstSliceAng")
        .map(number)
        .transpose_option()?
        .unwrap_or(0.);
    if !(0.0..=360.).contains(&angle) {
        return None;
    }
    let hole = if plot.name == "doughnutChart" {
        let h = plot
            .val("holeSize")
            .map(number)
            .transpose_option()?
            .unwrap_or(50.);
        if !(10.0..=90.).contains(&h) {
            return None;
        }
        h as f32 / 100.
    } else {
        0.
    };
    if plot.name == "pieChart" && series.len() != 1 {
        return None;
    }
    let vary = match plot.val("varyColors") {
        Some("0" | "false") => false,
        None | Some("1" | "true") => true,
        _ => return None,
    };
    let mut rings = Vec::with_capacity(series.len());
    for (i, (src, s)) in plot
        .children
        .iter()
        .filter(|p| p.ns == Ns::Chart && p.name == "ser")
        .zip(series)
        .enumerate()
    {
        rings.push(parse_circular_ring(
            plot, src, categories, s, i, vary, theme, default, partial,
        )?);
    }
    Some(Circular {
        angle: angle.to_radians(),
        hole,
        rings,
        legend_by_series: !vary && series.len() > 1,
    })
}
#[allow(clippy::too_many_arguments)]
fn parse_circular_ring(
    plot: &Node,
    src: &Node,
    categories: &[String],
    series: &Series,
    ring: usize,
    vary: bool,
    theme: &Theme,
    default: &Format,
    partial: &mut bool,
) -> Option<CircularRing> {
    let total = series.values.iter().flatten().map(|v| v.abs()).sum::<f64>();
    if !total.is_finite() || total <= 0. {
        return None;
    }
    if src
        .c("explosion")
        .is_some_and(|n| n.get("val") != Some("0"))
    {
        *partial = true;
    }
    if series.values.iter().any(Option::is_none) {
        *partial = true;
    }
    let mut overrides = BTreeMap::new();
    for pt in src
        .children
        .iter()
        .filter(|p| p.ns == Ns::Chart && p.name == "dPt")
    {
        let idx = pt.val("idx")?.parse::<usize>().ok()?;
        if idx >= categories.len() || overrides.insert(idx, pt).is_some() {
            return None;
        }
    }
    let colors = [0x4472C4, 0xED7D31, 0xA5A5A5, 0xFFC000, 0x5B9BD5, 0x70AD47];
    if src.c("dLbls").is_some() && plot.c("dLbls").is_some() {
        // Child overrides on inherited data-label settings are not merged yet.
        *partial = true;
    }
    let dl = src.c("dLbls").or_else(|| plot.c("dLbls"));
    // Support the measured centered native data labels, without pretending
    // that leaders, outside positions, rich custom labels or combined labels fit.
    let mut percent = false;
    let mut show_value = false;
    let mut show_cat = false;
    if let Some(d) = dl {
        percent = d.on("showPercent");
        show_value = d.on("showVal");
        show_cat = d.on("showCatName");
        if d.on("showLegendKey")
            || d.on("showSerName")
            || d.on("showBubbleSize")
            || d.c("dLbl").is_some()
            || d.c("leaderLines").is_some()
            || d.on("showLeaderLines")
            || d.c("separator").is_some()
            || d.c("spPr").is_some()
            || d.val("dLblPos").is_some_and(|v| v != "ctr")
            || [percent, show_value, show_cat]
                .iter()
                .filter(|&&x| x)
                .count()
                > 1
        {
            *partial = true;
        }
        if (percent || show_value || show_cat) && d.val("dLblPos") != Some("ctr") {
            *partial = true;
        }
        if d.c("numFmt").is_some() {
            *partial = true;
        }
        if d.on("delete") {
            percent = false;
            show_value = false;
            show_cat = false;
        }
    }
    let label_style = style(
        dl.and_then(|n| n.c("txPr")),
        default,
        10.,
        theme,
        false,
        partial,
    );
    let mut points = Vec::with_capacity(categories.len());
    for (i, v) in series.values.iter().enumerate() {
        let j = if vary { i } else { ring };
        let fallback = theme
            .scheme_color(&format!("accent{}", j % 6 + 1))
            .unwrap_or(colors[j % 6]);
        if j >= 6
            && !overrides
                .get(&i)
                .is_some_and(|p| p.c("spPr").is_some_and(|s| s.a("solidFill").is_some()))
        {
            *partial = true;
        }
        let base = if vary {
            if src.c("spPr").is_some_and(|s| s.a("solidFill").is_some()) {
                *partial = true;
            }
            Some(fallback)
        } else {
            fill(src.c("spPr"), theme, Some(fallback), partial)
        };
        let pt = overrides.get(&i).copied();
        let explosion = pt
            .and_then(|p| p.val("explosion"))
            .map(number)
            .transpose_option()?
            .unwrap_or(0.);
        if !(0.0..=400.).contains(&explosion) {
            return None;
        }
        if explosion > 0. && plot.name == "doughnutChart" {
            *partial = true;
        }
        if explosion > 20. {
            *partial = true;
        } // Large offsets can require plot clipping/resizing.

        let shape = pt.and_then(|p| p.c("spPr"));
        let color = fill(shape, theme, base, partial);
        let edge = stroke(
            shape,
            theme,
            stroke(src.c("spPr"), theme, None, partial),
            partial,
        );
        let fraction = v.unwrap_or(0.).abs() / total;
        let label = if percent {
            v.map(|v| format!("{:.0}%", (v / total * 100.).round()))
        } else if show_value {
            let format = src
                .c("val")
                .and_then(|n| n.first_desc(Ns::Chart, "formatCode"))
                .map(|n| n.text.as_str())
                .unwrap_or("General");
            if format != "General" {
                *partial = true;
            }
            v.map(|v| {
                let label = v.to_string();
                if label.len() > 12 {
                    *partial = true;
                }
                label
            })
        } else if show_cat {
            Some(categories[i].clone())
        } else {
            None
        };
        points.push(CircularPoint {
            fraction,
            color,
            stroke: edge,
            label,
            explosion: explosion as f32 / 100.,
        });
    }
    if plot.name == "doughnutChart" && points.iter().any(|p| p.label.is_some()) {
        *partial = true;
    }
    Some(CircularRing {
        points,
        label_style,
    })
}
/// Excel serial dates have two epochs and retain the fictitious 1900-02-29
/// at serial 60. Calendar lookup is bounded; date-only labels ignore time.
fn serial_date(serial: f64, date1904: bool) -> Option<(i32, i32, i32)> {
    if !serial.is_finite() || !(0. ..=3_000_000.).contains(&serial) {
        return None;
    }
    let serial = serial.floor() as i64;
    if !date1904 && serial == 60 {
        return Some((1900, 2, 29));
    }
    if !date1904 && serial == 0 {
        return Some((1900, 1, 0));
    }
    let before = |y: i64| {
        let n = y - 1;
        365 * n + n / 4 - n / 100 + n / 400
    };
    let day = if date1904 {
        before(1904) + serial
    } else {
        before(1900) + serial - 1 - i64::from(serial > 60)
    };
    if day < before(1900) || day >= before(10000) {
        return None;
    }
    let (mut l, mut h) = (1900i64, 10000i64);
    while h - l > 1 {
        let m = (l + h) / 2;
        if before(m) <= day {
            l = m;
        } else {
            h = m;
        }
    }
    let mut remaining = day - before(l);
    let leap = l % 4 == 0 && (l % 100 != 0 || l % 400 == 0);
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    for (i, len) in months.into_iter().enumerate() {
        if remaining < len {
            return Some((l as i32, i as i32 + 1, remaining as i32 + 1));
        }
        remaining -= len;
    }
    None
}
fn date_label(serial: f64, date1904: bool, fmt: &str) -> Option<String> {
    let (y, m, d) = serial_date(serial, date1904)?;
    Some(match fmt {
        "m/d/yyyy" => format!("{m}/{d}/{y}"),
        "m/d/yy" => format!("{m}/{d}/{:02}", y % 100),
        "mm/dd/yyyy" => format!("{m:02}/{d:02}/{y}"),
        "yyyy/m/d" => format!("{y}/{m}/{d}"),
        "yyyy/mm/dd" => format!("{y}/{m:02}/{d:02}"),
        "yyyy-mm-dd" => format!("{y}-{m:02}-{d:02}"),
        "d/m/yyyy" => format!("{d}/{m}/{y}"),
        "dd/mm/yyyy" => format!("{d:02}/{m:02}/{y}"),
        "m/d" => format!("{m}/{d}"),
        _ => return None,
    })
}
fn category_strings(
    cat: &Node,
    axis: Option<&Node>,
    root: &Node,
    partial: &mut bool,
) -> Option<Vec<String>> {
    let mut values = cache(cat)?;
    let numeric = cat
        .first_desc(Ns::Chart, "numCache")
        .or_else(|| cat.first_desc(Ns::Chart, "numLit"));
    if let Some(n) = numeric {
        let fmt = axis
            .and_then(|a| a.c("numFmt"))
            .and_then(|n| n.get("formatCode"))
            .filter(|f| *f != "General")
            .or_else(|| n.c("formatCode").map(|n| n.text.as_str()))
            .unwrap_or("General");
        let recognized = matches!(
            fmt,
            "m/d/yyyy"
                | "m/d/yy"
                | "mm/dd/yyyy"
                | "yyyy/m/d"
                | "yyyy/mm/dd"
                | "yyyy-mm-dd"
                | "d/m/yyyy"
                | "dd/mm/yyyy"
                | "m/d"
        );
        if recognized {
            let date1904 = match root.val("date1904") {
                None | Some("1" | "true") => true,
                Some("0" | "false") => false,
                _ => return None,
            };
            // Built-in short dates may be localized by the host Word UI. We
            // preserve the explicit format code deterministically, not a guessed locale.
            if matches!(fmt, "m/d/yyyy" | "m/d/yy") {
                *partial = true;
            }
            for v in values.iter_mut().flatten() {
                *v = date_label(number(v)?, date1904, fmt)?;
            }
        } else if matches!(fmt, "0" | "0.0" | "0.00" | "0%" | "0.0%") {
            for v in values.iter_mut().flatten() {
                let x = number(v)?;
                *v = match fmt {
                    "0" => format!("{:.0}", x.round()),
                    "0.0" => format!("{x:.1}"),
                    "0.00" => format!("{x:.2}"),
                    "0%" => format!("{:.0}%", (x * 100.).round()),
                    _ => format!("{:.1}%", x * 100.),
                };
            }
        } else if fmt != "General" {
            *partial = true;
        }
    }
    Some(values.into_iter().map(Option::unwrap_or_default).collect())
}
fn timeline(plot: &Node, axis: &Node, root: &Node, partial: &mut bool) -> Option<Timeline> {
    if axis.val("baseTimeUnit").is_some_and(|v| v != "days")
        || axis.val("majorTimeUnit").is_some_and(|v| v != "days")
    {
        return None;
    }
    let mut days = Vec::new();
    let mut fmt = None;
    for (i, s) in plot
        .children
        .iter()
        .filter(|n| n.ns == Ns::Chart && n.name == "ser")
        .enumerate()
    {
        let cat = s.c("cat")?;
        let n = cat
            .first_desc(Ns::Chart, "numCache")
            .or_else(|| cat.first_desc(Ns::Chart, "numLit"))?;
        let vals = cache(cat)?
            .into_iter()
            .map(|v| number(v.as_deref()?))
            .collect::<Option<Vec<_>>>()?;
        if vals.is_empty()
            || vals
                .iter()
                .any(|v| *v < 0. || v.fract() != 0. || *v > 3_000_000.)
            || vals.windows(2).any(|x| x[0] >= x[1])
        {
            return None;
        }
        if i == 0 {
            days = vals;
            fmt = n.c("formatCode").map(|n| n.text.as_str());
        } else if days != vals {
            return None;
        }
    }
    let fmt = axis
        .c("numFmt")
        .and_then(|n| n.get("formatCode"))
        .filter(|v| *v != "General")
        .or(fmt)
        .unwrap_or("m/d/yyyy");
    let epoch = match root.val("date1904") {
        None | Some("1" | "true") => true,
        Some("0" | "false") => false,
        _ => return None,
    };
    if matches!(fmt, "m/d/yyyy" | "m/d/yy") {
        *partial = true;
    }
    let scaling = axis.c("scaling")?;
    let first = scaling
        .val("min")
        .map(number)
        .transpose_option()?
        .unwrap_or(*days.first()?);
    let last = scaling
        .val("max")
        .map(number)
        .transpose_option()?
        .unwrap_or(*days.last()?);
    if first < 0.
        || first.fract() != 0.
        || last.fract() != 0.
        || last < first
        || last - first > 36_600.
        || last > 3_000_000.
    {
        return None;
    }
    let step = axis
        .val("majorUnit")
        .map(number)
        .transpose_option()?
        .unwrap_or_else(|| {
            if last - first > 99. {
                *partial = true;
                ((last - first) / 20.).ceil().max(1.)
            } else {
                1.
            }
        });
    if step < 1. || step.fract() != 0. || (last - first) / step > MAX_TICKS as f64 {
        return None;
    }
    let mut labels = Vec::new();
    let mut d = first;
    while d <= last {
        labels.push((d, date_label(d, epoch, fmt)?));
        d += step;
    }
    Some(Timeline {
        days,
        first,
        last,
        labels,
        step,
    })
}
fn parse_stock(
    plot: &Node,
    pa: &Node,
    root: &Node,
    count: usize,
    theme: &Theme,
    partial: &mut bool,
) -> Option<Stock> {
    if !matches!(count, 3 | 4) {
        return None;
    }
    let high_low = stroke(
        plot.c("hiLowLines").and_then(|n| n.c("spPr")),
        theme,
        Some((0x606060, 0.75)),
        partial,
    );
    let candles = if count == 4 {
        let bar = plot.c("upDownBars");
        if bar.is_none() {
            *partial = true;
        }
        let gap = bar
            .and_then(|n| n.val("gapWidth"))
            .map(number)
            .transpose_option()?
            .unwrap_or(150.);
        if !(0. ..=500.).contains(&gap) {
            return None;
        }
        let up = bar.and_then(|n| n.c("upBars")).and_then(|n| n.c("spPr"));
        let down = bar.and_then(|n| n.c("downBars")).and_then(|n| n.c("spPr"));
        Some((
            StockPaint {
                fill: fill(up, theme, Some(0xffffff), partial),
                stroke: stroke(up, theme, Some((0x333333, 0.75)), partial),
            },
            StockPaint {
                fill: fill(down, theme, Some(0x333333), partial),
                stroke: stroke(down, theme, Some((0x333333, 0.75)), partial),
            },
            gap as f32 / 100.,
        ))
    } else {
        if plot.c("upDownBars").is_some() {
            *partial = true;
        }
        None
    };
    let time = if let Some(axis) = pa.c("dateAx") {
        Some(timeline(plot, axis, root, partial)?)
    } else {
        None
    };
    Some(Stock {
        high_low,
        candles,
        timeline: time,
    })
}
pub(crate) fn parse(xml: &str, theme: &Theme, default: &Format) -> Option<Chart> {
    let r = tree(xml)?;
    if r.ns == Ns::Extended {
        return extended::parse(&r, theme, default);
    }
    let chart = r.c("chart")?;
    let pa = chart.c("plotArea")?;
    let plots: Vec<_> = pa
        .children
        .iter()
        .filter(|n| n.ns == Ns::Chart && n.name.ends_with("Chart"))
        .collect();
    if plots.len() != 1 {
        return None;
    }
    let pl = plots[0];
    let plot = match pl.name.as_str() {
        "barChart" => match pl.val("barDir")? {
            "bar" => Plot::Bar,
            "col" => Plot::Column,
            _ => return None,
        },
        "lineChart" => Plot::Line,
        "radarChart" => Plot::Radar,
        "stockChart" => Plot::Stock,
        "pieChart" | "doughnutChart" => Plot::Circular,
        _ => return None,
    };
    if plot == Plot::Circular
        && (pl.c("barDir").is_some()
            || pl.c("grouping").is_some()
            || pl.c("axId").is_some()
            || pa.c("catAx").is_some()
            || pa.c("valAx").is_some())
    {
        return None;
    }
    let radar = if plot == Plot::Radar {
        Some(match pl.val("radarStyle").unwrap_or("standard") {
            "standard" | "marker" => RadarStyle::Line,
            "filled" => RadarStyle::Filled,
            _ => return None,
        })
    } else {
        None
    };
    let group = match pl.val("grouping").unwrap_or("standard") {
        "standard" | "clustered" => Group::Clustered,
        "stacked" if matches!(plot, Plot::Column | Plot::Bar) => Group::Stacked,
        _ => return None,
    };
    if plot != Plot::Circular && pl.on("varyColors") {
        return None;
    }
    let mut partial = false;
    let mut categories: Vec<String> = Vec::new();
    let mut series = Vec::new();
    let mut total = 0;
    for (i, s) in pl
        .children
        .iter()
        .filter(|n| n.ns == Ns::Chart && n.name == "ser")
        .enumerate()
    {
        if i == MAX_SERIES {
            return None;
        }
        if (plot != Plot::Circular && s.c("dPt").is_some())
            || s.c("trendline").is_some()
            || s.c("errBars").is_some()
        {
            partial = true;
        }
        if let Some(d) = s.c("dLbls").filter(|_| plot != Plot::Circular) {
            if d.children
                .iter()
                .any(|n| n.name.starts_with("show") && n.get("val") != Some("0"))
            {
                partial = true;
            }
        }
        let cat = if matches!(plot, Plot::Radar | Plot::Stock) {
            category_strings(
                s.c("cat")?,
                pa.c("catAx").or_else(|| pa.c("dateAx")),
                &r,
                &mut partial,
            )?
        } else {
            cache(s.c("cat")?)?
                .into_iter()
                .map(Option::unwrap_or_default)
                .collect()
        };
        if i == 0 {
            categories = cat;
        } else if cat != categories {
            return None;
        }
        let vs = cache(s.c("val")?)?;
        if vs.len() != categories.len() {
            return None;
        }
        total += vs.len();
        if total > MAX_TOTAL_POINTS {
            return None;
        }
        let values = vs
            .into_iter()
            .map(|v| v.map(|s| number(&s)).transpose_option())
            .collect::<Option<Vec<_>>>()?;
        let name = if let Some(t) = s.c("tx") {
            if let Some(v) = t.c("v") {
                bounded_text(&v.text)?
            } else {
                cache(t)?.first()?.clone()?
            }
        } else {
            format!("Series {}", i + 1)
        };
        let fallback = theme
            .scheme_color(&format!("accent{}", i % 6 + 1))
            .unwrap_or([0x4472C4, 0xED7D31, 0xA5A5A5, 0xFFC000, 0x5B9BD5, 0x70AD47][i % 6]);
        if plot != Plot::Circular && s.c("spPr").is_some_and(|p| p.a("noFill").is_some()) {
            partial = true;
        }
        let base = fill(s.c("spPr"), theme, Some(fallback), &mut partial).unwrap_or(fallback);
        if radar == Some(RadarStyle::Filled)
            && s.c("spPr")
                .and_then(|p| p.a("ln"))
                .is_some_and(|l| l.a("noFill").is_none())
        {
            partial = true;
        }
        if plot == Plot::Stock
            && s.c("spPr")
                .and_then(|n| n.a("ln"))
                .is_some_and(|n| n.a("noFill").is_none())
        {
            partial = true;
        }
        let (color, lw) = if plot == Plot::Line || radar == Some(RadarStyle::Line) {
            stroke(s.c("spPr"), theme, Some((base, 1.5)), &mut partial).unwrap_or((base, 0.))
        } else {
            (base, 0.)
        };
        let marker = if radar == Some(RadarStyle::Filled) {
            Marker::None
        } else {
            match s.c("marker").and_then(|n| n.val("symbol")) {
                Some("none") => Marker::None,
                Some("square") => Marker::Square,
                Some("diamond") => Marker::Diamond,
                Some("circle") => Marker::Circle,
                Some("dot") if plot == Plot::Stock => Marker::Dot,
                Some("triangle") => Marker::Triangle,
                None | Some("auto") if plot == Plot::Stock => Marker::None,
                None | Some("auto") => {
                    if i % 3 == 0 {
                        Marker::Diamond
                    } else if i % 3 == 1 {
                        Marker::Square
                    } else {
                        Marker::Triangle
                    }
                }
                _ => {
                    partial = true;
                    Marker::None
                }
            }
        };
        if (plot == Plot::Line || radar == Some(RadarStyle::Line))
            && marker != Marker::None
            && s.c("marker").is_some_and(|m| m.c("spPr").is_some())
        {
            partial = true;
        }
        let marker_size = s
            .c("marker")
            .and_then(|m| m.val("size"))
            .map(number)
            .transpose_option()?
            .unwrap_or(6.);
        if !(2.0..=72.).contains(&marker_size) {
            return None;
        }
        let stock_marker = if plot == Plot::Stock && marker != Marker::None {
            let shape = s.c("marker").and_then(|m| m.c("spPr"));
            let fc = fill(shape, theme, Some(color), &mut partial);
            let st = stroke(shape, theme, Some((fc.unwrap_or(color), 0.5)), &mut partial);
            if marker != Marker::Dot {
                partial = true;
            }
            Some(StockPaint {
                fill: fc,
                stroke: st,
            })
        } else {
            None
        };
        let smooth = s
            .val("smooth")
            .or_else(|| pl.val("smooth"))
            .is_none_or(|v| matches!(v, "1" | "true"));
        series.push(Series {
            name,
            values,
            color,
            line_width: lw,
            marker,
            marker_size: marker_size as f32,
            smooth,
            stock_marker,
        });
    }
    if series.is_empty()
        || (radar.is_some() && categories.len() < 3)
        || categories.is_empty()
        || !series.iter().any(|s| s.values.iter().any(Option::is_some))
    {
        return None;
    }
    if let Some(d) = pl.c("dLbls").filter(|_| plot != Plot::Circular) {
        if d.children
            .iter()
            .any(|n| n.name.starts_with("show") && n.get("val") != Some("0"))
        {
            partial = true;
        }
    }
    let circular = if plot == Plot::Circular {
        Some(parse_circular(
            pl,
            &categories,
            &series,
            theme,
            default,
            &mut partial,
        )?)
    } else {
        None
    };
    let stock = if plot == Plot::Stock {
        Some(parse_stock(pl, pa, &r, series.len(), theme, &mut partial)?)
    } else {
        None
    };
    let (category, value, min, max, ticks) = if circular.is_some() {
        let hidden = Axis {
            visible: false,
            enabled: false,
            line: None,
            label: style(None, default, 10., theme, false, &mut partial),
            reversed: false,
            grid: None,
            grid_at_min: false,
        };
        (hidden.clone(), hidden, 0., 1., Vec::new())
    } else {
        let ca = pa.c("catAx").or_else(|| {
            if plot == Plot::Stock {
                pa.c("dateAx")
            } else {
                None
            }
        })?;
        let va = pa.c("valAx")?;
        let category = axis(ca, theme, default, &mut partial)?;
        let value = axis(va, theme, default, &mut partial)?;
        if value.reversed {
            return None;
        }
        let mut lo = 0f64;
        let mut hi = 0f64;
        for i in 0..categories.len() {
            let mut neg = 0.;
            let mut pos = 0.;
            for s in &series {
                if let Some(v) = s.values[i] {
                    if group == Group::Stacked {
                        if v < 0. {
                            neg += v
                        } else {
                            pos += v;
                        }
                    } else {
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                }
            }
            if group == Group::Stacked {
                lo = lo.min(neg);
                hi = hi.max(pos);
            }
        }
        if !lo.is_finite() || !hi.is_finite() {
            return None;
        }
        if lo == hi {
            hi = 1.;
            if lo < 0. {
                hi = 0.;
            }
        }
        let scaling = va.c("scaling")?;
        let raw_min = scaling.val("min").map(number).transpose_option()?;
        let raw_max = scaling.val("max").map(number).transpose_option()?;
        let target_min = raw_min.unwrap_or(lo);
        // Word stock plots reserve headroom and use denser automatic ticks.
        let auto_stock = plot == Plot::Stock && lo >= 0.;
        let target_max = raw_max.unwrap_or(if auto_stock { hi + (hi - lo) * 0.1 } else { hi });
        if plot == Plot::Stock && lo < 0. && (raw_min.is_none() || raw_max.is_none()) {
            partial = true;
        }

        let major = va
            .val("majorUnit")
            .map(number)
            .transpose_option()?
            .or_else(|| {
                nice_step(if auto_stock {
                    (raw_max.unwrap_or(hi) - target_min) / 2.
                } else {
                    target_max - target_min
                })
            })?;
        if major <= 0. {
            return None;
        }
        let min = raw_min.unwrap_or((lo / major).floor() * major);
        let max = raw_max.unwrap_or((target_max / major).ceil() * major);
        let fmt = va
            .c("numFmt")
            .and_then(|n| n.get("formatCode"))
            .unwrap_or("General");
        if !matches!(fmt, "General" | "0" | "0.0" | "0.00" | "0%" | "0.0%") {
            partial = true;
        }
        let ticks = ticks(min, max, major, fmt)?;
        (category, value, min, max, ticks)
    };
    let title = if let Some(t) = chart.c("title") {
        if let Some(tx) = t.c("tx") {
            if let Some(rich) = tx.c("rich") {
                let mut texts = Vec::new();
                rich.descendants(Ns::Draw, "t", &mut texts);
                let text = texts.iter().map(|t| t.text.as_str()).collect::<String>();
                Some(bounded_text(&text)?)
            } else {
                Some(cache(tx)?.first()?.clone()?)
            }
        } else if !chart.on("autoTitleDeleted") {
            partial = true;
            let lang = r.val("lang").unwrap_or("en-US");
            Some(
                if lang.starts_with("zh") {
                    "图表标题"
                } else {
                    "Chart Title"
                }
                .into(),
            )
        } else {
            None
        }
    } else {
        None
    };
    let title_style = style(chart.c("title"), default, 14., theme, true, &mut partial);
    let legend = if let Some(l) = chart.c("legend") {
        if l.on("overlay") || l.c("legendEntry").is_some() {
            partial = true;
        }
        Some(match l.val("legendPos").unwrap_or("r") {
            "b" => Legend::Bottom,
            "t" => Legend::Top,
            "l" => Legend::Left,
            "r" | "tr" => Legend::Right,
            _ => return None,
        })
    } else {
        None
    };
    let legend_style = style(
        chart.c("legend").and_then(|l| l.c("txPr")),
        default,
        10.,
        theme,
        false,
        &mut partial,
    );
    if chart.c("title").is_some_and(|t| t.on("overlay")) {
        partial = true;
    }
    if pa
        .c("layout")
        .is_some_and(|l| l.c("manualLayout").is_some())
    {
        partial = true;
    }
    let gap = pl
        .val("gapWidth")
        .map(number)
        .transpose_option()?
        .unwrap_or(150.);
    let overlap = pl
        .val("overlap")
        .map(number)
        .transpose_option()?
        .unwrap_or(if group == Group::Stacked { 100. } else { 0. });
    if !(0.0..=500.).contains(&gap) || !(-100.0..=100.).contains(&overlap) {
        return None;
    }
    if group == Group::Stacked && overlap != 100. {
        partial = true;
    }
    if chart.val("dispBlanksAs").is_some_and(|v| v != "gap")
        && series.iter().any(|s| s.values.iter().any(Option::is_none))
    {
        partial = true;
    }
    let background = fill(r.c("spPr"), theme, Some(0xffffff), &mut partial);
    let outline = stroke(r.c("spPr"), theme, Some((0x898989, 0.5)), &mut partial);
    let plot_fill = fill(pa.c("spPr"), theme, None, &mut partial);
    let plot_outline = stroke(pa.c("spPr"), theme, None, &mut partial);
    Some(Chart {
        plot,
        extended: None,
        circular,
        radar,
        stock,
        group,
        series,
        categories,
        title,
        title_style,
        legend,
        legend_style,
        category,
        value,
        min,
        max,
        ticks,
        gap: gap as f32 / 100.,
        overlap: overlap as f32 / 100.,
        background,
        outline,
        rounded: r
            .val("roundedCorners")
            .is_none_or(|v| matches!(v, "1" | "true")),
        plot_fill,
        plot_outline,
        partial,
    })
}
impl Chart {
    pub(crate) fn collect(&self, names: &mut BTreeSet<String>, chars: &mut BTreeSet<char>) {
        if let Some(e) = &self.extended {
            e.collect(names, chars);
        }
        if let Some(c) = &self.circular {
            for ring in &c.rings {
                for n in [
                    &ring.label_style.format.font_ascii,
                    &ring.label_style.format.font_ea,
                ]
                .into_iter()
                .flatten()
                {
                    names.insert(n.clone());
                }
                for p in &ring.points {
                    if let Some(l) = &p.label {
                        chars.extend(l.chars());
                    }
                }
            }
        }
        for s in [
            &self.title_style,
            &self.legend_style,
            &self.category.label,
            &self.value.label,
        ] {
            for n in [&s.format.font_ascii, &s.format.font_ea]
                .into_iter()
                .flatten()
            {
                names.insert(n.clone());
            }
        }
        if let Some(t) = &self.title {
            chars.extend(t.chars());
        }
        if self.legend.is_some() {
            if self.circular.as_ref().is_some_and(|c| !c.legend_by_series) {
                for c in &self.categories {
                    chars.extend(c.chars());
                }
            } else {
                for s in &self.series {
                    chars.extend(s.name.chars());
                }
            }
        }
        if self.category.visible {
            if let Some(t) = self.stock.as_ref().and_then(|s| s.timeline.as_ref()) {
                for (_, label) in &t.labels {
                    chars.extend(label.chars());
                }
            }
            for cat in &self.categories {
                chars.extend(cat.chars());
            }
        }
        if self.value.visible {
            for (_, t) in &self.ticks {
                chars.extend(t.chars());
            }
        }
    }
}

pub(crate) struct Label {
    pub text: String,
    pub style: TextStyle,
    pub x: f32,
    pub baseline: f32,
    pub align: Align,
    pub rotation: f32,
}
pub(crate) struct Scene {
    pub graphics: Vec<PageGraphic>,
    pub labels: Vec<Label>,
    pub partial: bool,
}
impl Scene {
    fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<u32>,
        stroke: Option<(u32, f32)>,
    ) {
        if w <= 0. || h <= 0. {
            return;
        }
        self.graphics.push(PageGraphic::Rect {
            x,
            y,
            w,
            h,
            geometry: ShapeGeometry::Rect,
            round_radius: 0.,
            rotation: 0.,
            fill: fill.map(|c| (c, 1.)),
            stroke: stroke.map(|(c, w)| (c, 1., w)),
        });
    }
    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: Option<(u32, f32)>) {
        if let Some((color, width)) = stroke {
            if width > 0. {
                self.graphics.push(PageGraphic::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    alpha: 1.,
                    width,
                });
            }
        }
    }
    fn label(&mut self, text: &str, style: &TextStyle, x: f32, baseline: f32, align: Align) {
        if !text.is_empty() {
            self.labels.push(Label {
                text: text.into(),
                style: style.clone(),
                x,
                baseline,
                align,
                rotation: 0.,
            });
        }
    }
    fn rotated_label(
        &mut self,
        text: &str,
        style: &TextStyle,
        x: f32,
        baseline: f32,
        align: Align,
        rotation: f32,
    ) {
        if !text.is_empty() {
            self.labels.push(Label {
                text: text.into(),
                style: style.clone(),
                x,
                baseline,
                align,
                rotation,
            });
        }
    }
    fn marker(&mut self, x: f32, y: f32, s: &Series) {
        let d = s.marker_size / 2.;
        let c = s.color;
        match s.marker {
            Marker::None => {}
            Marker::Dot => {
                let p = s.stock_marker.unwrap_or(StockPaint {
                    fill: Some(c),
                    stroke: Some((c, 0.5)),
                });
                self.rect(
                    x,
                    y - s.marker_size * 0.105,
                    s.marker_size * 0.48,
                    s.marker_size * 0.21,
                    p.fill,
                    p.stroke,
                );
            }
            Marker::Square | Marker::Circle => self.graphics.push(PageGraphic::Rect {
                x: x - d,
                y: y - d,
                w: d * 2.,
                h: d * 2.,
                geometry: if s.marker == Marker::Circle {
                    ShapeGeometry::Ellipse
                } else {
                    ShapeGeometry::Rect
                },
                round_radius: 0.,
                rotation: 0.,
                fill: Some((c, 1.)),
                stroke: Some((c, 1., 0.5)),
            }),
            Marker::Diamond | Marker::Triangle => {
                let pts = if s.marker == Marker::Diamond {
                    vec![(x, y + d), (x + d, y), (x, y - d), (x - d, y)]
                } else {
                    vec![(x, y + d), (x + d, y - d), (x - d, y - d)]
                };
                let mut commands = vec![PathCommand::Move(pts[0].0, pts[0].1)];
                commands.extend(pts.iter().skip(1).map(|(x, y)| PathCommand::Line(*x, *y)));
                commands.push(PathCommand::Close);
                self.graphics.push(PageGraphic::Path {
                    alpha: 1.0,
                    commands,
                    fill: Some(c),
                    stroke: Some((c, 0.5)),
                });
            }
        }
    }
}
/// Append true circular cubic segments (at most 90 degrees each), in PDF
/// coordinates; angle zero is the top and increasing angles turn clockwise.
fn arc(commands: &mut Vec<PathCommand>, cx: f32, cy: f32, r: f32, a: f64, b: f64) {
    let mut start = a;
    let max_step = std::f64::consts::FRAC_PI_2;
    while (b - start).abs() > 1e-10 {
        let end = start + (b - start).clamp(-max_step, max_step);
        let k = (4. / 3. * ((end - start) / 4.).tan()) as f32;
        let (sa, ca) = (start.sin() as f32, start.cos() as f32);
        let (sb, cb) = (end.sin() as f32, end.cos() as f32);
        commands.push(PathCommand::Cubic(
            cx + r * (sa + k * ca),
            cy + r * (ca - k * sa),
            cx + r * (sb - k * cb),
            cy + r * (cb + k * sb),
            cx + r * sb,
            cy + r * cb,
        ));
        start = end;
    }
}
impl Circular {
    fn draw(
        &self,
        sc: &mut Scene,
        cx: f32,
        cy: f32,
        r: f32,
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) {
        let thickness = r * (1. - self.hole) / self.rings.len() as f32;
        let mut labels = Vec::new();
        for (i, ring) in self.rings.iter().enumerate() {
            let inner = r * self.hole + thickness * i as f32;
            ring.draw(
                sc,
                (cx, cy),
                inner,
                inner + thickness,
                self.angle,
                &mut labels,
                measure,
            );
        }
    }
}
impl CircularRing {
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        sc: &mut Scene,
        center: (f32, f32),
        inner: f32,
        r: f32,
        angle: f64,
        labels: &mut Vec<(f32, f32, f32)>,
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) {
        let mut a = angle;
        for p in &self.points {
            let b = a + p.fraction * std::f64::consts::TAU;
            let mid = (a + b) / 2.;
            let cx = center.0 + r * p.explosion * mid.sin() as f32;
            let cy = center.1 + r * p.explosion * mid.cos() as f32;
            if p.fraction > 1e-12 {
                let (sa, ca) = (a.sin() as f32, a.cos() as f32);
                let mut commands = vec![PathCommand::Move(cx + r * sa, cy + r * ca)];
                arc(&mut commands, cx, cy, r, a, b);
                if inner > 0. {
                    commands.push(PathCommand::Line(
                        cx + inner * b.sin() as f32,
                        cy + inner * b.cos() as f32,
                    ));
                    arc(&mut commands, cx, cy, inner, b, a);
                } else if p.fraction < 1. - 1e-12 {
                    commands.push(PathCommand::Line(cx, cy));
                }
                commands.push(PathCommand::Close);
                if p.color.is_some() || p.stroke.is_some() {
                    sc.graphics.push(PageGraphic::Path {
                        alpha: 1.0,
                        commands,
                        fill: p.color,
                        stroke: p.stroke,
                    });
                }
            }
            if let Some(label) = &p.label {
                let rr = (r + inner) / 2.;
                let x = cx + rr * mid.sin() as f32;
                let y = cy + rr * mid.cos() as f32 - self.label_style.size * 0.29;
                let width = measure(label, &self.label_style);
                if labels.iter().any(|&(lx, ly, lw)| {
                    (lx - x).abs() < (lw + width) / 2. && (ly - y).abs() < self.label_style.size
                }) {
                    sc.partial = true;
                }
                labels.push((x, y, width));
                sc.label(label, &self.label_style, x, y, Align::Center);
            }
            a = b;
        }
    }
}
/// Fit axes, title and legend around the plot box, measuring each label with
/// the same font and glyph widths that the PDF writer will embed.
impl Chart {
    fn draw_stock(
        &self,
        sc: &mut Scene,
        stock: &Stock,
        bounds: (f32, f32, f32, f32),
        chart_x: f32,
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<()> {
        let (mut left, mut bottom, right, top) = bounds;
        let v = &self.value;
        let c = &self.category;
        if v.visible {
            let longest = self
                .ticks
                .iter()
                .map(|(_, t)| measure(t, &v.label))
                .fold(0., f32::max);
            left = left.max(chart_x + v.label.size * 1.45 + longest);
        }
        let time = stock.timeline.as_ref();
        let bands = time.map_or(self.categories.len() as f32, Timeline::bands);
        let show = c.visible;
        let mut rotate = false;
        if show {
            if let Some(t) = time {
                let longest = t
                    .labels
                    .iter()
                    .map(|(_, s)| measure(s, &c.label))
                    .fold(0., f32::max);
                if longest > (right - left) / bands * t.step as f32 * 0.98 {
                    // Word uses outlined diagonal labels at this density. Emit
                    // extractable rotated glyphs; approximate anchor is partial.
                    bottom += longest * 0.893;
                    rotate = true;
                    sc.partial = true;
                } else {
                    bottom += c.label.size * 1.132;
                }
            } else {
                bottom += c.label.size * 1.132;
            }
        }
        let pw = right - left;
        let ph = top - bottom;
        if pw < 10. || ph < 10. {
            return None;
        }
        sc.rect(left, bottom, pw, ph, self.plot_fill, self.plot_outline);
        let factor = |n: f64| ((n - self.min) / (self.max - self.min)).clamp(0., 1.) as f32;
        let y = |n: f64| bottom + ph * factor(n);
        let position = |i: usize| {
            if let Some(t) = time {
                t.fraction(t.days[i], c.reversed)
            } else {
                let q = (i as f32 + 0.5) / bands;
                if c.reversed {
                    1. - q
                } else {
                    q
                }
            }
        };
        for (n, label) in &self.ticks {
            if factor(*n) > 0.0001 || v.grid_at_min {
                sc.line(left, y(*n), right, y(*n), v.grid);
            }
            if v.visible {
                sc.label(
                    label,
                    &v.label,
                    left - v.label.size * 0.8,
                    y(*n) - v.label.size * 0.29,
                    Align::Right,
                );
            }
        }
        if v.enabled {
            sc.line(left, bottom, left, top, v.line);
        }
        if c.enabled {
            sc.line(left, bottom, right, bottom, c.line);
        }
        if show {
            if let Some(t) = time {
                for (day, label) in &t.labels {
                    let px = left + pw * t.fraction(*day, c.reversed);
                    if rotate {
                        sc.rotated_label(
                            label,
                            &c.label,
                            px + c.label.size * 0.20,
                            bottom - c.label.size * 1.113,
                            Align::Right,
                            45.,
                        );
                    } else {
                        sc.label(
                            label,
                            &c.label,
                            px,
                            bottom - c.label.size * 1.362,
                            Align::Center,
                        );
                    }
                }
            } else {
                for (i, label) in self.categories.iter().enumerate() {
                    if measure(label, &c.label) > pw / bands {
                        sc.partial = true;
                    }
                    sc.label(
                        label,
                        &c.label,
                        left + pw * position(i),
                        bottom - c.label.size * 1.362,
                        Align::Center,
                    );
                }
            }
        }
        let count = self.series.len();
        let hi = usize::from(count == 4);
        let low = hi + 1;
        let close = count - 1;
        // Draw high-low stems first, then bodies/markers in source series order.
        for i in 0..self.categories.len() {
            let q = position(i);
            if !(0. ..=1.).contains(&q) {
                continue;
            }
            let px = left + pw * q;
            let (Some(h), Some(l)) = (self.series[hi].values[i], self.series[low].values[i]) else {
                sc.partial = true;
                continue;
            };
            if h < l {
                sc.partial = true;
            }
            if h.max(l) >= self.min && h.min(l) <= self.max {
                sc.line(px, y(h), px, y(l), stock.high_low);
            }
        }
        for i in 0..self.categories.len() {
            let q = position(i);
            if !(0. ..=1.).contains(&q) {
                continue;
            }
            let px = left + pw * q;
            if let Some((up, down, gap)) = stock.candles {
                if let (Some(a), Some(b)) = (self.series[0].values[i], self.series[close].values[i])
                {
                    if a.max(b) >= self.min && a.min(b) <= self.max {
                        let p = if b >= a { up } else { down };
                        let yy = y(a).min(y(b));
                        let h = (y(a) - y(b)).abs();
                        let width = pw / bands / (1. + gap);
                        if h <= 0.0001 {
                            sc.line(
                                px - width / 2.,
                                yy,
                                px + width / 2.,
                                yy,
                                p.stroke.or(p.fill.map(|c| (c, 0.5))),
                            );
                        } else {
                            sc.rect(px - width / 2., yy, width, h, p.fill, p.stroke);
                        }
                    }
                } else {
                    sc.partial = true;
                }
            }
            for series in &self.series {
                if let Some(v) = series.values[i] {
                    if (self.min..=self.max).contains(&v) {
                        sc.marker(px, y(v), series);
                    }
                }
            }
        }
        Some(())
    }
    fn draw_radar(
        &self,
        sc: &mut Scene,
        radar: RadarStyle,
        bounds: (f32, f32, f32, f32),
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<()> {
        let (left, bottom, right, top) = bounds;
        let n = self.categories.len();
        let cx = (left + right) / 2.;
        let cy = (bottom + top) / 2.;
        let sz = self.category.label.size;
        let mut r = (right - left).min(top - bottom) / 2.;
        if self.category.visible {
            r -= sz * 0.787;
        }
        let theta = |i: usize| {
            let i = if self.category.reversed {
                (n - i) % n
            } else {
                i
            };
            i as f64 * std::f64::consts::TAU / n as f64
        };
        // Reserve outward measured labels if the plot is unusually narrow.
        if self.category.visible {
            for (i, text) in self.categories.iter().enumerate() {
                let a = theta(i);
                let sin = a.sin().abs() as f32;
                if sin > 0.01 {
                    let max = ((right - left) / 2.
                        - measure(text, &self.category.label)
                        - sz * 0.413 * sin)
                        / sin;
                    r = r.min(max);
                }
            }
        }
        if r < 5. || !r.is_finite() {
            return None;
        }
        let pos = |i: usize, f: f64| {
            let a = theta(i);
            (
                cx + r * f as f32 * a.sin() as f32,
                cy + r * f as f32 * a.cos() as f32,
            )
        };
        let factor = |v: f64| ((v - self.min) / (self.max - self.min)).clamp(0., 1.);
        sc.rect(
            cx - r,
            cy - r,
            2. * r,
            2. * r,
            self.plot_fill,
            self.plot_outline,
        );
        // Word keeps explicit major grid rings even if labels/spokes are hidden.
        for (v, label) in &self.ticks {
            let f = factor(*v);
            if f > 1e-10 {
                if let Some(stroke) = self.value.grid {
                    let (x, y) = pos(0, f);
                    let mut commands = vec![PathCommand::Move(x, y)];
                    for i in 1..n {
                        let (x, y) = pos(i, f);
                        commands.push(PathCommand::Line(x, y));
                    }
                    commands.push(PathCommand::Close);
                    sc.graphics.push(PageGraphic::Path {
                        alpha: 1.0,
                        commands,
                        fill: None,
                        stroke: Some(stroke),
                    });
                }
            }
            if self.value.visible {
                sc.label(
                    label,
                    &self.value.label,
                    cx - self.value.label.size * 1.049,
                    cy + r * f as f32 - self.value.label.size * 0.29,
                    Align::Right,
                );
            }
        }
        let spokes = |sc: &mut Scene| {
            if self.category.enabled {
                for i in 0..n {
                    let (x, y) = pos(i, 1.);
                    sc.line(cx, cy, x, y, self.category.line);
                }
            }
            if self.value.enabled {
                let (x, y) = pos(0, 1.);
                sc.line(cx, cy, x, y, self.value.line);
            }
        };
        if radar == RadarStyle::Line {
            spokes(sc);
        }
        for s in &self.series {
            let all = s.values.iter().all(Option::is_some);
            if !all {
                sc.partial = true;
            }
            if all {
                let (x, y) = pos(0, factor(s.values[0]?));
                let mut commands = vec![PathCommand::Move(x, y)];
                for (i, v) in s.values.iter().enumerate().skip(1) {
                    let (x, y) = pos(i, factor((*v)?));
                    commands.push(PathCommand::Line(x, y));
                }
                commands.push(PathCommand::Close);
                if radar == RadarStyle::Filled || s.line_width > 0. {
                    sc.graphics.push(PageGraphic::Path {
                        alpha: 1.0,
                        commands,
                        fill: (radar == RadarStyle::Filled).then_some(s.color),
                        stroke: (radar == RadarStyle::Line && s.line_width > 0.)
                            .then_some((s.color, s.line_width)),
                    });
                }
            } else {
                // Missing cached points break the perimeter, never invent values.
                for i in 0..n {
                    let j = (i + 1) % n;
                    if let (Some(a), Some(b)) = (s.values[i], s.values[j]) {
                        let (x, y) = pos(i, factor(a));
                        let (xx, yy) = pos(j, factor(b));
                        sc.line(x, y, xx, yy, Some((s.color, s.line_width)));
                    }
                }
            }
            if radar == RadarStyle::Line {
                for (i, v) in s.values.iter().enumerate() {
                    if let Some(v) = v {
                        let (x, y) = pos(i, factor(*v));
                        sc.marker(x, y, s);
                    }
                }
            }
        }
        if radar == RadarStyle::Filled {
            spokes(sc);
        }
        if self.category.visible {
            let mut labels: Vec<(f32, f32, f32)> = Vec::new();
            for (i, text) in self.categories.iter().enumerate() {
                let a = theta(i);
                let sin = a.sin() as f32;
                let cos = a.cos() as f32;
                let (x, y) = pos(i, 1.);
                let xx = x + sz * 0.413 * sin;
                let cardinal = sin.abs() < 0.01;
                let yy =
                    y + sz * 0.413 * cos - sz * 0.29 + if cardinal { sz * 0.525 * cos } else { 0. };
                let align = if cardinal {
                    Align::Center
                } else if sin > 0. {
                    Align::Left
                } else {
                    Align::Right
                };
                let w = measure(text, &self.category.label);
                let center = if cardinal {
                    xx
                } else {
                    xx + w / 2. * sin.signum()
                };
                if labels.iter().any(|&(lx, ly, lw)| {
                    (lx - center).abs() < (lw + w) / 2. && (ly - yy).abs() < sz
                }) {
                    sc.partial = true;
                }
                labels.push((center, yy, w));
                sc.label(text, &self.category.label, xx, yy, align);
            }
        }
        Some(())
    }
    pub(crate) fn scene(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        measure: impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<Scene> {
        if [x, y, w, h].iter().any(|v| !v.is_finite())
            || w < 40.
            || h < 40.
            || w > 4000.
            || h > 4000.
        {
            return None;
        }
        let mut sc = Scene {
            graphics: Vec::new(),
            labels: Vec::new(),
            partial: self.partial,
        };
        sc.graphics.push(PageGraphic::Rect {
            x,
            y,
            w,
            h,
            geometry: if self.rounded {
                ShapeGeometry::RoundRect
            } else {
                ShapeGeometry::Rect
            },
            round_radius: 10.,
            rotation: 0.,
            fill: self.background.map(|c| (c, 1.)),
            stroke: self.outline.map(|(c, w)| (c, 1., w)),
        });
        if let Some(e) = &self.extended {
            e.draw(self, &mut sc, (x, y, w, h), &measure)?;
            return Some(sc);
        }
        let pad = (w * 0.0255).clamp(6., 16.);
        let mut left = x + pad;
        let mut right = x + w - pad;
        let mut bottom = y + pad;
        let mut top = y + h - pad;
        if let Some(t) = &self.title {
            let ty = self.title_style.size;
            sc.label(
                t,
                &self.title_style,
                x + w / 2.,
                y + h - 6.5 - ty,
                Align::Center,
            );
            top -= ty + 11.1;
            if measure(t, &self.title_style) > w - 2. * pad {
                sc.partial = true;
            }
        }
        let sz = self.legend_style.size;
        let horizontal = self.plot == Plot::Bar;
        let legend_line = self.plot == Plot::Line || self.radar == Some(RadarStyle::Line);
        let by_category = self.circular.as_ref().is_some_and(|c| !c.legend_by_series);
        let count = if by_category {
            self.categories.len()
        } else {
            self.series.len()
        };
        let legend_name = |i: usize| {
            if by_category {
                self.categories[i].as_str()
            } else {
                self.series[i].name.as_str()
            }
        };
        let legend_fill = |i: usize| {
            self.circular.as_ref().map_or_else(
                || Some(self.series[i].color),
                |c| {
                    if c.legend_by_series {
                        c.rings[i].points[0].color
                    } else {
                        c.rings[0].points[i].color
                    }
                },
            )
        };
        let order: Vec<usize> = if horizontal {
            (0..count).rev().collect()
        } else {
            (0..count).collect()
        };
        if let Some(legend) = self.legend {
            let sw = if legend_line { sz * 1.92 } else { sz * 0.469 };
            let gap = sz * 0.2;
            let sep = sz
                * if legend_line {
                    0.935
                } else if by_category {
                    0.63
                } else {
                    0.73
                };
            let widths: Vec<_> = order
                .iter()
                .map(|&i| measure(legend_name(i), &self.legend_style) + sw + gap + sep)
                .collect();
            match legend {
                Legend::Bottom | Legend::Top => {
                    let available = w - 2. * pad;
                    let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
                    let mut used = 0.;
                    for (&i, ww) in order.iter().zip(widths) {
                        if used + ww > available && !rows.last()?.is_empty() {
                            rows.push(Vec::new());
                            used = 0.;
                        }
                        rows.last_mut()?.push((i, ww));
                        used += ww;
                    }
                    let region = sz * 2.23 + (rows.len().saturating_sub(1)) as f32 * sz * 1.25;
                    let first_y = if legend == Legend::Bottom {
                        bottom + sz * 0.027 + (rows.len().saturating_sub(1)) as f32 * sz * 1.25
                    } else {
                        top - sz
                    };
                    for (row_i, row) in rows.iter().enumerate() {
                        let total = row.iter().map(|(_, ww)| ww).sum::<f32>() - sep;
                        let mut xx = x + (w - total) / 2. + sz * 0.175;
                        let baseline = first_y - row_i as f32 * sz * 1.25;
                        for &(i, ww) in row {
                            let cy = baseline + sz * 0.29;
                            if legend_line {
                                let s = &self.series[i];
                                sc.line(xx, cy, xx + sw, cy, Some((s.color, s.line_width)));
                                sc.marker(xx + sw / 2., cy, s);
                            } else if self.stock.is_some() {
                                let s = &self.series[i];
                                sc.marker(
                                    xx + sw / 2.
                                        - if s.marker == Marker::Dot {
                                            s.marker_size * 0.24
                                        } else {
                                            0.
                                        },
                                    cy,
                                    s,
                                );
                            } else {
                                sc.rect(xx, cy - sw / 2., sw, sw, legend_fill(i), None);
                            }
                            sc.label(
                                legend_name(i),
                                &self.legend_style,
                                xx + sw + gap,
                                baseline,
                                Align::Left,
                            );
                            xx += ww;
                        }
                    }
                    if legend == Legend::Bottom {
                        bottom += region;
                    } else {
                        top -= region;
                    }
                }
                Legend::Left | Legend::Right => {
                    let circular = by_category;
                    let reserve = widths.iter().copied().fold(0., f32::max)
                        + if circular { sz * 0.84 } else { pad };
                    let side_gap = if circular { sz * 1.56 } else { pad };
                    let xx = if legend == Legend::Left {
                        let v = left;
                        left += reserve;
                        v
                    } else {
                        right -= reserve;
                        right + side_gap
                    };
                    let pitch = sz * if circular { 1.632 } else { 1.25 };
                    let center = (top + bottom) / 2.
                        + pitch * (order.len().saturating_sub(1)) as f32 / 2.
                        - if circular { sz * 0.29 } else { 0. };
                    for (j, &i) in order.iter().enumerate() {
                        let baseline = center - j as f32 * pitch;
                        let cy = baseline + sz * 0.29;
                        if legend_line {
                            let s = &self.series[i];
                            sc.line(xx, cy, xx + sw, cy, Some((s.color, s.line_width)));
                            sc.marker(xx + sw / 2., cy, s);
                        } else if self.stock.is_some() {
                            let s = &self.series[i];
                            sc.marker(
                                xx + sw / 2.
                                    - if s.marker == Marker::Dot {
                                        s.marker_size * 0.24
                                    } else {
                                        0.
                                    },
                                cy,
                                s,
                            );
                        } else {
                            sc.rect(xx, cy - sw / 2., sw, sw, legend_fill(i), None);
                        }
                        sc.label(
                            legend_name(i),
                            &self.legend_style,
                            xx + sw + gap,
                            baseline,
                            Align::Left,
                        );
                    }
                    if pitch * order.len() as f32 > (top - bottom) {
                        sc.partial = true;
                    }
                }
            }
        }
        if let Some(c) = &self.circular {
            let pw = right - left;
            let ph = top - bottom;
            if pw < 10. || ph < 10. {
                return None;
            }
            sc.rect(left, bottom, pw, ph, self.plot_fill, self.plot_outline);
            c.draw(
                &mut sc,
                (left + right) / 2.,
                (bottom + top) / 2.,
                pw.min(ph) / 2.,
                &measure,
            );
            return Some(sc);
        }
        if let Some(radar) = self.radar {
            self.draw_radar(&mut sc, radar, (left, bottom, right, top), &measure)?;
            return Some(sc);
        }
        if let Some(stock) = &self.stock {
            self.draw_stock(&mut sc, stock, (left, bottom, right, top), x, &measure)?;
            return Some(sc);
        }
        let left_axis = if horizontal {
            &self.category
        } else {
            &self.value
        };
        let bottom_axis = if horizontal {
            &self.value
        } else {
            &self.category
        };
        if left_axis.visible {
            let longest = if horizontal {
                self.categories
                    .iter()
                    .map(|t| measure(t, &left_axis.label))
                    .fold(0., f32::max)
            } else {
                self.ticks
                    .iter()
                    .map(|(_, t)| measure(t, &left_axis.label))
                    .fold(0., f32::max)
            };
            left = left.max(x + left_axis.label.size * 0.65 + longest + left_axis.label.size * 0.8);
        }
        if bottom_axis.visible {
            bottom += bottom_axis.label.size * 1.132;
            if horizontal {
                if let Some((_, name)) = self.ticks.last() {
                    right -= measure(name, &bottom_axis.label) / 2.;
                }
            }
        }
        let pw = right - left;
        let ph = top - bottom;
        if pw < 10. || ph < 10. {
            return None;
        }
        sc.rect(left, bottom, pw, ph, self.plot_fill, self.plot_outline);
        let factor = |v: f64| ((v - self.min) / (self.max - self.min)).clamp(0., 1.) as f32;
        let zero = factor(0.);
        let n = self.categories.len() as f32;
        let pos = |i: usize| {
            let index = if self.category.reversed {
                self.categories.len() - 1 - i
            } else {
                i
            };
            (index as f32 + 0.5) / n
        };
        for (v, t) in &self.ticks {
            let f = factor(*v);
            if horizontal {
                let gx = left + pw * f;
                if f > 0.0001 || self.value.grid_at_min {
                    sc.line(gx, bottom, gx, top, self.value.grid);
                }
                if self.value.visible {
                    sc.label(
                        t,
                        &self.value.label,
                        gx,
                        bottom - self.value.label.size * 1.362,
                        Align::Center,
                    );
                }
            } else {
                let gy = bottom + ph * f;
                if f > 0.0001 || self.value.grid_at_min {
                    sc.line(left, gy, right, gy, self.value.grid);
                }
                if self.value.visible {
                    sc.label(
                        t,
                        &self.value.label,
                        left - self.value.label.size * 0.8,
                        gy - self.value.label.size * 0.29,
                        Align::Right,
                    );
                }
            }
        }
        if self.category.visible {
            for (i, t) in self.categories.iter().enumerate() {
                let q = pos(i);
                if horizontal {
                    sc.label(
                        t,
                        &self.category.label,
                        left - self.category.label.size * 0.8,
                        bottom + ph * q - self.category.label.size * 0.29,
                        Align::Right,
                    );
                } else {
                    sc.label(
                        t,
                        &self.category.label,
                        left + pw * q,
                        bottom - self.category.label.size * 1.362,
                        Align::Center,
                    );
                    if measure(t, &self.category.label) > pw / n {
                        sc.partial = true;
                    }
                }
            }
        }
        if self.plot != Plot::Line {
            let band = if horizontal { ph / n } else { pw / n };
            let effective = if self.group == Group::Stacked {
                1.
            } else {
                1. + (self.series.len() - 1) as f32 * (1. - self.overlap)
            };
            let bw = band / (effective + self.gap).max(0.01);
            for i in 0..self.categories.len() {
                let center = if horizontal {
                    bottom + ph * pos(i)
                } else {
                    left + pw * pos(i)
                };
                let mut neg = 0.;
                let mut positive = 0.;
                for (j, s) in self.series.iter().enumerate() {
                    let Some(v) = s.values[i] else { continue };
                    let (a, b) = if self.group == Group::Stacked {
                        let cur = if v < 0. { &mut neg } else { &mut positive };
                        let a = *cur;
                        *cur += v;
                        (a, *cur)
                    } else {
                        (0., v)
                    };
                    let offset = center - effective * bw / 2.
                        + if self.group == Group::Stacked {
                            0.
                        } else {
                            j as f32 * bw * (1. - self.overlap)
                        };
                    let va = factor(a);
                    let vb = factor(b);
                    let lo = va.min(vb);
                    let hi = va.max(vb);
                    if horizontal {
                        sc.rect(
                            left + pw * lo,
                            offset,
                            pw * (hi - lo),
                            bw,
                            Some(s.color),
                            None,
                        );
                    } else {
                        sc.rect(
                            offset,
                            bottom + ph * lo,
                            bw,
                            ph * (hi - lo),
                            Some(s.color),
                            None,
                        );
                    }
                }
            }
        } else {
            for s in &self.series {
                let mut run: Vec<(f32, f32)> = Vec::new();
                let plot_run = |sc: &mut Scene, points: &[(f32, f32)]| {
                    if points.len() < 2 || s.line_width <= 0. {
                        return;
                    }
                    let mut commands = vec![PathCommand::Move(points[0].0, points[0].1)];
                    for i in 0..points.len() - 1 {
                        let a = points[i];
                        let b = points[i + 1];
                        if s.smooth {
                            let prev = if i == 0 {
                                (2. * a.0 - b.0, 2. * a.1 - b.1)
                            } else {
                                points[i - 1]
                            };
                            let next = if i + 2 == points.len() {
                                (2. * b.0 - a.0, 2. * b.1 - a.1)
                            } else {
                                points[i + 2]
                            };
                            let c1 = (
                                a.0 + (b.0 - prev.0) / 6.,
                                (a.1 + (b.1 - prev.1) / 6.).clamp(bottom, top),
                            );
                            let c2 = (
                                b.0 - (next.0 - a.0) / 6.,
                                (b.1 - (next.1 - a.1) / 6.).clamp(bottom, top),
                            );
                            commands.push(PathCommand::Cubic(c1.0, c1.1, c2.0, c2.1, b.0, b.1));
                        } else {
                            commands.push(PathCommand::Line(b.0, b.1));
                        }
                    }
                    sc.graphics.push(PageGraphic::Path {
                        alpha: 1.0,
                        commands,
                        fill: None,
                        stroke: Some((s.color, s.line_width)),
                    });
                };
                let mut markers = Vec::new();
                for (i, v) in s.values.iter().enumerate() {
                    if let Some(v) = v {
                        let pt = (left + pw * pos(i), bottom + ph * factor(*v));
                        run.push(pt);
                        markers.push(pt);
                    } else {
                        plot_run(&mut sc, &run);
                        run.clear();
                    }
                }
                plot_run(&mut sc, &run);
                for (mx, my) in markers {
                    sc.marker(mx, my, s);
                }
            }
        }
        if horizontal {
            sc.line(left, bottom, right, bottom, self.value.line);
            sc.line(
                left + pw * zero,
                bottom,
                left + pw * zero,
                top,
                self.category.line,
            );
        } else {
            sc.line(left, bottom, left, top, self.value.line);
            sc.line(
                left,
                bottom + ph * zero,
                right,
                bottom + ph * zero,
                self.category.line,
            );
        }
        Some(sc)
    }
}

/// Select a single branch for the narrowly supported inline chartEx alternative.
/// Leave unrelated AlternateContent untouched. A failed primary keeps its preview
/// and is counted as unsupported; preserving the preview is not native support.
#[cfg(test)]
pub(crate) fn select_extended_alternates<'a>(
    xml: &'a str,
    media_map: &std::collections::HashMap<String, usize>,
    media: &[crate::image::Media],
    theme: &Theme,
    default: &Format,
) -> (std::borrow::Cow<'a, str>, usize) {
    let Ok(checked) = crate::xml::ValidatedXml::new(xml) else {
        return (xml.into(), 1);
    };
    select_extended_alternates_validated(checked, media_map, media, theme, default)
}

pub(crate) fn select_extended_alternates_validated<'a>(
    checked: crate::xml::ValidatedXml<'a>,
    media_map: &std::collections::HashMap<String, usize>,
    media: &[crate::image::Media],
    theme: &Theme,
    default: &Format,
) -> (std::borrow::Cow<'a, str>, usize) {
    let xml = checked.text();
    if !xml.contains(std::str::from_utf8(CX).unwrap_or_default()) {
        return (xml.into(), 0);
    }
    const MC: &[u8] = b"http://schemas.openxmlformats.org/markup-compatibility/2006";
    const W: &[u8] = b"http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const WP: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
    const REL: &[u8] = b"http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    #[derive(Default)]
    struct Alt {
        depth: usize,
        choice: Option<(usize, usize)>,
        fallback: Option<(usize, usize)>,
        choice_start: Option<usize>,
        fallback_start: Option<usize>,
        rid: Option<String>,
        extended: bool,
        drawings: usize,
        size: Option<(f32, f32)>,
        invalid: bool,
    }
    let (mut reader, prefix) = checked.ns_reader_for_ranges();
    let mut depth = 0;
    let mut active: Option<Alt> = None;
    let mut cuts = Vec::new();
    let mut failed = 0;
    loop {
        let pos = prefix + reader.buffer_position() as usize;
        let Ok((ns, ev)) = reader.read_resolved_event() else {
            return (xml.into(), 0);
        };
        let ns = match ns {
            ResolveResult::Bound(n) => n.as_ref().to_vec(),
            _ => Vec::new(),
        };
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name();
                let name = name.as_ref();
                let attr = |key: &[u8]| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == key)
                        .and_then(|a| {
                            quick_xml::escape::unescape(std::str::from_utf8(&a.value).ok()?)
                                .ok()
                                .map(|v| v.into_owned())
                        })
                };
                if ns == MC && name == b"AlternateContent" {
                    if let Some(a) = active.as_mut() {
                        a.invalid = true;
                    } else {
                        active = Some(Alt {
                            depth,
                            ..Default::default()
                        });
                    }
                } else if let Some(a) = active.as_mut() {
                    if depth == a.depth + 1 && ns == MC {
                        match name {
                            b"Choice" => {
                                let valid_requirement = attr(b"Requires").is_some_and(|v| {
                                        let prefixes: Vec<_> = v.split_ascii_whitespace().collect();
                                        prefixes.len() == 1 && {
                                            let name = format!("{}:chartSpace", prefixes[0]);
                                            matches!(reader.resolver().resolve_element(quick_xml::name::QName(name.as_bytes())).0, ResolveResult::Bound(n) if n.as_ref() == CX)
                                        }
                                    });
                                if !valid_requirement {
                                    a.invalid = true;
                                }
                                if a.choice_start.is_some() || a.choice.is_some() {
                                    a.invalid = true;
                                }
                                a.choice_start = Some(pos);
                            }
                            b"Fallback" => {
                                if a.fallback_start.is_some() || a.fallback.is_some() {
                                    a.invalid = true;
                                }
                                a.fallback_start = Some(pos);
                            }
                            _ => a.invalid = true,
                        }
                    } else if a.choice_start.is_some() {
                        if ns == W && name == b"drawing" {
                            a.drawings += 1;
                        }
                        if ns == W && matches!(name, b"t" | b"p" | b"tbl" | b"object") {
                            a.invalid = true;
                        }
                        if ns == A
                            && name == b"graphicData"
                            && attr(b"uri").as_deref() == std::str::from_utf8(CX).ok()
                        {
                            a.extended = true;
                        }
                        if ns == WP && name == b"extent" {
                            a.size = attr(b"cx")
                                .and_then(|x| x.parse::<f32>().ok())
                                .zip(attr(b"cy").and_then(|y| y.parse::<f32>().ok()))
                                .map(|(x, y)| (x / 12700., y / 12700.));
                        }
                        if (ns == C || ns == CX) && name == b"chart" {
                            let id = e.attributes().flatten().find_map(|at| {
                                let (n, l) = reader.resolver().resolve_attribute(at.key);
                                if matches!(n,ResolveResult::Bound(k) if k.as_ref()==REL)
                                    && l.as_ref() == b"id"
                                {
                                    std::str::from_utf8(&at.value)
                                        .ok()
                                        .and_then(|s| quick_xml::escape::unescape(s).ok())
                                        .map(|v| v.into_owned())
                                } else {
                                    None
                                }
                            });
                            if a.rid.is_some() {
                                a.invalid = true;
                            }
                            a.rid = id;
                        }
                    }
                }
                if matches!(ev, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                let name = e.local_name();
                let name = name.as_ref();
                let end = prefix + reader.buffer_position() as usize;
                if let Some(a) = active.as_mut() {
                    if ns == MC && depth == a.depth + 1 {
                        match name {
                            b"Choice" => a.choice = a.choice_start.take().map(|s| (s, end)),
                            b"Fallback" => a.fallback = a.fallback_start.take().map(|s| (s, end)),
                            _ => {}
                        }
                    }
                }
                if ns == MC
                    && name == b"AlternateContent"
                    && active.as_ref().is_some_and(|a| a.depth == depth)
                {
                    let a = active.take().unwrap();
                    if !a.invalid && a.extended && a.drawings == 1 {
                        if let (Some(choice), Some(fallback), Some(id)) =
                            (a.choice, a.fallback, a.rid)
                        {
                            let supported = media_map
                                .get(&id)
                                .and_then(|i| media.get(*i))
                                .filter(|m| m.kind == crate::image::Kind::Chart)
                                .and_then(|m| {
                                    parse(std::str::from_utf8(&m.bytes).ok()?, theme, default)
                                })
                                .filter(|c| c.extended.is_some())
                                .zip(a.size)
                                .is_some_and(|(c, (w, h))| {
                                    c.scene(0., 0., w, h, |t, s| {
                                        t.chars().count() as f32 * s.size * 0.55
                                    })
                                    .is_some()
                                });
                            if supported {
                                cuts.push(fallback);
                            } else {
                                cuts.push(choice);
                                failed += 1;
                            }
                        }
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if cuts.is_empty() {
        return (xml.into(), failed);
    }
    let mut out = String::with_capacity(xml.len());
    let mut start = 0;
    for (a, b) in cuts {
        out.push_str(&xml[start..a]);
        start = b;
    }
    out.push_str(&xml[start..]);
    (out.into(), failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASIC: &str = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:tx><c:v>North</c:v></c:tx><c:cat><c:strLit><c:ptCount val="3"/><c:pt idx="2"><c:v>C</c:v></c:pt><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="3"/><c:pt idx="2"><c:v>4</c:v></c:pt><c:pt idx="0"><c:v>-2</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart><c:catAx><c:scaling/><c:delete val="0"/></c:catAx><c:valAx><c:scaling/><c:delete val="0"/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#;
    fn chart(s: &str) -> Option<Chart> {
        parse(s, &Theme::default(), &Format::default())
    }
    #[test]
    fn sparse_indexed_cache_and_native_shapes() {
        let c = chart(BASIC).unwrap();
        assert_eq!(c.categories, ["A", "B", "C"]);
        assert_eq!(c.series[0].values, [Some(-2.), None, Some(4.)]);
        assert!(!c.partial);
        let sc = c
            .scene(10., 20., 432., 288., |s, f| s.len() as f32 * f.size * 0.5)
            .unwrap();
        assert!(sc.labels.iter().any(|l| l.text == "North"));
        assert!(sc.labels.iter().any(|l| l.text == "B"));
        assert!(!sc.graphics.is_empty());
    }
    #[test]
    fn rejects_bad_cache_and_boundaries() {
        for (a, b) in [
            (r#"idx="2""#, r#"idx="0""#),
            (r#"val="3""#, r#"val="1025""#),
            ("<c:v>4</c:v>", "<c:v>NaN</c:v>"),
            ("c:numLit", "c:numRef"),
            ("barChart", "pieChart"),
            (
                "http://schemas.openxmlformats.org/drawingml/2006/chart",
                "urn:fake",
            ),
        ] {
            assert!(chart(&BASIC.replace(a, b)).is_none(), "{a} -> {b}");
        }
    }
    #[test]
    fn rejects_invalid_axis_scale_and_gap() {
        assert!(chart(&BASIC.replace(
            "<c:scaling/>",
            r#"<c:scaling><c:logBase val="10"/></c:scaling>"#
        ))
        .is_none());
        assert!(
            chart(&BASIC.replace("</c:barChart>", r#"<c:gapWidth val="bad"/></c:barChart>"#))
                .is_none()
        );
        assert!(
            chart(&BASIC.replace("</c:barChart>", r#"<c:gapWidth val="501"/></c:barChart>"#))
                .is_none()
        );
    }
    fn circular(kind: &str, extra: &str) -> String {
        format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:{kind}><c:ser><c:tx><c:v>North</c:v></c:tx><c:dPt><c:idx val="0"/><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:dPt><c:cat><c:strLit><c:ptCount val="3"/><c:pt idx="2"><c:v>C</c:v></c:pt><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/><c:pt idx="2"><c:v>4</c:v></c:pt><c:pt idx="1"><c:v>0</c:v></c:pt><c:pt idx="0"><c:v>-2</c:v></c:pt></c:numLit></c:val></c:ser>{extra}</c:{kind}></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#
        )
    }
    #[test]
    fn circular_signed_percent_and_zero_are_native() {
        let xml = circular(
            "pieChart",
            r#"<c:dLbls><c:dLblPos val="ctr"/><c:showPercent val="1"/></c:dLbls><c:firstSliceAng val="45"/>"#,
        );
        let c = chart(&xml).unwrap();
        assert!(!c.partial);
        let pie = c.circular.as_ref().unwrap();
        assert!((pie.rings[0].points[0].fraction - 1. / 3.).abs() < 1e-10);
        assert_eq!(pie.rings[0].points[0].color, Some(0xFF0000));
        assert_eq!(pie.rings[0].points[0].label.as_deref(), Some("-33%"));
        assert_eq!(pie.rings[0].points[1].fraction, 0.);
        assert_eq!(pie.rings[0].points[1].label.as_deref(), Some("0%"));
        let sc = c
            .scene(90., 100., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        let paths = sc
            .graphics
            .iter()
            .filter(|g| matches!(g, PageGraphic::Path { .. }))
            .count();
        assert_eq!(paths, 2);
        assert!(sc.labels.iter().any(|l| l.text == "A"));
        assert!(sc.labels.iter().any(|l| l.text == "0%"));
        assert!(!sc.labels.iter().any(|l| l.text == "North"));
    }
    #[test]
    fn doughnut_arc_has_reverse_inner_contour() {
        let c = chart(&circular(
            "doughnutChart",
            r#"<c:firstSliceAng val="90"/><c:holeSize val="70"/>"#,
        ))
        .unwrap();
        assert!(!c.partial);
        assert_eq!(c.circular.as_ref().unwrap().hole, 0.7);
        let sc = c
            .scene(0., 0., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        let commands = sc
            .graphics
            .iter()
            .find_map(|g| match g {
                PageGraphic::Path { commands, .. } => Some(commands),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            commands
                .iter()
                .filter(|x| matches!(x, PathCommand::Cubic(..)))
                .count(),
            4
        );
        assert!(matches!(commands.last(), Some(PathCommand::Close)));
    }
    #[test]
    fn circular_rejects_invalid_cache_or_geometry_and_marks_omitted_labels() {
        assert!(chart(&circular("doughnutChart", r#"<c:holeSize val="99"/>"#)).is_none());
        assert!(chart(&circular("pieChart", r#"<c:firstSliceAng val="361"/>"#)).is_none());
        assert!(chart(
            &circular("pieChart", "")
                .replace("<c:v>-2</c:v>", "<c:v>0</c:v>")
                .replace("<c:v>4</c:v>", "<c:v>0</c:v>")
        )
        .is_none());
        assert!(
            chart(&circular(
                "pieChart",
                r#"<c:dLbls><c:dLblPos val="outEnd"/><c:showPercent val="1"/></c:dLbls>"#
            ))
            .unwrap()
            .partial
        );
    }
    #[test]
    fn multiple_doughnut_rings_keep_source_order_and_legend_colors() {
        let xml = circular(
            "doughnutChart",
            r#"<c:holeSize val="50"/><c:varyColors val="0"/>"#,
        );
        let start = xml.find("<c:ser>").unwrap();
        let end = xml.find("</c:ser>").unwrap() + 8;
        let second = xml[start..end]
            .replace("<c:v>North</c:v>", "<c:v>South</c:v>")
            .replace("FF0000", "00FF00");
        let multiple = format!("{}{}{}", &xml[..end], second, &xml[end..]);
        let c = chart(&multiple).unwrap();
        let q = c.circular.as_ref().unwrap();
        assert_eq!(q.rings.len(), 2);
        assert!(q.legend_by_series);
        assert_eq!(q.rings[0].points[0].color, Some(0xFF0000));
        assert_eq!(q.rings[1].points[0].color, Some(0x00FF00));
        let sc = c
            .scene(0., 0., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        let starts: Vec<_> = sc
            .graphics
            .iter()
            .filter_map(|g| match g {
                PageGraphic::Path { commands, .. } => match commands[0] {
                    PathCommand::Move(_, y) => Some(y),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(starts.len(), 4);
        assert!(starts[2] > starts[0]);
        assert!(sc.labels.iter().any(|l| l.text == "North"));
        assert!(sc.labels.iter().any(|l| l.text == "South"));
    }
    #[test]
    fn circular_explosion_and_unsupported_alpha_report() {
        let xml = circular("pieChart", "");
        let separated = xml.replace(
            r#"<c:idx val="0"/><c:spPr>"#,
            r#"<c:idx val="0"/><c:explosion val="20"/><c:spPr>"#,
        );
        let c = chart(&separated).unwrap();
        assert!(!c.partial);
        assert_eq!(
            c.circular.as_ref().unwrap().rings[0].points[0].explosion,
            0.2
        );
        let alpha = xml.replace(
            r#"<a:srgbClr val="FF0000"/>"#,
            r#"<a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr>"#,
        );
        assert!(chart(&alpha).unwrap().partial);
    }
    #[test]
    fn excel_date_epochs_and_fictitious_leap_day() {
        assert_eq!(serial_date(1., false), Some((1900, 1, 1)));
        assert_eq!(serial_date(59., false), Some((1900, 2, 28)));
        assert_eq!(serial_date(60., false), Some((1900, 2, 29)));
        assert_eq!(serial_date(61., false), Some((1900, 3, 1)));
        assert_eq!(serial_date(37261., false), Some((2002, 1, 5)));
        assert_eq!(serial_date(37261., true), Some((2006, 1, 6)));
        assert_eq!(serial_date(0., true), Some((1904, 1, 1)));
        assert!(serial_date(-1., false).is_none());
        assert!(serial_date(f64::NAN, true).is_none());
        assert_eq!(
            date_label(60., false, "yyyy/m/d").as_deref(),
            Some("1900/2/29")
        );
        assert_eq!(
            date_label(37261., false, "mm/dd/yyyy").as_deref(),
            Some("01/05/2002")
        );
    }
    fn radar_xml() -> String {
        BASIC.replace("c:barChart","c:radarChart")
            .replace(r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,r#"<c:radarStyle val="marker"/>"#)
            .replace(r#"<c:pt idx="0"><c:v>-2</c:v></c:pt>"#,r#"<c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>3</c:v></c:pt>"#)
            .replace(r#"<c:valAx><c:scaling/>"#,r#"<c:valAx><c:scaling><c:max val="4"/><c:min val="0"/></c:scaling><c:majorGridlines/><c:majorUnit val="1"/>"#)
    }
    #[test]
    fn radar_grid_and_series_are_closed_vector_paths() {
        let c = chart(&radar_xml()).unwrap();
        assert!(!c.partial);
        assert_eq!(c.categories.len(), 3);
        let sc = c
            .scene(0., 0., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        assert!(sc.labels.iter().any(|l| l.text == "A"));
        assert!(sc.labels.iter().any(|l| l.text == "4"));
        assert!(sc.graphics.iter().filter(|g|matches!(g,PageGraphic::Path{commands,..} if matches!(commands.last(),Some(PathCommand::Close)))).count()>=5);
        let hidden = chart(&radar_xml().replace(r#"<c:delete val="0"/>"#, "")).unwrap();
        let scene = hidden
            .scene(0., 0., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        assert!(!scene.labels.iter().any(|l| l.text == "A" || l.text == "4"));
        assert!(scene.graphics.iter().filter(|g|matches!(g,PageGraphic::Path{commands,..} if matches!(commands.last(),Some(PathCommand::Close)))).count()>=5);
    }
    #[test]
    fn cached_dates_use_explicit_format_and_localization_partial() {
        let xml = radar_xml()
            .replace("<c:chart>", "<c:date1904 val=\"0\"/><c:chart>")
            .replace(
                "<c:strLit>",
                "<c:numLit><c:formatCode>yyyy/m/d</c:formatCode>",
            )
            .replace("</c:strLit>", "</c:numLit>")
            .replace("<c:v>A</c:v>", "<c:v>59</c:v>")
            .replace("<c:v>B</c:v>", "<c:v>60</c:v>")
            .replace("<c:v>C</c:v>", "<c:v>61</c:v>");
        let c = chart(&xml).unwrap();
        assert!(!c.partial);
        assert_eq!(c.categories, ["1900/2/28", "1900/2/29", "1900/3/1"]);
        let c = chart(&xml.replace("yyyy/m/d", "m/d/yyyy")).unwrap();
        assert!(c.partial);
        assert_eq!(c.categories, ["2/28/1900", "2/29/1900", "3/1/1900"]);
    }
    fn stock_xml() -> String {
        let mut ss = String::new();
        for (name, values) in [
            ("High", [35, 40, 45]),
            ("Low", [20, 25, 32]),
            ("Close", [25, 34, 41]),
        ] {
            let points = values
                .iter()
                .enumerate()
                .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
                .collect::<String>();
            let marker = if name == "Close" {
                r#"<c:marker><c:symbol val="dot"/><c:size val="3"/></c:marker>"#
            } else {
                r#"<c:marker><c:symbol val="none"/></c:marker>"#
            };
            ss.push_str(&format!(r#"<c:ser><c:tx><c:v>{name}</c:v></c:tx>{marker}<c:cat><c:numLit><c:formatCode>yyyy/m/d</c:formatCode><c:ptCount val="3"/><c:pt idx="0"><c:v>37261</c:v></c:pt><c:pt idx="1"><c:v>37262</c:v></c:pt><c:pt idx="2"><c:v>37265</c:v></c:pt></c:numLit></c:cat><c:val><c:numLit><c:ptCount val="3"/>{points}</c:numLit></c:val></c:ser>"#));
        }
        format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:date1904 val="0"/><c:chart><c:plotArea><c:stockChart>{ss}<c:hiLowLines/></c:stockChart><c:dateAx><c:scaling/><c:delete val="0"/><c:numFmt formatCode="yyyy/m/d"/><c:majorUnit val="2"/></c:dateAx><c:valAx><c:scaling/><c:delete val="0"/><c:majorGridlines/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#
        )
    }
    #[test]
    fn stock_date_axis_real_gap_and_auto_ticks() {
        let c = chart(&stock_xml()).unwrap();
        assert!(!c.partial);
        let t = c.stock.as_ref().unwrap().timeline.as_ref().unwrap();
        assert_eq!(t.bands(), 5.);
        assert_eq!(t.fraction(t.days[0], false), 0.1);
        assert_eq!(t.fraction(t.days[1], false), 0.3);
        assert_eq!(t.fraction(t.days[2], false), 0.9);
        assert_eq!(
            t.labels.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(),
            ["2002/1/5", "2002/1/7", "2002/1/9"]
        );
        assert_eq!(c.max, 50.);
        assert_eq!(c.ticks.len(), 11);
        let sc = c
            .scene(0., 0., 432., 288., |s, f| s.len() as f32 * f.size * 0.45)
            .unwrap();
        assert!(sc.labels.iter().any(|l| l.text == "2002/1/7"));
        assert_eq!(
            sc.graphics
                .iter()
                .filter(|g| matches!(
                    g,
                    PageGraphic::Line {
                        color: 0x606060,
                        ..
                    }
                ))
                .count(),
            3
        );
        let c = chart(&stock_xml().replace("<c:v>45</c:v>", "<c:v>58</c:v>")).unwrap();
        assert_eq!(c.max, 70.);
        assert_eq!(c.ticks.len(), 8);
    }
    #[test]
    fn stock_date_axis_rejects_duplicate_or_inconsistent_cached_days() {
        let xml = stock_xml();
        assert!(chart(&xml.replace("<c:v>37265</c:v>", "<c:v>37262</c:v>")).is_none());
        assert!(chart(&xml.replacen("<c:v>37265</c:v>", "<c:v>37264</c:v>", 1)).is_none());
        assert!(
            chart(&xml.replace(r#"<c:majorUnit val="2"/>"#, r#"<c:majorUnit val="0"/>"#)).is_none()
        );
    }
    #[test]
    fn stock_dense_day_labels_are_rotated_and_retained() {
        let xml = stock_xml().replace(r#"<c:majorUnit val="2"/>"#, r#"<c:majorUnit val="1"/>"#);
        let c = chart(&xml).unwrap();
        let scene = c
            .scene(0., 0., 180., 288., |s, f| s.len() as f32 * f.size * 0.6)
            .unwrap();
        assert!(scene.partial);
        assert_eq!(scene.labels.iter().filter(|l| l.rotation == 45.).count(), 5);
        assert!(scene
            .labels
            .iter()
            .any(|l| l.text == "2002/1/7" && l.rotation == 45.));
    }
}

#[cfg(test)]
mod xml_migration_tests {
    use super::*;

    #[test]
    fn chart_cache_text_preserves_entities_and_cdata() {
        let xml = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:v>R&amp;D &#x3bc; <![CDATA[<&>]]> &#37;</c:v></c:chartSpace>"#;
        let root = tree(xml).expect("valid chart cache");
        assert_eq!(root.children[0].text, "R&D μ <&> %");
        assert!(tree(&xml.replace("&amp;", "&unknown;")).is_none());
    }
}
