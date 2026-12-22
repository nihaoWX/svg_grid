//! Pretty (indented) XML serialization for composed SVGs (round-data/R72).
//!
//! The output must make nesting readable from indentation alone: every element
//! child starts on its own line, two spaces per depth level. Text content is
//! never reformatted (adding whitespace inside `<text>`/`<tspan>` would change
//! what the renderer draws), so elements with text children or inside a text
//! subtree are emitted inline exactly as stored. Outside a text subtree, source
//! formatting whitespace between elements is dropped and replaced by the
//! generated indentation.

use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::Writer;

use crate::dom::{Element, Node};
use crate::Result;

/// Serialize `root` as indented, UTF-8 XML ending in one newline.
pub(crate) fn serialize(root: &Element) -> Result<String> {
    let mut out = String::new();
    write_pretty(root, 0, false, &mut out);
    Ok(out)
}

fn write_pretty(element: &Element, depth: usize, inline: bool, out: &mut String) {
    let indent = if inline {
        String::new()
    } else {
        "  ".repeat(depth)
    };
    out.push_str(&indent);
    let start_tag = start_tag(element);

    let has_text = element.children.iter().any(|child| match child {
        Node::Text(text) => !text.trim().is_empty(),
        Node::Element(_) => false,
    });
    let texts_only_ws = element.children.iter().all(|child| match child {
        Node::Text(text) => text.trim().is_empty(),
        Node::Element(_) => false,
    }) && !element.children.is_empty();
    let in_text = matches!(element.name.as_str(), "text" | "tspan" | "textPath");
    let inline_children = inline || in_text || has_text;

    if element.children.is_empty() || (!inline_children && texts_only_ws) {
        out.push('<');
        out.push_str(&start_tag);
        out.push_str("/>");
        if !inline {
            out.push('\n');
        }
        return;
    }

    out.push('<');
    out.push_str(&start_tag);
    out.push('>');

    if inline_children {
        // Inline mode: preserve every text node and child element byte-for-byte
        // (names/attributes are escaped by the writer helper below).
        for child in &element.children {
            match child {
                Node::Element(child_element) => write_pretty(child_element, 0, true, out),
                Node::Text(text) => out.push_str(&escape_text(text)),
            }
        }
    } else {
        out.push('\n');
        for child in &element.children {
            if let Node::Element(child_element) = child {
                write_pretty(child_element, depth + 1, false, out);
            }
        }
        out.push_str(&indent);
    }

    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
    if !inline {
        out.push('\n');
    }
}

/// Render `<name attr="value" ...` (without the closing `>` / `/>`).
fn start_tag(element: &Element) -> String {
    let mut writer = Writer::new(Vec::new());
    let mut start = BytesStart::new(element.name.as_str());
    for (name, value) in &element.attrs {
        start.push_attribute((name.as_str(), value.as_str()));
    }
    // Write a Start event just to reuse quick_xml's attribute escaping, then
    // strip the leading `<` and the synthetic `>`. `write_event` on a scratch
    // writer is deterministic and keeps escaping identical to the old serializer.
    let _ = writer.write_event(Event::Start(start));
    let bytes = writer.into_inner();
    let text = String::from_utf8_lossy(&bytes);
    let inner = text
        .strip_prefix('<')
        .unwrap_or(&text)
        .strip_suffix('>')
        .unwrap_or(&text);
    inner.to_string()
}

fn escape_text(text: &str) -> String {
    let mut writer = Writer::new(Vec::new());
    let _ = writer.write_event(Event::Text(BytesText::new(text)));
    String::from_utf8_lossy(&writer.into_inner()).into_owned()
}
