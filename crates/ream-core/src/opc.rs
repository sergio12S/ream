//! OPC relationships are scoped to their owning part, not the word/ directory.
//! Package paths stay ZIP-relative; external resources are never read by Ream.
use crate::{container::Container, read_optional_xml, xml};
use quick_xml::events::Event;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Document,
    Styles,
    Settings,
    Theme,
    Numbering,
    Glossary,
    Header,
    Footer,
    Footnotes,
    Endnotes,
    Image,
    Chart,
    Hyperlink,
}

impl Kind {
    fn from_type(ty: &str) -> Option<Self> {
        let name = ty
            .strip_prefix("http://schemas.openxmlformats.org/officeDocument/2006/relationships/")
            .or_else(|| {
                ty.strip_prefix("http://purl.oclc.org/ooxml/officeDocument/relationships/")
            })?;
        Some(match name {
            "officeDocument" => Self::Document,
            "styles" => Self::Styles,
            "settings" => Self::Settings,
            "theme" => Self::Theme,
            "numbering" => Self::Numbering,
            "glossaryDocument" => Self::Glossary,
            "header" => Self::Header,
            "footer" => Self::Footer,
            "footnotes" => Self::Footnotes,
            "endnotes" => Self::Endnotes,
            "image" => Self::Image,
            "chart" => Self::Chart,
            "hyperlink" => Self::Hyperlink,
            _ => return None,
        })
    }
}

#[derive(Debug)]
struct Relationship {
    id: String,
    kind: Kind,
    target: String,
    external: bool,
}

#[derive(Default)]
pub(crate) struct Relationships {
    entries: Vec<Relationship>,
}

/// OPC part names use URI path separators. Resolve dot segments against the
/// source's parent, never the host filesystem. Encoded separators or dots are
/// rejected rather than interpreted inconsistently with ZIP member names.
fn internal_target(source: &str, target: &str) -> Result<String, String> {
    let invalid = || format!("invalid internal OPC target {target:?} from {source:?}");
    if target.is_empty()
        || target.starts_with("//")
        || target.contains(['\\', '?', '#'])
        || target.chars().any(|c| c.is_control())
        || target.split('/').next().is_some_and(|s| s.contains(':'))
    {
        return Err(invalid());
    }
    let lower = target.to_ascii_lowercase();
    if lower.contains("%2f") || lower.contains("%5c") || lower.contains("%2e") {
        return Err(invalid());
    }
    // A root-relative target ignores the source directory.
    let mut stack: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        source
            .rsplit_once('/')
            .map(|(dir, _)| dir.split('/').collect())
            .unwrap_or_default()
    };
    for component in target.trim_start_matches('/').split('/') {
        match component {
            "" => return Err(invalid()),
            "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return Err(invalid());
                }
            }
            _ => stack.push(component),
        }
    }
    if stack.is_empty() || matches!(target.rsplit('/').next(), Some("." | "..")) {
        return Err(invalid());
    }
    Ok(stack.join("/"))
}

fn relationship_path(source: &str) -> String {
    if source.is_empty() {
        "_rels/.rels".to_string()
    } else if let Some((parent, name)) = source.rsplit_once('/') {
        format!("{parent}/_rels/{name}.rels")
    } else {
        format!("_rels/{source}.rels")
    }
}

