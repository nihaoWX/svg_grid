//! The output wrapper `<g>` layers (round-data/R72, `INSTRUCTIONS.md`
//!「svg_grid输出的svg内部结构」): `svg_grid-cellN` wraps a grid cell, with
//! `svg_grid-panelN` for the cell's real input panel and `svg_grid-labelsN` for
//! the `--labels` `<text>`. N is 1-based; cell N follows grid-slot order
//! (spacers occupy a number), panel N counts real panels (spacers skipped), and
//! labels N counts the labels actually produced (`""` entries have no `<text>`).
//! R74 tightens N to `[1-9][0-9]*`: leading zeros (`svg_grid-panel01`,
//! `svg_grid-panel0`) are NOT wrapper ids (a `0` is not a 1-based slot number).

use crate::dom;

/// True when the subtree carries an svg_grid wrapper: an anchored
/// `id="svg_grid-(panel|cell|labels)<digits>"`, or the already-namespaced
/// `…-svg_grid-(panel|cell|labels)<digits>` form from an earlier composition
/// (the namespaced form is intentionally accepted: `X-svg_grid-labels3` stays
/// a product, resolved by the last `-svg_grid-` separator via `rsplit_once`).
/// The key is the exact wrapper grammar per `INSTRUCTIONS.md`; an unanchored
/// prefix/substring match would mistake ordinary ids such as `foo-svg_grid-cell`
/// or `svg_grid-decor` for a product and skip wrapping (R73 P3-1).
pub(crate) fn has_svg_grid_groups(root: &dom::Element) -> bool {
    fn is_grid_suffix(rest: &str) -> bool {
        let Some(digits) = rest
            .strip_prefix("panel")
            .or_else(|| rest.strip_prefix("cell"))
            .or_else(|| rest.strip_prefix("labels"))
        else {
            return false;
        };
        // N is 1-based with no leading zero: `[1-9][0-9]*` (R74).
        let mut bytes = digits.bytes();
        matches!(bytes.next(), Some(b'1'..=b'9')) && bytes.all(|byte| byte.is_ascii_digit())
    }

    fn is_grid_id(id: &str) -> bool {
        let plain = id.strip_prefix("svg_grid-").is_some_and(is_grid_suffix);
        let namespaced = id
            .rsplit_once("-svg_grid-")
            .is_some_and(|(_, rest)| is_grid_suffix(rest));
        plain || namespaced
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

#[cfg(test)]
mod tests {
    use super::has_svg_grid_groups;
    use crate::dom;

    fn root(id: &str) -> dom::Element {
        dom::parse(&format!(r#"<svg><g id="{id}"/></svg>"#)).unwrap()
    }

    #[test]
    fn grid_ids_are_exact_wrappers_only() {
        for id in [
            "svg_grid-panel1",
            "svg_grid-cell12",
            "svg_grid-labels1",
            "svg-grid-cell0-svg_grid-panel1",
            "svg-grid-cell0-svg_grid-cell1",
            "x-svg_grid-labels3",
        ] {
            assert!(has_svg_grid_groups(&root(id)), "{id} is a wrapper");
        }
        for id in [
            "foo-svg_grid-cell",
            "my-svg_grid-panel",
            "svg_grid-decor",
            "svg_grid-notes",
            "svg_grid-panel",
            "svg_grid-cellx",
            "svg_grid-cell1-extra",
            "xsvg_grid-panel1",
            "svg-grid-cell0-svg_grid-cellx",
        ] {
            assert!(!has_svg_grid_groups(&root(id)), "{id} is not a wrapper");
        }
    }
}

#[cfg(test)]
mod r74_tests {
    use super::*;
    use crate::dom;

    fn root(id: &str) -> dom::Element {
        dom::parse(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="{id}"><rect width="10" height="10"/></g></svg>"##
        ))
        .unwrap()
    }

    #[test]
    fn leading_zero_grid_ids_are_not_wrappers() {
        // R74: N is `[1-9][0-9]*`; a leading zero or bare `0` is not a 1-based
        // slot number, so it is ordinary input (wrapped + namespaced).
        for id in [
            "svg_grid-panel0",
            "svg_grid-panel01",
            "svg_grid-cell00",
            "svg_grid-cell0",
            "svg_grid-labels0",
            "x-svg_grid-labels03",
            "svg-grid-cell0-svg_grid-panel01",
        ] {
            assert!(!has_svg_grid_groups(&root(id)), "{id} is not a wrapper");
        }
        // Namespaced form (`X-svg_grid-labels3`) stays intentionally accepted by
        // the `rsplit_once("-svg_grid-")` rule; `panel1` is a normal wrapper.
        for id in [
            "svg_grid-panel1",
            "svg_grid-cell10",
            "svg_grid-labels3",
            "x-svg_grid-labels3",
            "X-svg_grid-panel2",
            "svg-grid-cell0-svg_grid-panel1",
        ] {
            assert!(has_svg_grid_groups(&root(id)), "{id} is a wrapper");
        }
    }
}
