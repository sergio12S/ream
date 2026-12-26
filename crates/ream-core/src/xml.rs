use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::reader::NsReader;
use quick_xml::Reader as XmlReader;
use std::collections::BTreeSet;

/// Decode entities in OOXML attributes and text. Custom DTD entities stay unsupported.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        match tail.find(';') {
            Some(end) if end <= 12 => {
                let ent = &tail[1..end];
                let ch = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                        u32::from_str_radix(&ent[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if ent.starts_with('#') => {
                        ent[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                match ch {
                    Some(c) => {
                        out.push(c);
                        rest = &tail[end + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &tail[1..];
                    }
                }
            }
            _ => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn attr(e: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    for a in e.attributes().with_checks(false).flatten() {
        if a.key.local_name().as_ref() == key {
            let raw = String::from_utf8_lossy(&a.value);
            return Some(unescape(&raw));
        }
    }
    None
}

/// OOXML boolean: absent `w:val` means true; `0`, `false` and `off` mean false.
pub fn attr_bool(e: &BytesStart<'_>) -> Option<bool> {
    match attr(e, b"val") {
        None => Some(true),
        Some(v) => match v.as_str() {
            "0" | "false" | "off" => Some(false),
            "1" | "true" | "on" => Some(true),
            _ => None,
        },
    }
}

pub fn parse_color(v: &str) -> Option<u32> {
    if v == "auto" {
        return None;
    }
    let hex = v.trim_start_matches('#');
    if hex.len() == 6 {
        u32::from_str_radix(hex, 16).ok()
    } else {
        None
    }
}

// Bound the amount of XML metadata consumed before downstream readers allocate their
// own structures. Namespace declarations are scoped; an empty element's declarations
// are checked but not retained. Limits are deliberately far above ordinary Word markup.
const MAX_XML_BYTES: usize = 128 * 1024 * 1024;
const MAX_TAG_BYTES: usize = 128 * 1024;
const MAX_ATTRIBUTES: usize = 256;
const MAX_QNAME_BYTES: usize = 1024;
const MAX_NS_BINDINGS: usize = 256;
const MAX_NS_BYTES: usize = 256 * 1024;

fn tag_budget(e: &BytesStart<'_>) -> Result<(usize, usize), String> {
    if e.as_ref().len() > MAX_TAG_BYTES || e.name().as_ref().len() > MAX_QNAME_BYTES {
        return Err("XML tag size limit exceeded".into());
    }
    let mut keys = BTreeSet::new();
    let mut bindings = 0usize;
    let mut bytes = 0usize;
    // This pass checks raw QName duplicates explicitly; the bounded set is also
    // independent of quick-xml's internal duplicate detection implementation.
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(|e| format!("invalid XML attribute: {e}"))?;
        let key = attr.key.0;
        if keys.len() >= MAX_ATTRIBUTES || key.len() > MAX_QNAME_BYTES {
            return Err("XML attribute limit exceeded".into());
        }
        if !keys.insert(key) {
            return Err("duplicate XML attribute".into());
        }
        if key == b"xmlns" || key.starts_with(b"xmlns:") {
            bindings += 1;
            bytes += key.len() + attr.value.len();
        }
    }
    Ok((bindings, bytes))
}

/// Count outermost opaque objects separately from equations eligible for native
/// rendering. A native equation may credit only a counted equation, never an
/// unrelated opaque object or a chart/shape fallback diagnostic.
#[derive(Clone, Copy, Default)]
struct ObjectCounts {
    opaque: usize,
    math: usize,
    // A cheap prefilter carried by the proof to avoid a second parse on ordinary parts.
    revision_candidate: bool,
}

impl ObjectCounts {
    fn record(&mut self, name: &[u8]) {
        if matches!(name, b"oMath" | b"oMathPara") {
            self.math += 1;
        } else {
            self.opaque += 1;
        }
    }

    fn total(self) -> usize {
        self.opaque + self.math
    }

    fn remaining(self, native_math: usize) -> usize {
        self.total() - self.math.min(native_math)
    }
}

/// Proof that the exact immutable XML bytes passed the structural and metadata
/// budget checks. Fields are private: callers cannot certify arbitrary text.
#[derive(Clone, Copy)]
pub(crate) struct ValidatedXml<'a> {
    text: &'a str,
    objects: ObjectCounts,
}

impl<'a> ValidatedXml<'a> {
    pub(crate) fn new(text: &'a str) -> Result<Self, String> {
        let objects = validate_document_objects(text)?;
        Ok(Self { text, objects })
    }

    pub(crate) fn text(self) -> &'a str {
        self.text
    }

    #[cfg(test)]
    fn unsupported(self) -> usize {
        self.objects.total()
    }

    pub(crate) fn remaining_unsupported(self, native_math: usize) -> usize {
        self.objects.remaining(native_math)
    }

    pub(crate) fn revision_candidate(self) -> bool {
        self.objects.revision_candidate
    }

    /// Reuse the proof only for the identical immutable string slice (address and
    /// length). A rewritten, copied, or sliced value is independently validated.
    pub(crate) fn recheck<'b>(self, text: &'b str) -> Result<ValidatedXml<'b>, String> {
        if std::ptr::eq::<str>(self.text, text) {
            Ok(ValidatedXml {
                text,
                objects: self.objects,
            })
        } else {
            ValidatedXml::new(text)
        }
    }

    pub(crate) fn ns_reader(self) -> NsReader<&'a [u8]> {
        self.ns_reader_for_ranges().0
    }

    /// Namespace readers report offsets relative to input after the BOM. Range
    /// selectors must add this explicit prefix length when slicing original text.
    pub(crate) fn ns_reader_for_ranges(self) -> (NsReader<&'a [u8]>, usize) {
        let input = self.text.trim_start_matches('\u{feff}');
        let prefix = self.text.len() - input.len();
        let mut r = NsReader::from_str(input);
        r.resolver_mut()
            .set_max_declarations_per_element(MAX_NS_BINDINGS);
        (r, prefix)
    }
}

