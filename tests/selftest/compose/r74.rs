//! R74 self-checks: R73 review P2-1/P2-2/P3 at the CLI level.
//!
//! * every definition tag + `<symbol>` own `font-size` under `position` stays
//!   12; a verbatim body (viewBox pattern/marker/symbol, strokeWidth marker)
//!   stays 12 under `xy` too, while a user-space body scales to 24;
//! * `<g style="font-size: nan">` warns W7 under `position`/`none` (the
//!   warnings.md scope pin);
//! * leading-zero wrapper ids (`svg_grid-panel01`, `svg_grid-panel0`) are not
//!   reused as products: wrapped + namespaced; `X-svg_grid-panel2` is reused.

use std::fs;
use std::path::PathBuf;

use crate::common::*;

fn write_input(name: &str, body: &str) -> PathBuf {
    let path = temp_path(&format!("r74_{name}.svg"));
    fs::write(
        &path,
        format!(
            r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
{body}</svg>"##
        ),
    )
    .unwrap();
    path
}

fn compose_sized(
    name: &str,
    inputs: &[PathBuf],
    width: &str,
    height: &str,
) -> (std::process::Output, String) {
    let out = temp_path(&format!("r74_{name}_out.svg"));
    let (result, _) = run_cli(
        &format!("r74_{name}_out.svg"),
        inputs,
        &[
            "--width",
            width,
            "--height",
            height,
            "--ncol",
            "1",
            "--plot-margin",
            "0",
        ],
    );
    let svg = fs::read_to_string(&out).unwrap_or_default();
    let _ = fs::remove_file(&out);
    (result, svg)
}

