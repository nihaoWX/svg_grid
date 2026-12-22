// --------------------------------------------------------------------------- #
// Non-fatal warnings (stderr, exit code stays 0, output unchanged).
// --------------------------------------------------------------------------- #

use std::fs;

use crate::common::*;
use crate::font_registry::require_font;

/// The assertions in this file describe the **diagnostic** surface, so every run
/// below opts into it explicitly. Without `--verbose` a successful run is silent
/// (covered once by `diagnostics_are_silent_by_default_and_verbose_restores_them`).
fn run_cli(
    name: &str,
    inputs: &[std::path::PathBuf],
    extra: &[&str],
) -> (std::process::Output, std::path::PathBuf) {
    let mut with_verbose = extra.to_vec();
    with_verbose.push("--verbose");
    crate::common::run_cli(name, inputs, &with_verbose)
}

#[test]
fn diagnostics_are_silent_by_default_and_verbose_restores_them() {
    let panels = write_panels(&["quiet_verbose"]);
    let build = |out: &std::path::Path, verbose: bool| -> Vec<String> {
        let mut args: Vec<String> = vec![
            "--input".to_string(),
            panels[0].to_string_lossy().into_owned(),
            "--output".to_string(),
            out.to_string_lossy().into_owned(),
            "--width".to_string(),
            "1000".to_string(),
            "--height".to_string(),
            "800".to_string(),
            "--ncol".to_string(),
            "1".to_string(),
            "--plot-margin".to_string(),
            "0".to_string(),
        ];
        if verbose {
            args.push("--verbose".to_string());
        }
        args
    };

    let quiet_out = temp_path("diagnostics_quiet.svg");
    let quiet = run_plot_grid(&build(&quiet_out, false));
    assert!(
        quiet.status.success(),
        "a warning must not change the exit code"
    );
    assert_eq!(
        quiet.stderr.len(),
        0,
        "without --verbose a successful run must be silent, got: {}",
        String::from_utf8_lossy(&quiet.stderr)
    );

    let loud_out = temp_path("diagnostics_loud.svg");
    let loud = run_plot_grid(&build(&loud_out, true));
    assert!(loud.status.success());
    let stderr = String::from_utf8_lossy(&loud.stderr);
    assert!(
        stderr.contains("scaled by the layout") && stderr.contains("non-fatal warning(s)"),
        "--verbose must restore the W1 diagnostics, got: {stderr}"
    );
    assert_eq!(
        fs::read(&quiet_out).unwrap(),
        fs::read(&loud_out).unwrap(),
        "--verbose must not change the output bytes"
    );

    for path in [quiet_out, loud_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn plan_notes_stay_on_stdout_and_do_not_depend_on_verbose() {
    let panels = write_panels(&["plan_note_a", "plan_note_b", "plan_note_c"]);
    let mut args: Vec<String> = Vec::new();
    for panel in &panels {
        args.push("--input".to_string());
        args.push(panel.to_string_lossy().into_owned());
    }
    args.extend(
        [
            "--width",
            "300",
            "--ncol",
            "3",
            "--plot-margin",
            "0",
            "--plan",
        ]
        .map(String::from),
    );

    let quiet = run_plot_grid(&args);
    assert!(quiet.status.success());
    let quiet_stdout = String::from_utf8_lossy(&quiet.stdout);
    assert!(
        quiet_stdout.contains("note:"),
        "the plan contract has a stdout note line: {quiet_stdout}"
    );
    assert!(quiet.stderr.is_empty(), "plan has no stderr diagnostics");

    args.push("--verbose".to_string());
    let loud = run_plot_grid(&args);
    assert!(loud.status.success());
    assert_eq!(
        quiet_stdout,
        String::from_utf8_lossy(&loud.stdout),
        "--verbose must not alter the plan's stdout contract"
    );
    assert!(loud.stderr.is_empty(), "plan has no stderr diagnostics");

    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn warns_when_an_input_is_rescaled_and_is_silent_at_unit_scale() {
    let panels = write_panels(&["scale"]);

    // (a) A 100x80 panel in a 1000x800 canvas is upscaled 10x: the layout
    // rescales the input, which (R71: font-size/textLength scale with the panel) rescales its text.
    let (scaled, scaled_out) = run_cli(
        "scale_warn_on.svg",
        &panels,
        &[
            "--width",
            "1000",
            "--height",
            "800",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
        ],
    );
    assert!(scaled.status.success(), "the warning must not fail the run");
    let stderr = String::from_utf8_lossy(&scaled.stderr);
    assert!(
        stderr.contains("scaled by the layout") && stderr.contains("sx=10.00000"),
        "an upscaled input must warn with its scale: {stderr}"
    );

    // (b) The same panel in exactly its own size: sx = sy = 1 -> no warning at all.
    let (unit, unit_out) = run_cli(
        "scale_warn_off.svg",
        &panels,
        &[
            "--width",
            "100",
            "--height",
            "80",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
        ],
    );
    assert!(unit.status.success());
    assert!(
        unit.stderr.is_empty(),
        "unit scale must be silent: {}",
        String::from_utf8_lossy(&unit.stderr)
    );

    for path in [scaled_out, unit_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn warns_when_a_cell_is_stretched_and_is_silent_for_the_natural_layout() {
    let panels = write_panels(&["stretch_a", "stretch_b"]);

    // --rel-widths 2,1 on two aspect-1.25 panels: cells are 200x120 and 100x120,
    // so each cell's aspect (1.667 / 0.833) misses the panel's (1.25).
    let (stretched, stretched_out) = run_cli(
        "stretch_warn_on.svg",
        &panels,
        &[
            "--width",
            "300",
            "--ncol",
            "2",
            "--rel-widths",
            "2,1",
            "--plot-margin",
            "0",
        ],
    );
    assert!(stretched.status.success());
    let stderr = String::from_utf8_lossy(&stretched.stderr);
    assert!(
        stderr.contains("are stretched") && stderr.contains("stretched +33.3%"),
        "a cell/panel aspect mismatch must warn with the stretch: {stderr}"
    );

    // Omitting --rel-* lets the layout allocate each cell from the panel aspect,
    // so the cells are 150x120 (both aspect 1.25): no stretch.
    let (natural, natural_out) = run_cli(
        "stretch_warn_off.svg",
        &panels,
        &["--width", "300", "--ncol", "2", "--plot-margin", "0"],
    );
    assert!(natural.status.success());
    let stderr = String::from_utf8_lossy(&natural.stderr);
    // Measured: both cells are 150x120 (sx = sy = 1.50000) and their aspect
    // (1.250) equals the panel's, so the natural layout does emit W1 (the panel is
    // drawn 1.5x larger than its canvas) and must NOT emit W2. Only warning lines
    // are inspected: the shared cause note may mention that cells *can* be
    // stretched.
    let stretch_lines: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("svg_grid: warning:") && line.contains("stretched"))
        .collect();
    assert!(
        stretch_lines.is_empty(),
        "the natural layout must not report a stretch: {stretch_lines:?}"
    );
    assert!(
        stderr.contains("scaled by the layout"),
        "the natural layout does rescale the inputs: {stderr}"
    );

    for path in [stretched_out, natural_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn warns_when_relettering_an_already_lettered_composite() {
    if require_font(
        "warnings::warns_when_relettering_an_already_lettered_composite",
        "Arial",
    )
    .is_none()
    {
        return;
    }
    let panels = write_panels(&["reletter"]);

    // Step 1: a lettered row block (it carries data-svg-grid-label).
    let (row, row_out) = run_cli(
        "reletter_row.svg",
        &panels,
        &[
            "--width",
            "100",
            "--height",
            "80",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
            "--labels",
            "A",
        ],
    );
    assert!(row.status.success());
    let row_svg = fs::read_to_string(&row_out).unwrap();
    assert!(row_svg.contains("data-svg-grid-label"), "{row_svg}");

    // Step 2: re-letter the block -> duplicate/misplaced letters.
    let (retagged, retagged_out) = run_cli(
        "reletter_on.svg",
        std::slice::from_ref(&row_out),
        &[
            "--width",
            "200",
            "--height",
            "160",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
            "--labels",
            "B",
        ],
    );
    assert_eq!(retagged.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&retagged.stderr);
    assert!(
        stderr.contains("already carry letters")
            && stderr.contains("data-svg-grid-label")
            && stderr.contains(r#"input #0 (letter "B")"#),
        "re-lettering a composite must be a hard error: {stderr}"
    );
    assert!(
        !std::path::Path::new(&retagged_out).exists(),
        "a rejected re-lettering must not write an output file"
    );

    // `--plan` must reject the same call without printing a plan.
    let plan = run_plot_grid(&[
        "reletter_plan".to_string(),
        "--input".to_string(),
        row_out.to_string_lossy().into_owned(),
        "--plan".to_string(),
        "--labels".to_string(),
        "B".to_string(),
    ]);
    assert_eq!(plan.status.code(), Some(2), "plan must fail closed");
    assert!(plan.stdout.is_empty(), "no plan may be printed on failure");

    // An empty first entry skips the lettered input, so this nesting stays legal.
    let (skipped, skipped_out) = run_cli(
        "reletter_skip.svg",
        std::slice::from_ref(&row_out),
        &[
            "--width",
            "200",
            "--height",
            "160",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
            "--labels",
            ",C",
        ],
    );
    assert!(
        skipped.status.success(),
        "an empty label slot must not conflict: {}",
        String::from_utf8_lossy(&skipped.stderr)
    );

    // Step 2 without --labels: the correct nesting -> no such warning.
    let (clean, clean_out) = run_cli(
        "reletter_off.svg",
        std::slice::from_ref(&row_out),
        &[
            "--width",
            "200",
            "--height",
            "160",
            "--ncol",
            "1",
            "--plot-margin",
            "0",
        ],
    );
    assert!(clean.status.success());
    let stderr = String::from_utf8_lossy(&clean.stderr);
    assert!(
        !stderr.contains("already carry letters"),
        "not passing --labels must not warn: {stderr}"
    );

    for path in [row_out, skipped_out, clean_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn warns_on_duplicate_and_mismatched_labels() {
    if require_font(
        "warnings::warns_on_duplicate_and_mismatched_labels",
        "Arial",
    )
    .is_none()
    {
        return;
    }
    let panels = write_panels(&["labels_a", "labels_b", "labels_c"]);
    let base = ["--width", "300", "--ncol", "3", "--plot-margin", "0"];

    // A,A,B -> "A" is repeated (the count still matches the 3 inputs).
    let mut duplicate_args = base.to_vec();
    duplicate_args.extend(["--labels", "A,A,B"]);
    let (duplicate, duplicate_out) = run_cli("labels_dup.svg", &panels, &duplicate_args);
    assert!(duplicate.status.success());
    let stderr = String::from_utf8_lossy(&duplicate.stderr);
    assert!(
        stderr.contains("repeats some letters") && stderr.contains("\"A\""),
        "duplicate letters must warn: {stderr}"
    );

    // A,B -> only 2 labels for 3 inputs: a silent count mismatch.
    let mut short_args = base.to_vec();
    short_args.extend(["--labels", "A,B"]);
    let (short, short_out) = run_cli("labels_short.svg", &panels, &short_args);
    assert!(short.status.success());
    let stderr = String::from_utf8_lossy(&short.stderr);
    assert!(
        stderr.contains("entries but the grid has 3 inputs"),
        "a label-count mismatch must warn: {stderr}"
    );

    // A,B,C -> unique and complete: neither warning.
    let mut clean_args = base.to_vec();
    clean_args.extend(["--labels", "A,B,C"]);
    let (clean, clean_out) = run_cli("labels_clean.svg", &panels, &clean_args);
    assert!(clean.status.success());
    let stderr = String::from_utf8_lossy(&clean.stderr);
    assert!(
        !stderr.contains("repeats some letters") && !stderr.contains("entries but the grid"),
        "unique, complete labels must not warn: {stderr}"
    );

    for path in [duplicate_out, short_out, clean_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

#[test]
fn warnings_do_not_change_the_output_bytes() {
    // Warnings only read the resolved layout; they must never touch the output.
    // Run a warning-producing invocation twice and require byte-identical output.
    let panels = write_panels(&["bytes"]);
    let args = [
        "--width",
        "1000",
        "--height",
        "800",
        "--ncol",
        "1",
        "--plot-margin",
        "0",
    ];

    let (first, first_out) = run_cli("bytes_first.svg", &panels, &args);
    let (second, second_out) = run_cli("bytes_second.svg", &panels, &args);
    assert!(first.status.success() && second.status.success());
    assert!(
        String::from_utf8_lossy(&first.stderr).contains("scaled by the layout"),
        "the invocation is expected to warn: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        fs::read(&first_out).unwrap(),
        fs::read(&second_out).unwrap(),
        "the output bytes must be identical regardless of warnings"
    );

    for path in [first_out, second_out] {
        let _ = fs::remove_file(path);
    }
    for panel in panels {
        let _ = fs::remove_file(panel);
    }
}

mod ink;
