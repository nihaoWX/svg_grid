//! Text lengths that follow the panel: `font-size` and `textLength` on `<text>`
//! and `<tspan>` (both the presentation attribute and an inline `style="..."`).
//!
//! R71 contract (`ARCHITECTURE/tag-protocol.md`): a `<text>`/`<tspan>` scales with
//! the panel under every policy that rescales geometry:
//!
//! | policy | text factor |
//! |---|---|
//! | `xy` / `position` | geometric mean `sqrt(sx*sy)` (like `stroke-width` under `xy`) |
//! | `x` | `sx` |
//! | `y` | `sy` |
//! | `none` | no scaling (translate only) |
//!
//! `Position` is handled here on its own (not via `length_scale_factor`, where it
//! means "no size changes"): `convert` wraps every `<text>` in
//! `data-scale="position"`, and those letters must still scale with the cell or a
//! resized panel's legend overflows its box. `circle r`, `stroke-width` and the
//! other point lengths keep their old `position`/`none` behaviour.
//!
//! A length suffix is preserved verbatim. Only absolute units (bare, `px`, `pt`,
//! `pc`, `cm`, `mm`, `in`) are multiplied (R72; e.g. `12pt` → `24pt`), while
//! relative units (`em`, `%`, `ex`, `rem`, …) are already relative to the
//! parent/initial font size, so multiplying them would double-scale (they are left
//! verbatim, and so are unparseable values — old lenient behaviour, never a new
//! hard error). A non-finite number is left verbatim and reported as W7.

use crate::dom::{Element, Node};
use crate::geom::Rect;
use crate::style::{is_absolute_font_unit, scale_font_length_report, scan_font_length_report};
use crate::warnings::Passthroughs;

use super::lengths::{note_non_finite, note_overflow, scaled_finite};
use super::ScalePolicy;

/// The factor applied to `<text>`/`<tspan>` `font-size`/`textLength`.
///
/// Kept separate from `length_scale_factor` because `Position` scales text here
/// (geometric mean) while it leaves `stroke-width`/`r` unchanged there.
pub(super) fn text_scale_factor(policy: ScalePolicy, source: Rect, target: Rect) -> Option<f32> {
    let sx = if source.width.abs() < f32::EPSILON {
        1.0
    } else {
        target.width / source.width
    };
    let sy = if source.height.abs() < f32::EPSILON {
        1.0
    } else {
        target.height / source.height
    };
    let (ax, ay) = (sx.abs(), sy.abs());
    match policy {
        ScalePolicy::Xy | ScalePolicy::Scale | ScalePolicy::Position => Some((ax * ay).sqrt()),
        ScalePolicy::X | ScalePolicy::ScaleX => Some(ax),
        ScalePolicy::Y | ScalePolicy::ScaleY => Some(ay),
        ScalePolicy::None => None,
    }
}

/// Scale `font-size` and `textLength` on `element` (attribute and inline
/// `style="font-size: …"`). Called for every `<text>`/`<tspan>`, including
/// definition bodies; the element's resolved policy decides the factor.
pub(super) fn rewrite_text_lengths(
    element: &mut Element,
    policy: ScalePolicy,
    source: Rect,
    target: Rect,
    index: usize,
    passthroughs: &mut Passthroughs,
) {
    let factor = text_scale_factor(policy, source, target);
    for attr in ["font-size", "textLength"] {
        rewrite_text_attr(element, attr, factor, index, passthroughs);
    }
    rewrite_style_font_size(element, factor, index, passthroughs);
}

/// Scale an inherited `font-size` on a non-text element (typically `<g
/// font-size="…">`, R72): the attribute and an inline `style="font-size: …"`.
/// Child `<text>`/`<tspan>` without their own `font-size` inherit the scaled
/// value, which is what keeps `scale(2)` of a `<g font-size="12">` label matching
/// the panel (d1render diff 0). An element's own font-size on `<text>`/`<tspan>`
/// is still handled by `rewrite_text_lengths`, so this helper is called only for
/// other elements and never doubles it.
pub(super) fn rewrite_inherited_font_size(
    element: &mut Element,
    policy: ScalePolicy,
    source: Rect,
    target: Rect,
    index: usize,
    passthroughs: &mut Passthroughs,
) {
    let factor = text_scale_factor(policy, source, target);
    rewrite_text_attr(element, "font-size", factor, index, passthroughs);
    rewrite_style_font_size(element, factor, index, passthroughs);
}

