//! The output wrapper `<g>` layers (round-data/R72, `INSTRUCTIONS.md`
//!「svg_grid输出的svg内部结构」): `svg_grid-cellN` wraps a grid cell, with
//! `svg_grid-panelN` for the cell's real input panel and `svg_grid-labelsN` for
//! the `--labels` `<text>`. N is 1-based; cell N follows grid-slot order
//! (spacers occupy a number), panel N counts real panels (spacers skipped), and
//! labels N counts the labels actually produced (`""` entries have no `<text>`).

use crate::dom;

/// True when the subtree carries an svg_grid wrapper: `id="svg_grid-…"` (or the
/// already-namespaced `…-svg_grid-…` form from an earlier composition). The key is
/// the `svg_grid-` prefix on `<g>` ids, per `INSTRUCTIONS.md`.
pub(crate) fn has_svg_grid_groups(root: &dom::Element) -> bool {
    fn is_grid_id(id: &str) -> bool {
        id.starts_with("svg_grid-")
            || id.contains("-svg_grid-panel")
            || id.contains("-svg_grid-cell")
            || id.contains("-svg_grid-labels")
    }
    fn walk(element: &dom::Element) -> bool {
        if element.name == "g" && element.attr("id").is_some_and(is_grid_id) {
            return true;
        }
        element.children.iter().any(|child| match child {
            dom::Node::Element(child) => walk(child),
            dom::Node::Text(_) => false,
        })
    }
    walk(root)
}

/// The output `<svg>` root and white background rect (kept in `lib.rs` before
/// R72; moved here when the wrapper groups were added to stay ≤20000 B/file).
pub(crate) fn output_root(width: f32, height: f32) -> dom::Element {
    use crate::format_number;
    let mut root = dom::Element {
        name: "svg".to_string(),
        attrs: vec![
            ("width".to_string(), format_number(width)),
            ("height".to_string(), format_number(height)),
            (
                "viewBox".to_string(),
                format!("0 0 {} {}", format_number(width), format_number(height)),
            ),
            (
                "xmlns".to_string(),
                "http://www.w3.org/2000/svg".to_string(),
            ),
        ],
        children: Vec::new(),
    };
    root.children.push(dom::Node::Element(dom::Element {
        name: "rect".to_string(),
        attrs: vec![
            ("x".to_string(), "0".to_string()),
            ("y".to_string(), "0".to_string()),
            ("width".to_string(), format_number(width)),
            ("height".to_string(), format_number(height)),
            ("fill".to_string(), "#FFFFFF".to_string()),
            ("stroke".to_string(), "none".to_string()),
        ],
        children: Vec::new(),
    }));
    root
}

/// A product's top-level white background rect, skipped when a whole previous
/// product is reused (the new output already draws its own canvas background).
fn is_background_rect(node: &dom::Node) -> bool {
    matches!(node, dom::Node::Element(element)
        if element.name == "rect"
            && element.attr("fill") == Some("#FFFFFF")
            && element.attr("stroke") == Some("none")
            && element.children.is_empty())
}

pub(crate) fn without_background(children: Vec<dom::Node>) -> Vec<dom::Node> {
    let mut skipped = false;
    children
        .into_iter()
        .filter(|child| {
            if !skipped && is_background_rect(child) {
                skipped = true;
                false
            } else {
                true
            }
        })
        .collect()
}

pub(crate) fn svg_grid_element(id: &str, children: Vec<dom::Node>) -> dom::Element {
    dom::Element {
        name: "g".to_string(),
        attrs: vec![("id".to_string(), id.to_string())],
        children,
    }
}
