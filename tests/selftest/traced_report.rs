//! End-to-end tests for `convert --report-traced`.
//!
//! The detector itself is unit-tested next to `src/convert/traced.rs`; these tests
//! pin the process-level contract: the real pandamap fixtures produce the expected
//! candidate groups, real `<text>` marks are never reported, the report never
//! spills path data, and asking for it does not change the conversion result,
//! the written bytes or the exit code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cmd() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_svg_grid"));
    command.arg("convert");
    command
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/user_tests/raw")
        .join(name)
}

fn out_path(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(dir).unwrap();
    dir.join(format!("{name}_{}", std::process::id()))
}

fn run(args: &[&str]) -> Output {
    let output = cmd().args(args).output().unwrap();
    assert!(
        output.status.success(),
        "convert {args:?} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn report_lines(stdout: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter(|line| line.contains(" bbox="))
        .map(str::to_owned)
        .collect()
}

/// The five raw pandamap fixtures and the outlined inner labels they contain.
/// The ring labels (aspect 0.16-0.21) and the three scatter markers
/// (`fill: #ffffff`) are deliberately excluded by the geometric gates.
const FIXTURES: &[(&str, u32, u32)] = &[
    ("pandamap_ALB_A.svg", 32, 46),
    ("pandamap_ALB_B.svg", 27, 50),
    ("pandamap_ALB_C.svg", 27, 43),
    ("pandamap_ALB_D.svg", 23, 33),
    ("pandamap_BACE1_A.svg", 38, 58),
];

#[test]
fn the_five_raw_fixtures_report_exactly_their_inner_outlined_labels() {
    for (name, first, last) in FIXTURES {
        let input = fixture(name);
        let output = run(&[
            "--input",
            input.to_str().unwrap(),
            "--check",
            "--report-traced",
        ]);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(&format!("traced-text report for {}", input.display())),
            "missing report header for {name}:\n{stdout}"
        );

        let lines = report_lines(&output.stdout);
        let expected: Vec<String> = (*first..=*last).map(|id| format!("text_{id}")).collect();
        assert_eq!(
            lines.len(),
            expected.len(),
            "{name}: report lines:\n{}",
            lines.join("\n")
        );
        for (line, id) in lines.iter().zip(&expected) {
            assert!(
                line.contains(&format!(" {id} bbox=")),
                "{name}: expected candidate {id}, got {line}"
            );
            assert!(line.contains("conf=high"), "{name}: {id} should be high");
        }
        assert!(
            stdout.contains(&format!("candidates={}", expected.len())),
            "{name}: missing summary:\n{stdout}"
        );
    }
}

#[test]
fn real_text_groups_are_never_reported() {
    // These `text_N` ids hold a real <text> element in the same fixture; the
    // detector must not claim them even though their ids look like glyph outlines.
    let cases = [
        ("pandamap_ALB_A.svg", &["text_15", "text_19", "text_20"][..]),
        (
            "pandamap_BACE1_A.svg",
            &["text_22", "text_26", "text_37"][..],
        ),
    ];
    for (name, real_ids) in cases {
        let input = fixture(name);
        let output = run(&[
            "--input",
            input.to_str().unwrap(),
            "--check",
            "--report-traced",
        ]);
        let lines = report_lines(&output.stdout);
        for id in real_ids {
            assert!(
                !lines.iter().any(|line| line.contains(&format!(" {id} "))),
                "{name}: real <text> group {id} was reported:\n{}",
                lines.join("\n")
            );
        }
    }
}

#[test]
fn the_report_never_contains_path_data() {
    let input = fixture("pandamap_ALB_A.svg");
    let output = run(&[
        "--input",
        input.to_str().unwrap(),
        "--check",
        "--report-traced",
    ]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("d=\""),
        "report leaked a d attribute:\n{stdout}"
    );
    assert!(
        !stdout.contains("<path"),
        "report leaked an element:\n{stdout}"
    );
    for line in stdout.lines().filter(|line| line.contains(" bbox=")) {
        assert!(
            line.len() < 320,
            "candidate line is suspiciously long ({} chars): {line}",
            line.len()
        );
    }
}

#[test]
fn the_flag_does_not_change_the_output_bytes_or_exit_code() {
    let input = fixture("pandamap_ALB_A.svg");
    let plain = out_path("traced_plain.svg");
    let flagged = out_path("traced_flagged.svg");
    let _ = fs::remove_file(&plain);
    let _ = fs::remove_file(&flagged);

    run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        plain.to_str().unwrap(),
    ]);
    run(&[
        "--input",
        input.to_str().unwrap(),
        "--output",
        flagged.to_str().unwrap(),
        "--report-traced",
    ]);
    assert_eq!(
        fs::read(&plain).unwrap(),
        fs::read(&flagged).unwrap(),
        "--report-traced must not change the converted SVG"
    );

    // The dry-run path and the plain dry-run path must agree on the exit code.
    let plain_check = run(&["--input", input.to_str().unwrap(), "--check"]);
    let traced_check = run(&[
        "--input",
        input.to_str().unwrap(),
        "--check",
        "--report-traced",
    ]);
    assert_eq!(plain_check.status.code(), traced_check.status.code());

    let _ = fs::remove_file(&plain);
    let _ = fs::remove_file(&flagged);
}

#[test]
fn an_already_converted_input_still_gets_a_report_and_exit_zero() {
    let input = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/user_tests/2026-11-20/pandamap_ALB_A.svg");
    let output = run(&[
        "--input",
        input.to_str().unwrap(),
        "--check",
        "--report-traced",
    ]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("already converted"), "{stdout}");
    assert!(stdout.contains("candidates=0"), "{stdout}");
    assert!(stdout.contains("glyphs: distinct=0"), "{stdout}");
}

#[test]
fn an_incompatible_input_keeps_its_exit_code_and_writes_no_report() {
    let input = out_path("traced_incompatible.svg");
    fs::write(
        &input,
        r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<svg x='0' y='0' width='10' height='10' viewBox='0 0 10 10'><circle cx='1' cy='1' r='1'/></svg>
</svg>"#,
    )
    .unwrap();

    let plain = cmd()
        .args(["--input", input.to_str().unwrap(), "--check"])
        .output()
        .unwrap();
    let flagged = cmd()
        .args([
            "--input",
            input.to_str().unwrap(),
            "--check",
            "--report-traced",
        ])
        .output()
        .unwrap();
    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(flagged.status.code(), plain.status.code());
    let stdout = String::from_utf8_lossy(&flagged.stdout);
    assert!(!stdout.contains("traced-text report"), "{stdout}");
    let _ = fs::remove_file(input);
}
