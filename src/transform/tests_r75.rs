//! R75: R74 review P2-1/P2-2 regression tests at the walker level.
//!
//! P2-1: a `<symbol>` **without** a valid `viewBox` is drawn in the instance's
//! user space, so its own and inherited `font-size` follow `policy` like a
//! panel (`position` scales 12 -> 24 by the geometric mean, `xy` 24, `none`
//! 12), together with its child `<text>` (own or inherited) and nested
//! `<g font-size>`. A viewBox symbol stays a verbatim definition body (12).
//!
//! P2-2: a **verbatim** definition body (viewBox pattern/marker/symbol,
//! `objectBoundingBox` mask/clipPath/gradient, `markerUnits="strokeWidth"`,
//! filter, user-space pattern/marker under `position`/`none`) still scans its
//! child `<text>`/`<tspan>` for non-finite `font-size`/`textLength` and records
//! W7 with the values kept verbatim.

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

fn symbol_attr(svg: &str, name: &str) -> Option<String> {
    let start = svg.find("<symbol ")?;
    let end = svg[start..].find('>').unwrap() + start;
    let element = &svg[start..end];
    let key = format!("{name}=\"");
    let pos = element.find(&key)? + key.len();
    let tail = &element[pos..];
    Some(tail[..tail.find('"')?].to_string())
}

fn text_open(svg: &str) -> String {
    let start = svg.find("<text ").unwrap();
    let end = svg[start..].find('>').unwrap() + start;
    svg[start..=end].to_string()
}

