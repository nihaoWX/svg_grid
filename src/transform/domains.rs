//! The second axis: the **content domain** a definition's numbers are read in.
//!
//! R46 decides that a definition is evaluated in the user space of whoever
//! references it, and copies it once per `data-scale` policy. That is only half of
//! the story. A body the renderer already maps — a `<pattern>` with a valid
//! `viewBox` or `patternContentUnits="objectBoundingBox"`, a `<marker>` with a
//! valid `viewBox` — is drawn in its **own** units: viewBox units, or fractions of
//! the referencing element's box. Those units already follow the panel, so a
//! definition referenced from such a body is *not* in panel user space: its tile,
//! coordinates and body stay verbatim. Passing the panel policy through the edge
//! scales it a second time and the motif is doubled (measured: an inner pattern
//! tile `8` became `16` and its body `4` became `8`, xor 12160 / maxdiff 255 at
//! s=2; with the inner definition kept verbatim, xor 0 — round-data/R62).
//!
//! So a definition is instantiated in a [`Slot`]: either the panel user space under
//! one policy (the R46 axis), or the verbatim domain of a mapped body. The set of
//! slots is propagated along the reference graph exactly like R46's policy set,
//! except that a verbatim body maps **every** incoming slot to [`Slot::Verbatim`]
//! — the outer policy decides where the body's box lands, not what its numbers
//! mean. A definition two domains share is cloned once per slot, still with the
//! `--svg-grid-<tag>` naming, and a single-slot definition is never copied.
//!
//! Whether a body is mapped is a property of the definition *itself*, not of its
//! referrers: a `<pattern>` with a `viewBox` stays a viewBox body under every
//! policy. That is why this module answers the question from the element (and the
//! inherited units along `href`, see [`super::patterns`] and
//! [`super::links::resolved_units`]) and never from the walk's current policy.
//!
//! The same question decides which copy a definition's **`href`** points at: the
//! link is an out-edge of the referrer's body, so a mapped body looks its target up
//! in the verbatim domain even when the referrer itself was instantiated in panel
//! user space (a `<pattern>` with a `viewBox` is scaled as a tile for a user-space
//! rect, yet the content it inherits through `href` lives in its viewBox units).
//! Gradients take part in this: a gradient whose resolved `gradientUnits` is
//! `objectBoundingBox` is read in bounding-box units, so everything it inherits
//! through `href` must stay verbatim too (round-data/R62, group E).

use super::links::{resolved_units, IdIndex};
use super::patterns::{self, PatternIndex};
use super::units::Units;
use super::ScalePolicy;
use crate::dom::Element;

/// How one definition is instantiated: the two axes R46 and R62.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Slot {
    /// Referenced from panel geometry, or from a body drawn in the panel's user
    /// space: the numbers are panel user units and follow this policy.
    UserSpace(ScalePolicy),
    /// Referenced from inside a body the renderer already maps (`viewBox` or
    /// `objectBoundingBox`): the numbers are that body's units and stay verbatim.
    Verbatim,
}

impl Slot {
    /// A fixed order so the copy that keeps the original id — and the ids of all
    /// the other copies — do not depend on hash iteration. Verbatim sorts last,
    /// after every user-space policy, so adding the domain never renames an
    /// existing R46 copy.
    pub(super) fn rank(self) -> u8 {
        match self {
            Slot::UserSpace(policy) => policy_rank(policy),
            Slot::Verbatim => 8,
        }
    }

    /// The suffix that names a copy. Deterministic, and readable in a diff.
    pub(super) fn tag(self) -> &'static str {
        match self {
            Slot::UserSpace(policy) => policy_tag(policy),
            Slot::Verbatim => "verbatim",
        }
    }

    pub(super) fn is_verbatim(self) -> bool {
        matches!(self, Slot::Verbatim)
    }
}

/// The suffix that names a user-space policy copy.
fn policy_tag(policy: ScalePolicy) -> &'static str {
    match policy {
        ScalePolicy::Xy => "xy",
        ScalePolicy::X => "x",
        ScalePolicy::Y => "y",
        ScalePolicy::Position => "position",
        ScalePolicy::None => "none",
        ScalePolicy::Scale => "scale",
        ScalePolicy::ScaleX => "scalex",
        ScalePolicy::ScaleY => "scaley",
    }
}

