//! Structural/geometric prefilter for glyph-outline candidate groups.

use std::collections::{HashMap, HashSet};

use crate::convert::affine::Affine;
use crate::convert::dom::{Element, Node};
use crate::convert::path::{flatten_path, segments, Subpath};

use super::fingerprint::fingerprint;
use super::helpers::{
    contains_text, ends_with_close, fill_ratio, has_dasharray, id_is_text_like, is_colored_fill,
    is_visible_fill, paint, stroke_is_white_or_none, truncate,
};
use super::report::BBox;
use super::{
    HUGE_BBOX_FRACTION, MAX_ASPECT, MAX_PATHS_PER_GROUP, MAX_SUBPATHS_PER_PATH, MIN_ASPECT,
    MIN_POINTS, SOLID_MARKER_RATIO,
};

/// A group that passed the hard gates, before the confidence decision.
pub(super) struct Prefilter {
    pub(super) id: String,
    pub(super) bbox: BBox,
    pub(super) members: usize,
    pub(super) fill: String,
    pub(super) straight: bool,
    pub(super) fingerprint: u64,
    /// The id or duplicate-copy evidence; shape repetition is added later.
    pub(super) strong: bool,
    pub(super) reasons: Vec<&'static str>,
    pub(super) style_medium: bool,
    pub(super) font_size: Option<f32>,
}

pub(super) fn prefilter(group: &Element, canvas: Option<(f32, f32)>) -> Option<Prefilter> {
    if group.name != "g" || contains_text(group) {
        return None;
    }

    let mut paths: Vec<&Element> = Vec::new();
    for child in &group.children {
        match child {
            Node::Element(element) if element.name == "path" => paths.push(element),
            Node::Text(text) if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    if paths.is_empty() || paths.len() > MAX_PATHS_PER_GROUP {
        return None;
    }

    let mut unique_d: Vec<&str> = Vec::new();
    let mut seen_d: HashSet<&str> = HashSet::new();
    let mut bbox: Option<BBox> = None;
    let mut all_subpaths: Vec<Subpath> = Vec::new();
    let mut straight = true;
    let mut visible_fill = false;
    let mut colored_fill = false;
    let mut fill = String::from("#000000");
    let mut fill_from_path = false;

    for path in &paths {
        let d = path.attr("d")?;
        if has_dasharray(path) {
            return None;
        }
        let subpaths = flatten_path(d, 0.02, &Affine::IDENTITY).ok()?;
        if subpaths.is_empty() || subpaths.len() > MAX_SUBPATHS_PER_PATH {
            return None;
        }
        if !subpaths.iter().all(|subpath| subpath.closed) || !ends_with_close(d) {
            return None;
        }
        let points: Vec<(f32, f32)> = subpaths
            .iter()
            .flat_map(|s| s.points.iter().copied())
            .collect();
        if points.len() < MIN_POINTS {
            return None;
        }
        let path_bbox = BBox::from_points(&points)?;
        bbox = Some(match bbox {
            Some(current) => current.union(path_bbox),
            None => path_bbox,
        });

        if seen_d.insert(d) {
            unique_d.push(d);
            all_subpaths.extend(subpaths);
        }

        let path_segments = segments(d).ok()?;
        if path_segments.iter().any(|(command, _)| {
            matches!(
                command,
                b'C' | b'c' | b'S' | b's' | b'Q' | b'q' | b'T' | b't' | b'A' | b'a'
            )
        }) {
            straight = false;
        }

        let path_fill = paint(path, "fill");
        if is_visible_fill(&path_fill) {
            visible_fill = true;
            if !fill_from_path {
                fill = if path_fill.is_empty() {
                    String::from("#000000")
                } else {
                    truncate(&path_fill, 40)
                };
                fill_from_path = true;
            }
        }
        if is_colored_fill(&path_fill) {
            colored_fill = true;
        }
    }

    let bbox = bbox?;
    let aspect = bbox.aspect();
    if !aspect.is_finite() || !(MIN_ASPECT..=MAX_ASPECT).contains(&aspect) {
        return None;
    }

    // A single path painting half the canvas is a region or an image trace, not
    // a label. Multiple paths stay eligible: a label can be several contours.
    if paths.len() == 1 {
        if let Some((canvas_w, canvas_h)) = canvas {
            if bbox.w * bbox.h > HUGE_BBOX_FRACTION * canvas_w * canvas_h {
                return None;
            }
        }
    }

    // A white-only fill is the scatter-marker idiom in the fixtures. Black is
    // accepted (it is the SVG default fill); it just is not medium style evidence.
    if !visible_fill {
        return None;
    }

    let ratio = fill_ratio(&all_subpaths, bbox);
    if ratio > 0.92 {
        return None;
    }
    let unique_contours: usize = all_subpaths.len();
    if unique_contours == 1 && (0.8..=1.25).contains(&aspect) && ratio > SOLID_MARKER_RATIO {
        return None;
    }

    let duplicate = unique_d.len() < paths.len();
    let id_text = id_is_text_like(group);
    let mut reasons = Vec::new();
    if id_text {
        reasons.push("id");
    }
    if duplicate {
        reasons.push("dup-d");
    }
    if straight {
        reasons.push("straight");
    }
    let style_medium = colored_fill && paths.iter().all(|path| stroke_is_white_or_none(path));

    Some(Prefilter {
        id: group
            .attr("id")
            .map(str::to_string)
            .unwrap_or_else(|| "(anonymous)".to_string()),
        bbox,
        members: paths.len(),
        fill,
        straight,
        fingerprint: fingerprint(&unique_d, bbox),
        strong: id_text || duplicate,
        reasons,
        style_medium,
        font_size: None,
    })
}

/// A group that only paints glyphs through `<use xlink:href="#glyph-…">`.
/// The referenced definition is cloned into a synthetic group so the normal
/// geometric/style gates still decide whether it really looks like text.
pub(super) fn prefilter_use(
    group: &Element,
    ids: &HashMap<&str, &Element>,
    canvas: Option<(f32, f32)>,
) -> Option<Prefilter> {
    if group.name != "g" || contains_text(group) {
        return None;
    }
    let mut uses = Vec::new();
    for child in &group.children {
        match child {
            Node::Element(element) if element.name == "use" => uses.push(element),
            Node::Text(text) if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    if uses.is_empty() || uses.len() > MAX_PATHS_PER_GROUP {
        return None;
    }

    let mut children = Vec::new();
    for use_element in uses {
        let href = use_element
            .attr("xlink:href")
            .or_else(|| use_element.attr("href"))?;
        let target = ids.get(href.strip_prefix('#')?)?;
        push_target_paths(target, &mut children)?;
    }

    let synthetic = Element {
        name: "g".to_string(),
        attrs: group.attrs.clone(),
        children,
    };
    let mut prefilter = prefilter(&synthetic, canvas)?;
    prefilter.strong = true;
    prefilter.reasons.push("use-glyph");
    Some(prefilter)
}

fn push_target_paths(target: &Element, out: &mut Vec<Node>) -> Option<()> {
    match target.name.as_str() {
        "path" => {
            out.push(Node::Element(target.clone()));
            Some(())
        }
        "g" => {
            if contains_text(target) {
                return None;
            }
            let before = out.len();
            for child in &target.children {
                match child {
                    Node::Element(element) if element.name == "path" => {
                        out.push(Node::Element(element.clone()));
                    }
                    Node::Text(text) if text.trim().is_empty() => {}
                    _ => return None,
                }
            }
            (out.len() > before).then_some(())
        }
        _ => None,
    }
}
