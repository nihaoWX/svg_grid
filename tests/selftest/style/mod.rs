//! End-to-end checks for `svg_grid style` with a temporary HOME (never the real one).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::temp_path;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_svg_grid"))
}

fn temp_home(name: &str) -> PathBuf {
    let home = temp_path(&format!("style_home_{name}"));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(home.join("svg_grid/style/assembly")).unwrap();
    fs::create_dir_all(home.join("svg_grid/style/draw")).unwrap();
    home
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .arg("style")
        .args(args)
        .env("HOME", home)
        .env_remove("USERPROFILE")
        .output()
        .unwrap()
}

fn write_style(home: &Path, kind: &str, file: &str, content: &[u8]) -> PathBuf {
    let path = home.join("svg_grid/style").join(kind).join(file);
    fs::write(&path, content).unwrap();
    path
}

const DEFAULT: &str =
    "---\nname: default\ndescription: 默认组图风格\n---\n\n# 正文\nnever list this body\n";

#[test]
fn list_shows_name_and_description_without_the_body() {
    let home = temp_home("list");
    write_style(&home, "assembly", "default.md", DEFAULT.as_bytes());
    write_style(
        &home,
        "draw",
        "default.md",
        b"---\nname: default\ndescription: draw desc\n---\ndraw body\n",
    );
    let out = run(&home, &["--list-assembly-style"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("default — 默认组图风格"),
        "stdout was {stdout:?}"
    );
    assert!(!stdout.contains("正文"));
    assert!(out.stderr.is_empty());
    let draw = run(&home, &["--list-draw-style"]);
    assert_eq!(draw.status.code(), Some(0));
    let stdout = String::from_utf8(draw.stdout).unwrap();
    assert!(stdout.contains("default — draw desc"));
    assert!(!stdout.contains("draw body"));
}

#[test]
fn view_prints_the_whole_file_byte_for_byte() {
    let home = temp_home("view");
    write_style(&home, "assembly", "default.md", DEFAULT.as_bytes());
    let out = run(&home, &["--view-assembly-style", "default"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, DEFAULT.as_bytes());
    assert!(out.stderr.is_empty());
}

#[test]
fn malformed_style_makes_list_exit_2_while_stdout_keeps_good_rows() {
    let home = temp_home("bad");
    write_style(
        &home,
        "assembly",
        "good.md",
        b"---\nname: good\ndescription: ok\n---\n",
    );
    let bad = write_style(&home, "assembly", "bad.md", b"---\nname: bad\n---\n");
    let out = run(&home, &["--list-assembly-style"]);
    assert_eq!(out.status.code(), Some(2));
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stdout.contains("good — ok"));
    assert!(
        stderr.contains(&bad.display().to_string()),
        "stderr was {stderr:?}"
    );
    assert!(stderr.contains("Fix:"));
    let view = run(&home, &["--view-assembly-style", "bad"]);
    assert_eq!(view.status.code(), Some(2));
    let stderr = String::from_utf8(view.stderr).unwrap();
    assert!(stderr.contains(&bad.display().to_string()));
    assert!(stderr.contains("Fix:"));
}

#[test]
fn unknown_view_name_exits_2_and_names_the_available_styles() {
    let home = temp_home("unknown");
    write_style(
        &home,
        "draw",
        "default.md",
        b"---\nname: default\ndescription: ok\n---\n",
    );
    let out = run(&home, &["--view-draw-style", "nope"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("nope"), "stderr was {stderr:?}");
    assert!(stderr.contains("default"));
}

#[test]
fn empty_or_missing_style_directory_lists_nothing_and_succeeds() {
    let home = temp_path("style_home_missing");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    let out = run(&home, &["--list-assembly-style"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    let empty = temp_home("empty");
    let out = run(&empty, &["--list-draw-style"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
}

#[test]
fn bad_usage_and_help_cover_the_style_flags() {
    let home = temp_home("usage");
    for args in [
        vec!["--bogus"],
        vec!["--view-assembly-style"],
        vec!["--list-assembly-style", "--list-draw-style"],
        vec![],
    ] {
        let out = run(&home, &args);
        assert_eq!(out.status.code(), Some(2), "{args:?} must be a usage error");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.contains("--help"), "{args:?}: {stderr:?}");
    }
    for args in [vec!["--help"], vec![]] {
        let mut command = Command::new(bin());
        if !args.is_empty() {
            command.arg("--help");
        } else {
            command.arg("style").arg("--help");
        }
        let out = command.env("HOME", &home).output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let stdout = String::from_utf8(out.stdout).unwrap();
        for flag in [
            "--list-assembly-style",
            "--list-draw-style",
            "--view-assembly-style",
            "--view-draw-style",
        ] {
            assert!(stdout.contains(flag), "help must mention {flag}");
        }
    }
}

#[test]
fn unset_home_is_a_configuration_error_not_a_crash() {
    let cwd = temp_path("style_home_unset_cwd");
    let _ = fs::remove_dir_all(&cwd);
    fs::create_dir_all(&cwd).unwrap();
    let out = Command::new(bin())
        .arg("style")
        .arg("--list-draw-style")
        .current_dir(&cwd)
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("HOME"), "stderr was {stderr:?}");
    assert!(
        !cwd.join("svg_grid").exists(),
        "must not create a relative data root"
    );
}
