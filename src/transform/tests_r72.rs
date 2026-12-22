//! R72: review P2/P3 regression tests at the walker level.
//!
//! A  definition-body `<text>`/`<tspan>` font-size/textLength follows the
//!    body's `body_policy` gate (`xy`/`x`/`y` scale, `position`/`none` verbatim;
//!    R58 coordinate remap unchanged); `<defs><g>` via `<use>` is not a body.
//! B  absolute units pt/pc/cm/mm/in multiply and keep suffix; leading CSS
//!    comment in style is skipped; inherited `<g font-size>` scales once.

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

// ---------------------------------------------------------------------------
// R72 A: definition-body text gating (position/none verbatim, xy/x/y scale).
// ---------------------------------------------------------------------------

#[test]
fn mask_body_text_stays_verbatim_under_position_and_none() {
    // R58 keeps the definition body's coordinates untouched under position/none;
    // R72 P2 keeps its `<text>`/`<tspan>` font-size/textLength untouched too.
    for policy in ["position", "none"] {
        let out = run_in(
            &format!(
                r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" font-size="12" textLength="50">A</text></mask></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##
            ),
            DOUBLED,
        );
        assert_eq!(
            attr(&out, "text", "font-size"),
            Some("12".into()),
            "{policy}: {out}"
        );
        assert_eq!(
            attr(&out, "text", "textLength"),
            Some("50".into()),
            "{policy}: {out}"
        );
        // R58 coordinate behaviour is unchanged: position still translates the body
        // by the panel offset (x 10 -> 20, y 50 -> 100); none leaves it unchanged.
        if policy == "position" {
            assert_eq!(attr(&out, "text", "x"), Some("20".into()), "{out}");
            assert_eq!(attr(&out, "text", "y"), Some("100".into()), "{out}");
        } else {
            assert_eq!(attr(&out, "text", "x"), Some("10".into()), "{out}");
            assert_eq!(attr(&out, "text", "y"), Some("50".into()), "{out}");
        }
    }
}

#[test]
fn mask_body_text_scales_under_xy() {
    let out = run_in(
        r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" font-size="12" textLength="50">A</text></mask></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##,
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()), "{out}");
    assert_eq!(
        attr(&out, "text", "textLength"),
        Some("100".into()),
        "{out}"
    );
    assert_eq!(attr(&out, "text", "x"), Some("20".into()), "{out}");
    assert_eq!(attr(&out, "text", "y"), Some("100".into()), "{out}");
}

