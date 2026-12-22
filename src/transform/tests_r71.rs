//! R71/R72: `<text>`/`<tspan>` `font-size` and `textLength` scale with the panel.
//!
//! The contract (`ARCHITECTURE/tag-protocol.md`): a resize must look like the
//! same picture. `xy` and `position` use the geometric mean `sqrt(sx*sy)`, `x`
//! uses `sx`, `y` uses `sy`, `none` translates only. `circle r`, `stroke-width`
//! and other point lengths keep their old `position`/`none` behaviour.
//! R72 review P2/P3 tests live in the sibling `tests_r72.rs`.
//!
//! Measured with `d1render` at s=2 (source 100x80 -> 200x160, `font-size="12"`):
//! before x=519 md=255 ink 87 vs oracle 327; after (24) xor 0. Relative units
//! (`em`/`%`) stay verbatim (pin: no double scale).

use super::super::transform_svg;
use super::super::ScalePolicy;
use super::text_scale_factor;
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
/// sx = 2, sy = 4: every policy picks a distinct factor (geom mean sqrt(8)*12).
const ANISO: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 200.0,
    height: 320.0,
};

fn run_in(body: &str, target: Rect) -> String {
    let svg = format!(
        r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
{body}</svg>"##
    );
    let mut root = dom::parse(&svg).unwrap();
    let mut passthroughs = Passthroughs::default();
    transform_svg(&mut root, SRC, target, 0, &mut passthroughs).unwrap();
    dom::serialize(&root).unwrap()
}

