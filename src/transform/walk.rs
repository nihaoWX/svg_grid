//! The walk that rewrites one panel: policy resolution, definitions, and the
//! per-element dispatch into [`super::primitives`]/[`super::paths`].
//!
//! Split out of `mod.rs` when the definition-policy branch pushed it past the
//! 20000-byte gate (round-data/R46).

use super::defs::{self, DefsPlan};
use super::dispatch::rewrite_primitive;
use super::domains::{
    definition_body_is_verbatim, marker_body_is_verbatim, symbol_body_is_verbatim, Slot,
};
use super::filters;
use super::links::IdIndex;
use super::patterns::{pattern_body_is_verbatim, PatternIndex};
use super::primitives::rewrite_marker_box;
use super::text::{rewrite_inherited_font_size, rewrite_text_lengths, scan_verbatim_body_text};
use super::units::{marker_units_are_user_space, units_of, Units};
use super::ScalePolicy;
use crate::dom::{Element, Node};
use crate::error::Result;
use crate::geom::Rect;
use crate::warnings::Passthroughs;

/// The user space a definition body is drawn in, once its box has been mapped:
/// bodies scale relative to their own box, never translate. `None` = leave verbatim.
fn body_policy(policy: ScalePolicy) -> Option<ScalePolicy> {
    match policy {
        ScalePolicy::Xy => Some(ScalePolicy::Scale),
        ScalePolicy::X => Some(ScalePolicy::ScaleX),
        ScalePolicy::Y => Some(ScalePolicy::ScaleY),
        ScalePolicy::Position | ScalePolicy::None => None,
        ScalePolicy::Scale | ScalePolicy::ScaleX | ScalePolicy::ScaleY => Some(policy),
    }
}

/// The indexes one panel's transform needs, so the walk does not thread them one by
/// one.
pub(super) struct Context<'a> {
    pub(super) source: Rect,
    pub(super) target: Rect,
    pub(super) index: usize,
    pub(super) patterns: &'a PatternIndex,
    pub(super) links: &'a IdIndex,
    pub(super) defs: &'a DefsPlan,
}

/// Rewrite every coordinate of `root` under the composer's `data-scale` policy.
///
/// `index` is the input's position in the grid and `passthroughs` collects the
/// attributes that could **not** be rewritten but were deliberately kept verbatim
/// (warning W7): a malformed `<path d>` or a non-finite numeric attribute does not
/// fail the run — the composer records it and leaves the value alone.
pub(crate) fn transform_svg(
    root: &mut Element,
    source_panel: Rect,
    target_panel: Rect,
    index: usize,
    passthroughs: &mut Passthroughs,
) -> Result<()> {
    // Definitions are evaluated in the user space of whoever references them, so
    // their policy is decided by the reference graph — and a definition several
    // policies share is copied once per policy before anything is rewritten.
    let defs = defs::split(root);
    let patterns = PatternIndex::collect(root);
    let links = IdIndex::collect(root);
    let context = Context {
        source: source_panel,
        target: target_panel,
        index,
        patterns: &patterns,
        links: &links,
        defs: &defs,
    };
    transform_element(
        root,
        ScalePolicy::None,
        false,
        false,
        &context,
        passthroughs,
    )
}

