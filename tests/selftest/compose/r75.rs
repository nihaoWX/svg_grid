//! R75 self-checks: R74 review P2-1/P2-2 at the CLI level.
//!
//! * a `<symbol>` **without** a valid viewBox is drawn in the instance's user
//!   space: its own `font-size="12"` and its child `<text>` (own or inherited,
//!   or under `<g font-size>`) follow the panel policy — `position`/`xy` 24,
//!   `none` 12. A viewBox symbol stays a verbatim definition body (12).
//! * a **verbatim** definition body (viewBox pattern, objectBoundingBox mask)
//!   still scans child `<text>`/`<tspan>` for non-finite `font-size`/`textLength`
//!   and reports W7 with the values kept verbatim (default output bytes and rc
//!   unchanged).

use std::fs;
use std::path::PathBuf;

use crate::common::*;

fn write_input(name: &str, body: &str) -> PathBuf {
    let path = temp_path(&format!("r75_{name}.svg"));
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
    let out = temp_path(&format!("r75_{name}_out.svg"));
    let (result, _) = run_cli(
        &format!("r75_{name}_out.svg"),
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

fn open_tag<'a>(svg: &'a str, tag: &str) -> &'a str {
    let start = svg
        .find(&format!("<{tag} "))
        .unwrap_or_else(|| panic!("no <{tag}> in {svg}"));
    let end = svg[start..].find('>').unwrap() + start;
    &svg[start..=end]
}

#[test]
fn symbol_without_viewbox_scales_own_and_child_text_like_the_panel() {
    for policy in ["position", "xy", "none"] {
        let want = if policy == "none" { "12" } else { "24" };
        for (child, own) in [
            (
                r##"<text x="10" y="40" fill="#000" font-family="Arial">A</text>"##,
                false,
            ),
            (
                r##"<text x="10" y="40" fill="#000" font-family="Arial" font-size="12">A</text>"##,
                true,
            ),
        ] {
            let name = format!("sym_{policy}_{own}");
            let input = write_input(
                &name,
                &format!(
                    r##"<defs><symbol id="s" font-size="12">{child}</symbol></defs><g data-scale="{policy}"><use href="#s" x="0" y="0"/></g>"##
                ),
            );
            let (result, svg) = compose_sized(&name, std::slice::from_ref(&input), "200", "160");
            assert!(
                result.status.success(),
                "{policy}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(
                tag_attr_value(&svg, "symbol", "font-size"),
                want,
                "symbol own font-size under {policy}: {svg}"
            );
            let text = open_tag(&svg, "text");
            if own {
                assert!(
                    text.contains(&format!(r##"font-size="{want}""##)),
                    "own child under {policy}: {svg}"
                );
            } else {
                // Inherited from `<symbol>` (24/12): no own font-size is emitted.
                assert!(
                    !text.contains("font-size"),
                    "inherited child under {policy}: {svg}"
                );
            }
            let _ = fs::remove_file(input);
        }
    }
    // `<g font-size="12">` nested in the symbol follows too.
    let input = write_input(
        "sym_g",
        r##"<defs><symbol id="s" font-size="12"><g font-size="12"><text x="10" y="40" fill="#000" font-family="Arial">A</text></g></symbol></defs><g data-scale="position"><use href="#s" x="0" y="0"/></g>"##,
    );
    let (result, svg) = compose_sized("sym_g", std::slice::from_ref(&input), "200", "160");
    assert!(result.status.success());
    assert!(
        svg.contains(r##"<g font-size="24">"##),
        "nested <g font-size> under position: {svg}"
    );
    let _ = fs::remove_file(input);
}

#[test]
fn symbol_with_viewbox_keeps_own_font_size_12() {
    for policy in ["position", "none", "xy"] {
        let name = format!("symvb_{policy}");
        let input = write_input(
            &name,
            &format!(
                r##"<defs><symbol id="s" viewBox="0 0 10 10" font-size="12"><text x="1" y="8" fill="#000" font-family="Arial">A</text></symbol></defs><g data-scale="{policy}"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>"##
            ),
        );
        let (result, svg) = compose_sized(&name, std::slice::from_ref(&input), "200", "160");
        assert!(result.status.success());
        assert_eq!(
            tag_attr_value(&svg, "symbol", "font-size"),
            "12",
            "viewBox symbol under {policy}: {svg}"
        );
        let _ = fs::remove_file(input);
    }
}

#[test]
fn verbatim_definition_body_text_w7_is_reported_and_values_kept() {
    // pattern viewBox (verbatim) + objectBoundingBox mask (verbatim): both
    // early-return in the walker, but their child text is still scanned.
    let cases = [
        (
            "pat_vb",
            r##"<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10"><text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text></pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>"##,
        ),
        (
            "mask_obb",
            r##"<defs><mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1"><text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>"##,
        ),
    ];
    for (name, body) in cases {
        let input = write_input(name, body);
        let (result, svg) = compose_sized(name, std::slice::from_ref(&input), "200", "160");
        assert!(
            result.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(r#"<text font-size> "nan""#)
                && stderr.contains(r#"<text textLength> "inf""#),
            "{name} W7: {stderr}"
        );
        let text = open_tag(&svg, "text");
        assert!(
            text.contains(r##"font-size="nan""##) && text.contains(r##"textLength="inf""##),
            "{name} value kept verbatim: {svg}"
        );
        let _ = fs::remove_file(input);
    }
}