impl Relationships {
    pub(crate) fn read(c: &mut Container, source: &str) -> Result<Option<Self>, String> {
        let path = relationship_path(source);
        let Some(text) = read_optional_xml(c, &path)? else {
            return Ok(None);
        };
        let mut out = Self::default();
        let mut ids = HashSet::new();
        let mut r = xml::reader(&text);
        while let Ok(ev) = r.read_event() {
            let e = match ev {
                Event::Eof => break,
                Event::Start(e) | Event::Empty(e) => e,
                _ => continue,
            };
            if e.local_name().as_ref() != b"Relationship" {
                continue;
            }
            let id = xml::attr(&e, b"Id").unwrap_or_default();
            if id.is_empty() || !ids.insert(id.clone()) {
                return Err(format!(
                    "{path}: missing or duplicate relationship ID {id:?}"
                ));
            }
            let Some(kind) = xml::attr(&e, b"Type").as_deref().and_then(Kind::from_type) else {
                continue;
            };
            let target = xml::attr(&e, b"Target").unwrap_or_default();
            let external = match xml::attr(&e, b"TargetMode").as_deref() {
                None | Some("Internal") => false,
                Some("External") => true,
                _ => return Err(format!("{path}: invalid TargetMode for {id}")),
            };
            // Only external hyperlinks create URI actions. Internal hyperlinks
            // are not package resources Ream needs to load.
            let target = if external || kind == Kind::Hyperlink {
                target
            } else {
                internal_target(source, &target)?
            };
            out.entries.push(Relationship {
                id,
                kind,
                target,
                external,
            });
        }
        Ok(Some(out))
    }

    pub(crate) fn has(&self, kind: Kind) -> bool {
        self.entries.iter().any(|r| r.kind == kind)
    }

    pub(crate) fn singleton(&self, kind: Kind) -> Result<Option<&str>, String> {
        let mut matches = self
            .entries
            .iter()
            .filter(|r| r.kind == kind && !r.external);
        let first = matches.next().map(|r| r.target.as_str());
        if matches.next().is_some() {
            return Err(format!("multiple {kind:?} relationships"));
        }
        Ok(first)
    }

    pub(crate) fn part(&self, id: &str, kind: Kind) -> Option<&str> {
        self.entries
            .iter()
            .find(|r| r.id == id && r.kind == kind && !r.external)
            .map(|r| r.target.as_str())
    }

    pub(crate) fn images(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter(|r| r.kind == Kind::Image && !r.external)
            .map(|r| (r.id.clone(), r.target.clone()))
            .collect()
    }

    pub(crate) fn charts(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter(|r| r.kind == Kind::Chart && !r.external)
            .map(|r| (r.id.clone(), r.target.clone()))
            .collect()
    }

    pub(crate) fn links(&self) -> HashMap<String, String> {
        self.entries
            .iter()
            .filter(|r| r.kind == Kind::Hyperlink && r.external && !r.target.is_empty())
            .map(|r| (r.id.clone(), r.target.clone()))
            .collect()
    }
}

/// Validate the selected main part's declared type where package metadata is
/// present. Root-less synthetic packages remain supported for compatibility.
pub(crate) fn validate_main_type(c: &mut Container, main: &str) -> Result<(), String> {
    let Some(text) = read_optional_xml(c, "[Content_Types].xml")? else {
        return Ok(());
    };
    let mut r = xml::reader(&text);
    let ext = main.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    let mut override_type = None;
    let mut default_type = None;
    while let Ok(ev) = r.read_event() {
        let e = match ev {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => e,
            _ => continue,
        };
        match e.local_name().as_ref() {
            b"Override"
                if xml::attr(&e, b"PartName")
                    .is_some_and(|p| p.strip_prefix('/') == Some(main)) =>
            {
                if override_type.is_some() {
                    return Err(format!("duplicate content type for {main}"));
                }
                override_type = xml::attr(&e, b"ContentType");
            }
            b"Default"
                if xml::attr(&e, b"Extension").is_some_and(|v| v.eq_ignore_ascii_case(ext)) =>
            {
                default_type = xml::attr(&e, b"ContentType");
            }
            _ => {}
        }
    }
    match override_type.or(default_type).as_deref() {
        Some(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml"
            | "application/vnd.ms-word.document.macroEnabled.main+xml"
            | "application/vnd.ms-word.template.macroEnabledTemplate.main+xml",
        ) => Ok(()),
        _ => Err(format!("invalid main document content type for {main}")),
    }
}
