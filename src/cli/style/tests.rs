//! Unit tests for `svg_grid style`. Every directory comes from a temporary path passed
//! as an argument: none of these tests reads `HOME` or the real data root.

use super::*;

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "svg_grid_style_test_{}_{}_{name}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_style(root: &Path, kind: Kind, file: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let dir = root.join("style").join(kind.dir_name());
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(file);
    fs::write(&path, content).unwrap();
    path
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

const VALID: &str = "---\nname: default\ndescription: 默认组图风格\n---\n\n# 正文\nbody\n";

#[test]
fn frontmatter_accepts_a_complete_block_and_crlf() {
    let parsed = parse_md(VALID);
    assert!(parsed.valid());
    assert_eq!(parsed.name.as_deref(), Some("default"));
    assert_eq!(parsed.description.as_deref(), Some("默认组图风格"));

    let crlf = "---\r\nname:  default \r\ndescription:  desc  \r\n---\r\nbody\r\n";
    let parsed = parse_md(crlf);
    assert!(parsed.valid());
    assert_eq!(parsed.name.as_deref(), Some("default"));
    assert_eq!(parsed.description.as_deref(), Some("desc"));
}

#[test]
fn frontmatter_rejects_every_malformed_shape() {
    let cases = [
        ("no opening", "name: x\ndescription: y\n---\n"),
        ("no closing", "---\nname: x\ndescription: y\n"),
        ("missing name", "---\ndescription: y\n---\n"),
        ("missing description", "---\nname: x\n---\n"),
        ("empty name", "---\nname:   \ndescription: y\n---\n"),
        ("empty description", "---\nname: x\ndescription:\n---\n"),
        ("bom", "\u{feff}---\nname: x\ndescription: y\n---\n"),
    ];
    for (label, text) in cases {
        let parsed = parse_md(text);
        assert!(!parsed.valid(), "{label} must be non-compliant");
        assert!(parsed.problem.is_some(), "{label} must explain the problem");
    }
}

#[test]
fn parse_action_accepts_one_action_and_rejects_bad_shapes() {
    assert_eq!(
        parse_action(&args(&["--list-assembly-style"])).unwrap(),
        Action::List(Kind::Assembly)
    );
    assert_eq!(
        parse_action(&args(&["--list-draw-style"])).unwrap(),
        Action::List(Kind::Draw)
    );
    assert_eq!(
        parse_action(&args(&["--view-assembly-style", "default"])).unwrap(),
        Action::View(Kind::Assembly, "default".to_string())
    );
    assert_eq!(
        parse_action(&args(&["--view-draw-style", "my-style"])).unwrap(),
        Action::View(Kind::Draw, "my-style".to_string())
    );
    for bad in [
        args(&[]),
        args(&["--list-assembly-style", "--list-draw-style"]),
        args(&["--view-assembly-style"]),
        args(&["--view-assembly-style", "default", "--list-draw-style"]),
        args(&["--bogus"]),
        args(&["default"]),
        args(&["--view-draw-style", "--list-assembly-style"]),
    ] {
        let error = parse_action(&bad).unwrap_err();
        assert_eq!(error.exit_code(), 2, "{bad:?} must be a usage error");
        assert!(
            error.message().contains("--help"),
            "{bad:?} must point at --help"
        );
    }
}

#[test]
fn list_empty_and_missing_directory_is_success_with_empty_stdout() {
    let temp = TempDir::new("empty");
    for kind in [Kind::Assembly, Kind::Draw] {
        let outcome = list(kind, &temp.path);
        assert_eq!(outcome.code, 0);
        assert_eq!(outcome.stdout, "");
        assert_eq!(outcome.stderr, "");
    }
}

#[test]
fn list_shows_name_and_description_only_sorted_and_ignores_non_md() {
    let temp = TempDir::new("list");
    write_style(
        &temp.path,
        Kind::Assembly,
        "zeta.md",
        "---\nname: beta\ndescription: second\n---\nSECRET BODY\n",
    );
    write_style(
        &temp.path,
        Kind::Assembly,
        "alpha.md",
        "---\nname: alpha\ndescription: first\n---\nSECRET BODY\n",
    );
    write_style(&temp.path, Kind::Assembly, "notes.txt", "ignored\n");
    write_style(&temp.path, Kind::Assembly, "UPPER.MD", "ignored\n");
    fs::create_dir_all(temp.path.join("style/assembly/sub.md")).unwrap();
    let outcome = list(Kind::Assembly, &temp.path);
    assert_eq!(outcome.code, 0);
    assert_eq!(outcome.stdout, "alpha — first\nbeta — second\n");
    assert!(!outcome.stdout.contains("SECRET"));
    assert_eq!(outcome.stderr, "");
    let draw = list(Kind::Draw, &temp.path);
    assert_eq!(draw.code, 0);
    assert_eq!(draw.stdout, "");
}

