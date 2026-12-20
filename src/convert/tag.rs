//! Geometry fixups and tag-protocol insertion.
//!
//! Percentage geometry is made absolute, `<defs>` is left alone, and everything
//! else is tagged with `data-scale` as the composer expects. Legacy
//! `data-panel-box` rects are stripped so no product emits one.

use crate::convert::dom::{Element, Node};
use crate::convert::geom::CanvasBox;
use crate::convert::transform::fmt_num;

/// Turn percentage geometry (e.g. svglite's `<rect width='100%' height='100%'/>`)
/// into absolute values, since the composer parses geometry with `parse_f32`.
///
/// Percentages hidden in a `style="..."` declaration are resolved the same way
/// (the composer would otherwise multiply a `%` length by a scale factor and keep
/// the `%`, e.g. `width: 100%` → `width: 200%`).
pub(crate) fn resolve_percentages(element: &mut Element, canvas: &CanvasBox) {
    // Per the SVG spec a percentage radius (and `stroke-*`) is relative to the
    // normalized diagonal `sqrt((w^2 + h^2) / 2)` — not to the width.
    let diagonal = ((canvas.width_value * canvas.width_value
        + canvas.height_value * canvas.height_value)
        / 2.0)
        .sqrt();
    for (name, value) in element.attrs.iter_mut() {
        if !value.contains('%') {
            continue;
        }
        let Some(axis) = percentage_axis(name, canvas, diagonal) else {
            continue;
        };
        if let Some(number) = value.trim().strip_suffix('%') {
            if let Ok(percent) = number.trim().parse::<f32>() {
                *value = fmt_num(percent / 100.0 * axis);
            }
        }
    }
    if let Some(style) = element.attr("style").map(str::to_string) {
        if let Some(resolved) = resolve_style_percentages(&style, canvas, diagonal) {
            element.set_attr("style", resolved);
        }
    }
    for child in &mut element.children {
        if let Node::Element(child) = child {
            resolve_percentages(child, canvas);
        }
    }
}

/// The canvas axis a percentage of `name` is measured against.
fn percentage_axis(name: &str, canvas: &CanvasBox, diagonal: f32) -> Option<f32> {
    match name {
        "x" | "cx" | "x1" | "x2" | "width" => Some(canvas.width_value),
        "y" | "cy" | "y1" | "y2" | "height" => Some(canvas.height_value),
        "r" | "stroke-width" | "stroke-dasharray" | "stroke-dashoffset" => Some(diagonal),
        _ => None,
    }
}

/// Resolve `%` length tokens inside a `style="..."` value, preserving the rest of
/// the declaration list (order, spacing, unrelated declarations) verbatim.
fn resolve_style_percentages(style: &str, canvas: &CanvasBox, diagonal: f32) -> Option<String> {
    let mut out = String::with_capacity(style.len() + 8);
    let mut changed = false;
    let mut rest = style;
    loop {
        let (declaration, remainder) = match rest.split_once(';') {
            Some((declaration, remainder)) => (declaration, Some(remainder)),
            None => (rest, None),
        };
        let rewritten = declaration.split_once(':').and_then(|(name, value)| {
            let axis = percentage_axis(name.trim(), canvas, diagonal)?;
            let value = resolve_percent_tokens(value, axis)?;
            Some(format!("{name}:{value}"))
        });
        match rewritten {
            Some(rewritten) => {
                out.push_str(&rewritten);
                changed = true;
            }
            None => out.push_str(declaration),
        }
        match remainder {
            Some(remainder) => {
                out.push(';');
                rest = remainder;
            }
            None => break,
        }
    }
    if changed {
        Some(out)
    } else {
        None
    }
}

/// Replace every `N%` token in a declaration value with `N/100 * axis`, keeping
/// the separators and any non-percentage token untouched.
fn resolve_percent_tokens(value: &str, axis: f32) -> Option<String> {
    let mut out = String::with_capacity(value.len() + 8);
    let mut changed = false;
    let mut rest = value;
    while !rest.is_empty() {
        let separator_len = rest
            .find(|ch: char| !(ch.is_whitespace() || ch == ','))
            .unwrap_or(rest.len());
        out.push_str(&rest[..separator_len]);
        rest = &rest[separator_len..];
        if rest.is_empty() {
            break;
        }
        let token_len = rest
            .find(|ch: char| ch.is_whitespace() || ch == ',')
            .unwrap_or(rest.len());
        let token = &rest[..token_len];
        match token.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
            Some(percent) => {
                out.push_str(&fmt_num(percent / 100.0 * axis));
                changed = true;
            }
            None => out.push_str(token),
        }
        rest = &rest[token_len..];
    }
    if changed {
        Some(out)
    } else {
        None
    }
}

