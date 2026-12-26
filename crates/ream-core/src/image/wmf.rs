//! Strict static *placeable* WMF subset (MS-WMF).
//! The Aldus placeable header provides a reliable destination frame. Bare
//! device-dependent WMF, unknown records and viewport-dependent playback
//! operations deliberately fail rather than manufacture coordinates.
use super::*;

struct WmfHeader {
    handles: usize,
    max_words: usize,
    window_org: P,
    window_ext: P,
    device_ext: P,
    norm: Matrix,
}
fn placeable(b: Bytes<'_>) -> Option<WmfHeader> {
    if b.u32(0)? != 0x9ac6cdd7 || b.u16(4)? != 0 || b.u32(16)? != 0 {
        return None;
    }
    let mut check = 0;
    for i in 0..10 {
        check ^= b.u16(i * 2)?;
    }
    if check != b.u16(20)? {
        return None;
    }
    let left = b.i16(6)? as f64;
    let top = b.i16(8)? as f64;
    let width = b.i16(10)? as f64 - left;
    let height = b.i16(12)? as f64 - top;
    let inch = b.u16(14)? as f64;
    if width <= 0. || height <= 0. || inch <= 0. {
        return None;
    }
    let device = (width * 96. / inch, height * 96. / inch);
    if device.0 < 1e-3 || device.1 < 1e-3 {
        return None;
    }
    let meta = Bytes(b.0.get(22..)?);
    if !matches!(meta.u16(0)?, 1 | 2)
        || meta.u16(2)? != 9
        || !matches!(meta.u16(4)?, 0x100 | 0x300)
        || (meta.u32(6)? as usize).checked_mul(2)? != meta.0.len()
        || meta.u16(16)? != 0
    {
        return None;
    }
    let handles = meta.u16(10)? as usize;
    let max_words = meta.u32(12)? as usize;
    if handles > MAX_HANDLES || max_words < 3 || max_words > meta.0.len() / 2 {
        return None;
    }
    let norm = mul(translate(0., 1.), scale(1. / device.0, -1. / device.1))?;
    Some(WmfHeader {
        handles,
        max_words,
        window_org: (left, top),
        window_ext: (width, height),
        device_ext: device,
        norm,
    })
}
// Most WMF state records store Y first, then X; polygon points are X,Y.
fn yx(b: Bytes<'_>, at: usize) -> Option<P> {
    let (y, x) = b.ps(at)?;
    Some((x, y))
}
fn rect(b: Bytes<'_>, at: usize) -> Option<[f64; 4]> {
    let (r, bot) = yx(b, at)?;
    let (l, t) = yx(b, at + 4)?;
    Some([l, t, r, bot])
}
fn points(b: Bytes<'_>) -> Option<Vec<P>> {
    let n = b.u16(6)? as usize;
    if !(2..=MAX_POINTS).contains(&n) || b.0.len() != 8 + 4 * n {
        return None;
    }
    (0..n).map(|i| b.ps(8 + 4 * i)).collect()
}
fn polygons(b: Bytes<'_>) -> Option<Vec<Cmd>> {
    let groups = b.u16(6)? as usize;
    if groups == 0 || groups > MAX_POINTS {
        return None;
    }
    let start = 8 + 2 * groups;
    let mut out = Vec::new();
    let mut i = 0usize;
    for g in 0..groups {
        let count = b.u16(8 + 2 * g)? as usize;
        if count < 2 || count > MAX_POINTS - i {
            return None;
        }
        let pts = (i..i + count)
            .map(|j| b.ps(start + 4 * j))
            .collect::<Option<Vec<_>>>()?;
        out.extend(poly(&pts, true)?);
        i += count;
    }
    (b.0.len() == start + 4 * i).then_some(out)
}
fn insert(objects: &mut [Option<Obj>], o: Obj) -> Option<()> {
    // WMF object creation uses the lowest unused index; deletion releases it.
    let slot = objects.iter_mut().find(|x| x.is_none())?;
    *slot = Some(o);
    Some(())
}
pub(crate) fn form(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let h = placeable(Bytes(bytes))?;
    let mut cursor = 40usize;
    let mut records = 0;
    let mut dc = Dc {
        mode: 8,
        win_org: h.window_org,
        win_ext: h.window_ext,
        view_ext: h.device_ext,
        ..Dc::default()
    };
    let mut stack: Vec<Dc> = Vec::new();
    let mut objects = vec![None; h.handles];
    let mut out = String::new();
    let mut eof = false;
    // Placeable units are converted into a nominal 96-DPI reference device
    // solely to distinguish width-zero (one device pixel) from geometric pens.
    let px_mm = (96. / 25.4, 96. / 25.4);
    while cursor < bytes.len() {
        records += 1;
        if records > MAX_RECORDS {
            return None;
        }
        let tail = Bytes(bytes.get(cursor..)?);
        let words = tail.u32(0)? as usize;
        if words < 3 || words > h.max_words {
            return None;
        }
        let size = words.checked_mul(2)?;
        let b = Bytes(tail.bytes(0, size)?);
        cursor += size;
        let typ = b.u16(4)?;
        match typ {
            0 => {
                b.size(6)?;
                if cursor != bytes.len() {
                    return None;
                }
                eof = true;
                break;
            }
            0x0103 => {
                b.size(8)?;
                if b.u16(6)? != 8 {
                    return None;
                }
            } // anisotropic only
            0x020b => {
                b.size(10)?;
                dc.win_org = yx(b, 6)?;
            }
            0x020c => {
                b.size(10)?;
                let p = yx(b, 6)?;
                if p.0 == 0. || p.1 == 0. {
                    return None;
                }
                dc.win_ext = p;
            }
            0x020f => {
                b.size(10)?;
                let p = yx(b, 6)?;
                dc.win_org = (finite(dc.win_org.0 + p.0)?, finite(dc.win_org.1 + p.1)?);
            }
            0x0102 => {
                b.size(8)?;
                if !matches!(b.u16(6)?, 1 | 2) {
                    return None;
                }
            } // background mix
            0x0104 => {
                b.size(8)?;
                if b.u16(6)? != 13 {
                    return None;
                }
            } // copy pen only
            0x0106 => {
                b.size(8)?;
                dc.even = match b.u16(6)? {
                    1 => true,
                    2 => false,
                    _ => return None,
                };
            }
            0x0201 | 0x0209 => {
                b.size(10)?;
                color(b.u32(6)?)?;
            } // solid strokes and fills do not use these
            0x001e => {
                b.size(6)?;
                if stack.len() >= MAX_SAVE {
                    return None;
                }
                stack.push(dc.clone());
            }
            0x0127 => {
                b.size(8)?;
                let n = b.i16(6)?;
                if n >= 0 {
                    return None;
                }
                let at = stack.len().checked_sub(n.unsigned_abs() as usize)?;
                dc = stack.get(at)?.clone();
                stack.truncate(at);
            }
            0x02fa => {
                b.size(16)?;
                let width = b.i16(8)? as f64;
                if width < 0. || b.i16(10)? != 0 {
                    return None;
                }
                let col = match b.u16(6)? {
                    0 => Some(color(b.u32(12)?)?),
                    5 => None,
                    _ => return None,
                };
                insert(
                    &mut objects,
                    Obj::Pen(Pen {
                        color: col,
                        width,
                        ..BLACK_PEN
                    }),
                )?;
            }
            0x02fc => {
                b.size(14)?;
                let col = match b.u16(6)? {
                    0 => Some(color(b.u32(8)?)?),
                    1 => None,
                    _ => return None,
                };
                insert(&mut objects, Obj::Brush(col))?;
            }
            0x012d => {
                b.size(8)?;
                let id = b.u16(6)? as u32;
                // Stock object selection is recorded as explicit logical object
                // creation by standard WMF writers. Do not guess high-bit handles.
                let o = objects.get(id as usize)?.as_ref().copied()?;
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
            0x01f0 => {
                b.size(8)?;
                let id = b.u16(6)? as u32;
                if dc.selected(id) || stack.iter().any(|s| s.selected(id)) {
                    return None;
                }
                objects.get_mut(id as usize)?.take()?;
            }
            0x0418 | 0x041b | 0x061c => {
                b.size(if typ == 0x061c { 18 } else { 14 })?;
                let p = match typ {
                    0x0418 => ellipse(rect(b, 6)?)?,
                    0x041b => rectangle(rect(b, 6)?, (0., 0.))?,
                    _ => rectangle(rect(b, 10)?, yx(b, 6)?)?,
                };
                paint(&mut out, &dc, h.norm, px_mm, &p, true)?;
            }
            0x0214 => {
                b.size(10)?;
                dc.current = yx(b, 6)?;
            }
            0x0213 => {
                b.size(10)?;
                let p = yx(b, 6)?;
                paint(
                    &mut out,
                    &dc,
                    h.norm,
                    px_mm,
                    &[Cmd::Move(dc.current), Cmd::Line(p)],
                    false,
                )?;
                dc.current = p;
            }
            0x0324 | 0x0325 => {
                let closed = typ == 0x0324;
                let p = poly(&points(b)?, closed)?;
                paint(&mut out, &dc, h.norm, px_mm, &p, closed)?;
            }
            0x0538 => {
                let p = polygons(b)?;
                paint(&mut out, &dc, h.norm, px_mm, &p, true)?;
            }
            _ => return None,
        }
    }
    if !eof || !stack.is_empty() {
        return None;
    }
    Some(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(typ: u16, p: &[u16]) -> Vec<u8> {
        let mut out = (3 + p.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&typ.to_le_bytes());
        for n in p {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out
    }
    fn place(records: Vec<Vec<u8>>) -> Vec<u8> {
        let mut out = 0x9ac6cdd7u32.to_le_bytes().to_vec();
        // Aldus header, bbox=(20,10)..(220,110), 100 units/in.
        for n in [0u16, 20, 10, 220, 110, 100, 0, 0] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        let check = out
            .as_chunks::<2>()
            .0
            .iter()
            .fold(0, |a, b| a ^ u16::from_le_bytes(*b));
        out.extend_from_slice(&check.to_le_bytes());
        assert_eq!(out.len(), 22);
        let end = record(0, &[]);
        let n = 18 + end.len() + records.iter().map(Vec::len).sum::<usize>();
        let max = records.iter().map(|r| r.len() / 2).max().unwrap_or(3);
        for v in [1u16, 9, 0x300] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(n as u32 / 2).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&(max as u32).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        for r in records {
            out.extend_from_slice(&r);
        }
        out.extend_from_slice(&end);
        out
    }
    #[test]
    fn placeable_mapping_and_solid_object_reuse() {
        let b = place(vec![
            record(0x0103, &[8]),
            record(0x020b, &[10, 20]),
            record(0x020c, &[100, 200]),
            record(0x02fa, &[0, 3, 0, 0xff, 0]),
            record(0x02fc, &[0, 0xff00, 0, 0]),
            record(0x012d, &[0]),
            record(0x012d, &[1]),
            record(0x041b, &[50, 100, 20, 30]),
            record(0x02fc, &[0, 0, 0xff, 0]),
            record(0x012d, &[2]),
            record(0x01f0, &[1]),
            record(0x02fc, &[0, 0xffff, 0, 0]),
            record(0x012d, &[1]),
            record(0x0418, &[90, 150, 30, 60]),
        ]);
        let s = String::from_utf8(form(&b).unwrap()).unwrap();
        assert!(s.contains(
            "0.0050000000 0.0000000000 0.0000000000 -0.0100000000 -0.1000000000 1.1000000000 cm"
        ));
        assert!(s.contains("0.000000 1.000000 0.000000 rg"));
        assert!(s.contains("1.000000 1.000000 0.000000 rg"));
        assert!(s.contains("1.000000 0.000000 0.000000 RG"));
    }
    #[test]
    fn malformed_placeable_unknown_record_and_bare_wmf_fail() {
        let good = place(vec![record(0x041b, &[50, 100, 20, 30])]);
        assert!(form(&good).is_some());
        assert!(form(&good[22..]).is_none());
        for i in 0..good.len() {
            assert!(form(&good[..i]).is_none());
        }
        let mut bad = good;
        bad[20] ^= 1;
        assert!(form(&bad).is_none());
        for rec in [
            record(0x0626, &[]),
            record(0x012d, &[0]),
            record(0x0103, &[1]),
            record(0x020c, &[0, 100]),
            record(0x020e, &[100, 100]),
        ] {
            assert!(form(&place(vec![rec])).is_none());
        }
    }
}