#[test]
fn list_reports_bad_files_on_stderr_but_keeps_good_rows_on_stdout() {
    let temp = TempDir::new("badlist");
    let bad = write_style(
        &temp.path,
        Kind::Draw,
        "broken.md",
        "---\nname: broken\n---\nbody\n",
    );
    let invalid_utf8 = write_style(&temp.path, Kind::Draw, "bytes.md", [0xff, 0xfe, 0x00]);
    write_style(&temp.path, Kind::Draw, "default.md", VALID);
    let outcome = list(Kind::Draw, &temp.path);
    assert_eq!(outcome.code, 2);
    assert_eq!(outcome.stdout, "default — 默认组图风格\n");
    assert!(outcome.stderr.contains(&bad.display().to_string()));
    assert!(outcome.stderr.contains("missing `description:`"));
    assert!(outcome.stderr.contains("Fix:"));
    assert!(outcome.stderr.contains(&invalid_utf8.display().to_string()));
    assert!(outcome.stderr.contains("not valid UTF-8"));
    assert!(!outcome.stdout.contains("body"));
}

#[test]
fn view_returns_the_whole_file_verbatim_byte_for_byte() {
    let temp = TempDir::new("view");
    write_style(&temp.path, Kind::Assembly, "one.md", VALID);
    let outcome = view(Kind::Assembly, "default", &temp.path);
    assert_eq!(outcome.code, 0);
    assert_eq!(outcome.stdout.as_bytes(), VALID.as_bytes());
    assert_eq!(outcome.stderr, "");
}

#[test]
fn view_reports_broken_match_and_lists_available_names_for_unknown() {
    let temp = TempDir::new("viewbad");
    let broken = write_style(
        &temp.path,
        Kind::Assembly,
        "broken.md",
        "---\nname: broken\ndescription: \n---\nbody\n",
    );
    let outcome = view(Kind::Assembly, "broken", &temp.path);
    assert_eq!(outcome.code, 2);
    assert_eq!(outcome.stdout, "");
    assert!(outcome.stderr.contains(&broken.display().to_string()));
    assert!(outcome.stderr.contains("empty `description:`"));
    assert!(outcome.stderr.contains("Fix:"));

    write_style(&temp.path, Kind::Assembly, "default.md", VALID);
    let unknown = view(Kind::Assembly, "missing", &temp.path);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("\"missing\""));
    assert!(unknown.stderr.contains("default"));
    assert!(unknown.stderr.contains("--list-assembly-style"));
}

#[test]
fn view_prefers_a_compliant_match_over_a_broken_stem_match() {
    let temp = TempDir::new("prefer");
    write_style(
        &temp.path,
        Kind::Draw,
        "default.md",
        "---\nname: bad\n---\nbody\n",
    );
    let good = "---\nname: default\ndescription: ok\n---\nGOOD\n";
    write_style(&temp.path, Kind::Draw, "other.md", good);
    let outcome = view(Kind::Draw, "default", &temp.path);
    assert_eq!(outcome.code, 0);
    assert_eq!(outcome.stdout, good);
}

#[test]
fn unreadable_or_non_directory_style_dir_is_a_configuration_error() {
    let temp = TempDir::new("notdir");
    fs::create_dir_all(&temp.path).unwrap();
    fs::write(temp.path.join("style"), "not a directory\n").unwrap();
    let outcome = list(Kind::Assembly, &temp.path);
    assert_eq!(outcome.code, 3);
    assert_eq!(outcome.stdout, "");
    assert!(outcome.stderr.contains("Fix:"));
}

#[test]
fn help_text_covers_every_style_flag() {
    let help = super::super::help::HELP;
    for flag in STYLE_FLAGS {
        assert!(help.contains(flag), "--help must document {flag}");
    }
    assert!(help.contains("style (saved style prompts"));
    assert!(help.contains("<home>/svg_grid"));
}
