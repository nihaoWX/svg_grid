//! R74: R73 review P2-1/P2-2/P3 regression tests at the walker level.
//!
//! P2-1: every `defs::DEFINITION_TAGS` tag (7) and `<symbol>` follows the
//! definition-own `font-size` gate (attr and inline style): a `position`/`none`
//! host keeps 12. A **verbatim** definition body (viewBox pattern/marker/symbol,
//! `objectBoundingBox` gradient/mask/clipPath, `markerUnits="strokeWidth"`)
//! keeps its own `font-size` under **every** policy including `xy`; a
//! user-space body scales to 24 under `xy`. `in_defs` is NOT gated: a plain
//! `<g font-size="12">` in `<defs>` still scales with the referencing panel.
//!
//! P2-2: `font-size: nan` on a non-text element (`<g>`, `<rect>`) warns W7
//! under every policy, through both the attribute and the inline-style path,
//! and keeps the value verbatim.

use super::transform_svg;
use crate::dom;
use crate::geom::Rect;
use crate::warnings::Passthroughs;

const SRC: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 100.0,
    height: 80.0,
};
const DOUBLED: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 200.0,
    height: 160.0,
};

fn run_with(body: &str) -> (String, Vec<String>) {
    let svg = format!(
        r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
{body}</svg>"##
    );
    let mut root = dom::parse(&svg).unwrap();
    let mut passthroughs = Passthroughs::default();
    transform_svg(&mut root, SRC, DOUBLED, 0, &mut passthroughs).unwrap();
    let offenders = passthroughs
        .offenders()
        .iter()
        .map(|p| format!("{} {} {}", p.element, p.attr, p.detail))
        .collect();
    (dom::serialize(&root).unwrap(), offenders)
}

fn find<'a>(svg: &'a str, tag: &'a str) -> &'a str {
    let open = format!("<{tag} ");
    let start = svg
        .find(&open)
        .unwrap_or_else(|| panic!("no <{tag}> in {svg}"));
    let end = svg[start..].find('>').unwrap() + start + 1;
    &svg[start..end]
}

fn attr(svg: &str, tag: &str, name: &str) -> Option<String> {
    let el = find(svg, tag);
    let key = format!("{name}=\"");
    let start = el.find(&key)? + key.len();
    let end = el[start..].find('"')? + start;
    Some(el[start..end].to_string())
}

/// One definition document: `<defs>open child</tag></defs>` plus a referencing
/// `<g data-scale="policy">` rect.
fn doc(tag: &str, open: &str, child: &str, apply: &str, policy: &str) -> String {
    format!(
        r##"<defs>{open}{child}</{tag}></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#369" {apply}/></g>"##
    )
}

struct Case {
    tag: &'static str,
    open: &'static str,
    child: &'static str,
    apply: &'static str,
    /// Expected `xy` value: `"12"` for a verbatim body, `"24"` for user space.
    xy: &'static str,
    /// Expected `position` value: `"24"` for a user-space `<symbol>` (R75 P2-1),
    /// `"12"` for every body-gated definition.
    position: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            tag: "mask",
            open: r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" font-size="12">"##,
            child: r##"<rect x="0" y="0" width="100" height="80" fill="#fff"/><text x="10" y="20" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"mask="url(#m)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "mask",
            open: r##"<mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1" font-size="12">"##,
            child: r##"<rect x="0" y="0" width="1" height="1" fill="#fff"/><text x="0.1" y="0.5" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"mask="url(#m)""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "clipPath",
            open: r##"<clipPath id="c" font-size="12">"##,
            child: r##"<text x="10" y="20" font-family="Arial">A</text>"##,
            apply: r##"clip-path="url(#c)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "clipPath",
            open: r##"<clipPath id="c" clipPathUnits="objectBoundingBox" font-size="12">"##,
            child: r##"<text x="0.1" y="0.5" font-family="Arial">A</text>"##,
            apply: r##"clip-path="url(#c)""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "pattern",
            open: r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">"##,
            child: r##"<text x="1" y="5" font-family="Arial">A</text>"##,
            apply: r##"fill="url(#p)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "pattern",
            open: r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10" font-size="12">"##,
            child: r##"<text x="1" y="5" font-family="Arial">A</text>"##,
            apply: r##"fill="url(#p)""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "marker",
            open: r##"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"##,
            child: r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "marker",
            open: r##"<marker id="mk" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"##,
            child: r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "marker",
            open: r##"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" viewBox="0 0 40 40" font-size="12">"##,
            child: r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "filter",
            open: r##"<filter id="f" font-size="12">"##,
            child: "",
            apply: r##"filter="url(#f)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "linearGradient",
            open: r##"<linearGradient id="lg" gradientUnits="userSpaceOnUse" font-size="12">"##,
            child: r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            apply: r##"fill="url(#lg)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "linearGradient",
            open: r##"<linearGradient id="lg" font-size="12">"##,
            child: r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            apply: r##"fill="url(#lg)""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "radialGradient",
            open: r##"<radialGradient id="rg" gradientUnits="userSpaceOnUse" font-size="12">"##,
            child: r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            apply: r##"fill="url(#rg)""##,
            xy: "24",
            position: "12",
        },
        Case {
            tag: "radialGradient",
            open: r##"<radialGradient id="rg" font-size="12">"##,
            child: r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            apply: r##"fill="url(#rg)""##,
            xy: "12",
            position: "12",
        },
        Case {
            tag: "symbol",
            open: r##"<symbol id="s" font-size="12">"##,
            child: r##"<text x="0" y="10" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"fill="#000""##,
            xy: "24",
            position: "24",
        },
        Case {
            tag: "symbol",
            open: r##"<symbol id="s" viewBox="0 0 10 10" font-size="12">"##,
            child: r##"<text x="1" y="8" fill="#000" font-family="Arial">A</text>"##,
            apply: r##"fill="#000""##,
            xy: "12",
            position: "12",
        },
    ]
}

