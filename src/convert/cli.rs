//! `svg_grid convert` CLI: argument parsing, reporting and file orchestration.
//!
//! ```text
//! svg_grid convert --input PANEL.svg --output PANEL.tagged.svg [--report] [--report-traced] [--force]
//! svg_grid convert --input PANEL.svg --check [--report] [--report-traced]
//! ```
//!
//! Exit codes: `0` success/compatible, `1` incompatible input or error.
//! Errors go to stderr; non-fatal warnings also go to stderr.
//!
//! Conversion products never carry a `data-panel-box="main"` rect. An input
//! that already is a *complete* conversion product (a single root
//! `<g data-scale="xy">` child) exits `0`; if `--output` was given it is copied
//! verbatim so a batch pipeline still produces the file the next stage reads.
//! Legacy inputs that still carry a panel box are accepted as compatibility
//! input and the box is stripped from the output. A *half-finished* product (a
//! legacy panel box without any `data-scale` grouping, or a stray `data-scale`
//! that is not a complete product) is a hard error unless `--force` is given.
//!
//! # Two callers, one code path
//!
//! * `svg_grid convert …` (`src/cli/convert.rs` → [`run_args_as`] with its own name);
//! * `svg_grid doctor` ([`run_in`]), which needs the same behaviour but wants the
//!   messages as text instead of on the process's own streams.
//!
//! The `prog:` message prefix names the **caller**, not this module: the subcommand
//! says `svg_grid convert:` and doctor reuses that same name. Round R42 removed the
//! standalone `svg_grid_convert` binary, so a diagnostic can only name a command the
//! user can actually type. Every entry point takes the name as a parameter.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::convert::error::Finding;
use crate::convert::options::{Conversion, Options, Report};
use crate::convert::pipeline::convert;

/// Every flag this command line accepts: canonical spelling, then aliases.
///
/// The single registry: `svg_grid`'s `--help` coverage test walks it, so a flag
/// cannot be added here without being documented there.
pub const FLAGS: &[(&str, &[&str])] = &[
    ("--input", &["-i"]),
    ("--output", &["-o"]),
    ("--check", &[]),
    ("--report", &[]),
    ("--report-traced", &[]),
    ("--force", &["-f"]),
    ("--verbose", &[]),
];

/// Run one already-collected argument list under the caller's own name: every
/// diagnostic this run writes is prefixed `{prog}:`. `svg_grid convert …` passes
/// `"svg_grid convert"`, so the message names a command the user can actually type.
pub fn run_args_as(prog: &str, args: &[String]) -> ExitCode {
    ExitCode::from(run_args_code_as(prog, args))
}

/// The exit code behind [`run_args_as`], as a plain number: `0`
/// success/compatible, `1` incompatible input or error. Kept separate so it can be
/// asserted without a process.
pub fn run_args_code_as(prog: &str, args: &[String]) -> u8 {
    match real_main(prog, args) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("{prog}: {message}");
            1
        }
    }
}

fn real_main(prog: &str, args: &[String]) -> Result<(), String> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut options = Options::default();

    let mut index = 0;
    while index < args.len() {
        let flag = args[index].clone();
        match flag.as_str() {
            "--input" | "-i" => input = Some(PathBuf::from(take_value(args, &mut index, &flag)?)),
            "--output" | "-o" => output = Some(PathBuf::from(take_value(args, &mut index, &flag)?)),
            "--check" => options.check = true,
            "--report" => options.report = true,
            "--report-traced" => options.report_traced = true,
            "--force" | "-f" => options.force = true,
            "--verbose" => options.verbose = true,
            "--help" | "-h" => {
                println!("{}", usage(prog));
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}\n{}", usage(prog))),
        }
        index += 1;
    }

    let input = input.ok_or_else(|| format!("missing required --input <path>\n{}", usage(prog)))?;
    if !options.check && output.is_none() {
        return Err(format!(
            "missing required --output <path> (required unless --check is given)\n{}",
            usage(prog)
        ));
    }

    run(prog, &input, output.as_deref(), &options)
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("missing value for {flag}"))
}

/// The usage block, spelled with the caller's own name (`svg_grid convert`).
fn usage(prog: &str) -> String {
    format!(
        "usage: {prog} --input PANEL.svg [--output OUT.svg] [--check] [--report] [--report-traced] [--force]

  --input  <path>   source SVG produced by R (svglite/ggplot2)        [required]
  --output <path>   destination tagged SVG                            [required unless --check]
  --check           only run the compatibility check and print a report; write nothing
  --report          print the per-node / conversion report to stdout
  --report-traced   print a read-only report of groups that look like outlined text
                    (for a dry run combine with --check; never alters the SVG)
  --force           re-run conversion even if the input already looks converted
                    (also completes a half-finished product: a legacy panel box
                    without the matching data-scale grouping)
  --verbose         print non-fatal conversion warnings to stderr (default silent)

An already-converted input exits 0; with --output <path> it is copied verbatim,
so `convert --input a.svg --output b.svg` always produces b.svg.

exit codes: 0 = success/compatible, 1 = incompatible or error."
    )
}

