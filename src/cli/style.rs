//! `svg_grid style`: list or show the saved style prompts (`ARCHITECTURE/cli.md` §style).
//!
//! The data root is resolved at run time from [`svg_grid::home::data_root`]; everything
//! that reads a style directory takes the root as a parameter, so the unit tests never
//! depend on the environment. Style files are live: `--list-*` scans
//! `<root>/style/<kind>/*.md` on every call and `--view-*` prints the matched file
//! verbatim (frontmatter included, byte for byte).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use super::CliError;

/// The two style families; each is a directory under `<data root>/style/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Assembly,
    Draw,
}

impl Kind {
    pub(crate) fn dir_name(self) -> &'static str {
        match self {
            Kind::Assembly => "assembly",
            Kind::Draw => "draw",
        }
    }
}

/// The four flag spellings accepted after `svg_grid style`.
pub(crate) const STYLE_FLAGS: &[&str] = &[
    "--list-assembly-style",
    "--list-draw-style",
    "--view-assembly-style",
    "--view-draw-style",
];

/// One action selected on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    List(Kind),
    View(Kind, String),
}

/// Parse the tail after `style`. Exactly one action is allowed; help/version were
/// already handled before dispatch (`src/cli/parse.rs`).
pub(crate) fn parse_action(rest: &[String]) -> Result<Action, CliError> {
    let mut action: Option<Action> = None;
    let mut index = 0;
    while index < rest.len() {
        let raw = rest[index].as_str();
        let (kind, is_list) = match raw {
            "--list-assembly-style" => (Kind::Assembly, true),
            "--list-draw-style" => (Kind::Draw, true),
            "--view-assembly-style" => (Kind::Assembly, false),
            "--view-draw-style" => (Kind::Draw, false),
            _ if raw.starts_with('-') => {
                return Err(CliError::usage(format!("unknown flag {raw:?}")));
            }
            _ => {
                return Err(CliError::usage(format!(
                    "unexpected argument {raw:?}: style takes one of --list-assembly-style, \
                     --list-draw-style, --view-assembly-style <name>, --view-draw-style <name>"
                )));
            }
        };
        if action.is_some() {
            return Err(CliError::usage(
                "style takes exactly one action flag (got more than one)",
            ));
        }
        if is_list {
            action = Some(Action::List(kind));
            index += 1;
        } else {
            let value = super::args_helpers::take_value(rest, index, raw)?;
            if value.is_empty() {
                return Err(CliError::usage(format!("empty value for {raw}")));
            }
            action = Some(Action::View(kind, value.to_string()));
            index += 2;
        }
    }
    action.ok_or_else(|| {
        CliError::usage(format!(
            "missing style action: use one of {}",
            STYLE_FLAGS.join(", ")
        ))
    })
}

/// The frontmatter read from one style markdown file. `name` and `description` are
/// best-effort even when `problem` is set, so `--view` can report a broken file that
/// names the requested style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) problem: Option<&'static str>,
}

impl Parsed {
    pub(crate) fn valid(&self) -> bool {
        self.problem.is_none()
    }

    pub(crate) fn entry(&self) -> Option<(&str, &str)> {
        match (&self.name, &self.description, self.problem) {
            (Some(name), Some(description), None) => Some((name, description)),
            _ => None,
        }
    }
}

/// Parse a style file's UTF-8 text.
///
/// Rules: line 1 is exactly `---`; a later line is exactly `---`; every line inside the
/// block is `key: value` (other keys are ignored, keys and values are trimmed); `name`
/// and `description` must both be present and non-empty. CRLF line endings are
/// accepted; a UTF-8 BOM makes line 1 `\u{feff}---`, so it is rejected.
pub(crate) fn parse_md(content: &str) -> Parsed {
    let mut lines = content.lines();
    if lines.next() != Some("---") {
        return Parsed {
            name: None,
            description: None,
            problem: Some("first line must be `---`"),
        };
    }
    let mut name: Option<String> = None;
    let mut description: Option<String> = None;
    let mut closed = false;
    for line in lines {
        if line == "---" {
            closed = true;
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            match key.trim() {
                "name" => name = Some(value.trim().to_string()),
                "description" => description = Some(value.trim().to_string()),
                _ => {}
            }
        }
    }
    if !closed {
        return Parsed {
            name,
            description,
            problem: Some("frontmatter block has no closing `---` line"),
        };
    }
    if name.is_none() {
        return Parsed {
            name,
            description,
            problem: Some("missing `name:` field in frontmatter"),
        };
    }
    if name.as_deref() == Some("") {
        return Parsed {
            name,
            description,
            problem: Some("empty `name:` field in frontmatter"),
        };
    }
    if description.is_none() {
        return Parsed {
            name,
            description,
            problem: Some("missing `description:` field in frontmatter"),
        };
    }
    if description.as_deref() == Some("") {
        return Parsed {
            name,
            description,
            problem: Some("empty `description:` field in frontmatter"),
        };
    }
    Parsed {
        name,
        description,
        problem: None,
    }
}