fn doc(body: &str) -> String {
    format!(r##"<g data-scale="xy">{body}</g>"##)
}
fn position_doc(body: &str) -> String {
    format!(r##"<g data-scale="position">{body}</g>"##)
}
fn x_doc(body: &str) -> String {
    format!(r##"<g data-scale="x">{body}</g>"##)
}
fn y_doc(body: &str) -> String {
    format!(r##"<g data-scale="y">{body}</g>"##)
}
fn none_doc(body: &str) -> String {
    format!(r##"<g data-scale="none">{body}</g>"##)
}

fn find<'a>(svg: &'a str, tag: &str) -> &'a str {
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

#[test]
fn text_scale_factor_policy_table() {
    // xy / position / Scale: geometric mean; x / ScaleX: sx; y / ScaleY: sy;
    // none: no scaling.
    let geom = (2.0f32 * 4.0).sqrt();
    for policy in [ScalePolicy::Xy, ScalePolicy::Position, ScalePolicy::Scale] {
        let f = text_scale_factor(policy, SRC, ANISO).unwrap();
        assert!((f - geom).abs() < 1e-5, "{policy:?} -> {f}, want {geom}");
    }
    for policy in [ScalePolicy::X, ScalePolicy::ScaleX] {
        assert_eq!(
            text_scale_factor(policy, SRC, ANISO),
            Some(2.0),
            "{policy:?}"
        );
    }
    for policy in [ScalePolicy::Y, ScalePolicy::ScaleY] {
        assert_eq!(
            text_scale_factor(policy, SRC, ANISO),
            Some(4.0),
            "{policy:?}"
        );
    }
    assert_eq!(text_scale_factor(ScalePolicy::None, SRC, ANISO), None);
}

#[test]
fn xy_panel_text_font_size_scales() {
    let out = run_in(
        &doc(r##"<text x="10" y="40" font-size="12" font-family="Arial">Hello</text>"##),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()));
    assert_eq!(attr(&out, "text", "x"), Some("20".into()));
}

#[test]
fn xy_panel_text_style_font_size_scales_keeping_px() {
    let out = run_in(
        &doc(r##"<text x="10" y="40" style="font-size: 12px" font-family="Arial">Hello</text>"##),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "style"), Some("font-size: 24px".into()));
}

#[test]
fn position_panel_text_font_size_scales() {
    // `convert` wraps every `<text>` in `data-scale="position"`: without scaling
    // here a resized panel's legend overflows its box (R71 user case).
    let out = run_in(
        &position_doc(r##"<text x="10" y="40" font-size="12" font-family="Arial">Hello</text>"##),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()));
    assert_eq!(attr(&out, "text", "x"), Some("20".into()));
}

#[test]
fn position_panel_text_style_font_size_scales() {
    let out = run_in(
        &position_doc(
            r##"<text x="10" y="40" style="font-size: 12px" font-family="Arial">Hello</text>"##,
        ),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "style"), Some("font-size: 24px".into()));
}

#[test]
fn none_panel_text_font_size_stays() {
    let out = run_in(
        &none_doc(r##"<text x="10" y="40" font-size="12" font-family="Arial">Hello</text>"##),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("12".into()));
    assert_eq!(attr(&out, "text", "x"), Some("10".into()));
}

#[test]
fn x_and_y_policies_use_their_own_axis_factor() {
    let body = r##"<text x="10" y="40" font-size="12" font-family="Arial">A</text>"##;
    let x = run_in(&x_doc(body), ANISO); // sx = 2
    assert_eq!(attr(&x, "text", "font-size"), Some("24".into()));
    let y = run_in(&y_doc(body), ANISO); // sy = 4
    assert_eq!(attr(&y, "text", "font-size"), Some("48".into()));
    let xy = run_in(&doc(body), ANISO); // geometric mean sqrt(8) * 12 = 33.941
    assert_eq!(attr(&xy, "text", "font-size"), Some("33.941".into()));
    let pos = run_in(&position_doc(body), ANISO);
    assert_eq!(attr(&pos, "text", "font-size"), Some("33.941".into()));
}

#[test]
fn tspan_font_size_scales_under_xy_and_position() {
    let body =
        r##"<text x="10" y="40" font-family="Arial"><tspan font-size="12">A</tspan></text>"##;
    for wrapped in [doc(body), position_doc(body)] {
        let out = run_in(&wrapped, DOUBLED);
        assert_eq!(attr(&out, "tspan", "font-size"), Some("24".into()));
    }
}

#[test]
fn text_length_scales_and_keeps_the_px_suffix() {
    let out = run_in(
        &doc(
            r##"<text x="10" y="40" font-size="12" textLength="50px" font-family="Arial">Hello</text>"##,
        ),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "textLength"), Some("100px".into()));
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()));
    let unitless = run_in(
        &position_doc(r##"<text x="10" y="40" textLength="50" font-family="Arial">Hi</text>"##),
        DOUBLED,
    );
    assert_eq!(attr(&unitless, "text", "textLength"), Some("100".into()));
}

#[test]
fn relative_font_size_units_are_left_verbatim() {
    // `1.5em` and `120%` are relative to the parent/initial font size: multiplying
    // them by the panel factor would double-scale. Both spellings stay verbatim.
    for size in [r#"font-size="1.5em""#, r#"font-size="120%""#] {
        let body = format!(r##"<text x="10" y="40" {size} font-family="Arial">A</text>"##);
        for wrapped in [doc(&body), position_doc(&body)] {
            let out = run_in(&wrapped, ANISO);
            let want = size.split_once('=').unwrap().1;
            assert_eq!(
                attr(&out, "text", "font-size"),
                Some(want.trim_matches('"').into())
            );
        }
    }
    for style in ["font-size: 1.5em", "font-size: 120%"] {
        let body = format!(r##"<text x="10" y="40" style="{style}" font-family="Arial">A</text>"##);
        let out = run_in(&doc(&body), ANISO);
        assert_eq!(attr(&out, "text", "style"), Some(style.into()));
    }
}

#[test]
fn unparseable_text_lengths_are_left_verbatim_without_a_hard_error() {
    // Old lenient behaviour for panel text: garbage is kept, not promoted to an
    // error for corpora that previously passed.
    let out = run_in(
        &doc(
            r##"<text x="10" y="40" font-size="abc" textLength="bogus" font-family="Arial">A</text>"##,
        ),
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("abc".into()));
    assert_eq!(attr(&out, "text", "textLength"), Some("bogus".into()));
    let unknown_unit = run_in(
        &doc(
            r##"<text x="10" y="40" font-size="12pt" textLength="5em" font-family="Arial">A</text>"##,
        ),
        DOUBLED,
    );
    // R72: `pt` is an absolute CSS length and scales with the panel (12pt→24pt);
    // relative units (`em`) stay verbatim.
    assert_eq!(
        attr(&unknown_unit, "text", "font-size"),
        Some("24pt".into())
    );
    assert_eq!(
        attr(&unknown_unit, "text", "textLength"),
        Some("5em".into())
    );
    for unit in ["pt", "pc", "cm", "mm", "in"] {
        let body =
            format!(r##"<text x="10" y="40" font-size="12{unit}" font-family="Arial">A</text>"##);
        let out = run_in(&doc(&body), DOUBLED);
        assert_eq!(
            attr(&out, "text", "font-size"),
            Some(format!("24{unit}")),
            "{unit}"
        );
    }
    for relative in ["rem", "%", "em", "ex"] {
        let body = format!(
            r##"<text x="10" y="40" font-size="12{relative}" font-family="Arial">A</text>"##
        );
        let out = run_in(&doc(&body), DOUBLED);
        assert_eq!(
            attr(&out, "text", "font-size"),
            Some(format!("12{relative}")),
            "{relative}"
        );
    }
}

#[test]
fn non_finite_text_font_size_is_kept_verbatim_and_reported() {
    let svg = r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<g data-scale="xy"><text x="10" y="40" font-size="nan">A</text></g></svg>"##;
    let mut root = dom::parse(svg).unwrap();
    let mut passthroughs = Passthroughs::default();
    transform_svg(&mut root, SRC, DOUBLED, 0, &mut passthroughs).unwrap();
    let out = dom::serialize(&root).unwrap();
    assert_eq!(attr(&out, "text", "font-size"), Some("nan".into()));
    assert!(
        passthroughs
            .offenders()
            .iter()
            .any(|o| o.attr == "font-size"),
        "{:?}",
        passthroughs.offenders()
    );
}

#[test]
fn position_still_leaves_radius_and_stroke_width_unscaled() {
    // R71 changed text only: point radius and stroke width still do NOT scale
    // under `position` (the geometric mean applies to `font-size`/`textLength`).
    let out = run_in(
        &position_doc(
            r##"<circle cx="10" cy="10" r="5" stroke-width="2" fill="#000000"/><text x="10" y="40" font-size="12">A</text>"##,
        ),
        DOUBLED,
    );
    assert_eq!(attr(&out, "circle", "r"), Some("5".into()));
    assert_eq!(attr(&out, "circle", "stroke-width"), Some("2".into()));
    assert_eq!(attr(&out, "circle", "cx"), Some("20".into()));
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()));
}
