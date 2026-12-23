// R70: `--plot-margin` is a percentage of the canvas axis. These are the
// end-to-end geometry checks: a CLI `--plan` must agree with the written SVG's
// viewBox and cell coordinates, the default is 1.2 % on every side, a bare flag is
// the default (and still reserves the letter band), 1/4 values apply per axis,
// nesting accumulates, and a call with zero margin stays byte-for-byte the panel.

use std::fs;

use crate::common::*;

/// A single 100×80 panel with a panel box covering the whole canvas, so the cell
/// equals the panel box and the coordinate mapping stays easy to predict.
const PANEL_100_80: &str = r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<g data-scale="position"><circle cx="10" cy="20" r="3" fill="#000"/></g>
</svg>"##;

fn write_one(name: &str) -> std::path::PathBuf {
    let path = temp_path(&format!("r70_{name}.svg"));
    fs::write(&path, PANEL_100_80).unwrap();
    path
}

/// Run `plot-grid --plan` and return stdout, asserting exit 0.
fn plan(args: &[String]) -> String {
    let mut argv = args.to_vec();
    argv.push("--plan".to_string());
    let output = run_plot_grid(&argv);
    assert!(
        output.status.success(),
        "plan must succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Read one numeric attribute (`cx`, `cy`...) from the composer's output; the
/// composer prints coordinates through `format_number` (integer or 3 decimals).
fn attr(svg: &str, name: &str) -> f32 {
    let needle = format!(r#"{name}=""#);
    let start = svg
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {needle}: {svg}"))
        + needle.len();
    let end = svg[start..].find('"').unwrap();
    svg[start..start + end].parse().unwrap()
}

fn output_svg(name: &str, args: &[String]) -> String {
    let out = temp_path(&format!("r70_{name}_out.svg"));
    let mut argv = args.to_vec();
    argv.push("--output".to_string());
    argv.push(out.to_string_lossy().into_owned());
    let result = run_plot_grid(&argv);
    assert!(
        result.status.success(),
        "plot-grid must succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let svg = fs::read_to_string(&out).unwrap();
    let _ = fs::remove_file(out);
    svg
}

/// The first `canvas WxH` line of a plan.
fn canvas(plan: &str) -> (f32, f32) {
    let line = plan.lines().next().expect("a plan has a canvas line");
    let rest = line
        .strip_prefix("canvas ")
        .expect("plan starts with `canvas`");
    let (w, h) = rest.split_once('x').expect("canvas WxH");
    (w.parse().unwrap(), h.parse().unwrap())
}

/// A cell WxH on one input line: `cell <w>x<h>`.
fn cell(plan: &str) -> (f32, f32) {
    let line = plan
        .lines()
        .find(|line| line.starts_with("#0 "))
        .expect("a plan lists input #0");
    let start = line.find("cell ").expect("plan line has a cell") + "cell ".len();
    let (w, h) = line[start..]
        .split_whitespace()
        .next()
        .unwrap()
        .split_once('x')
        .unwrap();
    (w.parse().unwrap(), h.parse().unwrap())
}

#[test]
fn default_margin_is_one_point_two_percent_of_each_axis() {
    // One 100×80 panel, default width 1200, --height omitted:
    // available_w = 1200 × (1 − 0.024) = 1171.2; natural row height = 1171.2 / 1.25
    // = 936.96; H = 936.96 / (1 − 0.024) = 960.0; top/bottom = 11.52, left/right = 14.4.
    let input = write_one("default");
    let args = vec!["--input".to_string(), input.to_string_lossy().into_owned()];
    let planned = plan(&args);
    assert_eq!(canvas(&planned), (1200.0, 960.0), "{planned}");
    assert_eq!(cell(&planned), (1171.2, 936.96), "{planned}");

    let svg = output_svg("default", &args);
    assert!(svg.contains(r#"width="1200" height="960""#), "{svg}");
    // The panel is scaled by 11.712 (cell 1171.2 / panel 100); its (10, 20)
    // circle maps to x = 14.4 + 10×11.712 = 131.52 and y = 11.52 + 20×11.712 = 245.76.
    assert!(svg.contains(r#"<g data-scale="position">"#), "{svg}");
    assert!((attr(&svg, "cx") - 131.52).abs() < 0.01, "cx: {svg}");
    assert!((attr(&svg, "cy") - 245.76).abs() < 0.01, "cy: {svg}");
    let _ = fs::remove_file(input);
}

#[test]
fn explicit_one_and_four_value_percentages_follow_the_axis() {
    // 10 % on every side of a 1200-wide canvas: available_w = 960; natural row
    // height = 960 / 1.25 = 768; H = 768 / 0.8 = 960; margins 120 left/right,
    // 96 top/bottom; cell 960×768.
    let input = write_one("one");
    let args = vec![
        "--input".to_string(),
        input.to_string_lossy().into_owned(),
        "--plot-margin".to_string(),
        "10".to_string(),
    ];
    let planned = plan(&args);
    assert_eq!(canvas(&planned), (1200.0, 960.0), "{planned}");
    assert_eq!(cell(&planned), (960.0, 768.0), "{planned}");
    let svg = output_svg("one", &args);
    // Scale = 960 / 100 = 9.6 (both axes): x = 120 + 10×9.6 = 216,
    // y = 96 + 20×9.6 = 288.
    assert!((attr(&svg, "cx") - 216.0).abs() < 0.01, "cx: {svg}");
    assert!((attr(&svg, "cy") - 288.0).abs() < 0.01, "cy: {svg}");

    // Four values 10,20,30,40 = top,right,bottom,left on an explicit 1000×800:
    // left = 400, right = 200, top = 80, bottom = 240, cell = 400×480.
    let args = vec![
        "--input".to_string(),
        input.to_string_lossy().into_owned(),
        "--width".to_string(),
        "1000".to_string(),
        "--height".to_string(),
        "800".to_string(),
        "--plot-margin".to_string(),
        "10,20,30,40".to_string(),
    ];
    let planned = plan(&args);
    assert_eq!(canvas(&planned), (1000.0, 800.0), "{planned}");
    assert_eq!(cell(&planned), (400.0, 480.0), "{planned}");
    let svg = output_svg("four", &args);
    // sx = 400 / 100 = 4 and sy = 480 / 80 = 6: x = 400 + 10×4 = 440,
    // y = 80 + 20×6 = 200.
    assert!((attr(&svg, "cx") - 440.0).abs() < 0.01, "cx: {svg}");
    assert!((attr(&svg, "cy") - 200.0).abs() < 0.01, "cy: {svg}");
    let _ = fs::remove_file(input);
}

#[test]
fn bare_plot_margin_means_the_default_and_keeps_the_letter_band() {
    if !fonts_available() {
        return;
    }
    let input = write_one("bare");
    let base = vec![
        "--input".to_string(),
        input.to_string_lossy().into_owned(),
        "--width".to_string(),
        "1000".to_string(),
        "--labels".to_string(),
        "A".to_string(),
    ];
    let omitted_plan = plan(&base);
    let mut bare = base.clone();
    bare.push("--plot-margin".to_string());
    let bare_plan = plan(&bare);
    assert_eq!(
        bare_plan.lines().next(),
        omitted_plan.lines().next(),
        "bare --plot-margin must behave exactly like omitting it"
    );

    // The zero-margin baseline differs: explicit `--plot-margin 0` is not given
    // the automatic band. With --labels + explicit 0 the top is 0 and the letter
    // is moved inside (clamped), while bare/omitted reserves the band above the cell.
    let main = |name: &str, extra: &[&str]| -> String {
        let mut args: Vec<String> = base.to_vec();
        args.extend(extra.iter().map(|value| value.to_string()));
        output_svg(name, &args)
    };
    let omitted_svg = main("bare_omitted", &[]);
    let bare_svg = main("bare_bare", &["--plot-margin"]);
    let baseline = |svg: &str| -> f32 {
        let tag = svg
            .split(r#"data-svg-grid-label="0""#)
            .nth(1)
            .expect("label 0");
        let tag = &tag[..tag.find('>').unwrap()];
        let y = tag.split(r#"y=""#).nth(1).expect("label y");
        y.split('"').next().unwrap().parse().unwrap()
    };
    let omitted_y = baseline(&omitted_svg);
    let bare_y = baseline(&bare_svg);
    assert!(
        bare_y > 12.0 && (bare_y - omitted_y).abs() < 0.01,
        "the bare flag must keep the reserved band: omitted y={omitted_y}, bare y={bare_y}"
    );
    let zero_svg = main("bare_zero", &["--plot-margin", "0"]);
    let zero_y = baseline(&zero_svg);
    assert!(
        zero_y < bare_y,
        "an explicit 0 must be respected and move the letter: zero y={zero_y}, bare y={bare_y}"
    );
    let _ = fs::remove_file(input);
}

#[test]
fn nested_calls_accumulate_their_percent_margins() {
    // Two levels: the 100×80 panel is composed once with default 1.2 % (outer
    // canvas 1200×960, margins 14.4 / 11.52), then that composite is composed
    // again with default 1.2 % into a new 2400-wide canvas.
    let input = write_one("nested");
    let inner = temp_path("r70_nested_inner.svg");
    let outer = temp_path("r70_nested_outer.svg");
    let run = |args: &[String]| {
        let result = run_plot_grid(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    run(&[
        "--input".to_string(),
        input.to_string_lossy().into_owned(),
        "--output".to_string(),
        inner.to_string_lossy().into_owned(),
    ]);
    // The inner composite is 1200×960. Composing it again: available_w =
    // 2400×0.976 = 2342.4; aspect = 1200/960 = 1.25; row height = 2342.4 / 1.25 =
    // 1873.92; as a single panel its aspect stays 1.25 and a single row is
    // 2342.4 / 1.25 … wait: natural_column_weights uses the aspect, so with one
    // column the row height is available_w / natural_w_sum = 2342.4 / 1.25 =
    // 1873.92 and H = 1873.92 / 0.976 = 1920.
    let planned = plan(&[
        "--input".to_string(),
        inner.to_string_lossy().into_owned(),
        "--width".to_string(),
        "2400".to_string(),
    ]);
    assert_eq!(canvas(&planned), (2400.0, 1920.0), "{planned}");
    // Total left margin in the outer canvas = outer 1.2 % (28.8) plus the inner
    // composite's own 1.2 % (14.4) scaled by the outer scale: 2342.4 / 1200 = 1.952,
    // so the inner left margin appears as 28.1088 px → outer left + inner margin
    // = 56.9088 px. The panel content sits at x = 28.8 + 28.1088 + 10×1.952.
    run(&[
        "--input".to_string(),
        inner.to_string_lossy().into_owned(),
        "--output".to_string(),
        outer.to_string_lossy().into_owned(),
        "--width".to_string(),
        "2400".to_string(),
    ]);
    let svg = fs::read_to_string(&outer).unwrap();
    // Outer left = 1.2 % of 2400 = 28.8; inner composite (1200×960) is scaled
    // 2342.4/1200 = 1.952 into the cell, so the inner circle cx 131.52 becomes
    // 28.8 + 131.52×1.952 = 285.527; outer top = 1.2 % of 1920 = 23.04 and
    // cy = 23.04 + 245.76×1.952 = 502.763. The inner margins themselves appear as
    // 14.4×1.952 = 28.1088 on the left, so the total whitespace is 28.8 + 28.1088.
    assert!((attr(&svg, "cx") - 285.527).abs() < 0.01, "cx: {svg}");
    assert!((attr(&svg, "cy") - 502.763).abs() < 0.01, "cy: {svg}");
    let _ = fs::remove_file(input);
    let _ = fs::remove_file(inner);
    let _ = fs::remove_file(outer);
}

#[test]
fn zero_margin_plan_and_svg_match_the_old_zero_margin_geometry() {
    // `--plot-margin 0` on an explicit 200×160 canvas: the cell is the full
    // canvas and the panel is untouched (sx=sy=1).
    let input = write_one("zero");
    let args = vec![
        "--input".to_string(),
        input.to_string_lossy().into_owned(),
        "--width".to_string(),
        "200".to_string(),
        "--height".to_string(),
        "160".to_string(),
        "--ncol".to_string(),
        "1".to_string(),
        "--plot-margin".to_string(),
        "0".to_string(),
    ];
    let planned = plan(&args);
    assert_eq!(canvas(&planned), (200.0, 160.0), "{planned}");
    assert_eq!(cell(&planned), (200.0, 160.0), "{planned}");
    let svg = output_svg("zero", &args);
    // Scale 200/100 = 2 with no margin: x = 10×2 = 20, y = 20×2 = 40.
    assert!((attr(&svg, "cx") - 20.0).abs() < 0.01, "cx: {svg}");
    assert!((attr(&svg, "cy") - 40.0).abs() < 0.01, "cy: {svg}");
    let _ = fs::remove_file(input);
}

#[test]
fn extreme_percent_margins_fail_closed_and_name_the_flag() {
    let input = write_one("extreme");
    let run = |value: &str| {
        let result = run_plot_grid(&[
            "--input".to_string(),
            input.to_string_lossy().into_owned(),
            "--output".to_string(),
            temp_path("r70_extreme_out.svg")
                .to_string_lossy()
                .into_owned(),
            "--plot-margin".to_string(),
            value.to_string(),
        ]);
        assert!(!result.status.success(), "{value} must fail");
        assert_eq!(
            result.status.code(),
            Some(2),
            "{value} must be a usage/input error"
        );
        String::from_utf8_lossy(&result.stderr).into_owned()
    };
    for value in ["100", "50", "60,0,60,0", "1.2%"] {
        let stderr = run(value);
        assert!(
            stderr.contains("--plot-margin"),
            "the error must name --plot-margin for {value}: {stderr}"
        );
    }
    let stderr = run("100");
    assert!(
        stderr.contains("canvas width") || stderr.contains("canvas height"),
        "the error must say which axis/area failed: {stderr}"
    );
    let _ = fs::remove_file(input);
}