/// Own a validated package part without exposing a mutable string or a constructor
/// from an unchecked string and count.
pub(crate) struct ValidatedPart {
    text: String,
    objects: ObjectCounts,
}

impl ValidatedPart {
    pub(crate) fn new(text: String) -> Result<Self, String> {
        let objects = validate_document_objects(&text)?;
        Ok(Self { text, objects })
    }

    pub(crate) fn checked(&self) -> ValidatedXml<'_> {
        ValidatedXml {
            text: &self.text,
            objects: self.objects,
        }
    }

    pub(crate) fn into_text(self) -> String {
        self.text
    }

    /// Placeholder expansion produces a new owned string. Exact equality with
    /// still-immutable validated bytes retains the old part; otherwise revalidate.
    pub(crate) fn replace(self, text: String) -> Result<Self, String> {
        if self.text == text {
            Ok(self)
        } else {
            Self::new(text)
        }
    }
}

/// Raw standalone chart XML (including fragments from untrusted package parts)
/// must still pass every structural/metadata check before namespace resolution.
pub(crate) fn guarded_ns_reader(xml: &str) -> Result<NsReader<&[u8]>, String> {
    Ok(ValidatedXml::new(xml)?.ns_reader())
}

/// Validate the document structure before best-effort layout parsers consume a part.
/// This is not schema validation; it prevents silent partial parsing on malformed XML.
fn validate_document_objects(xml: &str) -> Result<ObjectCounts, String> {
    // Diagnose opaque objects and candidate equations at their outermost boundary
    // rather than treating a retained preview or inner text as full support.
    fn unsupported(name: &[u8]) -> bool {
        matches!(
            name,
            b"object" | b"pict" | b"altChunk" | b"oMath" | b"oMathPara"
        )
    }
    const MAX_XML_DEPTH: usize = 1024;
    if xml.len() > MAX_XML_BYTES {
        return Err("XML part size limit exceeded".into());
    }
    if xml
        .bytes()
        .any(|b| b < 0x20 && !matches!(b, b'\t' | b'\r' | b'\n'))
    {
        return Err("invalid XML control character".to_string());
    }
    let mut r = XmlReader::from_str(xml.trim_start_matches('\u{feff}'));
    r.config_mut().check_end_names = true;
    let mut depth = 0usize;
    let mut ns_budget = (0usize, 0usize);
    let mut ns_stack = Vec::new();
    let mut root = false;
    let mut body_depth = None;
    let mut unsupported_depth = None;
    let mut objects = ObjectCounts::default();
    loop {
        let ev = r
            .read_event()
            .map_err(|e| format!("{e} at byte {}", r.buffer_position()))?;
        if let Event::Start(e) | Event::Empty(e) = &ev {
            if !objects.revision_candidate {
                objects.revision_candidate = crate::revisions::candidate(e.local_name().as_ref());
            }
            let (count, bytes) = tag_budget(e)?;
            let next = (ns_budget.0 + count, ns_budget.1 + bytes);
            if next.0 > MAX_NS_BINDINGS || next.1 > MAX_NS_BYTES {
                return Err("XML namespace scope limit exceeded".into());
            }
            if matches!(ev, Event::Start(_)) {
                ns_stack.push(ns_budget);
                ns_budget = next;
            }
        }
        match ev {
            Event::Start(e) => {
                if depth == 0 {
                    if root {
                        return Err("multiple XML roots".to_string());
                    }
                    root = true;
                }
                depth += 1;
                if depth > MAX_XML_DEPTH {
                    return Err("XML nesting limit exceeded".to_string());
                }
                let name = e.local_name();
                if body_depth.is_none() && name.as_ref() == b"body" {
                    body_depth = Some(depth);
                } else if body_depth.is_some()
                    && unsupported_depth.is_none()
                    && unsupported(name.as_ref())
                {
                    objects.record(name.as_ref());
                    unsupported_depth = Some(depth);
                }
            }
            Event::Empty(e)
                if body_depth.is_some()
                    && unsupported_depth.is_none()
                    && unsupported(e.local_name().as_ref()) =>
            {
                objects.record(e.local_name().as_ref());
            }
            Event::Empty(_) if depth == 0 => {
                if root {
                    return Err("multiple XML roots".to_string());
                }
                root = true;
            }
            Event::End(_) => {
                ns_budget = ns_stack.pop().ok_or("unexpected XML closing tag")?;
                if unsupported_depth == Some(depth) {
                    unsupported_depth = None;
                }
                if body_depth == Some(depth) {
                    body_depth = None;
                }
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| "unexpected XML closing tag".to_string())?;
            }
            Event::Text(t) if depth == 0 => {
                if !t
                    .as_ref()
                    .iter()
                    .all(|b| matches!(*b, b' ' | b'\t' | b'\r' | b'\n'))
                {
                    return Err("XML text outside the root".to_string());
                }
            }
            Event::GeneralRef(_) if depth == 0 => {
                return Err("XML reference outside the root".into())
            }
            Event::CData(_) if depth == 0 => return Err("XML CDATA outside the root".to_string()),
            Event::DocType(_) => return Err("XML DTD is unsupported in package parts".to_string()),
            Event::Eof => {
                if depth != 0 {
                    return Err("truncated XML document".to_string());
                }
                if !root {
                    return Err("missing XML root".to_string());
                }
                return Ok(objects);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
fn validate_document(xml: &str) -> Result<usize, String> {
    Ok(validate_document_objects(xml)?.total())
}

/// quick-xml 0.41 reports references as independent events. The engine's text
/// consumers expect contiguous escaped text (especially next_text and SDT CP
/// counting). Coalesce only contiguous text/reference fragments, borrowing the
/// original UTF-8 slice; markup and CDATA boundaries remain separate.
pub struct Reader<'a> {
    inner: XmlReader<&'a [u8]>,
    source: &'a str,
}

impl<'a> Reader<'a> {
    pub fn buffer_position(&self) -> u64 {
        self.inner.buffer_position()
    }

    pub fn read_to_end(
        &mut self,
        end: quick_xml::name::QName<'_>,
    ) -> quick_xml::Result<quick_xml::reader::Span> {
        self.inner.read_to_end(end)
    }

    pub fn read_text(
        &mut self,
        end: quick_xml::name::QName<'_>,
    ) -> quick_xml::Result<std::borrow::Cow<'a, str>> {
        Ok(self.inner.read_text(end)?.decode()?)
    }

    pub fn read_event(&mut self) -> quick_xml::Result<Event<'a>> {
        let start = self.inner.buffer_position() as usize;
        let event = self.inner.read_event()?;
        if !matches!(event, Event::Text(_) | Event::GeneralRef(_)) {
            return Ok(event);
        }
        let mut end = self.inner.buffer_position() as usize;
        if !matches!(self.source.as_bytes().get(end), Some(b) if *b != b'<')
            && matches!(event, Event::Text(_))
        {
            return Ok(event);
        }
        while matches!(self.source.as_bytes().get(end), Some(b) if *b != b'<') {
            // Raw bytes before the next markup can only be text/references.
            // Fail rather than silently discard the accumulated text if this
            // invariant ever changes in an upstream version.
            if !matches!(
                self.inner.read_event()?,
                Event::Text(_) | Event::GeneralRef(_)
            ) {
                return Err(quick_xml::Error::Io(std::sync::Arc::new(
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "unexpected XML text boundary",
                    ),
                )));
            }
            let next = self.inner.buffer_position() as usize;
            if next <= end {
                return Err(quick_xml::Error::Io(std::sync::Arc::new(
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "non-progressing XML text event",
                    ),
                )));
            }
            end = next;
        }
        Ok(Event::Text(BytesText::from_escaped(
            &self.source[start..end],
        )))
    }
}

