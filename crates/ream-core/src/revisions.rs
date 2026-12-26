//! Current-content projection for explicit revision history, not a revision
//! acceptance operation. The input package is never modified. Until markup,
//! original-view and structural revisions are implemented, affected parts are
//! reported incomplete even when their current visible content is recoverable.
use crate::xml::ValidatedXml;
use quick_xml::{events::Event, name::ResolveResult};
use std::{borrow::Cow, collections::BTreeSet};

const W: &[u8] = b"http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const WS: &[u8] = b"http://purl.oclc.org/ooxml/wordprocessingml/main";
const W14: &[u8] = b"http://schemas.microsoft.com/office/word/2010/wordml";
const W15: &[u8] = b"http://schemas.microsoft.com/office/word/2012/wordml";

/// Cheap candidate bit set during the existing structural validation pass.
/// Namespace resolution is done only for candidate parts; ordinary XML does not
/// gain a second parse. This is a conservative name prefilter, not a namespace test.
pub(crate) fn candidate(name: &[u8]) -> bool {
    matches!(
        name,
        b"ins"
            | b"del"
            | b"delText"
            | b"delInstrText"
            | b"moveFrom"
            | b"moveTo"
            | b"moveFromRangeStart"
            | b"moveFromRangeEnd"
            | b"moveToRangeStart"
            | b"moveToRangeEnd"
            | b"rPrChange"
            | b"pPrChange"
            | b"tblPrChange"
            | b"tblPrExChange"
            | b"trPrChange"
            | b"tcPrChange"
            | b"sectPrChange"
            | b"tblGridChange"
            | b"numberingChange"
            | b"numPrChange"
            | b"cellIns"
            | b"cellDel"
            | b"cellMerge"
            | b"customXmlDelRangeStart"
            | b"customXmlDelRangeEnd"
            | b"customXmlInsRangeStart"
            | b"customXmlInsRangeEnd"
            | b"customXmlMoveFromRangeStart"
            | b"customXmlMoveFromRangeEnd"
            | b"customXmlMoveToRangeStart"
            | b"customXmlMoveToRangeEnd"
            | b"conflictIns"
            | b"conflictDel"
            | b"customXmlConflictInsRangeStart"
            | b"customXmlConflictInsRangeEnd"
            | b"customXmlConflictDelRangeStart"
            | b"customXmlConflictDelRangeEnd"
            | b"dataBinding"
            | b"repeatingSection"
            | b"repeatingSectionItem"
    )
}

fn former_properties(name: &[u8]) -> bool {
    matches!(
        name,
        b"rPrChange"
            | b"pPrChange"
            | b"tblPrChange"
            | b"tblPrExChange"
            | b"trPrChange"
            | b"tcPrChange"
            | b"sectPrChange"
            | b"tblGridChange"
            | b"numberingChange"
            | b"numPrChange"
    )
}

fn property_context(name: &[u8]) -> bool {
    matches!(
        name,
        b"rPr"
            | b"pPr"
            | b"tblPr"
            | b"tblPrEx"
            | b"trPr"
            | b"tcPr"
            | b"sectPr"
            | b"numPr"
            | b"sdtPr"
            | b"sdtEndPr"
    )
}

pub(crate) struct Projection<'a> {
    pub text: Cow<'a, str>,
    pub revisions: bool,
    pub dynamic_controls: bool,
}

impl<'a> Projection<'a> {
    fn unchanged(text: &'a str) -> Self {
        Self {
            text: Cow::Borrowed(text),
            revisions: false,
            dynamic_controls: false,
        }
    }
}

/// Count affected package parts once, even if several sections reference a
/// shared header. The two counts are separate diagnostic categories, not
/// counts of omitted XML objects.
#[derive(Default)]
pub(crate) struct Diagnostics {
    revisions: BTreeSet<String>,
    dynamic_controls: BTreeSet<String>,
}

impl Diagnostics {
    pub(crate) fn record(&mut self, part: &str, projection: &Projection<'_>) {
        if projection.revisions {
            self.revisions.insert(part.to_owned());
        }
        if projection.dynamic_controls {
            self.dynamic_controls.insert(part.to_owned());
        }
    }

    pub(crate) fn revision_parts(&self) -> usize {
        self.revisions.len()
    }

    pub(crate) fn dynamic_control_parts(&self) -> usize {
        self.dynamic_controls.len()
    }
}

