//! End-to-end tests for W10: the default "necessary information" line for
//! glyph-outline input, its `--verbose` candidate list, and its mute flag.
//!
//! Rendering is deliberately not tested here beyond byte-equality: W10 is a
//! detection/reporting surface, and the instruction is explicit that it must not
//! change the output file or the exit code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_svg_grid"))
        .arg("plot-grid")
        .args(args)
        .output()
        .expect("plot-grid runs")
}

fn out_path(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(dir).unwrap();
    dir.join(format!("{name}_{}", std::process::id()))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/user_tests/raw")
        .join(name)
}

fn write_case(name: &str, body: &str) -> PathBuf {
    let path = out_path(name).with_extension("svg");
    fs::write(&path, body).unwrap();
    path
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_traced_fixture_warns_without_verbose_and_keeps_rendering_identical() {
    let input = fixture("pandamap_ALB_A.svg");
    let warned = out_path("w10_default.svg");
    let muted = out_path("w10_muted.svg");

    let default = run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        warned.to_str().unwrap(),
    ]);
    assert!(default.status.success());
    let text = stderr(&default);
    assert!(
        text.contains("input contains outlined text"),
        "missing default W10 line:\n{text}"
    );
    assert!(!text.contains("note: traced "));
    assert!(text.lines().all(|line| line.chars().count() <= 200));
    assert!(warned.is_file());

    let off = run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        muted.to_str().unwrap(),
        "--traced-text=off",
    ]);
    assert!(off.status.success());
    assert_eq!(stderr(&off), "", "mute flag must silence W10");
    assert_eq!(fs::read(&warned).unwrap(), fs::read(&muted).unwrap());
}

#[test]
fn verbose_lists_every_candidate_and_both_handling_strategies() {
    let input = fixture("pandamap_ALB_A.svg");
    let output_path = out_path("w10_verbose.svg");
    let output = run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        output_path.to_str().unwrap(),
        "--verbose",
    ]);
    assert!(output.status.success());
    let text = stderr(&output);
    let details: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("note: traced "))
        .collect();
    assert_eq!(details.len(), 15, "one row per candidate:\n{text}");
    assert!(details.iter().all(|line| line.contains("conf=")));
    assert!(details.iter().all(|line| line.contains("reasons=")));
    assert!(text.contains("real <text> never stretches"));
    assert!(text.contains("No stretch needed"));
    assert!(text.contains("re-export without outlining"));
    assert!(text.lines().all(|line| line.chars().count() <= 200));
}

#[test]
fn clean_and_real_text_inputs_are_silent() {
    let clean = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"80\">\
                 <rect x=\"5\" y=\"5\" width=\"90\" height=\"70\" fill=\"#336699\"/></svg>";
    let clean_input = write_case("w10_clean", clean);
    let clean_out = out_path("w10_clean_out.svg");
    let output = run(&[
        "--input",
        clean_input.to_str().unwrap(),
        "--output",
        clean_out.to_str().unwrap(),
    ]);
    assert!(output.status.success());
    assert_eq!(stderr(&output), "");

    let real_text = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"80\">\
                     <rect x=\"0\" y=\"0\" width=\"100\" height=\"80\" fill=\"#ffffff\"/>\
                     <g id=\"text_1\"><text x=\"10\" y=\"20\" font-family=\"DejaVu Sans\" \
                     font-size=\"9\">A</text></g></svg>";
    let text_input = write_case("w10_real_text", real_text);
    let text_out = out_path("w10_real_text_out.svg");
    let output = run(&[
        "--input",
        text_input.to_str().unwrap(),
        "--output",
        text_out.to_str().unwrap(),
    ]);
    assert!(output.status.success());
    assert_eq!(stderr(&output), "", "real <text> must never trigger W10");
}

#[test]
fn an_uncertain_medium_only_case_stays_silent() {
    let body = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"80\">\
                <g id=\"shape_a\"><path d=\"M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z\" \
                style=\"fill: #336699; stroke: #ffffff\"/></g>\
                <g id=\"shape_b\"><path d=\"M 30 10 L 40 10 L 40 20 L 30 20 Z M 32 12 L 38 12 L 38 18 L 32 18 Z\" \
                style=\"fill: #336699; stroke: #ffffff\"/></g></svg>";
    let input = write_case("w10_medium", body);
    let output_path = out_path("w10_medium_out.svg");
    let output = run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        output_path.to_str().unwrap(),
    ]);
    assert!(output.status.success());
    assert_eq!(
        stderr(&output),
        "",
        "medium candidates are not 'necessary information'"
    );
}