pub fn reader(xml: &str) -> Reader<'_> {
    let source = xml.trim_start_matches('\u{feff}');
    let mut inner = XmlReader::from_str(source);
    inner.config_mut().trim_text(false);
    inner.config_mut().check_end_names = false;
    Reader { inner, source }
}

pub fn local(e: &BytesStart<'_>) -> Vec<u8> {
    e.local_name().as_ref().to_vec()
}

pub fn next_text(r: &mut Reader<'_>) -> Option<String> {
    loop {
        match r.read_event() {
            Ok(Event::Text(t)) => {
                let raw = String::from_utf8_lossy(t.as_ref());
                return Some(unescape(&raw));
            }
            Ok(Event::CData(t)) => {
                return Some(String::from_utf8_lossy(t.as_ref()).to_string());
            }
            Ok(Event::End(_)) | Ok(Event::Eof) => return None,
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn references_are_contiguous_and_raw_offsets_are_retained() {
        let text = "前&amp;后&#x1F600;&#10;&quot;&apos;&lt;&gt;";
        let input = format!("<r><t>{text}</t><t>&amp;</t><t>plain</t><t><![CDATA[<&>]]></t></r>");
        assert_eq!(validate_document(&input), Ok(0));
        let mut r = reader(&input);
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        let start = r.buffer_position() as usize;
        let Event::Text(t) = r.read_event().unwrap() else {
            panic!("expected coalesced text")
        };
        assert_eq!(t.as_ref(), text.as_bytes());
        assert_eq!(&input[start..r.buffer_position() as usize], text);
        assert_eq!(unescape(&t.decode().unwrap()), "前&后😀\n\"'<>");
        assert!(matches!(r.read_event().unwrap(), Event::End(_)));
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        assert_eq!(next_text(&mut r).as_deref(), Some("&"));
        assert!(matches!(r.read_event().unwrap(), Event::End(_)));
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        assert_eq!(next_text(&mut r).as_deref(), Some("plain"));
        assert!(matches!(r.read_event().unwrap(), Event::End(_)));
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        assert_eq!(next_text(&mut r).as_deref(), Some("<&>"));
    }

    #[test]
    fn body_parser_keeps_entire_escaped_text_run() {
        let xml = r#"<w:document xmlns:w="urn:word"><w:body><w:p><w:r><w:t>R&amp;D &#x3bc; &lt;content&gt;</w:t></w:r></w:p></w:body></w:document>"#;
        let doc = crate::doc::parse_document(
            xml,
            &crate::styles::StyleTable::default(),
            &crate::theme::Theme::default(),
            &std::collections::HashMap::new(),
        );
        assert_eq!(doc.paragraphs().next().unwrap().text(), "R&D μ <content>");
    }

    #[test]
    fn raw_text_subtree_read_still_preserves_markup_and_entities() {
        let mut r = reader("<r><box><t>x&amp;y</t></box><next/></r>");
        assert!(matches!(r.read_event().unwrap(), Event::Start(_)));
        let Event::Start(e) = r.read_event().unwrap() else {
            panic!("expected box")
        };
        assert_eq!(r.read_text(e.name()).unwrap(), "<t>x&amp;y</t>");
        assert!(matches!(r.read_event().unwrap(), Event::Empty(_)));
    }

    #[test]
    fn validated_xml_proof_checks_new_and_sliced_text() {
        let part =
            ValidatedPart::new("\u{feff}<r><body><altChunk/></body><n/></r>".into()).unwrap();
        let original = part.checked();
        assert_eq!(original.unsupported(), 1);
        assert_eq!(original.recheck(original.text()).unwrap().unsupported(), 1);
        let copy = original.text().to_owned();
        assert_eq!(original.recheck(&copy).unwrap().unsupported(), 1);
        let replaced = "<r><body><altChunk/><pict/></body></r>";
        assert_eq!(original.recheck(replaced).unwrap().unsupported(), 2);
        // Same address with a different length is not the identical slice.
        let short = &original.text()[..original.text().len() - 1];
        assert!(original.recheck(short).is_err());
        // New rewrites must still pass all validation gates.
        let ns = (0..=MAX_NS_BINDINGS)
            .map(|i| format!("<n xmlns:p{i}='urn:{i}'>"))
            .collect::<String>()
            + &"</n>".repeat(MAX_NS_BINDINGS + 1);
        for bad in [
            "<r><n/></r><extra/>",
            "<r a='1' a='2'/>",
            "<r bad/>",
            "<r><n>",
            &ns,
        ] {
            assert!(original.recheck(bad).is_err());
        }
        // Both guarded paths expose matching event streams and offsets, including
        // the BOM and escaped text used by range-cutting selectors.
        let mut a = guarded_ns_reader(original.text()).unwrap();
        let mut b = original.ns_reader();
        loop {
            let ea = a.read_event().unwrap();
            let eb = b.read_event().unwrap();
            assert_eq!(ea, eb);
            assert_eq!(a.buffer_position(), b.buffer_position());
            if matches!(ea, Event::Eof) {
                break;
            }
        }
        let equal = part.replace(copy).ok().unwrap();
        assert_eq!(equal.checked().unsupported(), 1);
        assert!(equal.replace("<r a='1' a='2'/>".into()).is_err());
    }

    #[test]
    fn native_math_credit_is_capped_to_outermost_equation_candidates() {
        let xml = "<doc><body><object><pict/><oMath/></object><pict/><oMathPara><oMath/></oMathPara></body></doc>";
        let checked = ValidatedXml::new(xml).unwrap();
        assert_eq!(checked.unsupported(), 3); // two opaque objects, one equation
        assert_eq!(checked.remaining_unsupported(0), 3);
        assert_eq!(checked.remaining_unsupported(1), 2);
        assert_eq!(checked.remaining_unsupported(usize::MAX), 2);
    }

    #[test]
    fn duplicate_and_oversized_attribute_lists_rejected_before_parser() {
        assert!(validate_document("<r a='1' a='2'/>")
            .unwrap_err()
            .contains("duplicate"));
        let attrs = (0..=MAX_ATTRIBUTES)
            .map(|i| format!(" a{i}='v'"))
            .collect::<String>();
        assert!(validate_document(&format!("<r{attrs}/>"))
            .unwrap_err()
            .contains("attribute limit"));
        let tag = format!("<r a='{}'/>", "a".repeat(MAX_TAG_BYTES));
        assert!(validate_document(&tag).unwrap_err().contains("tag size"));
        assert!(validate_document("<r bad/>").is_err());
    }

    #[test]
    fn namespace_budget_is_active_scope_not_lifetime() {
        let start = (0..MAX_NS_BINDINGS)
            .map(|i| format!("<n xmlns:p{i}='urn:{i}'>"))
            .collect::<String>();
        let close = "</n>".repeat(MAX_NS_BINDINGS);
        let ok = format!("{start}<leaf/>{close}");
        assert!(guarded_ns_reader(&ok).is_ok());
        let bad = format!("{start}<leaf xmlns:extra='urn:extra'/>{close}");
        assert!(guarded_ns_reader(&bad)
            .unwrap_err()
            .contains("namespace scope"));
        let siblings = format!(
            "<r>{}</r>",
            (0..(MAX_NS_BINDINGS * 2))
                .map(|i| format!("<n xmlns:p='urn:{i}'/>"))
                .collect::<String>()
        );
        assert!(guarded_ns_reader(&siblings).is_ok());
        let value = "x".repeat(MAX_NS_BYTES / 3 + 16);
        let bytes =
            format!("<r xmlns:a='{value}'><n xmlns:b='{value}'><n xmlns:c='{value}'/></n></r>");
        assert!(guarded_ns_reader(&bytes)
            .unwrap_err()
            .contains("namespace scope"));
    }
}
