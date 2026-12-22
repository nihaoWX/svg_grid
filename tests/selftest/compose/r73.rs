//! R73 self-checks: R72 review P1-1/P2-1/P3-1 at the CLI level.
//!
//! * a definition element's own inherited `font-size` (attr and style) follows
//!   the body policy (`position`/`none` keep 12, `xy` scales to 24 at s=2);
//! * non-finite `font-size`/`textLength` on a definition body still print W7
//!   under `position`/`none` and leave the value verbatim;
//! * `<g font-size="nan">` records the intentional new W7;
//! * anchored wrapper ids only: false-positive ids such as `foo-svg_grid-cell`
//!   or `svg_grid-decor` are not reused as existing svg_grid grouping.

use std::fs;
use std::path::PathBuf;

use crate::common::*;

fn write_input(name: &str, body: &str) -> PathBuf {
    let path = temp_path(&format!("r73_{name}.svg"));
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
    let out = temp_path(&format!("r73_{name}_out.svg"));
    let (result, _) = run_cli(
        &format!("r73_{name}_out.svg"),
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
fn definition_own_font_size_attr_and_style_follow_body_policy() {
    let cases = [
        (
            "mask",
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" font-size="12">"##,
            r##"<rect x="0" y="0" width="100" height="80" fill="#fff"/><text x="10" y="20" fill="#000" font-family="Arial">A</text>"##,
            r##"mask="url(#m)""##,
        ),
        (
            "clipPath",
            r##"<clipPath id="c" font-size="12">"##,
            r##"<text x="10" y="20" font-family="Arial">A</text>"##,
            r##"clip-path="url(#c)""##,
        ),
        (
            "pattern",
            r##"<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">"##,
            r##"<text x="1" y="5" font-family="Arial">A</text>"##,
            r##"fill="url(#p)""##,
        ),
        (
            "marker",
            r##"<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">"##,
            r##"<text x="0" y="20" fill="#000" font-family="Arial">A</text>"##,
            r##"marker-end="url(#mk)" stroke="#000" stroke-width="2""##,
        ),
    ];
    for (tag, open, child, apply) in cases {
        let style_open = open.replace(r##"font-size="12""##, r##"style="font-size: 12px""##);
        for policy in ["position", "none", "xy"] {
            for (kind, open_attr, want) in [
                (
                    "attr",
                    open.to_string(),
                    if policy == "xy" { "24" } else { "12" }.to_string(),
                ),
                (
                    "style",
                    style_open.clone(),
                    if policy == "xy" {
                        "font-size: 24px".to_string()
                    } else {
                        "font-size: 12px".to_string()
                    },
                ),
            ] {
                let body = format!(
                    r##"<defs>{open_attr}{child}</{tag}></defs><g data-scale="{policy}"><rect x="0" y="0" width="100" height="80" fill="#369" {apply}/></g>"##
                );
                let input = write_input(&format!("{tag}_{policy}_{kind}"), &body);
                let (result, svg) = compose_sized(
                    &format!("{tag}_{policy}_{kind}"),
                    std::slice::from_ref(&input),
                    "200",
                    "160",
                );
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
                assert_eq!(got, want, "{tag} {kind} {policy}: {svg}");
                let _ = fs::remove_file(input);
            }
        }
    }
}

#[test]
fn non_finite_definition_body_text_warns_without_rewriting() {
    let input = write_input(
        "mask_nf_pos",
        r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" font-size="nan" textLength="inf">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##,
    );
    let (result, svg) = compose_sized("mask_nf_pos", std::slice::from_ref(&input), "200", "160");
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("2 attributes could not be rewritten, kept verbatim")
            && stderr.contains("<text font-size>")
            && stderr.contains("<text textLength>"),
        "W7 must survive position: {stderr}"
    );
    assert_eq!(tag_attr_value(&svg, "text", "font-size"), "nan", "{svg}");
    assert_eq!(tag_attr_value(&svg, "text", "textLength"), "inf", "{svg}");
    let _ = fs::remove_file(input);

    let input = write_input(
        "mask_nf_none",
        r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" style="font-size: nan; fill: #000">A</text></mask></defs><g data-scale="none"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##,
    );
    let (result, svg) = compose_sized("mask_nf_none", std::slice::from_ref(&input), "200", "160");
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("style token \"nan\" kept verbatim: not finite"),
        "W7 style must survive none: {stderr}"
    );
    assert_eq!(
        tag_attr_value(&svg, "text", "style"),
        "font-size: nan; fill: #000",
        "{svg}"
    );
    let _ = fs::remove_file(input);
}

#[test]
fn g_font_size_nan_warns_with_the_intentional_new_w7() {
    let input = write_input(
        "g_nan",
        r##"<g data-scale="xy" font-size="nan"><text x="10" y="40" font-family="Arial">A</text></g>"##,
    );
    let (result, svg) = compose_sized("g_nan", std::slice::from_ref(&input), "200", "160");
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("1 attribute could not be rewritten, kept verbatim")
            && stderr.contains("<g font-size>")
            && stderr.contains("non-finite number \"nan\""),
        "g font-size=nan warns: {stderr}"
    );
    assert!(
        svg.contains(r#"<g data-scale="xy" font-size="nan">"#),
        "inner g keeps font-size=nan verbatim: {svg}"
    );
    let _ = fs::remove_file(input);
}

#[test]
fn false_positive_grid_ids_are_not_reused_as_wrappers() {
    for id in [
        "foo-svg_grid-cell",
        "my-svg_grid-panel",
        "svg_grid-decor",
        "svg_grid-notes",
    ] {
        let input = write_input(
            &format!("fp_{id}"),
            &format!(
                r##"<g id="{id}" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>"##
            ),
        );
        let name = format!("fp_{id}");
        let (result, svg) = compose_sized(&name, std::slice::from_ref(&input), "100", "80");
        assert!(
            result.status.success(),
            "{id}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(svg.contains(r##"<g id="svg_grid-panel1">"##), "{id}: {svg}");
        assert!(svg.contains(r##"<g id="svg_grid-cell1">"##), "{id}: {svg}");
        assert!(
            svg.contains(&format!(r##"id="svg-grid-cell0-{id}""##)),
            "{id}: id is namespaced: {svg}"
        );
        let _ = fs::remove_file(input);
    }
    let input = write_input(
        "exact_wrapper",
        r##"<g id="svg_grid-cell1"><g id="svg_grid-panel1" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g></g>"##,
    );
    let (result, svg) = compose_sized("exact_wrapper", std::slice::from_ref(&input), "100", "80");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        svg.matches(r##"<g id="svg_grid-cell1">"##).count(),
        1,
        "{svg}"
    );
    assert_eq!(
        svg.matches(r##"<g id="svg_grid-panel1""##).count(),
        1,
        "{svg}"
    );
    let _ = fs::remove_file(input);
}