#[test]
fn definition_tags_and_symbol_own_font_size_follow_body_policy() {
    for case in cases() {
        // `<symbol>`/`<use>` needs a `<use>` referencing the symbol.
        let body_of = |open_attr: &str, policy: &str| {
            if case.tag == "symbol" {
                format!(
                    r##"<defs>{open_attr}{child}</symbol></defs><g data-scale="{policy}"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>"##,
                    child = case.child
                )
            } else {
                doc(case.tag, open_attr, case.child, case.apply, policy)
            }
        };
        let style_open = case
            .open
            .replace(r##"font-size="12""##, r##"style="font-size: 12px""##);
        for policy in ["position", "none", "xy"] {
            let want = match policy {
                "xy" => case.xy,
                "position" => case.position,
                _ => "12",
            };
            let (out, _) = run_with(&body_of(case.open, policy));
            assert_eq!(
                attr(&out, case.tag, "font-size"),
                Some(want.into()),
                "{} attr {policy}: {out}",
                case.tag
            );
            let (style_out, _) = run_with(&body_of(&style_open, policy));
            let swant = format!("font-size: {want}px");
            assert_eq!(
                attr(&style_out, case.tag, "style"),
                Some(swant),
                "{} style {policy}: {style_out}",
                case.tag
            );
        }
    }
}

#[test]
fn verbatim_bodies_keep_own_font_size_under_x_and_y_too() {
    // `x`/`y` scale only one axis for user-space bodies; verbatim bodies stay 12.
    let pattern = doc(
        "pattern",
        r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10" font-size="12">"##,
        r##"<text x="1" y="5" font-family="Arial">A</text>"##,
        r##"fill="url(#p)""##,
        "xy",
    );
    let (out, _) = run_with(&pattern);
    assert_eq!(attr(&out, "pattern", "font-size"), Some("12".into()));
    // A user-space `<pattern>` scales under `x`/`y`; check the same tag without
    // a viewBox.
    let plain = doc(
        "pattern",
        r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">"##,
        r##"<text x="1" y="5" font-family="Arial">A</text>"##,
        r##"fill="url(#p)""##,
        "xy",
    );
    let (out, _) = run_with(&plain);
    assert_eq!(attr(&out, "pattern", "font-size"), Some("24".into()));
}

#[test]
fn defs_plain_g_via_use_still_scales_under_position() {
    // R73 P1-1 / R74: `in_defs` is NOT gated: a plain `<g>` inside `<defs>` is a
    // `<use>` target, and its inherited font-size follows the referencing panel.
    let (out, _) = run_with(
        r##"<defs><g id="label" font-size="12" style="font-size: 12px"><text x="10" y="40" font-family="Arial">A</text></g></defs><g data-scale="position"><use href="#label" x="0" y="0"/></g>"##,
    );
    assert_eq!(attr(&out, "g", "font-size"), Some("24".into()), "{out}");
    assert_eq!(
        attr(&out, "g", "style"),
        Some("font-size: 24px".into()),
        "{out}"
    );
}

#[test]
fn non_finite_g_font_size_warns_under_every_policy_and_both_paths() {
    for policy in ["xy", "x", "y", "position", "none"] {
        let attr_doc = format!(
            r##"<g data-scale="{policy}" font-size="nan"><text x="10" y="40" font-family="Arial">A</text></g>"##
        );
        let (out, offenders) = run_with(&attr_doc);
        assert_eq!(
            offenders,
            vec![r#"g font-size non-finite number "nan""#.to_string()],
            "attr {policy}"
        );
        assert_eq!(attr(&out, "g", "font-size"), Some("nan".into()));

        let style_doc = format!(
            r##"<g data-scale="{policy}" style="font-size: nan"><text x="10" y="40" font-family="Arial">A</text></g>"##
        );
        let (out, offenders) = run_with(&style_doc);
        assert_eq!(offenders.len(), 1, "style {policy}: {offenders:?}");
        assert!(
            offenders[0].contains("style token \"nan\" kept verbatim: not finite"),
            "style {policy}: {offenders:?}"
        );
        assert_eq!(attr(&out, "g", "style"), Some("font-size: nan".into()));
    }
}

#[test]
fn non_finite_rect_style_font_size_warns_under_position_and_none() {
    // R73 P2-2 scope: any non-text element, not only `<g>`, and not only
    // scaling policies.
    for policy in ["position", "none"] {
        let body = format!(
            r##"<g data-scale="{policy}"><rect x="0" y="0" width="10" height="10" fill="#000" style="font-size: nan"/></g>"##
        );
        let (out, offenders) = run_with(&body);
        assert_eq!(offenders.len(), 1, "{policy}: {offenders:?}");
        assert!(
            offenders[0].contains("style token \"nan\" kept verbatim: not finite"),
            "{policy}: {offenders:?}"
        );
        assert!(
            out.contains(r##"style="font-size: nan""##),
            "value kept verbatim {policy}: {out}"
        );
    }
}