pub(crate) fn count_panel_boxes(element: &Element) -> usize {
    let mut count = if element.name == "rect" && element.attr("data-panel-box") == Some("main") {
        1
    } else {
        0
    };
    for child in &element.children {
        if let Node::Element(child) = child {
            count += count_panel_boxes(child);
        }
    }
    count
}

/// True when the tree already carries a `data-scale` grouping (the second half
/// of the tag protocol).
pub(crate) fn has_data_scale(element: &Element) -> bool {
    element.attr("data-scale").is_some()
        || element
            .children
            .iter()
            .any(|child| matches!(child, Node::Element(child) if has_data_scale(child)))
}

/// True when the document is a composed product: it carries at least one
/// `data-svg-grid-cell` wrapper. Composed outputs never contain a panel box and
/// must not be converted (or auto-converted) a second time.
pub(crate) fn has_grid_cells(element: &Element) -> bool {
    element.attr("data-svg-grid-cell").is_some()
        || element
            .children
            .iter()
            .any(|child| matches!(child, Node::Element(child) if has_grid_cells(child)))
}

/// True when the document is a converted conversion product: the root has no
/// protocol marker and exactly one element child, a `<g data-scale="...">`.
/// The canonical new product uses `data-scale="xy"`; a legacy product whose
/// panel box was stripped may keep its single root `position`/`none` group and
/// must still be idempotent. A raw dialect SVG (external source, no
/// `data-scale`) is not a conversion product, even when its root has a single
/// `<g class="svglite">` child.
pub(crate) fn is_card_product(root: &Element) -> bool {
    let mut elements = root
        .children
        .iter()
        .filter(|child| matches!(child, Node::Element(_)));
    let first = elements.next();
    let only_one = elements.next().is_none();
    only_one
        && matches!(first, Some(Node::Element(element))
            if element.name == "g" && element.attr("data-scale").is_some())
}

/// Remove every legacy `<rect data-panel-box="main">` from the tree. Returns the
/// number of removed rects. The panel box is an input compatibility shim only:
/// conversion and composition products never carry one.
pub(crate) fn strip_panel_boxes(element: &mut Element) -> usize {
    let mut removed = 0;
    let mut kept = Vec::with_capacity(element.children.len());
    for child in std::mem::take(&mut element.children) {
        match child {
            Node::Element(mut child) => {
                if child.name == "rect" && child.attr("data-panel-box") == Some("main") {
                    removed += 1;
                } else {
                    removed += strip_panel_boxes(&mut child);
                    kept.push(Node::Element(child));
                }
            }
            other => kept.push(other),
        }
    }
    element.children = kept;
    removed
}

/// Wrap every `<text>`/`<circle>` in an in-place `data-scale="position"` group.
/// Nodes nested in `<defs>` (e.g. a `<clipPath>`) are left alone so they inherit
/// the outer `xy` policy together with the geometry they clip.
pub(crate) fn wrap_text_circles(element: &mut Element, in_position: bool, stats: &mut Stats) {
    let mut out = Vec::with_capacity(element.children.len());
    for node in std::mem::take(&mut element.children) {
        let Node::Element(mut child) = node else {
            out.push(node);
            continue;
        };

        if child.name == "defs" {
            out.push(Node::Element(child));
        } else if child.name == "g" && child.attr("data-scale") == Some("position") {
            wrap_text_circles(&mut child, true, stats);
            out.push(Node::Element(child));
        } else if matches!(child.name.as_str(), "text" | "circle") && !in_position {
            if child.name == "text" {
                stats.texts += 1;
            } else {
                stats.circles += 1;
            }
            let group = Element {
                name: "g".to_string(),
                attrs: vec![("data-scale".to_string(), "position".to_string())],
                children: vec![Node::Element(child)],
            };
            out.push(Node::Element(group));
        } else {
            wrap_text_circles(&mut child, in_position, stats);
            out.push(Node::Element(child));
        }
    }
    element.children = out;
}

