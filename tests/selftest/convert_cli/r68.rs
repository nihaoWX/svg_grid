//! R68: products never emit `data-panel-box="main"`; legacy panel-box inputs
//! are accepted as compatibility input and stripped; the product marker is the
//! single root `<g data-scale="xy">` child.

use std::fs;

use super::{cmd, tmp, write_fixture, SVGLITE};

#[test]
fn legacy_panel_box_input_is_accepted_and_stripped() {
    // R68: a hand-authored legacy product still carries a hidden panel box.
    // `convert` accepts it as compatibility input, strips the box from the
    // output, and a second run on that output is idempotent.
    let input = write_fixture(
        "cli_legacy_box.svg",
        r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<rect data-panel-box='main' x='0' y='0' width='100' height='80' visibility='hidden' pointer-events='none'/>
<g data-scale='xy'><rect x='10' y='10' width='40' height='30' fill='#3366cc'/></g>
</svg>"#,
    );
    let output = tmp("cli_legacy_box_out.svg");
    let _ = fs::remove_file(&output);

    let first = cmd()
        .args(["--input"])
        .arg(&input)
        .args(["--output"])
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(first.status.code(), Some(0), "legacy box must be accepted");
    let svg = fs::read_to_string(&output).unwrap();
    assert!(
        !svg.contains("data-panel-box"),
        "box must be stripped: {svg}"
    );
    assert!(svg.contains(r#"data-scale="xy""#), "{svg}");

    // Re-running on the stripped output does not convert it again.
    let second = cmd()
        .args(["--input"])
        .arg(&output)
        .args(["--output"])
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(second.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(stdout.contains("already converted"), "stdout: {stdout}");
    assert_eq!(svg, fs::read_to_string(&output).unwrap());

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(output);
}

#[test]
fn converted_output_without_panel_box_is_idempotent() {
    // R68: the conversion product has no panel box at all; its marker is the
    // single root `<g data-scale="xy">`. `--check` and a second run both report
    // already-converted, byte-identically.
    let input = write_fixture("cli_nobox.svg", SVGLITE);
    let output = tmp("cli_nobox_out.svg");
    let _ = fs::remove_file(&output);

    let first = cmd()
        .args(["--input"])
        .arg(&input)
        .args(["--output"])
        .arg(&output)
        .status()
        .unwrap();
    assert!(first.success());
    let once = fs::read_to_string(&output).unwrap();
    assert!(!once.contains("data-panel-box"), "{once}");

    let check = cmd()
        .args(["--input"])
        .arg(&output)
        .arg("--check")
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains("already converted"), "stdout: {stdout}");

    let again = cmd()
        .args(["--input"])
        .arg(&output)
        .args(["--output"])
        .arg(&output)
        .status()
        .unwrap();
    assert!(again.success());
    assert_eq!(once, fs::read_to_string(&output).unwrap());

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(output);
}

#[test]
fn incomplete_marker_fails_closed_without_force() {
    // R68: a `data-scale` without a complete product shape (two root groups, no
    // panel box) is a half-finished product: fail closed, never re-scale.
    let input = write_fixture(
        "cli_bad_marker.svg",
        r#"<svg width='100' height='80' viewBox='0 0 100 80' xmlns='http://www.w3.org/2000/svg'>
<g data-scale='xy'><rect x='0' y='0' width='10' height='10'/></g>
<g data-scale='xy'><rect x='20' y='0' width='10' height='10'/></g>
</svg>"#,
    );
    let output = tmp("cli_bad_marker_out.svg");
    let _ = fs::remove_file(&output);
    let without = cmd()
        .args(["--input"])
        .arg(&input)
        .args(["--output"])
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(without.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&without.stderr);
    assert!(stderr.contains("force"), "stderr: {stderr}");
    assert!(!output.exists());

    let with_force = cmd()
        .args(["--input"])
        .arg(&input)
        .args(["--output"])
        .arg(&output)
        .arg("--force")
        .status()
        .unwrap();
    assert!(
        with_force.success(),
        "--force must rebuild a bad half product"
    );
    let svg = fs::read_to_string(&output).unwrap();
    assert!(!svg.contains("data-panel-box"));

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(output);
}
