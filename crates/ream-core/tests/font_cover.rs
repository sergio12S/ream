mod common;

use std::collections::BTreeSet;

use ream_core::font::FontSet;

fn set() -> Option<FontSet> {
    FontSet::new(&common::font_path()?)
}

#[test]
fn cover_accepts_text_the_default_face_draws() {
    let Some(mut set) = set() else {
        return;
    };
    let mut needed = BTreeSet::from(['中', '字', 'a']);
    set.cover(&mut needed);
    assert!(needed.is_empty(), "default face covers Han and Latin");
    assert_eq!(set.len(), 1, "no extra face is read");
}

#[test]
fn cover_keeps_characters_no_font_supplies() {
    let Some(mut set) = set() else {
        return;
    };
    // U+10FFFF is a noncharacter: no system font maps a glyph to it.
    let mut needed = BTreeSet::from(['\u{10FFFF}']);
    set.cover(&mut needed);
    assert_eq!(needed.len(), 1);
    assert_eq!(
        set.len(),
        1,
        "no face is kept for a character nothing draws"
    );
}