#[test]
fn symbol_without_viewbox_scales_own_and_child_font_size_under_position() {
    // R74 pinned the wrong expectation (symbol 12 under position). With the R75
    // fix the symbol's own font-size follows `policy` (position geometric mean 2),
    // and so does its child text: inherited (no own value), own 12, and `<g>` 12.
    for (child, label) in [
        (
            r##"<text x="10" y="40" fill="#000" font-family="Arial">A</text>"##,
            "inherited",
        ),
        (
            r##"<text x="10" y="40" fill="#000" font-family="Arial" font-size="12">A</text>"##,
            "own",
        ),
    ] {
        let body = format!(
            r##"<defs><symbol id="s" font-size="12">{child}</symbol></defs><g data-scale="position"><use href="#s" x="0" y="0"/></g>"##
        );
        let (out, offenders) = run_with(&body);
        assert_eq!(
            symbol_attr(&out, "font-size"),
            Some("24".into()),
            "{label}: {out}"
        );
        let open = text_open(&out);
        if label == "own" {
            assert!(open.contains(r##"font-size="24""##), "own child {out}");
        } else {
            assert!(!open.contains("font-size"), "inherited child {out}");
        }
        assert!(offenders.is_empty(), "{label}: {offenders:?}");
    }
    let body = r##"<defs><symbol id="s" font-size="12"><g font-size="12"><text x="10" y="40" fill="#000" font-family="Arial">A</text></g></symbol></defs><g data-scale="position"><use href="#s" x="0" y="0"/></g>"##;
    let (out, _) = run_with(body);
    assert_eq!(symbol_attr(&out, "font-size"), Some("24".into()), "{out}");
    assert!(out.contains(r##"<g font-size="24">"##), "nested g {out}");
}

#[test]
fn symbol_without_viewbox_keeps_xy_and_none_and_viewbox_symbol_stays_verbatim() {
    for (policy, want) in [("xy", "24"), ("none", "12")] {
        let body = format!(
            r##"<defs><symbol id="s" font-size="12"><text x="10" y="40" fill="#000" font-family="Arial">A</text></symbol></defs><g data-scale="{policy}"><use href="#s" x="0" y="0"/></g>"##
        );
        let (out, _) = run_with(&body);
        assert_eq!(
            symbol_attr(&out, "font-size"),
            Some(want.into()),
            "{policy}: {out}"
        );
    }
    for policy in ["position", "none", "xy"] {
        let body = format!(
            r##"<defs><symbol id="s" viewBox="0 0 10 10" font-size="12"><text x="1" y="8" fill="#000" font-family="Arial">A</text></symbol></defs><g data-scale="{policy}"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>"##
        );
        let (out, _) = run_with(&body);
        assert_eq!(
            symbol_attr(&out, "font-size"),
            Some("12".into()),
            "viewBox {policy}: {out}"
        );
    }
}

#[test]
fn verbatim_definition_bodies_still_warn_w7_for_non_finite_text_values() {
    let cases = [
        (
            "pattern viewBox",
            r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10"><text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text></pattern>"##,
            r##"<g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##,
        ),
        (
            "mask objectBoundingBox",
            r##"<mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1"><text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text></mask>"##,
            r##"<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>"##,
        ),
        (
            "clipPath objectBoundingBox",
            r##"<clipPath id="c" clipPathUnits="objectBoundingBox"><text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text></clipPath>"##,
            r##"<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" clip-path="url(#c)"/></g>"##,
        ),
        (
            "strokeWidth marker",
            r##"<marker id="mk" markerWidth="40" markerHeight="40" refX="0" refY="20"><text x="0" y="20" font-size="nan" textLength="inf" font-family="Arial">A</text></marker>"##,
            r##"<g data-scale="xy"><path d="M10 40 L60 40" fill="none" stroke="#000" stroke-width="2" marker-end="url(#mk)"/></g>"##,
        ),
        (
            "user-space pattern under position",
            r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30"><text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text></pattern>"##,
            r##"<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##,
        ),
        (
            "filter body",
            r##"<filter id="f"><feGaussianBlur stdDeviation="2"/><text x="10" y="20" font-size="nan" textLength="inf" font-family="Arial">A</text></filter>"##,
            r##"<g data-scale="position"><rect x="20" y="20" width="60" height="40" fill="#369" filter="url(#f)"/></g>"##,
        ),
    ];
    for (label, defs, apply) in cases {
        let body = format!("<defs>{defs}</defs>{apply}");
        let (out, offenders) = run_with(&body);
        assert_eq!(offenders.len(), 2, "{label}: {offenders:?}");
        assert!(
            offenders
                .iter()
                .any(|o| o == r#"text font-size non-finite number "nan""#),
            "{label}: {offenders:?}"
        );
        assert!(
            offenders
                .iter()
                .any(|o| o == r#"text textLength non-finite number "inf""#),
            "{label}: {offenders:?}"
        );
        let start = out.find("<text ").unwrap();
        let end = out[start..].find('>').unwrap() + start;
        assert!(
            out[start..end].contains(r##"font-size="nan""##),
            "{label} value kept"
        );
        assert!(
            out[start..end].contains(r##"textLength="inf""##),
            "{label} value kept"
        );
    }
}

#[test]
fn verbatim_definition_body_style_nan_still_warns_and_stays_verbatim() {
    let body = r##"<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10"><text x="1" y="5" style="font-size: nan; fill: #000" font-family="Arial">A</text></pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##;
    let (out, offenders) = run_with(body);
    assert_eq!(offenders.len(), 1, "{offenders:?}");
    assert!(
        offenders[0].contains("style token \"nan\" kept verbatim: not finite"),
        "{offenders:?}"
    );
    assert!(
        out.contains(r##"style="font-size: nan; fill: #000""##),
        "value kept verbatim: {out}"
    );
}

#[test]
fn verbatim_body_finite_text_values_are_untouched_and_silent() {
    let body = r##"<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10"><text x="1" y="5" font-size="12" font-family="Arial">A</text></pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##;
    let (out, offenders) = run_with(body);
    assert!(offenders.is_empty(), "{offenders:?}");
    let start = out.find("<text ").unwrap();
    let end = out[start..].find('>').unwrap() + start;
    assert!(
        out[start..end].contains(r##"font-size="12""##),
        "verbatim 12: {out}"
    );
}