/// One file in a style directory.
#[derive(Debug)]
struct Loaded {
    file: PathBuf,
    file_name: String,
    parsed: Option<Parsed>,
    problem: Option<String>,
    content: String,
}

impl Loaded {
    fn valid(&self) -> bool {
        self.problem.is_none() && self.parsed.as_ref().is_some_and(Parsed::valid)
    }
}

/// The result of one style action: text for stdout, diagnostics for stderr, exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) code: u8,
}

fn style_dir(kind: Kind, root: &Path) -> PathBuf {
    root.join("style").join(kind.dir_name())
}

fn dir_diag(dir: &Path, problem: &str) -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: format!(
            "svg_grid style: {}: {problem}\nFix: make {} a readable directory (or remove it \
             so the style set is treated as empty), then re-run\n",
            dir.display(),
            dir.display()
        ),
        code: 3,
    }
}

fn defect_diag(file: &Path, problem: &str) -> String {
    let fix = if problem.starts_with("cannot read file") {
        "check that the file is readable and its directory is searchable, then re-run"
    } else {
        "make the file valid UTF-8 markdown with a frontmatter block: first line `---`, \
         non-empty `name:` and `description:` fields, closing line `---` (see \
         ARCHITECTURE/cli.md §style)"
    };
    format!(
        "svg_grid style: {}: {problem}\nFix: {fix}\n",
        file.display()
    )
}

/// Load every lowercase `.md` file in `dir`, sorted by file name. A missing directory
/// is the empty set; anything that exists but cannot be read as a directory is a
/// configuration error (code 3).
fn load_dir(dir: &Path) -> Result<Vec<Loaded>, Outcome> {
    match fs::metadata(dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(dir_diag(
                dir,
                &format!("cannot inspect style directory: {error}"),
            ))
        }
        Ok(metadata) if !metadata.is_dir() => {
            return Err(dir_diag(dir, "exists but is not a directory"));
        }
        Ok(_) => {}
    }
    let entries = fs::read_dir(dir)
        .map_err(|error| dir_diag(dir, &format!("cannot read style directory: {error}")))?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                return Err(dir_diag(
                    dir,
                    &format!("cannot read style directory entry: {error}"),
                ));
            }
        };
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.ends_with(".md") {
            continue;
        }
        let path = entry.path();
        if fs::metadata(&path).is_ok_and(|metadata| metadata.is_dir()) {
            continue;
        }
        files.push((file_name, path));
    }
    files.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));

    let mut loaded = Vec::with_capacity(files.len());
    for (file_name, file) in files {
        match fs::read(&file) {
            Err(error) => loaded.push(Loaded {
                file,
                file_name,
                parsed: None,
                problem: Some(format!("cannot read file: {error}")),
                content: String::new(),
            }),
            Ok(bytes) => match String::from_utf8(bytes) {
                Err(_) => loaded.push(Loaded {
                    file,
                    file_name,
                    parsed: None,
                    problem: Some("not valid UTF-8".to_string()),
                    content: String::new(),
                }),
                Ok(content) => {
                    let parsed = parse_md(&content);
                    let problem = parsed.problem.map(str::to_string);
                    loaded.push(Loaded {
                        file,
                        file_name,
                        parsed: Some(parsed),
                        problem,
                        content,
                    });
                }
            },
        }
    }
    Ok(loaded)
}

fn file_stem(file_name: &str) -> &str {
    file_name.strip_suffix(".md").unwrap_or(file_name)
}

