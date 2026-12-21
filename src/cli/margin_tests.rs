//! Unit tests for `--plot-margin` under the percent rule (R70): the parser stores
//! axis fractions, a bare flag is the default without being "given", and `%`
//! suffixes are usage errors naming the flag and token.

use super::parse::{parse, Invocation};
use super::CliError;

fn plot_grid(args: &[&str]) -> super::parse::PlotGridArgs {
    let mut argv = vec![
        "plot-grid".to_string(),
        "--input".to_string(),
        "a.svg".to_string(),
    ];
    argv.extend(args.iter().map(|arg| arg.to_string()));
    match parse(&argv) {
        Ok(Invocation::PlotGrid(args)) => *args,
        other => panic!("expected plot-grid, got {other:?}"),
    }
}

fn usage(args: &[&str]) -> CliError {
    let mut argv = vec!["plot-grid".to_string()];
    argv.extend(args.iter().map(|arg| arg.to_string()));
    match parse(&argv) {
        Err(error) => {
            assert_eq!(error.exit_code(), 2, "usage error must exit 2: {error}");
            error
        }
        Ok(other) => panic!("expected a usage error, got {other:?}"),
    }
}

#[test]
fn percent_values_are_stored_as_axis_fractions() {
    let args = plot_grid(&["--plot-margin", "1.2"]);
    assert_eq!(args.plot_margin, svg_grid::Margins::percent(1.2));
    assert_eq!(args.plot_margin.top, 0.012);
    assert!(args.plot_margin_given);

    let args = plot_grid(&["--plot-margin", "10,20,30,40"]);
    assert_eq!(args.plot_margin.top, 0.1);
    assert_eq!(args.plot_margin.right, 0.2);
    assert_eq!(args.plot_margin.bottom, 0.3);
    assert_eq!(args.plot_margin.left, 0.4);
    assert!(args.plot_margin_given);

    let args = plot_grid(&["--plot-margin", "0"]);
    assert_eq!(args.plot_margin, svg_grid::Margins::zero());
    assert!(args.plot_margin_given, "an explicit 0 is still explicit");
}

#[test]
fn a_bare_plot_margin_is_the_default_and_not_given() {
    // Bare at the end of the command line.
    let args = plot_grid(&["--plot-margin"]);
    assert_eq!(args.plot_margin.top, 0.012);
    assert!(!args.plot_margin_given, "bare flag must not count as given");

    // Followed directly by another flag: the flag is not swallowed as a value.
    let args = plot_grid(&["--plot-margin", "--width", "800"]);
    assert_eq!(args.width, 800.0);
    assert_eq!(args.plot_margin.top, 0.012);
    assert!(!args.plot_margin_given);

    // A negative number is still a value (not a flag), so it is rejected and
    // named (R70b).
    let error = usage(&["--plot-margin", "-1"]);
    let message = error.message();
    assert!(message.contains("--plot-margin"), "{message}");
    assert!(message.contains("non-negative"), "{message}");
    assert!(message.contains("got \"-1\""), "{message}");
    assert!(message.contains("--help"), "{message}");

    // `--plot-margin --plot-margin 2` : the first is bare, the second sets 2 %.
    let args = plot_grid(&["--plot-margin", "--plot-margin", "2"]);
    assert_eq!(args.plot_margin.top, 0.02);
    assert!(args.plot_margin_given);
}

#[test]
fn a_percent_suffix_is_a_usage_error_naming_flag_and_token() {
    let error = usage(&["--plot-margin", "1.2%"]);
    let message = error.message();
    assert!(message.contains("--plot-margin"), "{message}");
    assert!(message.contains("1.2%"), "{message}");
    assert!(!message.contains("has no parser arm"), "{message}");

    let error = usage(&["--plot-margin", "10%,20,30,40"]);
    let message = error.message();
    assert!(
        message.contains("--plot-margin") && message.contains("10%"),
        "{message}"
    );
}

#[test]
fn malformed_lists_are_usage_errors_naming_the_flag_and_value() {
    for value in ["1,2", "1,2,3", "1,2,3,4,5", "abc", "1,,2"] {
        let error = usage(&["--plot-margin", value]);
        let message = error.message();
        assert!(message.contains("--plot-margin"), "{value:?}: {message}");
        assert!(
            message.contains(&format!("got \"{value}\"")),
            "{value:?} must name the value: {message}"
        );
        assert!(message.contains("--help"), "{value:?}: {message}");
    }
    // A negative value inside a four-value list names that token, not the whole
    // list and not `unknown flag` (R70b).
    for value in ["-1,2,3,4", "1,-2,3,4"] {
        let error = usage(&["--plot-margin", value]);
        let message = error.message();
        assert!(message.contains("--plot-margin"), "{value:?}: {message}");
        assert!(message.contains("non-negative"), "{value:?}: {message}");
        assert!(
            message.contains("got \"-1\"") || message.contains("got \"-2\""),
            "{value:?} must name the negative token: {message}"
        );
    }
    // `--plot-margin 60,50,0,0` is a valid (if extreme) four-value request: the
    // layout rules check each axis sum, not the sum of all four values.
    let args = plot_grid(&["--plot-margin", "60,50,0,0"]);
    assert_eq!(
        (
            args.plot_margin.top,
            args.plot_margin.right,
            args.plot_margin.bottom,
            args.plot_margin.left
        ),
        (0.6, 0.5, 0.0, 0.0)
    );
}

#[test]
fn empty_segments_are_usage_errors_naming_the_flag_and_value() {
    for value in [
        "1,2,,3,4",
        ",1,2,3,4",
        "1,2,3,4,",
        "1,2, ,3,4",
        "1,2,   ,3,4",
    ] {
        let error = usage(&["--plot-margin", value]);
        let message = error.message();
        assert_eq!(error.exit_code(), 2, "{value:?}: {message}");
        assert!(message.contains("--plot-margin"), "{value:?}: {message}");
        assert!(
            message.contains(&format!("got \"{value}\"")),
            "{value:?} must name the value: {message}"
        );
        assert!(message.contains("--help"), "{value:?}: {message}");
    }
    // The empty string keeps its old rule sentence, now also naming the value.
    let error = usage(&["--plot-margin", ""]);
    let message = error.message();
    assert!(message.contains("--plot-margin"), "{message}");
    assert!(message.contains("at least one number"), "{message}");
    assert!(message.contains("got \"\""), "{message}");
    assert!(message.contains("--help"), "{message}");
}

#[test]
fn other_list_flags_keep_their_legacy_empty_segment_behavior() {
    // R70b only tightens `--plot-margin`: `--label-x/--label-y/--hjust/--vjust`
    // still drop empty segments exactly as before, and their empty-string
    // rejection is unchanged.
    let args = plot_grid(&["--label-x", "1,,2", "--hjust", "0,,1", "--vjust", "1,"]);
    assert_eq!(args.label_x, vec![1.0, 2.0]);
    assert_eq!(args.label_hjust, vec![0.0, 1.0]);
    assert_eq!(args.label_vjust, vec![1.0]);
    for flag in ["--label-x", "--label-y", "--hjust", "--vjust"] {
        let error = usage(&[flag, ""]);
        assert!(
            error.message().contains(flag) && error.message().contains("at least one number"),
            "{flag} empty value: {}",
            error.message()
        );
    }
    // `--rel-*` still uses the lenient list and its own positive check.
    let args = plot_grid(&["--rel-widths", "1,,2"]);
    assert_eq!(args.rel_widths, vec![1.0, 2.0]);
}