/// `body` is true for every element whose numbers live in a **definition body**
/// (a pattern/mask/clipPath/marker body rather than panel geometry). Since R71
/// `<text>`/`<tspan>` `font-size`/`textLength` scale on panel text too, under the
/// element's resolved policy; for definition bodies the text scaling follows the
/// same `body_policy` gate as the geometry (R72: `position`/`none` hosts keep the
/// body verbatim; `xy`/`x`/`y` scale it).
///
/// `in_defs` is true for anything written inside a `<defs>` block. Together with
/// `body` it marks a **reference scope**: content that is not drawn where it is
/// written but instantiated by whoever points at it, so its `id` may have a referrer
/// policy even when the element is an ordinary `<rect>`/`<g>` rather than one of
/// [`defs::DEFINITION_TAGS`] (round-data/R64: a `<use href="#r">` pointed at a plain
/// `<rect>` inside `<defs>` never scaled it).
pub(super) fn transform_element(
    element: &mut Element,
    inherited: ScalePolicy,
    body: bool,
    in_defs: bool,
    context: &Context<'_>,
    passthroughs: &mut Passthroughs,
) -> Result<()> {
    // A definition does not inherit the policy of the `<defs>` block it is written
    // in: it inherits the policy of the elements that point at it, which is what
    // `defs` resolved (round-data/R46).
    //
    // A definition can also be instantiated **verbatim**: when every reference comes
    // from inside a body the renderer already maps (a pattern with a `viewBox` or
    // `patternContentUnits="objectBoundingBox"`, a marker with a `viewBox`), its
    // numbers are that body's units and scaling them again doubles the motif
    // (round-data/R62). Then the whole subtree is left alone — tile, coordinates,
    // body and `stroke-width` alike; the referenced definitions were resolved to
    // this slot too, so they are skipped on their own visit.
    // `reference_only` says "this element is only drawn through a reference": a
    // definition tag, or any element written inside `<defs>`/a definition body. Those
    // are the elements whose `id` can carry a referrer's policy (round-data/R64);
    // ordinary panel geometry keeps following the tree.
    let reference_only = in_defs || body;
    let slot = context.defs.slot_of(element, reference_only);
    if slot.is_some_and(Slot::is_verbatim) && defs::is_definition(element) {
        return {
            scan_verbatim_body_text(element, context.index, passthroughs);
            Ok(())
        };
    }
    let policy = match slot {
        Some(Slot::UserSpace(policy)) => policy,
        // A plain element in a definition scope that is reached only from a body the
        // renderer already maps: there is nothing to scale, but the pre-R64 walk did
        // rewrite it with the scope's (root: `None`) policy, which materialises a
        // `<rect>`'s default `x="0" y="0"`. Skipping that pass would change bytes for
        // input that must stay identical (R64 control u15), so fall through with
        // `None` — numerically a no-op, byte-for-byte the old output.
        Some(Slot::Verbatim) => ScalePolicy::None,
        None => element
            .attr("data-scale")
            .map(parse_policy)
            .unwrap_or(inherited),
    };

    rewrite_primitive(element, policy, context, passthroughs)?;

    // R71/R72: `<text>`/`<tspan>` `font-size` and `textLength` scale with the panel
    // (`super::text`) under every policy that rescales geometry (`xy`/`position`
    // geometric mean, `x`/`y` axis factor, `none` none). A **definition body**
    // (mask/clipPath/pattern/marker body) follows the same `body_policy` gate as
    // its geometry: `xy`/`x`/`y` scale it (`Scale`/`ScaleX`/`ScaleY`) while a
    // `position`/`none` host leaves the body verbatim (R58; R72 fixes the R71
    // overshoot where `mask`/`clipPath` bodies were still doubled under
    // `position`). Both the attribute and an inline `style="font-size: 12px"` are
    // rewritten.
    // R73/R74: DEFINITION_TAGS + viewBox `<symbol>` follow the body gate; `in_defs`
    // is not gated (R72 A4). R75 P2-1: a symbol without a valid viewBox is drawn in
    // instance user space, so it follows `policy` like a panel.
    let is_def = body
        || defs::is_definition(element)
        || (element.name == "symbol" && symbol_body_is_verbatim(element));
    // R74: verbatim bodies keep their own units (see
    // `domains::definition_body_is_verbatim`); other definitions follow `body_policy`.
    let verbatim_body =
        is_def && definition_body_is_verbatim(element, context.patterns, context.links);
    let text_policy = if verbatim_body {
        ScalePolicy::None
    } else if is_def {
        body_policy(policy).unwrap_or(ScalePolicy::None)
    } else {
        policy
    };
    // R73 P2-1: a `None` policy still scans text lengths and records W7.
    if matches!(element.name.as_str(), "text" | "tspan") {
        rewrite_text_lengths(
            element,
            text_policy,
            context.source,
            context.target,
            context.index,
            passthroughs,
        );
    } else {
        // An inherited `font-size` on e.g. `<g font-size="12">` scales with the
        // panel too (R72); plain non-text elements without one are a no-op. A
        // non-finite inherited `font-size` is always reported as W7 (R73).
        rewrite_inherited_font_size(
            element,
            text_policy,
            context.source,
            context.target,
            context.index,
            passthroughs,
        );
    }

    // A `<pattern>` body is tile local (R38): numbers are relative to the tile
    // origin. `patternContentUnits`/viewBox (inherited along `href`, see
    // `pattern_body_is_verbatim`) decide what they mean: user units scale without
    // translating (`Scale`); objectBoundingBox fractions (R39) and viewBox units
    // (R40) are already mapped, so the body stays verbatim without recursion.
    // `patternTransform` was conjugated in `rewrite_primitive` (R55).
    if element.name == "pattern" {
        if pattern_body_is_verbatim(element, context.patterns) {
            return {
                scan_verbatim_body_text(element, context.index, passthroughs);
                Ok(())
            };
        }
        let Some(body) = body_policy(policy) else {
            return {
                scan_verbatim_body_text(element, context.index, passthroughs);
                Ok(())
            };
        };
        for child in &mut element.children {
            if let Node::Element(child) = child {
                transform_element(child, body, true, in_defs, context, passthroughs)?;
            }
        }
        return Ok(());
    }

    // A `<marker>` body is relative to the reference point (round-data/R37): the
    // renderer translates to the vertex, rotates, then translates by
    // `-refX,-refY`, and clips the body to `(0, 0, markerWidth, markerHeight)`.
    //
    // Under the default `markerUnits="strokeWidth"` the body is scaled by the
    // stroke width, and `stroke-width` *is* rewritten below, so the arrowhead
    // follows the panel for free: leaving the body alone is correct. Under
    // `markerUnits="userSpaceOnUse"` the body, the viewport and the reference
    // point are all plain user lengths instead, and nothing else rewrites them —
    // so they have to be scaled here (round-data/R43; measured at s=2:
    // xor 622, ink 1952 -> 1459). The units attribute is compared literally:
    // every other value means the `strokeWidth` default.
    //
    // A **valid `viewBox`** changes what the body's numbers mean: `usvg-0.47.0/
    // src/parser/marker.rs:183-196` builds `Size::from_wh(markerWidth, markerHeight)`
    // and scales the body through `ViewBox::to_transform(size)`, so the body is
    // already expanded to the viewport. Scaling it a second time over-expands it
    // (round-data/R46: `mk.svg` at width 248 drew the arrowhead at 24.8 units inside
    // a 24.8-unit box, xor 747). Only the viewport and `refX`/`refY` scale then.
    if element.name == "marker" {
        if !marker_units_are_user_space(element) {
            return {
                scan_verbatim_body_text(element, context.index, passthroughs);
                Ok(())
            };
        }
        let Some(body) = body_policy(policy) else {
            return {
                scan_verbatim_body_text(element, context.index, passthroughs);
                Ok(())
            };
        };
        rewrite_marker_box(
            element,
            body,
            context.source,
            context.target,
            context.index,
            passthroughs,
        )?;
        if marker_body_is_verbatim(element) {
            return {
                scan_verbatim_body_text(element, context.index, passthroughs);
                Ok(())
            };
        }
        for child in &mut element.children {
            if let Node::Element(child) = child {
                transform_element(child, body, true, in_defs, context, passthroughs)?;
            }
        }
        return Ok(());
    }

    // A `<mask>` body is user space by default (`maskContentUnits` defaults to
    // `userSpaceOnUse`), so it is rewritten with the geometry. Only a **valid**
    // `objectBoundingBox` makes the numbers fractions of the masked element's
    // box, and then they must stay untouched. An invalid value (a stray space, a
    // typo) is not a synonym for `objectBoundingBox`: the renderer falls back to
    // the `userSpaceOnUse` default and the body must be scaled (round-data/R43;
    // `maskContentUnits="foo"` measured at s=2: xor 6800, ink 6400 -> 1600).
    if element.name == "mask"
        && units_of(element, "maskContentUnits", Units::UserSpaceOnUse) == Units::ObjectBoundingBox
    {
        return {
            scan_verbatim_body_text(element, context.index, passthroughs);
            Ok(())
        };
    }

    // A `<filter>`'s primitives are not shapes, but their numbers *are* user
    // lengths whenever `primitiveUnits` is `userSpaceOnUse` — which is its
    // **default** (`usvg-0.47.0/src/parser/filter.rs:171`). Leaving them verbatim
    // keeps `stdDeviation`/`dx`/`radius`/`baseFrequency`/the light at the unscaled
    // panel's size (measured at s=2: `feGaussianBlur stdDeviation="2"` xor 8360).
    // So the primitives get their own rewrite pass instead of the generic descent:
    // the generic one would look at a `<path>`/`<rect>` that happens to sit inside
    // a primitive as if it were panel geometry (`super::filters`).
    //
    // The pass runs for every filter, not only the user-space ones: the light
    // sources are user-space positions whatever `primitiveUnits` says, and the
    // `objectBoundingBox` case is handled per attribute inside
    // `filters::rewrite_primitives` (round-data/R60).
    if element.name == "filter" {
        filters::rewrite_primitives(element, policy, context, passthroughs)?;
        return {
            scan_verbatim_body_text(element, context.index, passthroughs);
            Ok(())
        };
    }

    // A `<linearGradient>`/`<radialGradient>` has no body worth descending into:
    // its `<stop>`s only carry `offset` (a fraction of the gradient vector). The
    // `gradientTransform` itself *is* a user-space length when
    // `gradientUnits="userSpaceOnUse"` and has already been conjugated by
    // `rewrite_primitive` (round-data/R55); under the `objectBoundingBox` default
    // it is a box fraction and stays untouched.
    if element.name == "linearGradient" || element.name == "radialGradient" {
        return {
            scan_verbatim_body_text(element, context.index, passthroughs);
            Ok(())
        };
    }

    // An `objectBoundingBox` clipPath body is expressed in fractions of the
    // referencing element's box, which already follows the panel. Rewriting those
    // fractions with the panel scale — and materialising the `x`/`y` defaults a
    // `<rect>` gets — turns `width="1" height="0.5"` into `width="2" height="1"
    // x="0" y="0"`, i.e. a clip that covers the whole element (measured: source
    // ink 16000 vs product 32000; the verbatim body is xor 0/0 — round-data/R67).
    // The body is therefore skipped entirely, exactly like an obb pattern body.
    // Definitions it references are still visited on their own and keep their
    // resolved slot, so a user-space pattern used as the clip's paint still
    // scales (8→16) and the pattern case stays 0/0.
    if element.name == "clipPath"
        && units_of(element, "clipPathUnits", Units::UserSpaceOnUse) == Units::ObjectBoundingBox
    {
        return {
            scan_verbatim_body_text(element, context.index, passthroughs);
            Ok(())
        };
    }

    // `<use>` places a `<symbol>` in a nested viewport. A valid `viewBox` makes the
    // renderer map the box (`ViewBox::to_transform`), so the body is viewBox units
    // (R64: scaling it again gives xor 1792). Without a `viewBox` it keeps descending.
    if element.name == "symbol" && symbol_body_is_verbatim(element) {
        // The body is already in instance units, so it must not scale — but it was
        // still *visited* before R64 (with the then-inherited `None`), which
        // materialises defaults such as a `<rect>`'s `x="0" y="0"`. Descend with
        // `None` so the control's bytes stay identical (u6).
        for child in &mut element.children {
            if let Node::Element(child) = child {
                transform_element(
                    child,
                    ScalePolicy::None,
                    true,
                    in_defs,
                    context,
                    passthroughs,
                )?;
            }
        }
        return Ok(());
    }

    // A `<mask>` body and a `<clipPath>` body are definition bodies too, but their
    // numbers are placed in the **referencing element's** user space (translated to
    // the cell), so they keep the inherited policy for coordinates and text. An
    // `objectBoundingBox` clipPath has already returned above: its body is
    // fractions, not user space.
    let child_body = body || matches!(element.name.as_str(), "mask" | "clipPath");
    for child in &mut element.children {
        if let Node::Element(child) = child {
            transform_element(
                child,
                policy,
                child_body,
                in_defs || element.name == "defs",
                context,
                passthroughs,
            )?;
        }
    }

    Ok(())
}

pub(crate) fn parse_policy(value: &str) -> ScalePolicy {
    match value {
        "xy" => ScalePolicy::Xy,
        "x" => ScalePolicy::X,
        "y" => ScalePolicy::Y,
        "position" => ScalePolicy::Position,
        "none" => ScalePolicy::None,
        _ => ScalePolicy::None,
    }
}
