use std::collections::{BTreeMap, BTreeSet};

mod common;

use ream_core::subset::subset;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

struct Counter {
    contours: usize,
    points: usize,
    open: bool,
}

impl OutlineBuilder for Counter {
    fn move_to(&mut self, _: f32, _: f32) {
        if self.open {
            self.contours += 1;
        }
        self.open = true;
        self.points += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.points += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.points += 2;
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {
        self.contours += 1;
        self.open = false;
    }
}

fn shape(face: &Face, gid: u16) -> (usize, usize) {
    let mut c = Counter {
        contours: 0,
        points: 0,
        open: false,
    };
    face.outline_glyph(GlyphId(gid), &mut c);
    (c.contours, c.points)
}

#[test]
fn subset_preserves_every_contour() {
    let Some(data) = common::font_data() else {
        return;
    };
    let face = Face::parse(&data, 0).unwrap();
    let cmap = face.tables().cmap.unwrap();

    let mut used: BTreeSet<u16> = BTreeSet::new();
    let mut expect: BTreeMap<u16, (usize, usize)> = BTreeMap::new();
    for ch in "样本排版回归".chars() {
        let gid = cmap
            .subtables
            .into_iter()
            .find_map(|s| s.glyph_index(ch as u32))
            .unwrap()
            .0;
        used.insert(gid);
        expect.insert(gid, shape(&face, gid));
    }

    let (bytes, map) = subset(&face, face.units_per_em(), &used)
        .expect("test face permits subset outline embedding");
    let sub = Face::parse(&bytes, 0).unwrap();
    // Cubic CFF outlines become several quadratics, so point counts change; check contours only.
    let cubic = face.tables().glyf.is_none();

    for (old, want) in &expect {
        let new = map[old];
        let got = shape(&sub, new);
        assert_eq!(got.0, want.0, "glyph {} contour count differs", old);
        if cubic {
            assert!(got.1 >= want.1, "glyph {} lost points", old);
        } else {
            assert_eq!(got.1, want.1, "glyph {} point count differs", old);
        }
        assert!(want.0 > 0, "test glyph must not be empty");
    }
}

#[test]
fn subset_advances_match_source() {
    let Some(data) = common::font_data() else {
        return;
    };
    let face = Face::parse(&data, 0).unwrap();
    let cmap = face.tables().cmap.unwrap();
    let mut used: BTreeSet<u16> = BTreeSet::new();
    for ch in "断行禁则分页".chars() {
        if let Some(g) = cmap
            .subtables
            .into_iter()
            .find_map(|s| s.glyph_index(ch as u32))
        {
            used.insert(g.0);
        }
    }
    let (bytes, map) = subset(&face, face.units_per_em(), &used)
        .expect("test face permits subset outline embedding");
    let sub = Face::parse(&bytes, 0).unwrap();
    for old in &used {
        assert_eq!(
            sub.glyph_hor_advance(GlyphId(map[old])),
            face.glyph_hor_advance(GlyphId(*old)),
            "glyph {} advance differs",
            old
        );
    }
}

#[test]
fn empty_set_yields_notdef_only_font() {
    let Some(data) = common::font_data() else {
        return;
    };
    let face = Face::parse(&data, 0).unwrap();
    let (bytes, map) = subset(&face, face.units_per_em(), &BTreeSet::new())
        .expect("test face permits subset outline embedding");
    let sub = Face::parse(&bytes, 0).unwrap();
    assert_eq!(sub.number_of_glyphs(), 1);
    assert_eq!(map.len(), 1);
}