#[test]
fn clip_path_body_text_follows_body_policy() {
    let clip = r##"<clipPath id="c"><text x="10" y="50" font-size="12">A</text></clipPath>"##;
    let position = run_in(
        &format!(
            r##"{clip}<g data-scale="position"><rect x="0" y="0" width="100" height="80" clip-path="url(#c)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(
        attr(&position, "text", "font-size"),
        Some("12".into()),
        "{position}"
    );
    // R58: a position host still translates the body coordinates (10 -> 20, 50 -> 100).
    assert_eq!(
        attr(&position, "text", "x"),
        Some("20".into()),
        "{position}"
    );
    assert_eq!(
        attr(&position, "text", "y"),
        Some("100".into()),
        "{position}"
    );
    let none = run_in(
        &format!(
            r##"{clip}<g data-scale="none"><rect x="0" y="0" width="100" height="80" clip-path="url(#c)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(
        attr(&none, "text", "font-size"),
        Some("12".into()),
        "{none}"
    );
    assert_eq!(attr(&none, "text", "x"), Some("10".into()), "{none}");
    assert_eq!(attr(&none, "text", "y"), Some("50".into()), "{none}");
    let xy = run_in(
        &format!(
            r##"{clip}<g data-scale="xy"><rect x="0" y="0" width="100" height="80" clip-path="url(#c)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(attr(&xy, "text", "font-size"), Some("24".into()), "{xy}");
    assert_eq!(attr(&xy, "text", "x"), Some("20".into()), "{xy}");
}

#[test]
fn pattern_and_marker_body_text_follow_body_policy() {
    let pattern = r##"<pattern id="p" patternUnits="userSpaceOnUse" width="10" height="10"><text x="1" y="5" font-size="12">A</text></pattern>"##;
    let pos = run_in(
        &format!(
            r##"{pattern}<g data-scale="position"><rect width="100" height="80" fill="url(#p)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(attr(&pos, "text", "font-size"), Some("12".into()), "{pos}");
    let xy = run_in(
        &format!(
            r##"{pattern}<g data-scale="xy"><rect width="100" height="80" fill="url(#p)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(attr(&xy, "text", "font-size"), Some("24".into()), "{xy}");

    let marker = r##"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="5" refY="5"><text x="1" y="5" font-size="12">A</text></marker>"##;
    let pos_m = run_in(
        &format!(
            r##"{marker}<g data-scale="position"><path d="M0 0L100 80" marker-end="url(#mk)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(
        attr(&pos_m, "text", "font-size"),
        Some("12".into()),
        "{pos_m}"
    );
    let xy_m = run_in(
        &format!(
            r##"{marker}<g data-scale="xy"><path d="M0 0L100 80" marker-end="url(#mk)"/></g>"##
        ),
        DOUBLED,
    );
    assert_eq!(
        attr(&xy_m, "text", "font-size"),
        Some("24".into()),
        "{xy_m}"
    );
}

#[test]
fn defs_g_use_text_still_scales_under_position() {
    // A `<g>` in `<defs>` is a `<use>` target, not a mask/clipPath/pattern/marker
    // definition body, so it follows the referencing panel's position policy
    // (d1render: at 24 the scaled `<use>` matches the 2x oracle, xor 0).
    let out = run_in(
        r##"<defs><g id="g"><text x="10" y="50" font-size="12">A</text></g></defs><g data-scale="position"><use href="#g"/></g>"##,
        DOUBLED,
    );
    assert_eq!(attr(&out, "text", "font-size"), Some("24".into()), "{out}");
    assert_eq!(attr(&out, "text", "x"), Some("20".into()), "{out}");
    assert_eq!(attr(&out, "text", "y"), Some("100".into()), "{out}");
}

// ---------------------------------------------------------------------------
// R72 B: absolute units, CSS comment, inherited <g font-size>.
// ---------------------------------------------------------------------------

#[test]
fn absolute_font_size_units_multiply_and_keep_suffix() {
    for unit in ["pt", "pc", "cm", "mm", "in"] {
        let out = run_in(
            &doc(&format!(
                r##"<text x="10" y="40" font-size="12{unit}">A</text>"##
            )),
            DOUBLED,
        );
        assert_eq!(
            attr(&out, "text", "font-size"),
            Some(format!("24{unit}")),
            "{unit}: {out}"
        );
    }
}

#[test]
fn absolute_text_length_units_multiply_and_keep_suffix() {
    for unit in ["pt", "pc", "cm", "mm", "in"] {
        let out = run_in(
            &doc(&format!(
                r##"<text x="10" y="40" font-size="12" textLength="5{unit}">A</text>"##
            )),
            DOUBLED,
        );
        assert_eq!(
            attr(&out, "text", "textLength"),
            Some(format!("10{unit}")),
            "{unit}: {out}"
        );
    }
}

#[test]
fn style_leading_css_comment_is_skipped_without_breaking_declarations() {
    let out = run_in(
        &doc(r##"<text x="10" y="40" style="/* note */ font-size: 12px; fill: red">A</text>"##),
        DOUBLED,
    );
    assert_eq!(
        attr(&out, "text", "style"),
        Some("/* note */ font-size: 24px; fill: red".into())
    );
    let out2 = run_in(
        &doc(r##"<text x="10" y="40" style="fill: red; /* c */ font-size: 12pt">A</text>"##),
        DOUBLED,
    );
    assert_eq!(
        attr(&out2, "text", "style"),
        Some("fill: red; /* c */ font-size: 24pt".into())
    );
}

#[test]
fn inherited_g_font_size_scales_once() {
    let out = run_in(
        &doc(r##"<g font-size="12" fill="#000"><text x="10" y="40">A</text></g>"##),
        DOUBLED,
    );
    assert!(
        out.contains(r##"<g font-size="24" fill="#000">"##),
        "inherited g font-size scales to 24: {out}"
    );
    assert_eq!(
        attr(&out, "text", "font-size"),
        None,
        "child text has no own font-size: {out}"
    );
}
