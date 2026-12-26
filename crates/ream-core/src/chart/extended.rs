//! Office chartEx cached-data renderer. Statistics are computed from observations,
//! not from embedded workbooks. No implicit recalculation or external access.
use super::*;
#[derive(Clone)]
pub(super) enum Extended {
    Box(BoxPlot),
    Sun(Sunburst),
}
#[derive(Clone)]
pub(super) struct BoxPlot {
    groups: Vec<Vec<Option<Distribution>>>,
    colors: Vec<u32>,
    flags: Vec<Visibility>,
    gap: f32,
}
#[derive(Clone, Copy)]
struct Visibility {
    mean: bool,
    mean_line: bool,
    inner: bool,
    outliers: bool,
}
#[derive(Clone)]
struct Distribution {
    q1: f64,
    median: f64,
    q3: f64,
    low: f64,
    high: f64,
    mean: f64,
    values: Vec<f64>,
}
fn median(v: &[f64]) -> f64 {
    let m = v.len() / 2;
    if v.len().is_multiple_of(2) {
        (v[m - 1] + v[m]) / 2.
    } else {
        v[m]
    }
}
fn distribution(mut v: Vec<f64>, inclusive: bool) -> Option<Distribution> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let mid = median(&v);
    // Excel uses interpolated PERCENTILE.INC / PERCENTILE.EXC, rather
    // than the median-of-halves approximation, notably for even samples.
    let quantile = |p: f64| {
        let rank = if inclusive {
            p * (n - 1) as f64
        } else {
            p * (n + 1) as f64 - 1.
        };
        let rank = rank.clamp(0., (n - 1) as f64);
        let i = rank.floor() as usize;
        v[i] + (v[rank.ceil() as usize] - v[i]) * rank.fract()
    };
    let (q1, q3) = (quantile(0.25), quantile(0.75));
    let fence = 1.5 * (q3 - q1);
    let low = *v.iter().find(|&&x| x >= q1 - fence)?;
    let high = *v.iter().rev().find(|&&x| x <= q3 + fence)?;
    let mean = v.iter().sum::<f64>() / n as f64;
    Some(Distribution {
        q1,
        median: mid,
        q3,
        low,
        high,
        mean,
        values: v,
    })
}
#[derive(Clone)]
struct Branch {
    name: String,
    weight: f64,
    children: Vec<Branch>,
    color: u32,
}
#[derive(Clone)]
pub(super) struct Sunburst {
    roots: Vec<Branch>,
    depth: usize,
    labels: bool,
    style: TextStyle,
}
fn cx<'a>(n: &'a Node, name: &str) -> Option<&'a Node> {
    n.child(Ns::Extended, name)
}
fn children<'a>(n: &'a Node, name: &'a str) -> impl Iterator<Item = &'a Node> {
    n.children
        .iter()
        .filter(move |c| c.ns == Ns::Extended && c.name == name)
}
fn level(n: &Node) -> Option<Vec<Option<String>>> {
    let len = n.get("ptCount")?.parse::<usize>().ok()?;
    if len == 0 || len > MAX_POINTS {
        return None;
    }
    let mut vals = vec![None; len];
    let mut seen = BTreeSet::new();
    for p in children(n, "pt") {
        let i = p.get("idx")?.parse::<usize>().ok()?;
        if i >= len || !seen.insert(i) {
            return None;
        }
        let t = bounded_text(&p.text)?;
        vals[i] = (!t.is_empty()).then_some(t);
    }
    Some(vals)
}
fn dim(n: &Node, kind: &str, t: &str) -> Option<Vec<Vec<Option<String>>>> {
    let mut ds = children(n, kind).filter(|d| d.get("type") == Some(t));
    let d = ds.next()?;
    if ds.next().is_some() {
        return None;
    }
    let levels = children(d, "lvl").map(level).collect::<Option<Vec<_>>>()?;
    if levels.is_empty() || levels.len() > 16 {
        return None;
    }
    Some(levels)
}
fn palette(theme: &Theme, i: usize) -> u32 {
    theme
        .scheme_color(&format!("accent{}", i % 6 + 1))
        .unwrap_or([0x4472c4, 0xed7d31, 0xa5a5a5, 0xffc000, 0x5b9bd5, 0x70ad47][i % 6])
}
fn darken(c: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |a, s| {
        a | ((((c >> s) & 255) as f32 * 0.8).round() as u32) << s
    })
}
fn flag(n: Option<&Node>, key: &str, default: bool) -> Option<bool> {
    match n.and_then(|x| x.get(key)) {
        None => Some(default),
        Some("1" | "true") => Some(true),
        Some("0" | "false") => Some(false),
        _ => None,
    }
}
fn add_path(nodes: &mut Vec<Branch>, path: &[String], weight: f64, color: u32) {
    if let Some((name, rest)) = path.split_first() {
        let i = nodes
            .iter()
            .position(|n| n.name == *name)
            .unwrap_or_else(|| {
                nodes.push(Branch {
                    name: name.clone(),
                    weight: 0.,
                    children: Vec::new(),
                    color,
                });
                nodes.len() - 1
            });
        let n = &mut nodes[i];
        n.weight += weight;
        add_path(&mut n.children, rest, weight, n.color);
    }
}
pub(super) fn parse(r: &Node, theme: &Theme, default: &Format) -> Option<Chart> {
    let data = cx(r, "chartData")?;
    let ch = cx(r, "chart")?;
    let pa = cx(ch, "plotArea")?;
    let region = cx(pa, "plotAreaRegion")?;
    let ss = children(region, "series").collect::<Vec<_>>();
    if ss.is_empty() || ss.len() > MAX_SERIES {
        return None;
    }
    let kind = ss[0].get("layoutId")?;
    if ss.iter().any(|s| s.get("layoutId") != Some(kind)) {
        return None;
    }
    let datasets = children(data, "data")
        .map(|d| Some((d.get("id")?, d)))
        .collect::<Option<Vec<_>>>()?;
    let mut ids = BTreeSet::new();
    if datasets.iter().any(|(id, _)| !ids.insert(*id)) {
        return None;
    }
    let mut partial = false;
    let mut categories = Vec::new();
    let mut ts = Vec::new();
    let mut min = 0.;
    let mut max = 1.;
    let title_node = cx(ch, "title");
    let title = title_node
        .map(|t| {
            let mut text = Vec::new();
            t.descendants(Ns::Draw, "t", &mut text);
            bounded_text(
                &text
                    .iter()
                    .map(|n| n.text.as_str())
                    .collect::<Vec<_>>()
                    .join(""),
            )
        })
        .transpose_option()?
        .filter(|s| !s.is_empty());
    let title_style = style(title_node, default, 14., theme, true, &mut partial);
    let axis_style = style(None, default, 9., theme, false, &mut partial);
    let mut axis = Axis {
        visible: false,
        enabled: false,
        line: None,
        label: axis_style.clone(),
        reversed: false,
        grid: None,
        grid_at_min: false,
    };
    let mut value = axis.clone();
    let mut total = 0;
    let ext = match kind {
        "boxWhisker" => {
            let mut per_series = Vec::new();
            let mut colors = Vec::new();
            let mut flags = Vec::new();
            let mut lo = 0f64;
            let mut hi = 0f64;
            for (i, s) in ss.iter().enumerate() {
                let id = cx(s, "dataId")?.get("val")?;
                let d = datasets.iter().find(|(k, _)| *k == id)?.1;
                let cats = dim(d, "strDim", "cat")?;
                let vals = dim(d, "numDim", "val")?;
                if cats.len() != 1 || vals.len() != 1 || cats[0].len() != vals[0].len() {
                    return None;
                }
                total += vals[0].len();
                if total > MAX_TOTAL_POINTS {
                    return None;
                }
                let lp = cx(s, "layoutPr");
                let inclusive = match lp
                    .and_then(|n| cx(n, "statistics"))
                    .and_then(|s| s.get("quartileMethod"))
                    .unwrap_or("exclusive")
                {
                    "inclusive" => true,
                    "exclusive" => false,
                    _ => return None,
                };
                let vis = lp.and_then(|p| cx(p, "visibility"));
                flags.push(Visibility {
                    mean: flag(vis, "meanMarker", true)?,
                    mean_line: flag(vis, "meanLine", false)?,
                    inner: flag(vis, "nonoutliers", false)?,
                    outliers: flag(vis, "outliers", true)?,
                });
                let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
                for (cat, val) in cats[0].iter().zip(&vals[0]) {
                    let cat = cat.as_ref()?.clone();
                    if !categories.contains(&cat) {
                        categories.push(cat.clone());
                    }
                    let Some(val) = val else { continue };
                    let v = number(val)?;
                    lo = lo.min(v);
                    hi = hi.max(v);
                    groups.entry(cat).or_default().push(v);
                }
                let groups = groups
                    .into_iter()
                    .map(|(k, v)| Some((k, distribution(v, inclusive)?)))
                    .collect::<Option<BTreeMap<_, _>>>()?;
                if groups.is_empty() {
                    return None;
                }
                per_series.push(groups);
                colors.push(fill(
                    cx(s, "spPr"),
                    theme,
                    Some(palette(theme, i)),
                    &mut partial,
                )?);
                if cx(s, "dataPt").is_some() || cx(s, "dataLabels").is_some() {
                    partial = true;
                }
            }
            if categories.is_empty() || categories.len() * ss.len() > MAX_TOTAL_POINTS {
                return None;
            }
            let groups = categories
                .iter()
                .map(|k| per_series.iter().map(|s| s.get(k).cloned()).collect())
                .collect();
            let ca = children(pa, "axis").find(|a| cx(a, "catScaling").is_some())?;
            let va = children(pa, "axis").find(|a| cx(a, "valScaling").is_some())?;
            let gap = cx(ca, "catScaling")?
                .get("gapWidth")
                .map(number)
                .transpose_option()?
                .unwrap_or(1.);
            if !(0.0..=5.).contains(&gap) {
                return None;
            }
            let scale = cx(va, "valScaling")?;
            let step = scale
                .get("majorUnit")
                .map(number)
                .transpose_option()?
                .unwrap_or_else(|| nice_step((hi - lo).max(1.) * 1.1).unwrap_or(1.));
            if step <= 0. {
                return None;
            }
            min = scale
                .get("min")
                .map(number)
                .transpose_option()?
                .unwrap_or((lo / step).floor() * step);
            max = scale.get("max").map(number).transpose_option()?.unwrap_or(
                (hi / step).ceil() * step
                    + if (hi / step).fract().abs() < 1e-9 {
                        step
                    } else {
                        0.
                    },
            );
            if max <= min {
                max = min + step;
            }
            if lo < min || hi > max {
                partial = true;
            }
            ts = ticks(min, max, step, "General")?;
            axis.visible = cx(ca, "tickLabels").is_some();
            value.visible = cx(va, "tickLabels").is_some();
            value.grid = cx(va, "majorGridlines").map(|_| (0xd9d9d9, 0.75));
            Extended::Box(BoxPlot {
                groups,
                colors,
                flags,
                gap: gap as f32,
            })
        }
        "sunburst" => {
            if ss.len() != 1 {
                return None;
            }
            let s = ss[0];
            if cx(s, "spPr").is_some() || cx(s, "dataPt").is_some() {
                partial = true;
            }
            let id = cx(s, "dataId")?.get("val")?;
            let d = datasets.iter().find(|(k, _)| *k == id)?.1;
            let cats = dim(d, "strDim", "cat")?;
            let vals = dim(d, "numDim", "size")?;
            if vals.len() != 1
                || cats.iter().any(|c| c.len() != vals[0].len())
                || cats.len() * vals[0].len() > MAX_TOTAL_POINTS
            {
                return None;
            }
            let mut roots = Vec::new();
            for (i, v) in vals[0].iter().enumerate() {
                let v = number(v.as_ref()?)?;
                if v < 0. {
                    return None;
                }
                if v == 0. {
                    continue;
                }
                let mut path = Vec::new();
                let mut blank = false;
                for lev in cats.iter().rev() {
                    match &lev[i] {
                        Some(t) if !blank => path.push(t.clone()),
                        Some(_) => return None,
                        None => blank = true,
                    }
                }
                if path.is_empty() {
                    return None;
                }
                let index = roots
                    .iter()
                    .position(|r: &Branch| r.name == path[0])
                    .unwrap_or(roots.len());
                add_path(&mut roots, &path, v, palette(theme, index));
            }
            if roots.is_empty() {
                return None;
            }
            fn sort(nodes: &mut [Branch]) {
                nodes.sort_by(|a, b| a.weight.total_cmp(&b.weight));
                for n in nodes {
                    sort(&mut n.children);
                }
            }
            sort(&mut roots);
            let labels_node = cx(s, "dataLabels");
            let labels = flag(
                labels_node.and_then(|n| cx(n, "visibility")),
                "categoryName",
                labels_node.is_some(),
            )?;
            if flag(
                labels_node.and_then(|n| cx(n, "visibility")),
                "value",
                false,
            )? || flag(
                labels_node.and_then(|n| cx(n, "visibility")),
                "seriesName",
                false,
            )? {
                partial = true;
            }
            let mut text_style = style(labels_node, default, 9., theme, false, &mut partial);
            text_style.format.color = Some(0xffffff);
            Extended::Sun(Sunburst {
                roots,
                depth: cats.len(),
                labels,
                style: text_style,
            })
        }
        _ => return None,
    };
    if cx(ch, "legend").is_some()
        || title_node.is_some_and(|t| {
            t.get("pos").is_some_and(|v| v != "t") || t.get("overlay") == Some("1")
        })
    {
        partial = true;
    }
    // ChartEx styles are independent parts; render the verified default palette and
    // flag unsupported explicit features, rather than silently claiming exactness.
    let background = fill(cx(r, "spPr"), theme, Some(0xffffff), &mut partial);
    let outline = stroke(cx(r, "spPr"), theme, Some((0xd9d9d9, 0.75)), &mut partial);
    Some(Chart {
        plot: Plot::Column,
        extended: Some(ext),
        circular: None,
        radar: None,
        stock: None,
        group: Group::Clustered,
        series: Vec::new(),
        categories,
        title,
        title_style,
        legend: None,
        legend_style: axis_style,
        category: axis,
        value,
        min,
        max,
        ticks: ts,
        gap: 0.,
        overlap: 0.,
        background,
        outline,
        rounded: false,
        plot_fill: None,
        plot_outline: None,
        partial,
    })
}
impl Extended {
    pub(super) fn collect(&self, names: &mut BTreeSet<String>, chars: &mut BTreeSet<char>) {
        if let Self::Sun(s) = self {
            if s.labels {
                for f in [&s.style.format.font_ascii, &s.style.format.font_ea]
                    .into_iter()
                    .flatten()
                {
                    names.insert(f.clone());
                }
                fn labels(n: &Branch, c: &mut BTreeSet<char>) {
                    c.extend(n.name.chars());
                    for child in &n.children {
                        labels(child, c);
                    }
                }
                for n in &s.roots {
                    labels(n, chars);
                }
            }
        }
    }
    pub(super) fn draw(
        &self,
        c: &Chart,
        sc: &mut Scene,
        bounds: (f32, f32, f32, f32),
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<()> {
        let (x, y, w, h) = bounds;
        let top = y + h
            - if let Some(t) = &c.title {
                sc.label(
                    t,
                    &c.title_style,
                    x + w / 2.,
                    y + h - 4.4 - c.title_style.size,
                    Align::Center,
                );
                if measure(t, &c.title_style) > w - 10. {
                    sc.partial = true;
                }
                c.title_style.size
                    + if matches!(self, Self::Sun(_)) {
                        11.6
                    } else {
                        17.3
                    }
            } else {
                6.6
            };
        match self {
            Self::Box(b) => b.draw(c, sc, (x, y, w, top), measure),
            Self::Sun(s) => s.draw(sc, (x, y, w, top), measure),
        }
    }
}
impl BoxPlot {
    fn draw(
        &self,
        c: &Chart,
        sc: &mut Scene,
        bounds: (f32, f32, f32, f32),
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<()> {
        let (x, y, w, top) = bounds;
        let left = x + if c.value.visible {
            c.ticks
                .iter()
                .map(|(_, t)| measure(t, &c.value.label))
                .fold(0., f32::max)
                + 11.4
        } else {
            6.6
        };
        let right = x + w - 6.6;
        let bottom = y + if c.category.visible { 24.24 } else { 6.6 };
        if right - left < 10. || top - bottom < 10. {
            return None;
        }
        let py =
            |v: f64| bottom + (top - bottom) * ((v - c.min) / (c.max - c.min)).clamp(0., 1.) as f32;
        for (v, t) in &c.ticks {
            let yy = py(*v);
            if *v > c.min {
                sc.line(left, yy, right, yy, c.value.grid);
            }
            if c.value.visible {
                sc.label(
                    t,
                    &c.value.label,
                    left - 5.9,
                    yy - c.value.label.size * 0.29,
                    Align::Right,
                );
            }
        }
        let band = (right - left) / self.groups.len() as f32;
        let n = self.colors.len() as f32;
        let slot = band / (n * (1. + self.gap));
        let width = slot * if n > 1. { 0.935 } else { 1. };
        for (i, g) in self.groups.iter().enumerate() {
            let center = left + (i as f32 + 0.5) * band;
            if c.category.visible {
                sc.label(
                    &c.categories[i],
                    &c.category.label,
                    center,
                    bottom - 15.3,
                    Align::Center,
                );
                if measure(&c.categories[i], &c.category.label) > band {
                    sc.partial = true;
                }
            }
            for (j, d) in g.iter().enumerate() {
                let Some(d) = d else { continue };
                let xx = center - if n > 1. { slot * 0.025 } else { 0. }
                    + (j as f32 - (n - 1.) / 2.) * slot * 1.025;
                let col = self.colors[j];
                let line = Some((darken(col), 0.75));
                let lower = py(d.q1);
                let upper = py(d.q3);
                for (v, q) in [(d.low, d.q1), (d.high, d.q3)] {
                    sc.line(xx - width * 0.15, py(v), xx + width * 0.15, py(v), line);
                    sc.line(xx, py(v), xx, py(q), line);
                }
                sc.rect(
                    xx - width / 2.,
                    lower,
                    width,
                    upper - lower,
                    Some(col),
                    line,
                );
                sc.line(
                    xx - width / 2.,
                    py(d.median),
                    xx + width / 2.,
                    py(d.median),
                    line,
                );
                let f = self.flags[j];
                for &v in &d.values {
                    let outside = v < d.low || v > d.high;
                    if (outside && f.outliers) || (!outside && f.inner) {
                        sc.graphics.push(PageGraphic::Rect {
                            x: xx - 1.5,
                            y: py(v) - 1.5,
                            w: 3.,
                            h: 3.,
                            geometry: ShapeGeometry::Ellipse,
                            round_radius: 0.,
                            rotation: 0.,
                            fill: Some((col, 1.)),
                            stroke: Some((darken(col), 1., 0.75)),
                        });
                    }
                }
                if f.mean {
                    let yy = py(d.mean);
                    sc.line(xx - 3., yy - 3., xx + 3., yy + 3., line);
                    sc.line(xx - 3., yy + 3., xx + 3., yy - 3., line);
                }
                if f.mean_line {
                    if let Some(next) = self.groups.get(i + 1).and_then(|g| g[j].as_ref()) {
                        sc.line(xx, py(d.mean), xx + band, py(next.mean), line);
                    }
                }
            }
        }
        sc.line(left, bottom, right, bottom, Some((0xd9d9d9, 0.75)));
        sc.line(left, bottom, left, top, Some((0xd9d9d9, 0.75)));
        Some(())
    }
}
impl Sunburst {
    fn draw(
        &self,
        sc: &mut Scene,
        bounds: (f32, f32, f32, f32),
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) -> Option<()> {
        let (x, y, w, top) = bounds;
        let bottom = y + 6.;
        let r = (w - 12.).min(top - bottom) / 2.;
        if r < 10. {
            return None;
        }
        let center = (x + w / 2., (top + bottom) / 2.);
        let thickness = r / (self.depth + 1) as f32;
        let sum = self.roots.iter().map(|n| n.weight).sum::<f64>();
        self.draw_level(
            sc,
            &self.roots,
            center,
            thickness,
            1,
            (0., std::f64::consts::TAU),
            sum,
            measure,
        );
        Some(())
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_level(
        &self,
        sc: &mut Scene,
        nodes: &[Branch],
        (cx, cy): (f32, f32),
        thick: f32,
        depth: usize,
        (start, end): (f64, f64),
        sum: f64,
        measure: &impl Fn(&str, &TextStyle) -> f32,
    ) {
        let mut a = end;
        let inner = thick * depth as f32;
        let r = inner + thick;
        for n in nodes {
            let b = a - (end - start) * n.weight / sum;
            if a - b < 1e-10 {
                continue;
            }
            let mut commands = vec![PathCommand::Move(
                cx + r * a.sin() as f32,
                cy + r * a.cos() as f32,
            )];
            arc(&mut commands, cx, cy, r, a, b);
            commands.push(PathCommand::Line(
                cx + inner * b.sin() as f32,
                cy + inner * b.cos() as f32,
            ));
            arc(&mut commands, cx, cy, inner, b, a);
            commands.push(PathCommand::Close);
            sc.graphics.push(PageGraphic::Path {
                alpha: 1.0,
                commands,
                fill: Some(n.color),
                stroke: Some((0xffffff, 1.5)),
            });
            if self.labels {
                let mid = (a + b) / 2.;
                let rad = (inner + r) / 2.;
                let mut angle = std::f32::consts::FRAC_PI_2 - mid as f32;
                let width = measure(&n.name, &self.style);
                if width > thick * 0.98 {
                    angle += std::f32::consts::FRAC_PI_2;
                }
                while angle > std::f32::consts::FRAC_PI_2 {
                    angle -= std::f32::consts::PI;
                }
                while angle < -std::f32::consts::FRAC_PI_2 {
                    angle += std::f32::consts::PI;
                }
                if width > thick.max(rad * (a - b) as f32) || self.style.size > thick {
                    sc.partial = true;
                }
                sc.rotated_label(
                    &n.name,
                    &self.style,
                    cx + rad * mid.sin() as f32,
                    cy + rad * mid.cos() as f32 - 0.29 * self.style.size,
                    Align::Center,
                    angle.to_degrees(),
                );
            }
            if !n.children.is_empty() {
                self.draw_level(
                    sc,
                    &n.children,
                    (cx, cy),
                    thick,
                    depth + 1,
                    (b, a),
                    n.weight,
                    measure,
                );
            }
            a = b;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quartiles_and_outlier() {
        let v = vec![1., 2., 3., 4., 5., 6., 20.];
        let e = distribution(v.clone(), false).unwrap();
        assert_eq!((e.q1, e.median, e.q3, e.low, e.high), (2., 4., 6., 1., 6.));
        let i = distribution(v, true).unwrap();
        assert_eq!((i.q1, i.q3), (2.5, 5.5));
        let e = distribution(vec![2., 4., 6., 8., 10., 12.], false).unwrap();
        assert_eq!((e.q1, e.median, e.q3), (3.5, 7., 10.5));
    }
    #[test]
    fn hierarchy_ragged_path() {
        let mut r = Vec::new();
        add_path(&mut r, &["A".into(), "B".into()], 3., 0);
        add_path(&mut r, &["A".into()], 2., 0);
        assert_eq!(r[0].weight, 5.);
        assert_eq!(r[0].children[0].weight, 3.);
    }
    fn sun_xml() -> String {
        r#"<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="2"><cx:pt idx="0">Leaf A</cx:pt><cx:pt idx="1">Leaf B</cx:pt></cx:lvl><cx:lvl ptCount="2"><cx:pt idx="0">Root</cx:pt><cx:pt idx="1">Root</cx:pt></cx:lvl></cx:strDim><cx:numDim type="size"><cx:lvl ptCount="2"><cx:pt idx="0">3</cx:pt><cx:pt idx="1">5</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="sunburst"><cx:dataLabels pos="ctr"><cx:visibility categoryName="1"/></cx:dataLabels><cx:dataId val="0"/></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"#.into()
    }
    #[test]
    fn chart_ex_caches_and_native_scene() {
        let xml = sun_xml();
        let t = Theme::default();
        let f = Format::default();
        let c = super::super::parse(&xml, &t, &f).unwrap();
        let scene = c
            .scene(0., 0., 400., 300., |t, s| t.len() as f32 * s.size * 0.5)
            .unwrap();
        assert_eq!(
            scene
                .graphics
                .iter()
                .filter(|p| matches!(p, PageGraphic::Path { .. }))
                .count(),
            3
        );
        assert_eq!(scene.labels.len(), 3);
        assert!(super::super::parse(&xml.replace("idx=\"1\">5", "idx=\"0\">5"), &t, &f).is_none());
        assert!(super::super::parse(&xml.replace("idx=\"1\">5", "idx=\"1\">-5"), &t, &f).is_none());
        assert!(
            super::super::parse(&xml.replace("dataId val=\"0\"", "dataId val=\"9\""), &t, &f)
                .is_none()
        );
    }
    #[test]
    fn alternate_content_selects_supported_chart_or_preserves_fallback() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><m:AlternateContent><m:Choice Requires="cx"><w:drawing><wp:inline><wp:extent cx="5080000" cy="3810000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex"><c:chart r:id="chart"/></a:graphicData></a:graphic></wp:inline></w:drawing></m:Choice><m:Fallback><w:t>Unique fallback</w:t></m:Fallback></m:AlternateContent></w:r></w:p></w:body></w:document>"#;
        let map = std::collections::HashMap::from([("chart".into(), 0)]);
        let t = Theme::default();
        let f = Format::default();
        let bytes = sun_xml().into_bytes();
        let media = [crate::image::Media {
            kind: crate::image::Kind::Chart,
            bytes,
        }];
        let (native, failed) = super::super::select_extended_alternates(xml, &map, &media, &t, &f);
        assert_eq!(failed, 0);
        assert!(native.contains("c:chart"));
        assert!(!native.contains("Unique fallback"));
        let bom = format!("\u{feff}{xml}");
        let (with_bom, failed) =
            super::super::select_extended_alternates(&bom, &map, &media, &t, &f);
        assert_eq!(failed, 0);
        assert_eq!(with_bom.as_ref(), format!("\u{feff}{native}"));
        assert!(crate::xml::ValidatedXml::new(&with_bom).is_ok());
        let (fallback, failed) = super::super::select_extended_alternates(xml, &map, &[], &t, &f);
        assert_eq!(failed, 1);
        assert!(!fallback.contains("c:chart"));
        assert!(fallback.contains("Unique fallback"));
        let unrelated = xml.replace("Requires=\"cx\"", "Requires=\"w\"");
        let (unchanged, failed) =
            super::super::select_extended_alternates(&unrelated, &map, &media, &t, &f);
        assert_eq!(failed, 0);
        assert_eq!(unchanged, unrelated);
    }
}
