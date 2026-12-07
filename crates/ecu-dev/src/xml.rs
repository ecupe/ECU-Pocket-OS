//! XML format / validate (well-formedness only; no DTD or schema loading,
//! so no external entities are ever fetched).

use quick_xml::Reader;
use quick_xml::Writer;
use quick_xml::events::Event;
use serde::Serialize;

use crate::Position;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[error("invalid XML at {position}: {message}")]
pub struct XmlError {
    pub position: Position,
    pub message: String,
}

fn err(input: &str, offset: u64, e: impl std::fmt::Display) -> XmlError {
    XmlError {
        position: Position::of_offset(input, offset as usize),
        message: e.to_string(),
    }
}

/// Re-indent an XML document with `indent` spaces. Text content is trimmed
/// of surrounding whitespace; everything else is preserved.
pub fn format(input: &str, indent: usize) -> Result<String, XmlError> {
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(true);
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', indent.min(8));
    let mut depth: i64 = 0;
    let mut saw_root = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| err(input, reader.error_position(), e))?;
        match &event {
            Event::Eof => break,
            Event::Start(_) => {
                depth += 1;
                saw_root = true;
            }
            Event::End(_) => depth -= 1,
            Event::Empty(_) => saw_root = true,
            _ => {}
        }
        writer
            .write_event(event)
            .map_err(|e| err(input, reader.buffer_position(), e))?;
    }
    if depth != 0 {
        return Err(err(
            input,
            input.len() as u64,
            "unclosed element at end of document",
        ));
    }
    if !saw_root {
        return Err(err(input, 0, "no root element"));
    }
    Ok(String::from_utf8(writer.into_inner()).expect("input was UTF-8"))
}

fn tag_name(e: &quick_xml::events::BytesStart<'_>) -> String {
    let name = e.name();
    let s: &str = name.as_ref();
    s.to_owned()
}

/// Summary of a well-formed document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XmlSummary {
    pub root: String,
    pub elements: usize,
    pub depth: usize,
}

pub fn validate(input: &str) -> Result<XmlSummary, XmlError> {
    let mut reader = Reader::from_str(input);
    let (mut depth, mut max, mut elements) = (0usize, 0usize, 0usize);
    let mut root = None;
    loop {
        match reader
            .read_event()
            .map_err(|e| err(input, reader.error_position(), e))?
        {
            Event::Eof => break,
            Event::Start(e) => {
                if root.is_none() {
                    root = Some(tag_name(&e));
                }
                elements += 1;
                depth += 1;
                max = max.max(depth);
            }
            Event::Empty(e) => {
                if root.is_none() {
                    root = Some(tag_name(&e));
                }
                elements += 1;
                max = max.max(depth + 1);
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if depth != 0 {
        return Err(err(
            input,
            input.len() as u64,
            "unclosed element at end of document",
        ));
    }
    let root = root.ok_or_else(|| err(input, 0, "no root element"))?;
    Ok(XmlSummary {
        root,
        elements,
        depth: max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_nested_document() {
        let out = format("<a><b x=\"1\">text</b><c/></a>", 2).unwrap();
        assert_eq!(out, "<a>\n  <b x=\"1\">text</b>\n  <c/>\n</a>");
    }

    #[test]
    fn validate_reports_structure() {
        let s = validate("<?xml version=\"1.0\"?>\n<root><item/><item><x/></item></root>").unwrap();
        assert_eq!(
            s,
            XmlSummary {
                root: "root".into(),
                elements: 4,
                depth: 3
            }
        );
    }

    #[test]
    fn mismatched_and_unclosed_tags_fail_with_positions() {
        let e = validate("<a>\n  <b></c>\n</a>").unwrap_err();
        assert_eq!(e.position.line, 2, "{e}");
        assert!(validate("<a><b></b>").is_err(), "unclosed root");
        assert!(validate("just text").is_err(), "no root element");
        assert!(format("<a></b>", 2).is_err());
    }

    #[test]
    fn doctype_is_not_resolved() {
        // External entities are never fetched; the DOCTYPE is passed through.
        let s = validate("<!DOCTYPE x SYSTEM \"http://example.invalid/x.dtd\"><x/>").unwrap();
        assert_eq!(s.root, "x");
    }
}
