use crate::dom::{Element, Node};
use crate::error::{Result, SvgGridError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub fn parse_f32(value: &str, attr: &str) -> Result<f32> {
    value.parse::<f32>().map_err(|_| {
        SvgGridError::InvalidInput(format!("invalid numeric SVG attribute {attr}={value:?}"))
    })
}

/// The legacy panel box when the document has one, `None` when it does not.
/// R68: products never emit a panel box; this is only the compatibility lookup
/// for hand-authored legacy input.
pub(crate) fn find_panel_box_opt(root: &Element) -> Result<Option<Rect>> {
    find_panel_box_element(root)
}

/// True when the document is a composed product (carries any
/// `data-svg-grid-cell` wrapper). R68: composed products never contain a
/// panel box and must not be auto-converted a second time.
pub(crate) fn has_grid_cells(root: &Element) -> bool {
    fn walk(element: &Element) -> bool {
        element.attr("data-svg-grid-cell").is_some()
            || element.children.iter().any(|child| match child {
                Node::Element(child) => walk(child),
                _ => false,
            })
    }
    walk(root)
}

/// True when any element in the tree carries a `data-scale` attribute: the
/// protocol is in use, so plot-grid applies its transforms directly instead of
/// treating the input as a raw external dialect SVG.
pub(crate) fn has_data_scale(root: &Element) -> bool {
    fn walk(element: &Element) -> bool {
        element.attr("data-scale").is_some()
            || element.children.iter().any(|child| match child {
                Node::Element(child) => walk(child),
                _ => false,
            })
    }
    walk(root)
}

/// True when the root has exactly one element child and it is
/// `<g data-scale="...">` (a converted panel product; no panel box needed).
/// A canonical conversion product uses `data-scale="xy"`; a legacy product
/// whose panel box was stripped may keep its single root `position`/`none`
/// group, and is still a complete product (re-running must not re-convert it).
pub(crate) fn is_card_product(root: &Element) -> bool {
    let mut elements = root.children.iter().filter_map(|child| match child {
        Node::Element(child) => Some(child),
        _ => None,
    });
    let first = elements.next();
    elements.next().is_none()
        && matches!(first, Some(element)
            if element.name == "g" && element.attr("data-scale").is_some())
}

/// Remove every legacy `<rect data-panel-box="main">` from a main-DOM tree.
pub(crate) fn strip_panel_boxes(root: &mut Element) {
    fn walk(element: &mut Element) {
        let mut kept = Vec::with_capacity(element.children.len());
        for child in std::mem::take(&mut element.children) {
            match child {
                Node::Element(mut child) => {
                    if child.name == "rect" && child.attr("data-panel-box") == Some("main") {
                        continue;
                    }
                    walk(&mut child);
                    kept.push(Node::Element(child));
                }
                other => kept.push(other),
            }
        }
        element.children = kept;
    }
    walk(root);
}

/// The panel geometry the composer uses: the legacy `data-panel-box="main"`
/// rect when the input has one, otherwise the canvas box
/// ([`find_canvas_box`]: `viewBox` first, else root width/height).
///
/// R68: conversion and composition products no longer emit a panel box. The
/// canvas box is the fallback for inputs without one (verified: in every
/// historical file with a panel box, the box equals the canvas or its cell).
pub fn find_panel_or_canvas_box(root: &Element) -> Result<Rect> {
    match find_panel_box_opt(root)? {
        Some(panel) => Ok(panel),
        None => find_canvas_box(root),
    }
}

pub fn find_canvas_box(root: &Element) -> Result<Rect> {
    if let Some(view_box) = root.attr("viewBox") {
        let values: Vec<_> = view_box.split_whitespace().collect();
        if values.len() == 4 {
            return Ok(Rect {
                x: parse_f32(values[0], "viewBox.x")?,
                y: parse_f32(values[1], "viewBox.y")?,
                width: parse_f32(values[2], "viewBox.width")?,
                height: parse_f32(values[3], "viewBox.height")?,
            });
        }
    }

    Ok(Rect {
        x: 0.0,
        y: 0.0,
        width: parse_f32(root.attr("width").unwrap_or("0"), "width")?,
        height: parse_f32(root.attr("height").unwrap_or("0"), "height")?,
    })
}

/// The layout scale of one panel: `sx = cell.width / canvas.width`,
/// `sy = cell.height / canvas.height`.
///
/// The **single** definition of that ratio — [`scale_panel_to_cell`] applies it, W1
/// reports it and `plot-grid --plan` prints it, so "what the plan says" and "what the
/// figure does" cannot drift apart.
pub fn cell_scale(cell: Rect, canvas: Rect) -> Result<(f32, f32)> {
    if canvas.width <= 0.0 || canvas.height <= 0.0 {
        return Err(SvgGridError::InvalidInput(
            "input SVG canvas must have positive width and height".to_string(),
        ));
    }
    Ok((cell.width / canvas.width, cell.height / canvas.height))
}

pub fn scale_panel_to_cell(panel: Rect, canvas: Rect, cell: Rect) -> Result<Rect> {
    let (sx, sy) = cell_scale(cell, canvas)?;
    Ok(Rect {
        x: cell.x + (panel.x - canvas.x) * sx,
        y: cell.y + (panel.y - canvas.y) * sy,
        width: panel.width * sx,
        height: panel.height * sy,
    })
}

fn find_panel_box_element(element: &Element) -> Result<Option<Rect>> {
    if element.name == "rect" && element.attr("data-panel-box") == Some("main") {
        return Ok(Some(Rect {
            x: parse_f32(element.attr("x").unwrap_or("0"), "x")?,
            y: parse_f32(element.attr("y").unwrap_or("0"), "y")?,
            width: parse_f32(element.attr("width").unwrap_or("0"), "width")?,
            height: parse_f32(element.attr("height").unwrap_or("0"), "height")?,
        }));
    }

    for child in &element.children {
        if let Node::Element(child) = child {
            if let Some(rect) = find_panel_box_element(child)? {
                return Ok(Some(rect));
            }
        }
    }

    Ok(None)
}