#[test]
fn definition_tags_own_font_size_attr_and_style_follow_body_policy() {
    let cases = [
        (
            "filter",
            r##"<filter id="f" font-size="12">"##,
            "",
            r##"filter="url(#f)""##,
            ("24", "12"),
        ),
        (
            "linearGradient",
            r##"<linearGradient id="g" font-size="12">"##,
            r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            r##"fill="url(#g)""##,
            ("12", "12"),
        ),
        (
            "radialGradient",
            r##"<radialGradient id="g" gradientUnits="userSpaceOnUse" font-size="12">"##,
            r##"<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>"##,
            r##"fill="url(#g)""##,
            ("24", "12"),
        ),
        (
            "symbol",
            r##"<symbol id="s" viewBox="0 0 10 10" font-size="12">"##,
            r##"<text x="1" y="8" fill="#000" font-family="Arial">A</text>"##,
            r##"fill="#000""##,
            ("12", "12"),
        ),
    ];
    for (tag, open, child, apply, (xy_want, pos_want)) in cases {
        let style_open = open.replace(r##"font-size="12""##, r##"style="font-size: 12px""##);
        for policy in ["position", "none", "xy"] {
            let want = if policy == "xy" { xy_want } else { pos_want };
            for (kind, open_attr, want_attr) in [
                ("attr", open.to_string(), want.to_string()),
                ("style", style_open.clone(), format!("font-size: {want}px")),
            ] {
                let body = if tag == "symbol" {
                    format!(
                        r##"<defs>{open_attr}{child}</symbol></defs><g data-scale="{policy}"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>"##
                    )
                } else {
                    format!(
                        r##"<defs>{open_attr}{child}</{tag}></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#369" {apply}/></g>"##
                    )
                };
                let name = format!("{tag}_{policy}_{kind}");
                let input = write_input(&name, &body);
                let (result, svg) =
                    compose_sized(&name, std::slice::from_ref(&input), "200", "160");
                assert!(
                    result.status.success(),
                    "{tag} {kind} {policy}: {}",
                    String::from_utf8_lossy(&result.stderr)
                );
                let got = if kind == "attr" {
                    tag_attr_value(&svg, tag, "font-size")
                } else {
                    tag_attr_value(&svg, tag, "style")
                };
                assert_eq!(got, want_attr, "{tag} {kind} {policy}: {svg}");
                let _ = fs::remove_file(input);
            }
        }
    }
}

#[test]
fn verbatim_body_own_font_size_stays_12_under_xy() {
    // d1render scale(2) oracle: keeping 12 matches source 0/0; scaling 24
    // differs (5502 px pattern viewBox, 428 px marker viewBox, 577 px
    // strokeWidth marker, 1660 px symbol viewBox).
    let cases = [
        (
            "pattern",
            r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10" font-size="12">"##,
            r##"<text x="1" y="5" fill="#000" font-family="Arial">A</text>"##,
            r##"fill="url(#p)""##,
        ),
        (
            "marker",
            r##"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" viewBox="0 0 40 40" font-size="12">"##,
            r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
        ),
        (
            "marker",
            r##"<marker id="mk" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"##,
            r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
        ),
    ];
    for (tag, open, child, apply) in cases {
        let body = format!(
            r##"<defs>{open}{child}</{tag}></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="#369" {apply}/></g>"##
        );
        let name = format!("vb_{tag}");
        let input = write_input(&name, &body);
        let (result, svg) = compose_sized(&name, std::slice::from_ref(&input), "200", "160");
        assert!(result.status.success());
        assert_eq!(
            tag_attr_value(&svg, tag, "font-size"),
            "12",
            "{tag} verbatim body under xy: {svg}"
        );
        let _ = fs::remove_file(input);
    }
}

#[test]
fn g_style_font_size_nan_warns_under_position_and_none() {
    for policy in ["position", "none"] {
        let input = write_input(
            &format!("g_style_nan_{policy}"),
            &format!(
                r##"<g data-scale="{policy}" style="font-size: nan"><text x="10" y="40" font-family="Arial">A</text></g>"##
            ),
        );
        let (result, svg) = compose_sized(
            &format!("g_style_nan_{policy}"),
            std::slice::from_ref(&input),
            "200",
            "160",
        );
        assert!(result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("style token \"nan\" kept verbatim: not finite")
                && stderr.contains("<g font-size>"),
            "W7 style nan under {policy}: {stderr}"
        );
        assert!(
            svg.contains(r##"style="font-size: nan""##),
            "value kept verbatim under {policy}: {svg}"
        );
        let _ = fs::remove_file(input);
    }
}

#[test]
fn leading_zero_grid_ids_are_not_reused_as_wrappers() {
    for id in ["svg_grid-panel01", "svg_grid-panel0", "svg_grid-cell00"] {
        let name = format!("rz_{id}");
        let input = write_input(
            &name,
            &format!(
                r##"<g id="{id}" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>"##
            ),
        );
        let (result, svg) = compose_sized(&name, std::slice::from_ref(&input), "100", "80");
        assert!(result.status.success());
        assert!(svg.contains(r##"<g id="svg_grid-panel1">"##), "{id}: {svg}");
        assert!(svg.contains(r##"<g id="svg_grid-cell1">"##), "{id}: {svg}");
        assert!(
            svg.contains(&format!(r##"id="svg-grid-cell0-{id}""##)),
            "{id}: id is namespaced: {svg}"
        );
        let _ = fs::remove_file(input);
    }
    let input = write_input(
        "namespaced_panel2",
        r##"<g id="X-svg_grid-panel2"><g data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g></g>"##,
    );
    let (result, svg) = compose_sized(
        "namespaced_panel2",
        std::slice::from_ref(&input),
        "100",
        "80",
    );
    assert!(result.status.success());
    assert_eq!(
        svg.matches(r##"<g id="X-svg_grid-panel2">"##).count(),
        1,
        "namespaced wrapper form stays a product: {svg}"
    );
    assert_eq!(
        svg.matches(r##"<g id="svg_grid-panel1""##).count(),
        0,
        "no new panel wrapper for a namespaced product: {svg}"
    );
    let _ = fs::remove_file(input);
}
