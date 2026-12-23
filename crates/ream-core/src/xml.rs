use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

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

pub fn reader(xml: &str) -> Reader<&[u8]> {
    let mut r = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    r.config_mut().trim_text(false);
    r.config_mut().check_end_names = false;
    r
}

pub fn local(e: &BytesStart<'_>) -> Vec<u8> {
    e.local_name().as_ref().to_vec()
}

pub fn next_text(r: &mut Reader<&[u8]>) -> Option<String> {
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
