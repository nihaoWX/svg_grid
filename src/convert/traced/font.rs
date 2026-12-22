//! Optional font-size corroboration from a reference `<text>` and the system
//! font database.

use crate::convert::dom::{Element, Node};

use super::helpers::declaration;
use super::{FONT_SIZES, REFERENCE_SIZE_TOLERANCE, STANDARD_SIZE_TOLERANCE};

pub(super) fn nearest_standard_size(value: f32) -> Option<f32> {
    FONT_SIZES.iter().copied().min_by(|a, b| {
        (value - *a)
            .abs()
            .partial_cmp(&(value - *b).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

pub(super) fn near_standard_size(value: f32) -> bool {
    nearest_standard_size(value).is_some_and(|size| (value - size).abs() <= STANDARD_SIZE_TOLERANCE)
}

pub(super) fn near_reference_size(value: f32, reference: f32) -> bool {
    reference > 0.0 && (value - reference).abs() <= REFERENCE_SIZE_TOLERANCE * reference
}

pub(super) struct FontHint {
    pub(super) family: String,
    pub(super) size: f32,
}

pub(super) fn find_font_hint(root: &Element) -> Option<FontHint> {
    let text = find_text(root)?;
    let style = text.attr("style").unwrap_or("");
    let family = text_family(text, style)?;
    let size = text_font_size(text, style)?;
    Some(FontHint { family, size })
}

fn find_text(element: &Element) -> Option<&Element> {
    if element.name == "text" {
        return Some(element);
    }
    for child in &element.children {
        if let Node::Element(element) = child {
            if let Some(found) = find_text(element) {
                return Some(found);
            }
        }
    }
    None
}

fn text_family(text: &Element, style: &str) -> Option<String> {
    let raw = declaration(style, "font-family")
        .map(str::to_string)
        .or_else(|| text.attr("font-family").map(str::to_string))?;
    for family in raw.split(',') {
        let family = family.trim().trim_matches(['\'', '"']).trim();
        if family.is_empty() || is_generic_family(family) {
            continue;
        }
        return Some(family.to_string());
    }
    None
}

fn is_generic_family(family: &str) -> bool {
    matches!(
        family.to_ascii_lowercase().as_str(),
        "serif"
            | "sans-serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-serif"
            | "ui-sans-serif"
            | "ui-monospace"
            | "ui-rounded"
            | "inherit"
            | "initial"
            | "unset"
            | "auto"
    )
}

fn text_font_size(text: &Element, style: &str) -> Option<f32> {
    let raw = declaration(style, "font-size")
        .map(str::to_string)
        .or_else(|| text.attr("font-size").map(str::to_string))?;
    let raw = raw.trim().to_ascii_lowercase();
    let number: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    let value = number.parse::<f32>().ok()?;
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    if raw.ends_with("pt") {
        Some(value * 4.0 / 3.0)
    } else if raw.ends_with("pc") {
        Some(value * 16.0)
    } else {
        Some(value)
    }
}

pub(super) fn face_cap_ratio(family: &str) -> Option<f32> {
    let database = system_database();
    let query = fontdb::Query {
        families: &[fontdb::Family::Name(family)],
        weight: fontdb::Weight::NORMAL,
        stretch: fontdb::Stretch::Normal,
        style: fontdb::Style::Normal,
    };
    let id = database.query(&query)?;
    database
        .with_face_data(id, |data, face_index| {
            let face = ttf_parser::Face::parse(data, face_index).ok()?;
            let units = f32::from(face.units_per_em());
            if units <= 0.0 {
                return None;
            }
            let cap = face
                .capital_height()
                .filter(|height| *height > 0)
                .map(f32::from)
                .or_else(|| {
                    let glyph = face.glyph_index('H')?;
                    let bounds = face.glyph_bounding_box(glyph)?;
                    Some(f32::from(bounds.y_max - bounds.y_min))
                })?;
            let ratio = cap / units;
            (0.4..=1.2).contains(&ratio).then_some(ratio)
        })
        .flatten()
}

fn system_database() -> &'static fontdb::Database {
    static DATABASE: std::sync::OnceLock<fontdb::Database> = std::sync::OnceLock::new();
    DATABASE.get_or_init(|| {
        let mut database = fontdb::Database::new();
        for directory in system_font_dirs() {
            database.load_fonts_dir(directory);
        }
        database
    })
}

fn system_font_dirs() -> Vec<std::path::PathBuf> {
    let mut directories = vec![
        std::path::PathBuf::from("/usr/share/fonts"),
        std::path::PathBuf::from("/usr/local/share/fonts"),
        std::path::PathBuf::from("/System/Library/Fonts"),
        std::path::PathBuf::from("/Library/Fonts"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        directories.push(std::path::PathBuf::from(&home).join(".fonts"));
        directories.push(std::path::PathBuf::from(&home).join(".local/share/fonts"));
    }
    if let Ok(windows) = std::env::var("WINDIR") {
        directories.push(std::path::PathBuf::from(windows).join("Fonts"));
    }
    directories
}