/// `--list-assembly-style` / `--list-draw-style`.
///
/// Prints one `name — description` line per compliant file, sorted by name then file
/// name, and prints no body text. Any non-compliant `.md` file is named on stderr with
/// its problem and a `Fix:` line, and makes the exit code 2 even though the compliant
/// entries stay on stdout (fail-closed, still inspectable).
pub(crate) fn list(kind: Kind, root: &Path) -> Outcome {
    let dir = style_dir(kind, root);
    let loaded = match load_dir(&dir) {
        Ok(loaded) => loaded,
        Err(outcome) => return outcome,
    };
    let mut rows: Vec<(&str, &str, &str)> = Vec::new();
    let mut stderr = String::new();
    for item in &loaded {
        match (&item.parsed, &item.problem) {
            (Some(parsed), None) => {
                if let Some((name, description)) = parsed.entry() {
                    rows.push((name, description, item.file_name.as_str()));
                }
            }
            _ => {
                let problem = item.problem.as_deref().unwrap_or("invalid frontmatter");
                stderr.push_str(&defect_diag(&item.file, problem));
            }
        }
    }
    rows.sort_by(|left, right| left.0.cmp(right.0).then_with(|| left.2.cmp(right.2)));
    let mut stdout = String::new();
    for (name, description, _) in rows {
        stdout.push_str(name);
        stdout.push_str(" — ");
        stdout.push_str(description);
        stdout.push('\n');
    }
    let code = if loaded.iter().any(|item| !item.valid()) {
        2
    } else {
        0
    };
    Outcome {
        stdout,
        stderr,
        code,
    }
}

/// `--view-assembly-style <name>` / `--view-draw-style <name>`.
///
/// The matched compliant file is returned in full, verbatim (frontmatter included, no
/// extra newline); a compliant match wins over a broken file with the same name. A
/// non-compliant file whose frontmatter names `<name>` (or whose file stem is `<name>`)
/// is reported by file with its problem and `Fix:`, exit 2. An unknown name lists the
/// requested name and every available compliant name, exit 2.
pub(crate) fn view(kind: Kind, name: &str, root: &Path) -> Outcome {
    let dir = style_dir(kind, root);
    let loaded = match load_dir(&dir) {
        Ok(loaded) => loaded,
        Err(outcome) => return outcome,
    };
    if let Some(item) = loaded.iter().find(|item| {
        item.valid()
            && item
                .parsed
                .as_ref()
                .is_some_and(|parsed| parsed.name.as_deref() == Some(name))
    }) {
        return Outcome {
            stdout: item.content.clone(),
            stderr: String::new(),
            code: 0,
        };
    }
    if let Some(item) = loaded.iter().find(|item| {
        if item.valid() {
            return false;
        }
        let parsed_name = item
            .parsed
            .as_ref()
            .and_then(|parsed| parsed.name.as_deref());
        parsed_name == Some(name) || file_stem(&item.file_name) == name
    }) {
        let problem = item.problem.as_deref().unwrap_or("invalid frontmatter");
        return Outcome {
            stdout: String::new(),
            stderr: defect_diag(&item.file, problem),
            code: 2,
        };
    }
    let mut available: Vec<&str> = loaded
        .iter()
        .filter(|item| item.valid())
        .filter_map(|item| {
            item.parsed
                .as_ref()
                .and_then(|parsed| parsed.name.as_deref())
        })
        .collect();
    available.sort_unstable();
    available.dedup();
    let available_text = if available.is_empty() {
        "(none)".to_string()
    } else {
        available.join(", ")
    };
    Outcome {
        stdout: String::new(),
        stderr: format!(
            "svg_grid style: no {} style named {name:?} in {}\navailable: {available_text}\n\
             Fix: check the name with `svg_grid style --list-{}-style`, or add a .md file \
             with a valid frontmatter block to {}\n",
            kind.dir_name(),
            dir.display(),
            kind.dir_name(),
            dir.display()
        ),
        code: 2,
    }
}

/// Execute one `svg_grid style …` tail. Usage errors exit 2; when the data root cannot
/// be located (no absolute HOME/USERPROFILE), exit 3 without reading the cwd.
pub(crate) fn run(rest: &[String]) -> ExitCode {
    let action = match parse_action(rest) {
        Ok(action) => action,
        Err(error) => return super::report(&error),
    };
    let root = svg_grid::home::data_root();
    if root.is_relative() {
        let error = CliError::config(
            "cannot locate the data root for styles (HOME/USERPROFILE is unset or relative); \
             set HOME to an absolute path and re-run",
        );
        return super::report(&error);
    }
    let outcome = match action {
        Action::List(kind) => list(kind, &root),
        Action::View(kind, name) => view(kind, &name, &root),
    };
    if !outcome.stdout.is_empty() {
        print!("{}", outcome.stdout);
        let _ = std::io::stdout().flush();
    }
    if !outcome.stderr.is_empty() {
        eprint!("{}", outcome.stderr);
        let _ = std::io::stderr().flush();
    }
    ExitCode::from(outcome.code)
}

#[cfg(test)]
mod tests;