fn rewrite_style_font_size(
    element: &mut Element,
    factor: Option<f32>,
    index: usize,
    passthroughs: &mut Passthroughs,
) {
    if let Some(style) = element.attr("style").map(str::to_string) {
        let (scaled, kept) = match factor {
            Some(factor) => scale_font_length_report(&style, "font-size", factor),
            None => (None, scan_font_length_report(&style, "font-size")),
        };
        if let Some(scaled) = scaled {
            element.set_attr("style", scaled);
        }
        for token in kept {
            passthroughs.record(
                index,
                &element.name,
                "font-size",
                format!("style token {token:?} kept verbatim: not finite"),
            );
        }
    }
}

/// Split a length into its numeric prefix and verbatim suffix: `"12"` → `(2, 12,
/// "")`, `"50px"` → `(2, 50, "px")`. Returns `None` for a token with no numeric
/// prefix (kept verbatim, never a hard error — panel text was never validated).
fn split_length(value: &str) -> Option<(usize, f32)> {
    match value.parse::<f32>() {
        Ok(number) => Some((value.len(), number)),
        Err(_) => {
            let mut best = None;
            for (index, _) in value.char_indices() {
                if index == 0 {
                    continue;
                }
                if let Ok(number) = value[..index].parse::<f32>() {
                    best = Some((index, number));
                }
            }
            best
        }
    }
}

/// Only an absolute unit is multiplied (bare, `px`, `pt`, `pc`, `cm`, `mm`, `in`;
/// R72). Every other suffix is left alone: `em`/`%`/`rem` are relative to the
/// parent font size, and an unknown unit is safer verbatim than guessed at.
fn is_absolute_text_unit(suffix: &str) -> bool {
    is_absolute_font_unit(suffix)
}

fn rewrite_text_attr(
    element: &mut Element,
    attr: &str,
    factor: Option<f32>,
    index: usize,
    passthroughs: &mut Passthroughs,
) {
    let Some(raw) = element.attr(attr).map(str::to_string) else {
        return;
    };
    let Some((number_end, value)) = split_length(&raw) else {
        return;
    };
    let suffix = &raw[number_end..];
    if !value.is_finite() {
        if is_absolute_text_unit(suffix) {
            note_non_finite(passthroughs, index, element, attr, &raw, value);
        }
        return;
    }
    if !is_absolute_text_unit(suffix) {
        return;
    }
    match factor {
        Some(factor) => {
            if let Some(scaled) = scaled_finite(value, factor) {
                element.set_attr(attr, format!("{}{}", crate::format_number(scaled), suffix));
            } else {
                note_overflow(passthroughs, index, element, attr, &raw, factor);
            }
        }
        None => {
            // `none` leaves the length verbatim; a non-finite one already
            // returned above, matching the lenient rule of the other lengths.
        }
    }
}

/// Scan a definition body the walk leaves **verbatim** (a viewBox pattern/marker,
/// an objectBoundingBox mask/clipPath, a user-space body under position/none, …)
/// for non-finite `font-size`/`textLength` values and record W7 (R75 P2-2).
///
/// The values are only scanned — never rewritten — so the output bytes stay
/// identical. A body the walk descends into already runs the normal text pass;
/// this helper exists for the branches that return before that descent.
pub(super) fn scan_verbatim_body_text(
    element: &mut Element,
    index: usize,
    passthroughs: &mut Passthroughs,
) {
    if !matches!(element.name.as_str(), "text" | "tspan") {
        rewrite_text_attr(element, "font-size", None, index, passthroughs);
        rewrite_style_font_size(element, None, index, passthroughs);
    }
    for node in &mut element.children {
        let Node::Element(child) = node else {
            continue;
        };
        if matches!(child.name.as_str(), "text" | "tspan") {
            for attr in ["font-size", "textLength"] {
                rewrite_text_attr(child, attr, None, index, passthroughs);
            }
            rewrite_style_font_size(child, None, index, passthroughs);
        } else {
            rewrite_text_attr(child, "font-size", None, index, passthroughs);
            rewrite_style_font_size(child, None, index, passthroughs);
        }
        scan_verbatim_body_text(child, index, passthroughs);
    }
}

#[cfg(test)]
#[path = "tests_r71.rs"]
mod tests;