/// The rank of a user-space policy, unchanged from R46.
fn policy_rank(policy: ScalePolicy) -> u8 {
    match policy {
        ScalePolicy::Xy => 0,
        ScalePolicy::X => 1,
        ScalePolicy::Y => 2,
        ScalePolicy::Position => 3,
        ScalePolicy::None => 4,
        ScalePolicy::Scale => 5,
        ScalePolicy::ScaleX => 6,
        ScalePolicy::ScaleY => 7,
    }
}

/// Whether `element`'s body is drawn in a domain the renderer already maps, so a
/// definition referenced from it must stay verbatim.
///
/// Only the constructs with a measured defect are listed: a `<pattern>` whose
/// resolved content units are `objectBoundingBox` or whose resolved `viewBox`
/// parses, a `<marker>` with its own valid `viewBox`, a `<symbol>` with a valid
/// `viewBox` (the `<use>` viewport maps that box to the instance's width/height,
/// so the body is viewBox units — R64 control u6), and a gradient whose resolved
/// `gradientUnits` is `objectBoundingBox` (the renderer's default). An unmapped
/// body (`patternContentUnits="userSpaceOnUse"` without a `viewBox`, an
/// objectBoundingBox mask/clipPath body) keeps the R46 propagation: its numbers
/// *are* panel units (round-data/R62 registers the obb clipPath/mask residue as
/// untouched).
pub(super) fn body_is_verbatim(
    element: &Element,
    patterns: &PatternIndex,
    links: &IdIndex,
) -> bool {
    match element.name.as_str() {
        "pattern" => patterns::pattern_body_is_verbatim(element, patterns),
        "marker" => marker_body_is_verbatim(element),
        "symbol" => symbol_body_is_verbatim(element),
        "linearGradient" | "radialGradient" => {
            resolved_units(element, links, "gradientUnits", Units::ObjectBoundingBox)
                == Units::ObjectBoundingBox
        }
        _ => false,
    }
}

/// Whether a `<symbol>`'s body is already expanded to the `<use>` viewport by the
/// renderer (`usvg`'s `ViewBox::to_transform`), so its numbers must not scale.
///
/// A `<symbol>` without a `viewBox` has no such mapping: the body is drawn in the
/// instance's user space, so it keeps following the referrer's policy.
pub(super) fn symbol_body_is_verbatim(element: &Element) -> bool {
    element
        .attr("viewBox")
        .is_some_and(patterns::valid_view_box)
}

/// Whether a `<marker>`'s body is already expanded to its viewport by the
/// renderer (`usvg`'s `ViewBox::to_transform`), so its numbers must not scale.
pub(super) fn marker_body_is_verbatim(element: &Element) -> bool {
    element
        .attr("viewBox")
        .is_some_and(patterns::valid_view_box)
}