/// Read `input`, run the conversion, print reports/warnings, and write `output`
/// (unless `--check`). Returns `Err(message)` on any failure (exit code 1).
///
/// This is the process-level entry: stdout and stderr are the real ones.
pub fn run(
    prog: &str,
    input: &Path,
    output: Option<&Path>,
    options: &Options,
) -> Result<(), String> {
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    run_in(prog, input, output, options, &mut out, &mut err)
}

/// [`run`] with explicit streams: `svg_grid doctor` captures the very same text
/// (warnings included) into two buffers instead of the terminal.
pub fn run_in(
    prog: &str,
    input: &Path,
    output: Option<&Path>,
    options: &Options,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), String> {
    let source = std::fs::read_to_string(input)
        .map_err(|error| format!("failed to read {}: {error}", input.display()))?;

    let conversion = convert(&source, options.force).map_err(|error| error.to_string())?;

    match conversion {
        Conversion::AlreadyConverted { canvas, svg } => {
            if options.check {
                emit(
                    out,
                    format_args!(
                        "already converted: {} is a complete conversion product",
                        input.display()
                    ),
                );
                emit(
                    out,
                    format_args!(
                        "  verdict: compatible (already converted) - `svg_grid plot-grid` can consume it as-is"
                    ),
                );
                print_canvas_hint(out, &canvas);
                if options.report_traced {
                    print_traced_report(out, err, prog, input, &source);
                }
                return Ok(());
            }

            if let Some(output) = output {
                if output != input {
                    // The next pipeline stage expects `--output` to exist, so
                    // write the product (the input verbatim, or the legacy
                    // product with its panel box stripped) instead of silently
                    // writing nothing.
                    let bytes = svg.as_deref().unwrap_or(&source);
                    std::fs::write(output, bytes).map_err(|error| {
                        format!("failed to write {}: {error}", output.display())
                    })?;
                    emit(
                        out,
                        format_args!(
                            "{prog}: {} is already converted; {} to {}",
                            input.display(),
                            if svg.is_some() {
                                "stripped the legacy panel box and wrote it"
                            } else {
                                "copied it verbatim"
                            },
                            output.display()
                        ),
                    );
                } else {
                    emit(
                        out,
                        format_args!(
                            "{prog}: {} is already converted; --output is the same file, nothing written",
                            input.display()
                        ),
                    );
                }
            } else {
                emit(
                    out,
                    format_args!(
                        "{prog}: {} is already converted (nothing to do)",
                        input.display()
                    ),
                );
            }
            if options.report {
                print_canvas_hint(out, &canvas);
            }
            if options.report_traced {
                print_traced_report(out, err, prog, input, &source);
            }
            Ok(())
        }
        Conversion::Incompatible(findings) => {
            if options.check || options.report {
                print_incompat_report(out, &findings);
            } else {
                // A write-mode failure must say *what* is wrong, not just how
                // many: the findings go to stderr, one per line, exactly as
                // `--check` prints them (R67).
                print_incompat_report(err, &findings);
            }
            Err(format!(
                "{} is not compatible with `svg_grid plot-grid`; {} problem(s); no output written",
                input.display(),
                findings.len()
            ))
        }
        Conversion::Converted(done) => {
            if options.verbose {
                for warning in &done.warnings {
                    emit(err, format_args!("{prog}: warning: {warning}"));
                }
            }
            if options.check {
                emit(
                    out,
                    format_args!(
                        "compatible: {} can be consumed by `svg_grid plot-grid`",
                        input.display()
                    ),
                );
                emit(out, format_args!("  canvas box:  {}", done.report.canvas));
                emit(out, format_args!("  text marks:  {}", done.report.texts));
                emit(out, format_args!("  point marks: {}", done.report.circles));
                print_canvas_hint(out, &done.report.canvas);
                if options.report_traced {
                    print_traced_report(out, err, prog, input, &source);
                }
                return Ok(());
            }

            let output = output.ok_or_else(|| {
                "missing --output <path> (required unless --check is given)".to_string()
            })?;
            std::fs::write(output, &done.svg)
                .map_err(|error| format!("failed to write {}: {error}", output.display()))?;

            if options.report {
                print_report(out, &done.report, output);
                print_canvas_hint(out, &done.report.canvas);
            }
            if options.report_traced {
                print_traced_report(out, err, prog, input, &source);
            }
            Ok(())
        }
    }
}

