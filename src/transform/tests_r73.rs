//! R73: R72 review P1-1/P2-1 regression tests at the walker level.
//!
//! P1-1: a definition element's **own** inherited `font-size` (attribute and
//! inline style) follows the same `body_policy` gate as its children:
//! `position`/`none` keep `<mask>/<clipPath>/<pattern>/<marker font-size="12">`
//! at 12, `xy`/`x`/`y` scale it (R72 had mistakenly scaled the definition
//! element itself under `position`/`none`). `in_defs` is NOT gated: a plain
//! `<g font-size="12">` in `<defs>` still scales with the referencing panel.
//!
//! P2-1: a `None` factor still scans definition-body `<text>/<tspan>`
//! `font-size`/`textLength` (attribute and style) for non-finite values and
//! records W7 without rewriting the value; `<g font-size="nan">` always warns
//! W7 (an intentional new warning vs the pre-R72 base).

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
const ANISO: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 200.0,
    height: 320.0,
};

fn run_with(body: &str, target: Rect) -> (String, Vec<String>) {
    let svg = format!(
        r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
{body}</svg>"##
    );
    let mut root = dom::parse(&svg).unwrap();
    let mut passthroughs = Passthroughs::default();
    transform_svg(&mut root, SRC, target, 0, &mut passthroughs).unwrap();
    let offenders = passthroughs
        .offenders()
        .iter()
        .map(|p| format!("{} {} {}", p.element, p.attr, p.detail))
        .collect();
    (dom::serialize(&root).unwrap(), offenders)
}

