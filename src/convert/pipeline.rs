//! Top-level conversion orchestration.

use crate::convert::dom::{parse, serialize};
use crate::convert::error::ConvertError;
use crate::convert::geom::canvas_box;
use crate::convert::options::{Conversion, Converted, Report};
use crate::convert::scan::scan;
use crate::convert::self_check::self_check;
use crate::convert::stroke;
use crate::convert::tag::{
    count_panel_boxes, count_primitives, has_data_scale, has_grid_cells, is_card_product,
    resolve_percentages, strip_panel_boxes, wrap_root_content_in_xy, wrap_text_circles, Stats,
};
use crate::convert::translate::translate_dialect;
use crate::convert::units::{strip_px_lengths, viewport_allows_px};
use crate::convert::warnings::collect_warnings;

/// Convert one SVG document. Pure: no I/O, nothing written.
///
/// The order is deliberate: **validate first, then decide idempotency, then
/// convert** — the "already converted" shortcut must never skip validation.
pub fn convert(source: &str, force: bool) -> Result<Conversion, ConvertError> {
    let mut root = parse(source)?;

    // 1. Validate the root element and the canvas box (never short-circuited).
    let canvas = match canvas_box(&root) {
        Ok(canvas) => canvas,
        Err(findings) => return Ok(Conversion::Incompatible(findings)),
    };

    // Decide `px` acceptance from the *original* root, before `resolve_percentages`
    // rewrites a `100%` width into its absolute value: an absolute width that then
    // matches the `viewBox` would look like a 1:1 viewport and the unit would be
    // stripped with the wrong scale.
    let px_is_user_unit = viewport_allows_px(&root);
    resolve_percentages(&mut root, &canvas);
    if px_is_user_unit {
        // 2. Adapt `px` lengths into plain user units (RDKit's
        // `width='300px' viewBox='0 0 300 200'`). A non-1:1 viewport keeps its
        // unit-bearing lengths and fails the scan below, as before.
        strip_px_lengths(&mut root);
    }

    // 3. Full fail-closed scan of the whole tree.
    let findings = scan(&root);
    if !findings.is_empty() {
        return Ok(Conversion::Incompatible(findings));
    }

    // 4. Idempotency and fail-closed half-product detection.
    //
    // The product marker no longer involves the panel box: a conversion product
    // has a single root `<g data-scale="xy">` child and no panel box; a composed
    // product carries `data-svg-grid-cell` wrappers and no panel box. A legacy
    // product with a `data-panel-box="main"` rect is accepted as compatible input
    // and canonicalized (the box is stripped) rather than copied verbatim; a
    // legacy box without any `data-scale` grouping is still a half-finished
    // product and requires `--force`.
    let boxes = count_panel_boxes(&root);
    let has_scale = has_data_scale(&root);
    let composed = has_grid_cells(&root);
    if !force && composed {
        // A composed figure (`data-svg-grid-cell` wrappers) is never re-converted:
        // that would wrap the whole grid in another `data-scale="xy"` layer and
        // scale it twice. A legacy composite that still carries panel boxes is
        // canonicalized (boxes stripped).
        let svg = if boxes > 0 {
            strip_panel_boxes(&mut root);
            Some(serialize(&root))
        } else {
            None
        };
        return Ok(Conversion::AlreadyConverted {
            canvas: canvas.as_string(),
            svg,
        });
    }
    if !force && is_card_product(&root) {
        // Complete conversion product: a single root `<g data-scale="xy">` with
        // no panel box → already converted, copied verbatim.
        return Ok(Conversion::AlreadyConverted {
            canvas: canvas.as_string(),
            svg: None,
        });
    }
    if !force && boxes >= 1 {
        // Legacy product compatibility: a single `<rect data-panel-box="main">`
        // plus any `data-scale` grouping was the pre-R68 complete-product shape
        // and is accepted as already converted; the box is stripped from the
        // output, never copied verbatim.
        if boxes == 1 && has_scale {
            strip_panel_boxes(&mut root);
            // A legacy product can have several root children (the old composer
            // wrapped them in `data-scale="xy"`; a hand-authored one need not).
            // Keep a single root `<g data-scale="...">` as is so its re-run is
            // idempotent; wrap other shapes in one `xy` group (same as --force).
            if !is_card_product(&root) {
                wrap_root_content_in_xy(&mut root);
            }
            return Ok(Conversion::AlreadyConverted {
                canvas: canvas.as_string(),
                svg: Some(serialize(&root)),
            });
        }
        let detail = if has_scale {
            format!(
                "input contains {boxes} legacy `data-panel-box=\"main\"` rect(s) but a complete \
                 conversion product must have exactly one; re-run with --force to rebuild it \
                 (the panel box is stripped from the output)"
            )
        } else {
            format!(
                "input contains {boxes} legacy `data-panel-box=\"main\"` rect(s) but no `data-scale` \
                 grouping, so it is a half-finished conversion; re-run with --force to complete it \
                 (the panel box is stripped from the output)"
            )
        };
        return Err(ConvertError::Incomplete(detail));
    }
    if !force && has_scale {
        return Err(ConvertError::Incomplete(
            "input contains a `data-scale` attribute but is not a complete conversion product \
             (expected a single root `<g data-scale=\"xy\">`); refusing to re-scale it; re-run \
             with --force to rebuild it"
                .to_string(),
        ));
    }

    // 5. Convert: translate the matplotlib dialect into the composer's
    // vocabulary (affine baking, path flattening, use expansion, image baking).
    // `translate_dialect` also normalizes the remaining (svglite) text
    // transforms, in the order that lets a translate-rotate text under a
    // translated ancestor be baked exactly.
    let warnings = collect_warnings(&root);
    translate_dialect(&mut root)?;
    // Give every stroked primitive an explicit `stroke-width` so the composer can
    // rescale it; a shape relying on the SVG default would stay a hairline.
    stroke::materialize_stroke_width(&mut root);

    // Legacy `data-panel-box="main"` rects are compatibility input only: they are
    // never emitted in a conversion product.
    strip_panel_boxes(&mut root);

    let mut stats = Stats::default();
    wrap_text_circles(&mut root, false, &mut stats);
    wrap_root_content_in_xy(&mut root);

    self_check(&root)?;

    let svg = serialize(&root);
    let report = Report {
        canvas: canvas.as_string(),
        texts: stats.texts,
        circles: stats.circles,
        primitives: count_primitives(&root),
    };

    Ok(Conversion::Converted(Box::new(Converted {
        svg,
        report,
        warnings,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::dom::parse;
    use crate::convert::options::Conversion;
    use crate::convert::self_check::self_check;
    use crate::convert::test_support::{convert_with, converted, incompatible, SVGLITE};

    #[test]
    fn svglite_fixture_converts_and_is_tagged() {
        let done = converted(SVGLITE);

        // No panel box is emitted; the canvas box stays on the root.
        assert!(!done.svg.contains("data-panel-box"));
        assert!(done.svg.contains(r#"width="288" height="216""#));

        // Geometry group uses xy; text/circle are wrapped in place with position.
        assert!(done.svg.contains(r#"<g data-scale="xy">"#));
        assert!(done
            .svg
            .contains(r#"<g data-scale="position"><circle cx="60.82" cy="135.96""#));
        assert!(done
            .svg
            .contains(r#"<g data-scale="position"><text x="147.29" y="18.33""#));

        // No panel box, and text/circle counts.
        assert_eq!(done.report.texts, 2);
        assert_eq!(done.report.circles, 2);

        // The clip rect lives in <defs> and is NOT given its own tag.
        assert!(done.svg.contains(r#"<defs>"#));
        assert!(!done.svg.contains(r#"<g data-scale="position"><rect"#));

        // The 100% background rect was resolved to absolute canvas values.
        assert!(!done.svg.contains("100%"));

        // svglite's rotate idiom was normalized to the composer's form.
        assert!(done
            .svg
            .contains(r#"transform="rotate(-90, 12.720, 143.530)""#));
        assert!(done.svg.contains(r#"x="12.720" y="143.530""#));

        // The `<style>` CSS block is still reported (the composer does not parse
        // CSS). The fixture's inline `font-size`/`stroke-width` lengths are now
        // rescaled, so they are no longer flagged.
        assert!(done.warnings.iter().any(|w| w.contains("<style>")));
        assert!(!done
            .warnings
            .iter()
            .any(|w| w.contains("will NOT be rescaled")));

        // The output re-passes the self-check.
        let reparsed = parse(&done.svg).unwrap();
        self_check(&reparsed).unwrap();
    }

    #[test]
    fn already_converted_input_is_detected() {
        assert!(matches!(
            convert(SVGLITE, false)
                .and_then(|_| convert(&converted(SVGLITE).svg, false))
                .unwrap(),
            Conversion::AlreadyConverted { svg: None, .. }
        ));
    }

    #[test]
    fn half_converted_input_is_an_error_without_force() {
        let half = r#"<svg width='288' height='216' viewBox='0 0 288 216' xmlns='http://www.w3.org/2000/svg'>
<rect data-panel-box='main' x='0' y='0' width='288' height='216' visibility='hidden' pointer-events='none'/>
<circle cx='10' cy='10' r='1'/></svg>"#;
        assert!(matches!(
            convert(half, false),
            Err(ConvertError::Incomplete(_))
        ));
        // `--force` completes it.
        assert!(matches!(
            convert(half, true).unwrap(),
            Conversion::Converted(_)
        ));
    }

    #[test]
    fn force_conversion_is_stable() {
        let once = converted(SVGLITE).svg;
        let twice = convert_with(&once, true).svg;
        assert_eq!(once, twice);
    }

    #[test]
    fn converted_looking_input_is_still_validated() {
        // A legacy panel box *and* a data-scale group, but a node the composer
        // cannot rewrite: validation must not be short-circuited by the
        // idempotency check, so this is Incompatible (not AlreadyConverted).
        let source = r#"<svg width='288' height='216' viewBox='0 0 288 216' xmlns='http://www.w3.org/2000/svg'>
<rect data-panel-box='main' x='0' y='0' width='288' height='216' visibility='hidden' pointer-events='none'/>
<g data-scale='xy'><symbol id='s'><rect x='0' y='0' width='10' height='10'/></symbol></g></svg>"#;
        let findings = incompatible(source);
        assert!(findings.iter().any(|f| f.tag == "symbol"));
    }

    #[test]
    fn panel_box_does_not_hide_a_bad_canvas() {
        // A panel box + data-scale that "looks converted" but whose canvas
        // (no viewBox, `pt` units) is not a pure number must still be rejected.
        let source = r#"<svg width='100pt' height='80pt' xmlns='http://www.w3.org/2000/svg'>
<rect data-panel-box='main' x='0' y='0' width='100' height='80' visibility='hidden' pointer-events='none'/>
<g data-scale='xy'><circle cx='1' cy='1' r='1'/></g></svg>"#;
        let findings = incompatible(source);
        assert!(
            findings[0].reason.contains("not a pure number"),
            "{:?}",
            findings[0]
        );
    }
}
