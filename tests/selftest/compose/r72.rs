//! R72 self-checks: R71 review P2/P3 plus the three svg_grid wrapper groups,
//! composite reuse and pretty XML serialization (the lib unit tests in
//! `src/transform/tests_r71.rs` cover the same rules at the walker level).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;

use crate::common::*;

fn compose(inputs: &[PathBuf], out: &Path, width: &str, height: &str, ncol: &str, extra: &[&str]) {
    let mut args: Vec<String> = Vec::new();
    for input in inputs {
        args.push("--input".into());
        args.push(input.to_string_lossy().into_owned());
    }
    args.extend(
        [
            "--output",
            out.to_str().unwrap(),
            "--width",
            width,
            "--height",
            height,
            "--ncol",
            ncol,
            "--plot-margin",
            "0",
        ]
        .iter()
        .map(|value| value.to_string()),
    );
    args.extend(extra.iter().map(|value| value.to_string()));
    let result = run_plot_grid(&args);
    assert!(
        result.status.success(),
        "plot-grid failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn write_panel(name: &str, body: &str) -> PathBuf {
    let path = temp_path(name);
    fs::write(
        &path,
        format!(
            r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
{body}
</svg>"##
        ),
    )
    .unwrap();
    path
}

fn group_ids(svg: &str) -> Vec<String> {
    svg.split("<g id=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .filter(|id| id.starts_with("svg_grid-"))
        .map(str::to_string)
        .collect()
}

#[test]
fn definition_body_text_stays_verbatim_under_position_and_none() {
    let mask = r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="20" font-size="12" textLength="50">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>"##;
    for policy in ["position", "none", "xy"] {
        let input = write_panel(
            &format!("r72_mask_{policy}.svg"),
            &mask.replace("position", policy),
        );
        let out = temp_path(&format!("r72_mask_{policy}_out.svg"));
        compose(std::slice::from_ref(&input), &out, "200", "160", "1", &[]);
        let svg = fs::read_to_string(&out).unwrap();
        let want = if policy == "xy" { "24" } else { "12" };
        assert_eq!(
            tag_attr_value(&svg, "text", "font-size"),
            want,
            "{policy}: {svg}"
        );
        assert_eq!(
            tag_attr_value(&svg, "text", "textLength"),
            if policy == "xy" { "100" } else { "50" },
            "{policy}: {svg}"
        );
        let _ = fs::remove_file(input);
        let _ = fs::remove_file(out);
    }
    // A clipPath body follows the same body_policy gate.
    let clip = write_panel(
        "r72_clip_position.svg",
        r##"<clipPath id="c"><text x="10" y="20" font-size="12">A</text></clipPath><g data-scale="position"><rect x="0" y="0" width="100" height="80" clip-path="url(#c)"/></g>"##,
    );
    let out = temp_path("r72_clip_position_out.svg");
    compose(std::slice::from_ref(&clip), &out, "200", "160", "1", &[]);
    let svg = fs::read_to_string(&out).unwrap();
    assert_eq!(tag_attr_value(&svg, "text", "font-size"), "12", "{svg}");
    let _ = fs::remove_file(clip);
    let _ = fs::remove_file(out);
}

#[test]
fn absolute_units_css_comment_and_inherited_g_font_size() {
    for unit in ["pt", "pc", "cm", "mm", "in"] {
        let input = write_panel(
            &format!("r72_unit_{unit}.svg"),
            &format!(
                r##"<g data-scale="xy"><text x="10" y="20" font-size="12{unit}">A</text></g>"##
            ),
        );
        let out = temp_path(&format!("r72_unit_{unit}_out.svg"));
        compose(std::slice::from_ref(&input), &out, "200", "160", "1", &[]);
        let svg = fs::read_to_string(&out).unwrap();
        assert_eq!(
            tag_attr_value(&svg, "text", "font-size"),
            format!("24{unit}"),
            "{unit}: {svg}"
        );
        let _ = fs::remove_file(input);
        let _ = fs::remove_file(out);
    }
    let input = write_panel(
        "r72_comment_gfont.svg",
        r##"<g data-scale="xy" font-size="12"><text x="10" y="20" style="/* c */ font-size: 12px; fill: red">A</text></g>"##,
    );
    let out = temp_path("r72_comment_gfont_out.svg");
    compose(std::slice::from_ref(&input), &out, "200", "160", "1", &[]);
    let svg = fs::read_to_string(&out).unwrap();
    assert!(svg.contains(r##"font-size="24""##), "{svg}");
    assert!(
        svg.contains(r#"style="/* c */ font-size: 24px; fill: red""#),
        "{svg}"
    );
    let _ = fs::remove_file(input);
    let _ = fs::remove_file(out);
}

#[test]
fn output_has_three_svg_grid_group_layers_with_spacers_and_empty_labels() {
    if !fonts_available() {
        return;
    }
    let a = write_panel(
        "r72_group_a.svg",
        r##"<g data-scale="xy"><rect x="10" y="10" width="40" height="30" fill="#3366cc"/></g>"##,
    );
    let b = write_panel(
        "r72_group_b.svg",
        r##"<g data-scale="position"><circle cx="50" cy="40" r="3" fill="#000"/></g>"##,
    );
    let out = temp_path("r72_group_out.svg");
    compose(
        &[a.clone(), PathBuf::from("none"), b.clone()],
        &out,
        "300",
        "80",
        "3",
        &["--labels", "A,,C", "--label-fontfamily", "Arial"],
    );
    let svg = fs::read_to_string(&out).unwrap();
    assert_eq!(
        group_ids(&svg),
        vec![
            "svg_grid-cell1",
            "svg_grid-panel1",
            "svg_grid-labels1",
            "svg_grid-cell2",
            "svg_grid-cell3",
            "svg_grid-panel2",
            "svg_grid-labels2",
        ],
        "{svg}"
    );
    assert!(
        svg.contains(r#"<g id="svg_grid-cell2"/>"#),
        "empty spacer still occupies cell 2: {svg}"
    );
    assert!(!svg.contains(r#"data-svg-grid-cell="1""#), "{svg}");
    let cell1 = &svg[svg.find(r#"<g id="svg_grid-cell1">"#).unwrap()
        ..svg.find(r#"<g id="svg_grid-cell2"#).unwrap()];
    assert!(cell1.find("svg_grid-panel1") < cell1.find("svg_grid-labels1"));
    assert!(svg.contains(r#"<text data-svg-grid-label="0" data-scale="position""#));
    let _ = fs::remove_file(a);
    let _ = fs::remove_file(b);
    let _ = fs::remove_file(out);
}

#[test]
fn composite_product_reused_without_extra_wrapper_and_ids_unique() {
    if !fonts_available() {
        return;
    }
    let a = write_panel(
        "r72_reuse_a.svg",
        r##"<g data-scale="xy"><rect x="10" y="10" width="40" height="30" fill="#3366cc"/></g>"##,
    );
    let b = write_panel(
        "r72_reuse_b.svg",
        r##"<g data-scale="position"><circle cx="50" cy="40" r="3" fill="#000"/></g>"##,
    );
    let first = temp_path("r72_reuse_first.svg");
    let second = temp_path("r72_reuse_second.svg");
    compose(&[a.clone(), b.clone()], &first, "100", "80", "2", &[]);
    compose(std::slice::from_ref(&first), &second, "100", "80", "1", &[]);
    let s1 = fs::read_to_string(&first).unwrap();
    let s2 = fs::read_to_string(&second).unwrap();
    assert_eq!(s1, s2, "a sole composite input is reused wholesale");
    assert_eq!(
        group_ids(&s2),
        vec![
            "svg_grid-cell1",
            "svg_grid-panel1",
            "svg_grid-cell2",
            "svg_grid-panel2"
        ]
    );
    assert_eq!(s2.matches(r#"data-svg-grid-cell="0""#).count(), 1, "{s2}");

    let mixed = temp_path("r72_reuse_mixed.svg");
    compose(
        &[first.clone(), a.clone()],
        &mixed,
        "400",
        "80",
        "2",
        &["--labels", "A,B", "--label-fontfamily", "Arial"],
    );
    let s3 = fs::read_to_string(&mixed).unwrap();
    assert_eq!(
        group_ids(&s3),
        vec![
            "svg_grid-cell1",
            "svg_grid-panel1",
            "svg_grid-labels1",
            "svg_grid-cell2",
            "svg_grid-panel2",
            "svg_grid-labels2",
        ],
        "{s3}"
    );
    assert!(
        s3.contains("id=\"svg-grid-cell0-svg_grid-panel1\"")
            && s3.contains("id=\"svg-grid-cell0-svg_grid-cell1\""),
        "inner composite ids namespaced once: {s3}"
    );
    let mut ids: Vec<&str> = s3
        .split("id=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count, "ids must be unique: {s3}");
    for file in [a, b, first, second, mixed] {
        let _ = fs::remove_file(file);
    }
}

#[test]
fn pretty_xml_indents_groups_keeps_text_inline_and_svgz_matches() {
    let a = write_panel(
        "r72_pretty.svg",
        r##"<g data-scale="xy"><rect x="10" y="10" width="40" height="30" fill="#3366cc"/><text x="10" y="60" font-size="12" font-family="Arial">Hi <tspan x="10" dy="0">there</tspan></text></g>"##,
    );
    let out = temp_path("r72_pretty_out.svg");
    let svgz = temp_path("r72_pretty_out.svgz");
    compose(
        &[a.clone(), a.clone()],
        &out,
        "200",
        "80",
        "2",
        &["--output-svgz", svgz.to_str().unwrap()],
    );
    let svg = fs::read_to_string(&out).unwrap();
    assert!(
        svg.contains("  <g id=\"svg_grid-cell1\">\n    <g id=\"svg_grid-panel1\">\n      <g data-svg-grid-cell=\"0\">"),
        "{svg}"
    );
    assert!(svg.contains(">Hi <tspan"), "text stays inline: {svg}");
    assert!(
        svg.ends_with("</svg>\n") && svg.matches("</svg>").count() == 1 && !svg.contains("\n\n")
    );
    let mut decoder = GzDecoder::new(fs::File::open(&svgz).unwrap());
    let mut decoded = String::new();
    decoder.read_to_string(&mut decoded).unwrap();
    assert_eq!(decoded, svg, "svgz decompresses to the same serialized SVG");
    let _ = fs::remove_file(a);
    let _ = fs::remove_file(out);
    let _ = fs::remove_file(svgz);
}
