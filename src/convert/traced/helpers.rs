//! Small DOM, paint/style and point-in-shape helpers shared by the prefilter
//! and fingerprint stages.

use std::collections::HashMap;

use crate::convert::dom::{Element, Node};
use crate::convert::path::Subpath;

use super::report::BBox;
use super::FILL_GRID;

pub(super) fn collect_ids<'a>(element: &'a Element, ids: &mut HashMap<&'a str, &'a Element>) {
    if let Some(id) = element.attr("id") {
        ids.insert(id, element);
    }
    for child in &element.children {
        if let Node::Element(element) = child {
            collect_ids(element, ids);
        }
    }
}

pub(super) fn contains_text(element: &Element) -> bool {
    for child in &element.children {
        if let Node::Element(element) = child {
            if matches!(element.name.as_str(), "text" | "tspan" | "textPath") {
                return true;
            }
            if contains_text(element) {
                return true;
            }
        }
    }
    false
}

pub(super) fn ends_with_close(d: &str) -> bool {
    matches!(d.trim_end().chars().last(), Some('z' | 'Z'))
}

pub(super) fn has_dasharray(path: &Element) -> bool {
    if let Some(value) = path.attr("stroke-dasharray") {
        let value = value.trim();
        return !value.is_empty() && value != "none";
    }
    if let Some(style) = path.attr("style") {
        if let Some(value) = declaration(style, "stroke-dasharray") {
            let value = value.trim();
            return !value.is_empty() && value != "none";
        }
    }
    false
}

pub(super) fn declaration<'a>(style: &'a str, key: &str) -> Option<&'a str> {
    for part in style.split(';') {
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case(key) {
            return Some(value.trim());
        }
    }
    None
}

pub(super) fn paint(element: &Element, key: &str) -> String {
    if let Some(style) = element.attr("style") {
        if let Some(value) = declaration(style, key) {
            return value.trim().to_string();
        }
    }
    element.attr(key).unwrap_or("").trim().to_string()
}

pub(super) fn is_visible_fill(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    !matches!(
        value.as_str(),
        "none"
            | "transparent"
            | "#fff"
            | "#ffffff"
            | "white"
            | "rgb(255,255,255)"
            | "rgba(255,255,255,1)"
    )
}

pub(super) fn is_colored_fill(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    is_visible_fill(&value)
        && !matches!(
            value.as_str(),
            "#000" | "#000000" | "black" | "rgb(0,0,0)" | "rgba(0,0,0,1)"
        )
}

pub(super) fn stroke_is_white_or_none(path: &Element) -> bool {
    let value = paint(path, "stroke").to_ascii_lowercase();
    value.is_empty()
        || value == "none"
        || value == "transparent"
        || value == "#fff"
        || value == "#ffffff"
        || value == "white"
        || value == "rgb(255,255,255)"
}

pub(super) fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut result: String = value.chars().take(max.saturating_sub(1)).collect();
        result.push('…');
        result
    }
}

pub(super) fn id_is_text_like(group: &Element) -> bool {
    if let Some(id) = group.attr("id") {
        let lower = id.to_ascii_lowercase();
        if word_prefix(&lower, "text")
            || word_prefix(&lower, "glyph")
            || word_prefix(&lower, "char")
        {
            return true;
        }
    }
    if let Some(label) = group.attr("inkscape:label") {
        let lower = label.to_ascii_lowercase();
        if lower.contains("text") || lower.contains("glyph") {
            return true;
        }
    }
    false
}

/// `text`, `text_1`, `text-1`, `text1`; but not `texture`.
fn word_prefix(value: &str, prefix: &str) -> bool {
    if value == prefix {
        return true;
    }
    let Some(rest) = value.strip_prefix(prefix) else {
        return false;
    };
    if let Some(rest) = rest.strip_prefix(['_', '-']) {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

pub(super) fn fill_ratio(subpaths: &[Subpath], bbox: BBox) -> f32 {
    let mut inside = 0usize;
    for row in 0..FILL_GRID {
        for column in 0..FILL_GRID {
            let x = bbox.x + (column as f32 + 0.5) / FILL_GRID as f32 * bbox.w;
            let y = bbox.y + (row as f32 + 0.5) / FILL_GRID as f32 * bbox.h;
            if point_in_subpaths(x, y, subpaths) {
                inside += 1;
            }
        }
    }
    inside as f32 / (FILL_GRID * FILL_GRID) as f32
}

fn point_in_subpaths(x: f32, y: f32, subpaths: &[Subpath]) -> bool {
    let mut inside = false;
    for subpath in subpaths {
        let points = &subpath.points;
        if points.len() < 3 {
            continue;
        }
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let (xi, yi) = points[i];
            let (xj, yj) = points[j];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}