/// Put every child of the root into a single `data-scale="xy"` group so both the
/// geometry and the `<clipPath>` rectangles receive the same policy. Legacy
/// panel boxes are stripped before this runs (and are never re-inserted).
pub(crate) fn wrap_root_content_in_xy(root: &mut Element) {
    let rest: Vec<Node> = std::mem::take(&mut root.children);
    let already_wrapped = {
        let elements: Vec<&Node> = rest
            .iter()
            .filter(|node| matches!(node, Node::Element(_)))
            .collect();
        elements.len() == 1
            && matches!(elements[0], Node::Element(element)
                if element.name == "g" && element.attr("data-scale") == Some("xy"))
    };

    let wrapped = if already_wrapped {
        rest
    } else {
        vec![Node::Element(Element {
            name: "g".to_string(),
            attrs: vec![("data-scale".to_string(), "xy".to_string())],
            children: rest,
        })]
    };

    root.children.clear();
    root.children.extend(wrapped);
}

#[derive(Default)]
pub(crate) struct Stats {
    pub(crate) texts: usize,
    pub(crate) circles: usize,
}

pub(crate) fn count_primitives(root: &Element) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    walk_count(root, &mut counts);
    counts
}

fn walk_count(element: &Element, counts: &mut Vec<(String, usize)>) {
    if matches!(
        element.name.as_str(),
        "text" | "circle" | "rect" | "line" | "polyline" | "polygon" | "path" | "use"
    ) {
        if let Some(entry) = counts.iter_mut().find(|(name, _)| name == &element.name) {
            entry.1 += 1;
        } else {
            counts.push((element.name.clone(), 1));
        }
    }
    for child in &element.children {
        if let Node::Element(child) = child {
            walk_count(child, counts);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::convert::test_support::converted;

    #[test]
    fn clip_rect_inside_defs_is_allowed() {
        let source = r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<defs><clipPath id='c'><rect x='1' y='1' width='10' height='10'/></clipPath></defs>
<circle cx='1' cy='1' r='1'/></svg>"#;
        let done = converted(source);
        assert!(done.svg.contains("<clipPath"));
        assert!(done
            .svg
            .contains("<rect x=\"1\" y=\"1\" width=\"10\" height=\"10\"/>"));
    }

    #[test]
    fn primitive_report_counts_flattened_paths() {
        // The `shapes` stage now emits one flattened `<path>` for a fill region
        // with three or more subpaths; `--report` must count it, not report only
        // the polygons around it.
        let done = converted(
            r#"<svg width='100' height='100' viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg'>
<path d='M 0 0 L 60 0 L 60 40 L 0 40 Z M 10 10 L 30 10 L 30 30 L 10 30 Z M 40 10 L 50 10 L 50 30 L 40 30 Z' fill='#123456'/></svg>"#,
        );
        assert!(done.svg.contains("<path"), "{}", done.svg);
        let count = |name: &str| {
            done.report
                .primitives
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, count)| *count)
                .unwrap_or(0)
        };
        assert_eq!(count("path"), 1, "{:?}", done.report.primitives);
        assert_eq!(count("polygon"), 0, "{:?}", done.report.primitives);
    }

    #[test]
    fn style_percentages_use_the_same_axes_as_attributes() {
        // width 100 / height 80 → normalized diagonal sqrt(8200) = 90.5539.
        let done = converted(
            r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<circle cx='50%' cy='25%' r='10%' style='stroke-width: 10%; stroke: #000000'/></svg>"#,
        );
        assert!(done.svg.contains(r#"cx="50""#), "{}", done.svg);
        assert!(done.svg.contains(r#"cy="20""#), "{}", done.svg);
        assert!(done.svg.contains(r#"r="9.055""#), "{}", done.svg);
        assert!(
            done.svg.contains(r#"stroke-width: 9.055"#),
            "the style stroke-width percent must use the diagonal: {}",
            done.svg
        );
        assert!(
            !done.svg.contains('%'),
            "no percent may remain: {}",
            done.svg
        );
    }

    #[test]
    fn percentage_radius_uses_normalized_diagonal() {
        // sqrt((100^2 + 80^2) / 2) = sqrt(8200) = 90.5539 → 10% = 9.055
        let done = converted(
            r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<circle cx='50' cy='40' r='10%'/></svg>"#,
        );
        assert!(
            done.svg.contains(r#"r="9.055""#),
            "expected normalized-diagonal radius, got: {}",
            done.svg
        );
    }
}
