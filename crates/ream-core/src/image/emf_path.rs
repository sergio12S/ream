//! Bounded GDI path bracket and clipping state shared by native EMF drawing.
use super::*;
use std::rc::Rc;
const MAX_CLIPS: usize = 32;
const MAX_CLIP_COMMANDS: usize = 65536;
const MAX_SAVED_CLIP_COMMANDS: usize = 131072;

#[derive(Clone)]
pub(super) struct Clip {
    path: Rc<Vec<Cmd>>,
    even: bool,
}
fn transform_path(path: &[Cmd], m: Matrix) -> Option<Vec<Cmd>> {
    path.iter()
        .map(|c| {
            Some(match *c {
                Cmd::Move(p) => Cmd::Move(apply(m, p)?),
                Cmd::Line(p) => Cmd::Line(apply(m, p)?),
                Cmd::Cubic(a, b, e) => Cmd::Cubic(apply(m, a)?, apply(m, b)?, apply(m, e)?),
                Cmd::Close => Cmd::Close,
            })
        })
        .collect()
}
/// A clip is stored in device coordinates at selection time; subsequent
/// mapping changes cannot retroactively move it. SaveDC shares immutable data.
pub(super) fn add_clip(
    dc: &mut Dc,
    path: Vec<Cmd>,
    map: Matrix,
    even: bool,
    mode: u32,
) -> Option<()> {
    match mode {
        1 => {}
        5 => dc.clips.clear(),
        _ => return None,
    }
    if dc.clips.len() >= MAX_CLIPS {
        return None;
    }
    let total = dc.clips.iter().map(|c| c.path.len()).sum::<usize>();
    if path.len() > MAX_CLIP_COMMANDS.saturating_sub(total) {
        return None;
    }
    dc.clips.push(Clip {
        path: Rc::new(transform_path(&path, map)?),
        even,
    });
    Some(())
}
/// SaveDC clones Rc handles rather than paths. Bound distinct clip geometry
/// retained across active and saved contexts, without double-charging shared
/// paths. Replacing clips between nested saves cannot bypass the per-DC limit.
pub(super) fn saved_clip_budget(dc: &Dc, stack: &[Dc]) -> Option<()> {
    let mut seen = std::collections::HashSet::new();
    let mut n = 0usize;
    for state in std::iter::once(dc).chain(stack) {
        for clip in &state.clips {
            if seen.insert(Rc::as_ptr(&clip.path)) {
                n = n.checked_add(clip.path.len())?;
                if n > MAX_SAVED_CLIP_COMMANDS {
                    return None;
                }
            }
        }
    }
    Some(())
}
pub(super) fn emit_clips(out: &mut String, dc: &Dc, norm: Matrix) -> Option<bool> {
    if dc.clips.is_empty() {
        return Some(false);
    }
    out.push_str("q\n");
    for clip in &dc.clips {
        if clip.path.is_empty() {
            out.push_str("0 0 0 0 re W n\n");
        } else {
            // Bounds check the normalized clip just as for ordinary shapes.
            let check =
                |p: P| apply(norm, p).is_some_and(|(x, y)| x.abs() <= 1e4 && y.abs() <= 1e4);
            if !clip.path.iter().all(|c| match *c {
                Cmd::Move(p) | Cmd::Line(p) => check(p),
                Cmd::Cubic(a, b, e) => check(a) && check(b) && check(e),
                Cmd::Close => true,
            }) {
                return None;
            }
            emit(out, &clip.path, norm)?;
            out.push_str(if clip.even { "W* n\n" } else { "W n\n" });
        }
        if out.len() > MAX_STREAM {
            return None;
        }
    }
    Some(true)
}
pub(super) fn intersect_rect(dc: &mut Dc, bounds: [f64; 4], map: Matrix) -> Option<()> {
    let [l, t, r, b] = bounds;
    let path = if r > l && b > t {
        rectangle(bounds, (0., 0.))?
    } else {
        Vec::new()
    };
    add_clip(dc, path, map, false, 1)
}
/// EXSELECTCLIPRGN rectangular RegionData. Recording APIs and EMF docs
/// disagree about units for transformed contexts; the verified subset accepts
/// non-empty regions only with identity logical-to-device mapping.
pub(super) fn region(dc: &mut Dc, b: Bytes<'_>, map: Matrix) -> Option<()> {
    let size = b.u32(8)? as usize;
    let mode = b.u32(12)?;
    if b.0.len() != 16usize.checked_add(size)? {
        return None;
    }
    if size == 0 {
        if mode != 5 {
            return None;
        }
        dc.clips.clear();
        return Some(());
    }
    if map != ID || size < 32 || b.u32(16)? != 32 || b.u32(20)? != 1 {
        return None;
    }
    let n = b.u32(24)? as usize;
    if n > MAX_CLIP_COMMANDS / 5 || b.u32(28)? as usize != n.checked_mul(16)? || size != 32 + 16 * n
    {
        return None;
    }
    let mut path = Vec::new();
    for i in 0..n {
        path.extend(rectangle(b.rect(48 + 16 * i)?, (0., 0.))?);
    }
    // All rectangles have the same winding; nonzero fill describes their union.
    add_clip(dc, path, ID, false, mode)
}