fn run_in(body: &str, target: Rect) -> String {
    run_with(body, target).0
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

fn mask_doc(open: &str, policy: &str) -> String {
    format!(
        r##"<defs>{open}<rect x="0" y="0" width="100" height="80" fill="#fff"/><text x="10" y="20" fill="#000" font-family="Arial">A</text></mask></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>"##
    )
}

fn clip_doc(open: &str, policy: &str) -> String {
    format!(
        r##"<defs>{open}<text x="10" y="20" font-family="Arial">A</text></clipPath></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#369" clip-path="url(#c)"/></g>"##
    )
}

fn pattern_doc(open: &str, policy: &str) -> String {
    format!(
        r##"<defs>{open}<text x="1" y="5" font-family="Arial">A</text></pattern></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##
    )
}

fn marker_doc(open: &str, policy: &str) -> String {
    format!(
        r##"<defs>{open}<text x="0" y="20" fill="#000" font-family="Arial">A</text></marker></defs><g data-scale="{policy}"><path d="M20 80 L180 80" stroke="#000" stroke-width="2" marker-end="url(#mk)"/></g>"##
    )
}

#[test]
fn definition_own_font_size_is_verbatim_under_position_and_none() {
    let opens = ["mask", "clipPath", "pattern", "marker"];
    for tag in opens {
        let attr_open = match tag {
            "mask" => {
                r#"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" font-size="12">"#
            }
            "clipPath" => r#"<clipPath id="c" font-size="12">"#,
            "pattern" => {
                r#"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">"#
            }
            "marker" => {
                r#"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"#
            }
            _ => unreachable!(),
        };
        let style_open = attr_open.replace(r#"font-size="12""#, r#"style="font-size: 12px""#);
        for policy in ["position", "none"] {
            let doc = match tag {
                "mask" => mask_doc(attr_open, policy),
                "clipPath" => clip_doc(attr_open, policy),
                "pattern" => pattern_doc(attr_open, policy),
                "marker" => marker_doc(attr_open, policy),
                _ => unreachable!(),
            };
            let out = run_in(&doc, DOUBLED);
            assert_eq!(
                attr(&out, tag, "font-size"),
                Some("12".into()),
                "{tag} attr {policy}: {out}"
            );
            let style_doc = match tag {
                "mask" => mask_doc(&style_open, policy),
                "clipPath" => clip_doc(&style_open, policy),
                "pattern" => pattern_doc(&style_open, policy),
                "marker" => marker_doc(&style_open, policy),
                _ => unreachable!(),
            };
            let style_out = run_in(&style_doc, DOUBLED);
            assert_eq!(
                attr(&style_out, tag, "style"),
                Some("font-size: 12px".into()),
                "{tag} style {policy}: {style_out}"
            );
        }
    }
}

#[test]
fn definition_own_font_size_scales_under_xy_x_y() {
    let mask = |policy: &str| {
        mask_doc(
            r#"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" font-size="12">"#,
            policy,
        )
    };
    let xy = run_in(&mask("xy"), DOUBLED);
    assert_eq!(attr(&xy, "mask", "font-size"), Some("24".into()));
    let x = run_in(&mask("x"), ANISO);
    assert_eq!(attr(&x, "mask", "font-size"), Some("24".into()));
    let y = run_in(&mask("y"), ANISO);
    assert_eq!(attr(&y, "mask", "font-size"), Some("48".into()));
    let clip = run_in(
        &clip_doc(r#"<clipPath id="c" style="font-size: 12px">"#, "xy"),
        DOUBLED,
    );
    assert_eq!(
        attr(&clip, "clipPath", "style"),
        Some("font-size: 24px".into())
    );
    let pattern = run_in(
        &pattern_doc(
            r#"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">"#,
            "xy",
        ),
        DOUBLED,
    );
    assert_eq!(attr(&pattern, "pattern", "font-size"), Some("24".into()));
    let marker = run_in(
        &marker_doc(
            r#"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" style="font-size: 12px">"#,
            "xy",
        ),
        DOUBLED,
    );
    assert_eq!(
        attr(&marker, "marker", "style"),
        Some("font-size: 24px".into())
    );
}

#[test]
fn defs_g_via_use_still_scales_under_position() {
    // R73 P1-1: `in_defs` must not be gated with `is_def`: a plain `<g>` inside
    // `<defs>` is a `<use>` target, and its inherited font-size follows the
    // referencing panel (position still scales text to 24 at s=2).
    let out = run_in(
        r##"<defs><g id="label" font-size="12" style="font-size: 12px"><text x="10" y="40" font-family="Arial">A</text></g></defs><g data-scale="position"><use href="#label" x="0" y="0"/></g>"##,
        DOUBLED,
    );
    assert_eq!(attr(&out, "g", "font-size"), Some("24".into()), "{out}");
    assert_eq!(
        attr(&out, "g", "style"),
        Some("font-size: 24px".into()),
        "{out}"
    );
}

#[test]
fn owner_definition_scales_mask_and_marker_only_for_user_space() {
    // A marker with default `markerUnits="strokeWidth"` (or a viewBox) keeps the
    // body verbatim; its own font-size follows the same `body_policy` gate.
    // Under xy the user-space marker scales; the strokeWidth one does not.
    let stroke = run_in(
        &marker_doc(
            r#"<marker id="mk" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"#,
            "xy",
        ),
        DOUBLED,
    );
    // R74: `markerUnits` default is strokeWidth, so the whole body scales with
    // the (already scaled) stroke width; its own inherited font-size is in those
    // marker units and stays verbatim 12 under xy too (d1render oracle: 12 vs
    // 24 differs by 577 px). A user-space marker still scales to 24 (tested in
    // `definition_own_font_size_is_verbatim_under_position_and_none`).
    assert_eq!(
        attr(&stroke, "marker", "font-size"),
        Some("12".into()),
        "{stroke}"
    );
}

#[test]
fn non_finite_definition_body_text_warns_under_position_and_none() {
    let body = |policy: &str| {
        format!(
            r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" font-size="nan" textLength="inf">A</text></mask></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##
        )
    };
    for policy in ["position", "none"] {
        let (out, offenders) = run_with(&body(policy), DOUBLED);
        assert_eq!(offenders.len(), 2, "{policy}: {offenders:?}");
        assert!(
            offenders
                .iter()
                .any(|o| o == r#"text font-size non-finite number "nan""#),
            "{offenders:?}"
        );
        assert!(
            offenders
                .iter()
                .any(|o| o == r#"text textLength non-finite number "inf""#),
            "{offenders:?}"
        );
        assert_eq!(attr(&out, "text", "font-size"), Some("nan".into()), "{out}");
        assert_eq!(
            attr(&out, "text", "textLength"),
            Some("inf".into()),
            "{out}"
        );
    }
    // xy scales finite values but non-finite stay verbatim and warn too.
    let (out, offenders) = run_with(&body("xy"), DOUBLED);
    assert_eq!(offenders.len(), 2, "{offenders:?}");
    assert_eq!(attr(&out, "text", "font-size"), Some("nan".into()));
}

#[test]
fn non_finite_style_font_size_on_definition_body_warns_under_position() {
    let doc = r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" style="font-size: nan; fill: #000">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##;
    let (out, offenders) = run_with(doc, DOUBLED);
    assert_eq!(offenders.len(), 1, "{offenders:?}");
    assert!(
        offenders[0].contains("style token \"nan\" kept verbatim: not finite"),
        "{offenders:?}"
    );
    assert_eq!(
        attr(&out, "text", "style"),
        Some("font-size: nan; fill: #000".into()),
        "{out}"
    );
}

#[test]
fn g_font_size_nan_warns_as_an_intentional_new_warning() {
    // R73 P2-1 decision: `<g font-size="nan">` now records W7 under a scaling
    // policy (the value would be rewritten but is non-finite); the pre-R72 base
    // was silent because it did not scale inherited g font-size at all. Keep
    // the warning (documented in ARCHITECTURE/warnings.md) and test both the
    // policy and the kept value.
    let (out, offenders) = run_with(
        r##"<g data-scale="xy" font-size="nan"><text x="10" y="40" font-family="Arial">A</text></g>"##,
        DOUBLED,
    );
    assert_eq!(offenders.len(), 1, "{offenders:?}");
    assert_eq!(offenders[0], r#"g font-size non-finite number "nan""#);
    assert_eq!(attr(&out, "g", "font-size"), Some("nan".into()));
    assert_eq!(attr(&out, "text", "x"), Some("20".into()));
}

#[test]
fn sense_check_position_body_text_inherits_definition_font_size_without_doubling() {
    // Regression guard for the original R72 P1-1 symptom: `<mask font-size="12">`
    // with a child `<text>` that has no own font-size must stay at 12 under
    // position (never 24), and child coordinates still remap.
    let out = run_in(
        &mask_doc(
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" font-size="12">"##,
            "position",
        ),
        DOUBLED,
    );
    assert_eq!(attr(&out, "mask", "font-size"), Some("12".into()), "{out}");
    assert_eq!(
        attr(&out, "text", "font-size"),
        None,
        "child inherits, own attr absent: {out}"
    );
    assert_eq!(attr(&out, "text", "x"), Some("20".into()), "{out}");
    assert_eq!(attr(&out, "text", "y"), Some("40".into()), "{out}");
}