/// Whether a definition's **own** `font-size` lives in a body the renderer
/// already maps (R74): viewBox pattern/marker/symbol and objectBoundingBox
/// gradients via [`body_is_verbatim`], plus objectBoundingBox mask/clipPath
/// bodies and `markerUnits="strokeWidth"` markers (the body scales with the
/// already-scaled stroke width). Their numbers must stay verbatim under every
/// policy including `xy` — d1render scale(2) oracle: keeping 12 matches at
/// 0/0, scaling to 24 differs by 5502 px (viewBox pattern), 428 px (viewBox
/// marker), 577 px (strokeWidth marker), 1660 px (viewBox symbol), 13 px (obb
/// mask). A user-space body (plain pattern/marker/mask/clipPath, filter,
/// user-space gradient) still follows `body_policy`.
pub(super) fn definition_body_is_verbatim(
    element: &Element,
    patterns: &PatternIndex,
    links: &IdIndex,
) -> bool {
    if body_is_verbatim(element, patterns, links) {
        return true;
    }
    match element.name.as_str() {
        "mask" => {
            super::units::units_of(element, "maskContentUnits", Units::UserSpaceOnUse)
                == Units::ObjectBoundingBox
        }
        "clipPath" => {
            super::units::units_of(element, "clipPathUnits", Units::UserSpaceOnUse)
                == Units::ObjectBoundingBox
        }
        "marker" => element.attr("markerUnits") != Some("userSpaceOnUse"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dom::parse;

    fn root(svg: &str) -> Element {
        parse(svg).unwrap()
    }

    #[test]
    fn a_view_box_pattern_body_is_verbatim() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <pattern id="p" width="4" height="4" viewBox="0 0 8 8"><rect width="8" height="8"/></pattern>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let pattern = root.children.iter().find_map(|node| match node {
            crate::dom::Node::Element(element) if element.name == "pattern" => Some(element),
            _ => None,
        });
        assert!(body_is_verbatim(pattern.unwrap(), &index, &links));
    }

    #[test]
    fn an_unmapped_pattern_body_is_not_verbatim() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <pattern id="p" width="4" height="4" patternContentUnits="userSpaceOnUse"><rect width="8" height="8"/></pattern>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let pattern = root.children.iter().find_map(|node| match node {
            crate::dom::Node::Element(element) if element.name == "pattern" => Some(element),
            _ => None,
        });
        assert!(!body_is_verbatim(pattern.unwrap(), &index, &links));
    }

    #[test]
    fn a_view_box_marker_body_is_verbatim_and_a_bare_marker_is_not() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <marker id="a" viewBox="0 0 10 10"/><marker id="b"/>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let markers: Vec<&Element> = root
            .children
            .iter()
            .filter_map(|node| match node {
                crate::dom::Node::Element(element) if element.name == "marker" => Some(element),
                _ => None,
            })
            .collect();
        assert!(body_is_verbatim(markers[0], &index, &links));
        assert!(!body_is_verbatim(markers[1], &index, &links));
    }

    #[test]
    fn definition_body_is_verbatim_viewbox_pattern_and_symbol_and_marker_units() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <pattern id="pv" width="4" height="4" viewBox="0 0 8 8"><rect width="8" height="8"/></pattern>
            <pattern id="pu" width="4" height="4" patternContentUnits="userSpaceOnUse"><rect width="8" height="8"/></pattern>
            <symbol id="sv" viewBox="0 0 8 8"><rect width="8" height="8"/></symbol>
            <symbol id="su"><rect width="8" height="8"/></symbol>
            <marker id="mv" markerUnits="userSpaceOnUse" viewBox="0 0 10 10"><rect width="8" height="8"/></marker>
            <marker id="ms" markerWidth="40" markerHeight="40"><rect width="8" height="8"/></marker>
            <marker id="mu" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40"><rect width="8" height="8"/></marker>
            <marker id="mi" markerUnits="bogus" markerWidth="40" markerHeight="40"><rect width="8" height="8"/></marker>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let find = |id: &str| {
            root.children
                .iter()
                .find_map(|node| match node {
                    crate::dom::Node::Element(element) if element.attr("id") == Some(id) => {
                        Some(element)
                    }
                    _ => None,
                })
                .unwrap()
        };
        // viewBox pattern/symbol/marker are mapped by the renderer.
        assert!(definition_body_is_verbatim(find("pv"), &index, &links));
        assert!(definition_body_is_verbatim(find("sv"), &index, &links));
        assert!(definition_body_is_verbatim(find("mv"), &index, &links));
        // default/invalid markerUnits fall back to strokeWidth (scaled with stroke).
        assert!(definition_body_is_verbatim(find("ms"), &index, &links));
        assert!(definition_body_is_verbatim(find("mi"), &index, &links));
        // user-space pattern/symbol (no viewBox) and userSpaceOnUse marker are not.
        assert!(!definition_body_is_verbatim(find("pu"), &index, &links));
        assert!(!definition_body_is_verbatim(find("su"), &index, &links));
        assert!(!definition_body_is_verbatim(find("mu"), &index, &links));
    }

    #[test]
    fn definition_body_is_verbatim_obb_mask_and_clip_path_only() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <mask id="mo" maskContentUnits="objectBoundingBox"><rect width="1" height="1"/></mask>
            <mask id="mu" maskContentUnits="userSpaceOnUse"><rect width="8" height="8"/></mask>
            <mask id="mb" maskContentUnits="bogus"><rect width="8" height="8"/></mask>
            <clipPath id="co" clipPathUnits="objectBoundingBox"><rect width="1" height="1"/></clipPath>
            <clipPath id="cu"><rect width="8" height="8"/></clipPath>
            <clipPath id="cb" clipPathUnits="bogus"><rect width="8" height="8"/></clipPath>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let find = |id: &str| {
            root.children
                .iter()
                .find_map(|node| match node {
                    crate::dom::Node::Element(element) if element.attr("id") == Some(id) => {
                        Some(element)
                    }
                    _ => None,
                })
                .unwrap()
        };
        assert!(definition_body_is_verbatim(find("mo"), &index, &links));
        assert!(definition_body_is_verbatim(find("co"), &index, &links));
        // Invalid units fall back to userSpaceOnUse (R43), so the body scales.
        assert!(!definition_body_is_verbatim(find("mu"), &index, &links));
        assert!(!definition_body_is_verbatim(find("mb"), &index, &links));
        assert!(!definition_body_is_verbatim(find("cu"), &index, &links));
        assert!(!definition_body_is_verbatim(find("cb"), &index, &links));
    }

    #[test]
    fn definition_body_is_verbatim_gradient_default_and_filter_are_not() {
        let root = root(
            r##"<svg xmlns="http://www.w3.org/2000/svg">
            <linearGradient id="lo"><stop offset="0" stop-color="#000"/></linearGradient>
            <linearGradient id="lu" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#000"/></linearGradient>
            <radialGradient id="ro"><stop offset="0" stop-color="#000"/></radialGradient>
            <radialGradient id="rh" href="#ro"/><linearGradient id="lh" href="#lu"/>
            <filter id="f"><feGaussianBlur stdDeviation="2"/></filter>
        </svg>"##,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let find = |id: &str| {
            root.children
                .iter()
                .find_map(|node| match node {
                    crate::dom::Node::Element(element) if element.attr("id") == Some(id) => {
                        Some(element)
                    }
                    _ => None,
                })
                .unwrap()
        };
        // objectBoundingBox gradient default, inherited along href.
        assert!(definition_body_is_verbatim(find("lo"), &index, &links));
        assert!(definition_body_is_verbatim(find("ro"), &index, &links));
        assert!(definition_body_is_verbatim(find("rh"), &index, &links));
        assert!(!definition_body_is_verbatim(find("lu"), &index, &links));
        assert!(!definition_body_is_verbatim(find("lh"), &index, &links));
        // A filter has no mapped body: font-size follows body_policy.
        assert!(!definition_body_is_verbatim(find("f"), &index, &links));
    }

    #[test]
    fn definition_body_is_verbatim_invalid_view_box_falls_back_to_user_space() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <pattern id="pb" width="4" height="4" viewBox="0 0 0 8"><rect width="8" height="8"/></pattern>
            <symbol id="sb" viewBox="bogus"><rect width="8" height="8"/></symbol>
            <marker id="vb" markerWidth="40" markerHeight="40" viewBox="0 0 8"><rect width="8" height="8"/></marker>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let find = |id: &str| {
            root.children
                .iter()
                .find_map(|node| match node {
                    crate::dom::Node::Element(element) if element.attr("id") == Some(id) => {
                        Some(element)
                    }
                    _ => None,
                })
                .unwrap()
        };
        // Invalid viewBox is ignored; default marker still counts as strokeWidth.
        assert!(!definition_body_is_verbatim(find("pb"), &index, &links));
        assert!(!definition_body_is_verbatim(find("sb"), &index, &links));
        assert!(definition_body_is_verbatim(find("vb"), &index, &links));
        assert!(!symbol_body_is_verbatim(find("sb")));
    }

    #[test]
    fn definition_body_is_verbatim_user_space_pattern_and_marker_are_not() {
        let root = root(
            r#"<svg xmlns="http://www.w3.org/2000/svg">
            <pattern id="p" width="4" height="4" patternContentUnits="userSpaceOnUse"><rect width="8" height="8"/></pattern>
            <marker id="m" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40"><rect width="8" height="8"/></marker>
            <mask id="mask" maskContentUnits="userSpaceOnUse"><rect width="8" height="8"/></mask>
            <clipPath id="clip"><rect width="8" height="8"/></clipPath>
        </svg>"#,
        );
        let index = PatternIndex::collect(&root);
        let links = IdIndex::collect(&root);
        let find = |id: &str| {
            root.children
                .iter()
                .find_map(|node| match node {
                    crate::dom::Node::Element(element) if element.attr("id") == Some(id) => {
                        Some(element)
                    }
                    _ => None,
                })
                .unwrap()
        };
        for id in ["p", "m", "mask", "clip"] {
            assert!(
                !definition_body_is_verbatim(find(id), &index, &links),
                "{id} must follow body_policy"
            );
        }
    }

    #[test]
    fn the_verbatim_slot_sorts_after_every_user_space_policy() {
        let mut slots = vec![
            Slot::Verbatim,
            Slot::UserSpace(ScalePolicy::Xy),
            Slot::UserSpace(ScalePolicy::ScaleY),
        ];
        slots.sort_by_key(|slot| slot.rank());
        assert_eq!(
            slots,
            vec![
                Slot::UserSpace(ScalePolicy::Xy),
                Slot::UserSpace(ScalePolicy::ScaleY),
                Slot::Verbatim,
            ]
        );
        assert_eq!(Slot::Verbatim.tag(), "verbatim");
        assert_eq!(Slot::UserSpace(ScalePolicy::Xy).tag(), "xy");
    }
}