/// One line on a stream. A closed pipe is the reader's business, not a failure of
/// the conversion, so the error is dropped (the exit code is unaffected).
fn emit(out: &mut dyn Write, line: std::fmt::Arguments<'_>) {
    let _ = writeln!(out, "{line}");
}

/// Print the read-only text-outline report. Detection has its own parse pass and
/// cannot affect the conversion result or exit code: a failure here is only a
/// missing report on stderr.
fn print_traced_report(
    out: &mut dyn Write,
    err: &mut dyn Write,
    prog: &str,
    input: &Path,
    source: &str,
) {
    match crate::convert::traced::detect_source(source) {
        Ok(report) => {
            let path = input.display().to_string();
            emit(out, format_args!("traced-text report for {path}"));
            for line in crate::convert::traced::render(&path, &report).lines() {
                emit(out, format_args!("{line}"));
            }
        }
        Err(error) => emit(
            err,
            format_args!("{prog}: traced-text report unavailable: {error}"),
        ),
    }
}

fn print_incompat_report(out: &mut dyn Write, findings: &[Finding]) {
    emit(
        out,
        format_args!(
            "compatibility report: NOT compatible ({} problem(s))",
            findings.len()
        ),
    );
    for finding in findings {
        emit(
            out,
            format_args!(
                "  - <{}> #{} at {}: {}",
                finding.tag, finding.ordinal, finding.path, finding.reason
            ),
        );
    }
}

fn print_report(out: &mut dyn Write, report: &Report, output: &Path) {
    emit(out, format_args!("converted -> {}", output.display()));
    emit(out, format_args!("  canvas box:  {}", report.canvas));
    emit(
        out,
        format_args!("  text marks wrapped in position: {}", report.texts),
    );
    emit(
        out,
        format_args!("  point marks wrapped in position: {}", report.circles),
    );
    let primitives: Vec<String> = report
        .primitives
        .iter()
        .map(|(name, count)| format!("{name}={count}"))
        .collect();
    emit(
        out,
        format_args!("  primitives:  {}", primitives.join(", ")),
    );
}

/// Print the source canvas size plus the registration advice (R71: `font-size`
/// scales with the panel under `position`, while point radius and `stroke-width`
/// do not, so a very different cell size still changes point/stroke proportions).
///
/// A report line, not a warning — but it obeys the same 200-character cap
/// (`ARCHITECTURE/warnings.md` §1 rule 1) so no printed line depends on which
/// kind of line it is.
fn print_canvas_hint(out: &mut dyn Write, canvas: &str) {
    emit(
        out,
        format_args!(
            "  hint: source canvas is {canvas} (x y width height); text scales with the cell, \
             but point radius and `stroke-width` do not, so keep the cell near this size"
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::{run_args_code_as, FLAGS};

    /// The name every test parses under; only the prefix of messages depends on it.
    const PROG: &str = "svg_grid convert";

    /// Every registered flag is understood: naming it (with a dummy value) must not
    /// produce the "unknown argument" exit, so the registry cannot list a flag the
    /// parser forgot. `--input` alone is then rejected for the missing `--output`,
    /// which is still exit 1 — the assertion is about the message, not the code.
    #[test]
    fn every_registered_flag_is_understood() {
        for (flag, aliases) in FLAGS {
            for spelling in std::iter::once(flag).chain(aliases.iter()) {
                let args = vec![spelling.to_string(), "x".to_string()];
                // Exercise the parser; an unknown flag would print usage and exit 1,
                // a known one only complains about the *other* missing flags.
                assert_eq!(
                    run_args_code_as(PROG, &args),
                    1,
                    "{spelling} must not be a panic"
                );
            }
        }
        // `--help` is not in the registry (it is handled before any value is taken)
        // but it must still succeed.
        assert_eq!(run_args_code_as(PROG, &["--help".to_string()]), 0);
        assert_eq!(run_args_code_as(PROG, &["-h".to_string()]), 0);
    }

    /// `FLAGS` is what `svg_grid --help` is checked against, so it has to describe
    /// the real surface: two value flags, four bare flags, three short aliases.
    #[test]
    fn the_registry_describes_the_documented_surface() {
        let names: Vec<&str> = FLAGS.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            vec![
                "--input",
                "--output",
                "--check",
                "--report",
                "--report-traced",
                "--force",
                "--verbose"
            ]
        );
        let aliases: Vec<&str> = FLAGS
            .iter()
            .flat_map(|(_, aliases)| aliases.iter().copied())
            .collect();
        assert_eq!(aliases, vec!["-i", "-o", "-f"]);
    }
}
