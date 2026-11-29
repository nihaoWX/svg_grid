//! Loud, registered skips for tests that need a real font face.
//!
//! Release binaries do not embed fonts: Arial and Times New Roman are
//! proprietary Microsoft fonts and are never redistributed. CI therefore has no
//! font library, so the tests that render real glyphs must skip there — but a
//! silent skip would hide a lost font dependency. [`require_font`] prints one
//! `SKIP` line, and [`font_dependent_tests_are_exactly_registered`] keeps the
//! hardcoded list exactly equal to the call sites.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Every test that needs the real `Arial` face, by its libtest name.
pub(crate) const FONT_DEPENDENT_TESTS: &[&str] = &[
    "labels::auto_labels_skip_null_and_explicit_labels_can_fill_the_empty_cell",
    "labels::cli_labels_flag_semantics",
    "labels::cli_reserves_label_band_and_warns_on_tight_margin",
    "labels::duplicates::cli_rejects_duplicate_letters_across_composites",
    "labels::duplicates::cli_rejects_duplicate_letters_in_the_tagged_corpus",
    "labels::margin_zero_moves_every_letter_inside_the_canvas",
    "labels::messages::an_explicit_letter_on_a_spacer_cell_still_collides",
    "labels::messages::explicit_labels_collapse_internal_whitespace_like_inherited_ones",
    "labels::messages::the_message_reports_the_cell_inside_a_nested_composite",
    "warnings::warns_on_duplicate_and_mismatched_labels",
    "warnings::warns_when_relettering_an_already_lettered_composite",
];

/// `Some(())` when `face` is installed; `None` after printing one loud `SKIP`.
///
/// The directory is resolved exactly like the CLI default (`SVG_GRID_FONT_DIR`,
/// else `<home>/svg_grid/fontlib`) through [`svg_grid::default_font_dir`]. The
/// caller returns early on `None`, so a machine without the proprietary font
/// still exercises every test that does not need glyphs.
pub(crate) fn require_font(test_name: &str, face: &str) -> Option<()> {
    assert!(
        FONT_DEPENDENT_TESTS.contains(&test_name),
        "font-dependent test `{test_name}` is not registered in FONT_DEPENDENT_TESTS"
    );

    let dir = svg_grid::default_font_dir();
    let installed = svg_grid::font_families(&dir)
        .map(|families| {
            families
                .iter()
                .any(|family| family.eq_ignore_ascii_case(face))
        })
        .unwrap_or(false);
    if installed {
        return Some(());
    }

    eprintln!(
        "\nSKIP {test_name} — {face} not found in {} (run fontlib/setup.sh to install it)",
        dir.display()
    );
    None
}

/// The registration guard: the hardcoded list must equal the call sites.
///
/// It runs on every machine, with or without fonts, and fails when a test is
/// deleted but left registered, or when a test starts calling [`require_font`]
/// without being added to [`FONT_DEPENDENT_TESTS`]. Scanning the source (rather
/// than compiling a second list) keeps this the single source of truth.
#[test]
fn font_dependent_tests_are_exactly_registered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/selftest");
    let mut found = BTreeSet::new();
    collect_require_font_calls(&root, &mut found);
    let registered: BTreeSet<String> = FONT_DEPENDENT_TESTS
        .iter()
        .map(|name| (*name).to_string())
        .collect();

    assert_eq!(
        found, registered,
        "FONT_DEPENDENT_TESTS must exactly match every require_font(...) call site"
    );
}

fn collect_require_font_calls(dir: &Path, found: &mut BTreeSet<String>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|error| {
        panic!("cannot read {}: {error}", dir.display());
    });
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_require_font_calls(&path, found);
            continue;
        }
        if path.extension().and_then(|value| value.to_str()) != Some("rs")
            || path.file_name().and_then(|value| value.to_str()) == Some("font_registry.rs")
        {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("cannot read {}: {error}", path.display());
        });
        for (marker, _) in source.match_indices("require_font(") {
            let rest = &source[marker + "require_font(".len()..];
            let rest = rest.trim_start();
            let Some(rest) = rest.strip_prefix('"') else {
                panic!(
                    "{}: require_font(...) must start with a string literal test name",
                    path.display()
                );
            };
            let Some(end) = rest.find('"') else {
                panic!(
                    "{}: unterminated test name in require_font(...)",
                    path.display()
                );
            };
            found.insert(rest[..end].to_string());
        }
    }
}