#[derive(Default)]
pub(super) enum Slot {
    #[default]
    None,
    Recording {
        map: Matrix,
        commands: Vec<Cmd>,
        active: Option<P>,
    },
    Ready {
        map: Matrix,
        commands: Vec<Cmd>,
    },
}
impl Slot {
    pub(super) fn recording(&self) -> bool {
        matches!(self, Self::Recording { .. })
    }
    pub(super) fn begin(&mut self, map: Matrix) -> Option<()> {
        if self.recording() {
            return None;
        }
        *self = Self::Recording {
            map,
            commands: Vec::new(),
            active: None,
        };
        Some(())
    }
    pub(super) fn append(&mut self, path: &[Cmd], map: Matrix, connect: bool) -> Option<()> {
        let Self::Recording {
            map: stored,
            commands,
            active,
        } = self
        else {
            return None;
        };
        if *stored != map || commands.len() + path.len() > MAX_POINTS {
            return None;
        }
        let start = if connect && matches!(path.first(),Some(Cmd::Move(p))if Some(*p)==*active) {
            1
        } else {
            0
        };
        for c in &path[start..] {
            match *c {
                Cmd::Move(p) | Cmd::Line(p) => *active = Some(p),
                Cmd::Cubic(_, _, e) => *active = Some(e),
                Cmd::Close => *active = None,
            }
            commands.push(*c);
        }
        Some(())
    }
    pub(super) fn close(&mut self, map: Matrix) -> Option<()> {
        let Self::Recording {
            active: Some(_), ..
        } = self
        else {
            return None;
        };
        self.append(&[Cmd::Close], map, false)
    }
    pub(super) fn end(&mut self, map: Matrix) -> Option<()> {
        let Self::Recording {
            map: stored,
            commands,
            ..
        } = std::mem::take(self)
        else {
            return None;
        };
        if stored != map {
            return None;
        }
        *self = Self::Ready { map, commands };
        Some(())
    }
    pub(super) fn abort(&mut self) {
        *self = Self::None;
    }
    pub(super) fn take(&mut self) -> Option<(Matrix, Vec<Cmd>)> {
        let Self::Ready { map, commands } = std::mem::take(self) else {
            return None;
        };
        Some((map, commands))
    }
}
/// GDI StrokeAndFillPath closes every open figure, including those that end
/// before a later MoveTo. FILLPATH itself uses PDF implicit fill closure.
pub(super) fn close_figures(path: Vec<Cmd>) -> Option<Vec<Cmd>> {
    let mut out = Vec::new();
    let mut open = false;
    for c in path {
        match c {
            Cmd::Move(_) => {
                if open {
                    out.push(Cmd::Close);
                }
                open = true;
            }
            Cmd::Close => open = false,
            _ => {}
        }
        out.push(c);
        if out.len() > MAX_POINTS {
            return None;
        }
    }
    if open {
        out.push(Cmd::Close);
    }
    (out.len() <= MAX_POINTS).then_some(out)
}
/// Dispatch an ordinary drawing command into the path under construction, or
/// paint it immediately outside a path bracket.
pub(super) fn submit(
    out: &mut String,
    dc: &Dc,
    h: &Header,
    slot: &mut Slot,
    path: &[Cmd],
    fill: bool,
    connect: bool,
) -> Option<()> {
    if slot.recording() {
        slot.append(path, dc.matrix(h.px_mm)?, connect)
    } else {
        paint(out, dc, h.norm, h.px_mm, path, fill)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_unique_clip_budget_rejects_without_double_charging_shared_paths() {
        let mut dc = Dc::default();
        add_clip(
            &mut dc,
            vec![Cmd::Move((0., 0.)); MAX_CLIP_COMMANDS],
            ID,
            false,
            5,
        )
        .unwrap();
        let a = dc.clone();
        assert!(saved_clip_budget(&dc, &[a.clone(), a.clone()]).is_some());
        add_clip(
            &mut dc,
            vec![Cmd::Move((1., 1.)); MAX_CLIP_COMMANDS],
            ID,
            false,
            5,
        )
        .unwrap();
        let b = dc.clone();
        assert!(saved_clip_budget(&dc, std::slice::from_ref(&a)).is_some());
        add_clip(&mut dc, vec![Cmd::Move((2., 2.))], ID, false, 5).unwrap();
        assert!(saved_clip_budget(&dc, &[a, b]).is_none());
    }
}