/// Render the clearly defined current-content subset: keep inserted/move-to
/// content, omit explicit deleted run content/move sources, and omit former
/// property snapshots. Structural deletion markers (paragraph mark, table
/// row/cell, etc.) are deliberately left untouched and diagnosed; applying them
/// correctly requires model-level merges and table-grid reconstruction.
/// Bound/repeating controls retain cached visible content, not guessed values.
pub(crate) fn project(checked: ValidatedXml<'_>) -> Result<Projection<'_>, String> {
    let text = checked.text();
    let mut result = Projection::unchanged(text);
    if !checked.revision_candidate() {
        return Ok(result);
    }
    let (mut reader, prefix) = checked.ns_reader_for_ranges();
    let mut property_stack = Vec::<bool>::new();
    let mut projected: Option<String> = None;
    let mut last_cut_end = 0usize;
    loop {
        let start = prefix + reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event().map_err(|e| e.to_string())?;
        let is_word = matches!(&ns, ResolveResult::Bound(n) if n.as_ref() == W || n.as_ref() == WS);
        let is_extended =
            matches!(&ns, ResolveResult::Bound(n) if n.as_ref() == W14 || n.as_ref() == W15);
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name();
                let name = name.as_ref();
                let in_props = property_stack.last().copied().unwrap_or(false);
                let nonempty = matches!(event, Event::Start(_));
                if candidate(name) {
                    let dynamic = matches!(
                        name,
                        b"dataBinding" | b"repeatingSection" | b"repeatingSectionItem"
                    );
                    if is_word || is_extended {
                        if dynamic {
                            result.dynamic_controls = true;
                        } else {
                            result.revisions = true;
                        }
                    } else if matches!(ns, ResolveResult::Unknown(_)) {
                        // An unbound candidate prefix is ambiguous, never cut content.
                        // The base structural validator does not validate namespace bindings.
                        if dynamic {
                            result.dynamic_controls = true;
                        } else {
                            result.revisions = true;
                        }
                    }
                    let cut = is_word
                        && (former_properties(name)
                            || (!in_props && matches!(name, b"del" | b"moveFrom")));
                    if cut {
                        if nonempty {
                            reader.read_to_end(e.name()).map_err(|e| e.to_string())?;
                        }
                        let end = prefix + reader.buffer_position() as usize;
                        if start >= end
                            || end > text.len()
                            || !text.is_char_boundary(start)
                            || !text.is_char_boundary(end)
                        {
                            return Err("invalid revision projection range".into());
                        }
                        if start < last_cut_end {
                            return Err("overlapping revision projection ranges".into());
                        }
                        projected
                            .get_or_insert_with(|| String::with_capacity(text.len()))
                            .push_str(&text[last_cut_end..start]);
                        last_cut_end = end;
                        continue;
                    }
                }
                if nonempty {
                    property_stack.push(in_props || (is_word && property_context(name)));
                }
            }
            Event::End(_) => {
                property_stack
                    .pop()
                    .ok_or("unexpected revision projection closing element")?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !property_stack.is_empty() {
        return Err("truncated revision projection".into());
    }
    if let Some(mut projected) = projected {
        projected.push_str(&text[last_cut_end..]);
        result.text = Cow::Owned(projected);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_and_strict_alias_projection_preserves_surrounding_bytes() {
        let source = format!("\u{feff}<x:document xmlns:x=\"{}\"><x:body><x:p><x:r><x:t>left</x:t></x:r><x:del><x:r><x:t>removed</x:t></x:r><x:ins><x:r><x:t>nested removed</x:t></x:r></x:ins></x:del><x:r><x:t>right</x:t></x:r></x:p></x:body></x:document>", std::str::from_utf8(WS).unwrap());
        let checked = ValidatedXml::new(&source).unwrap();
        let projected = project(checked).unwrap();
        assert_eq!(projected.text.as_ref(), format!("\u{feff}<x:document xmlns:x=\"{}\"><x:body><x:p><x:r><x:t>left</x:t></x:r><x:r><x:t>right</x:t></x:r></x:p></x:body></x:document>", std::str::from_utf8(WS).unwrap()));
        assert!(projected.revisions);
        assert!(!projected.dynamic_controls);
        assert!(checked.recheck(&projected.text).is_ok());
    }

    #[test]
    fn part_reason_counts_deduplicate_repeated_reads() {
        let source = format!(
            "<w:r xmlns:w=\"{}\"><w:ins/><w:dataBinding/></w:r>",
            std::str::from_utf8(W).unwrap()
        );
        let projected = project(ValidatedXml::new(&source).unwrap()).unwrap();
        let mut d = Diagnostics::default();
        d.record("word/header1.xml", &projected);
        d.record("word/header1.xml", &projected);
        d.record("word/header2.xml", &projected);
        assert_eq!(d.revision_parts(), 2);
        assert_eq!(d.dynamic_control_parts(), 2);
    }
}
