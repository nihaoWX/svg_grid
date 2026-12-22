//! Non-fatal warnings for `plot_grid`.
//!
//! The composer must never *silently* produce a result that looks right but is
//! quietly wrong — that is the failure mode this tool exists to avoid. When the
//! layout rescales an input, stretches a cell away from its panel's aspect
//! ratio, or receives inconsistent labels, the run still succeeds (exit code 0)
//! and the output file is still written byte-for-byte as before; with
//! `--verbose`, a warning is printed to stderr so an agent driving the tool can
//! notice and fix the invocation. Without that flag the *hints* are suppressed:
//! stderr is reserved for errors (a usage error, re-lettering an already-lettered
//! composite, a mismatched label list, a missing font), for **W7**, whose
//! "kept verbatim" means the output's numbers no longer match its geometry — a
//! silently wrong figure — and for **W10**, the glyph-outline "necessary
//! information" the instruction names. Those two families print even on a
//! non-verbose run; a successful run with neither stays byte-for-byte silent.
//!
//! Every message answers three questions: *what happened*, *why it matters*, and
//! *what to do about it* — but the *why* is never repeated from line to line. A
//! cause that several messages share is lifted into one `svg_grid: note:` line,
//! printed at most once per run (see [`NOTE_FONT_SIZE`] and friends); each
//! warning then carries only *what happened*, *which input*, and the `Fix:`.
//! A run with no warnings prints neither a warning nor a note (zero bytes of
//! stderr — that is a regression item), and a non-verbose run prints only the
//! W7 and W10 lines (see [`Warnings::emit`]).
//!
//! The presentation rules live in `ARCHITECTURE/warnings.md` §1:
//!
//! 1. one printed line is at most [`MAX_LINE`] characters, prefix included;
//! 2. a shared cause is one note per run, and it disappears with the warnings;
//! 3. a single offender is never wrapped in a count (`1 input`, not `1 input(s)`).
//!
//! ## Layout
//!
//! The warning groups live in sibling modules; this file keeps the module
//! documentation, the shared tolerances, the [`Warnings`] collector and the
//! formatting helpers, and re-exports every item so the rest of the crate keeps
//! calling `crate::warnings::…` unchanged.
//!
//! * [`scale`] — W1 ([`describe_scale`]) and W2 ([`describe_stretch`]).
//! * [`labels`] — W3 ([`describe_existing_labels`], a hard error), W4a
//!   ([`describe_label_count`]), W4b ([`describe_label_duplicates`]) and W5
//!   ([`describe_clipped_label`] / [`describe_moved_label`]).
//! * [`content`] — W6 ([`describe_content_outside_canvas`]).
//! * [`passthrough`] — W7 ([`Passthroughs`] / [`describe_passthrough`]).
//! * [`fonts`] — W8 ([`describe_missing_font_error`], a hard error).
//! * [`refs`] — W9 ([`dangling_references`] / [`describe_dangling_reference`]).

mod codes;
mod content;
mod fonts;
mod labels;
mod passthrough;
mod refs;
mod scale;

#[cfg(test)]
mod codes_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;

pub use codes::{classify, WARNING_CODES};
pub use content::*;
pub use fonts::*;
pub use labels::*;
pub use passthrough::*;
pub use refs::*;
pub use scale::*;

/// Relative tolerance for "this input was rescaled by the layout"
/// (`|sx - 1|` / `|sy - 1|`).
///
/// 0.5 %: the canonical silent bug — an outer assembly that forgets
/// `--plot-margin 0` — now shrinks each row block by the default 1.2 % margin
/// on each side (`(W - 2·0.012·W) / W = 0.976`, a **2.4 %** deviation; before R70
/// the fixed 24 units gave `0.99032` at `W = 4961`). A 1 % tolerance would miss
/// exactly the case this warning exists for, so the threshold is 0.5 %. The S22
/// reference pipeline draws every panel at its cell size and is exact to 1e-4,
/// so it never trips this.
pub const SCALE_TOLERANCE: f32 = 0.005;

/// Relative tolerance for "this cell's aspect ratio differs from its panel's".
/// A stretch of more than 1 % is where distortion becomes visible.
pub const ASPECT_TOLERANCE: f32 = 0.01;

/// Tolerance (in canvas units / px) for W6: ink this far outside the input's own
/// canvas box is treated as *inside*. The text run is only a proportional
/// estimate, so a small overshoot (a fraction of a px) is expected and must not
/// be reported.
pub const CONTENT_OUTSIDE_TOLERANCE: f64 = 1.0;

/// "Dust" threshold (px) for the W6 self-priority hint: when *every* reported
/// overflow is below this, the message is flagged with [`DUST_HINT`] and the run
/// also prints [`NOTE_INK_DUST`]. The verdict itself is **not** changed — the
/// 1 px tolerance keeps any real overflow reported (a 1.5 px overshoot is still
/// an overflow).
pub const CONTENT_OUTSIDE_DUST: f64 = 2.0;

/// Flag appended to W6 when every reported overflow is below
/// [`CONTENT_OUTSIDE_DUST`]. What it *means* is [`NOTE_INK_DUST`], printed once.
pub(crate) const DUST_HINT: &str = " (all overflows < 2 px)";

/// How many offending inputs/letters a single grouped warning lists before it
/// collapses the rest into `+N more`.
const MAX_LISTED: usize = 6;

/// Prefix of every warning line. [`MAX_LINE`] includes it.
pub const WARNING_PREFIX: &str = "svg_grid: warning: ";

/// Prefix of a per-run *cause note*: one line, printed at most once per run.
pub const NOTE_PREFIX: &str = "svg_grid: note: ";

/// Hard cap on one printed stderr line, **prefix included**
/// (`ARCHITECTURE/warnings.md` §1 rule 1). Measured with `awk length`.
pub const MAX_LINE: usize = 200;

/// What is left for a warning body once the prefix is printed.
pub(crate) const MAX_BODY: usize = MAX_LINE - WARNING_PREFIX.len();

/// What is left for a note body once the note prefix is printed.
pub(crate) const MAX_NOTE: usize = MAX_LINE - NOTE_PREFIX.len();

/// What is left for a `--verbose`-only detail row once the note prefix is
/// printed. Detail rows are still one screen line, never a dumped `d` string.
const MAX_DETAIL_BODY: usize = MAX_LINE - NOTE_PREFIX.len();

/// What is left for a **hard error** body once `svg_grid: <tier>: ` is printed.
///
/// A hard error does not go through [`WARNING_PREFIX`]; the longest tier prefix
/// is `font library error: ` (see `SvgGridError`'s `Display`), so this is the
/// budget every error body must respect to keep the printed line within
/// [`MAX_LINE`].
pub(crate) const MAX_ERROR_BODY: usize = MAX_LINE - "svg_grid: font library error: ".len();

/// Cause shared by W1 and W2 (R71): `font-size` and `textLength` now scale with
/// the panel, so a uniform rescale keeps the text proportional to its geometry;
/// an anisotropic cell past a 1 % aspect change still has only one scalar to
/// scale both axes, so the stretch cannot keep glyph aspect. Printed once per
/// run; W1/W2 themselves only report numbers. Must contain "are stretched"
/// (round-data/R9).
pub const NOTE_FONT_SIZE: &str =
    "font-size/textLength scale with the panel: uniform rescale keeps text proportional, \
     but cells past a 1 % aspect change are stretched so one glyph size cannot keep both axes.";

/// Cause behind W6: what an ink overflow past the canvas edge actually does.
pub const NOTE_CANVAS_INK: &str = "ink past the canvas edge is DROPPED by the panel's own raster \
     export (its PNG); in a composite a positive margin there shows it flush against the finished \
     edge.";

/// W6's self-priority caveat, printed only when every overflow is "dust".
pub const NOTE_INK_DUST: &str =
    "every overflow above is under 2 px — a margin normally absorbs that, so it is informational only.";

/// Cause behind W7: why a value that cannot be rewritten is passed through.
pub const NOTE_PASSTHROUGH: &str = "a browser is lenient about a malformed or non-finite value, so \
     it is passed through rather than rejected; it was not remapped, though, so its ink may land in \
     the wrong place.";

/// Cause behind W5: what a clipped letter looks like in the output.
pub const NOTE_LABEL_CLIP: &str =
    "a letter stays inside the canvas: a small --plot-margin moves its baseline inward; \
     omit it to reserve a band.";

/// Cause behind W9: what a dangling `url(#…)` costs, and which `<defs>` elements
/// can define the id.
pub const NOTE_DANGLING: &str = "a dropped paint server (<linearGradient>, <radialGradient> or \
     <pattern>) or <clipPath> paints its shapes with nothing, so the ink is gone while the figure \
     still looks complete.";

/// Why an untagged input is converted on the fly: the conversion is an in-memory
/// copy, so the panel the caller pointed at is never opened for writing.
pub const NOTE_AUTO_CONVERTED: &str = "an input with no protocol marker (`data-scale` / \
     `data-svg-grid-cell` / legacy panel box) is converted in memory; the source SVG is only \
     ever read, never rewritten.";

/// Cause behind W10, printed only with `--verbose`: what actually stretches, and
/// the two handling strategies from `INSTRUCTIONS.md` §文字转曲. Deliberately
/// explicit that real text does not stretch — this warning is about the input's
/// own outlined glyphs, not a bug in svg_grid.
pub const NOTE_TRACED: &str = "real <text> never stretches; only outlined glyphs stretch — not \
     an svg_grid bug. No stretch needed: ignore. Stretch needed: re-export without outlining, or \
     edit the SVG by hand.";

/// Warnings and cause notes collected during a single `plot_grid` call. Emitting
/// them together keeps a run with many offenders to a handful of lines instead of
/// one line per offender.
#[derive(Default)]
pub struct Warnings {
    messages: Vec<String>,
    notes: Vec<String>,
    /// `--verbose`-only rows (e.g. one line per traced-text candidate). They are
    /// deliberately not warning lines: `doctor` counts warnings by prefix, and a
    /// long candidate list must not turn into `warnings=N`.
    details: Vec<String>,
}

impl Warnings {
    pub fn add(&mut self, message: String) {
        self.messages.push(message);
    }

    /// Register one `--verbose`-only detail row. Printed after the warning
    /// messages, before the cause notes; never printed on a non-verbose run.
    pub fn detail(&mut self, detail: String) {
        self.details.push(detail);
    }

    /// Register a cause note (one of the `NOTE_*` constants). It is printed at
    /// most **once per run**, only when the run has at least one warning — a
    /// clean run stays byte-for-byte silent.
    pub fn note(&mut self, note: &str) {
        debug_assert!(
            note.chars().count() <= MAX_NOTE,
            "a note must fit {MAX_LINE} characters: {} ch",
            note.chars().count()
        );
        if !self.notes.iter().any(|existing| existing == note) {
            self.notes.push(note.to_string());
        }
    }

    /// Register one W10 "necessary information" line for every input whose
    /// detector found at least one **high-confidence** glyph-outline group.
    /// Medium candidates never turn a clean run noisy: they appear as detail rows
    /// only when a high-confidence group already made the run speak.
    ///
    /// The summary is one aggregate line (one input, one line); `--verbose`
    /// additionally gets one clipped row per candidate and the two handling
    /// strategies in [`NOTE_TRACED`].
    pub(crate) fn collect_traced(
        &mut self,
        inputs: &[crate::SvgInput],
        prepared: &[Option<crate::plan::PreparedInput>],
    ) {
        let mut total_high = 0;
        let mut traced_inputs = 0;
        let mut first: Option<(String, String)> = None;

        for (source, item) in inputs.iter().zip(prepared) {
            let crate::SvgInput::Path(path) = source else {
                continue;
            };
            let Some(item) = item else { continue };
            let Some(report) = &item.traced else { continue };
            let high = report.high_count();
            if high == 0 {
                continue;
            }
            traced_inputs += 1;
            total_high += high;
            let label = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input")
                .to_string();
            if first.is_none() {
                if let Some(candidate) = report.high_candidates().next() {
                    first = Some((label.clone(), candidate.id.clone()));
                }
            }
            for candidate in &report.candidates {
                let row = format!("traced {label} {}", candidate.detail());
                self.detail(clip(&row, MAX_DETAIL_BODY));
            }
        }

        if total_high == 0 {
            return;
        }

        let noun = if traced_inputs == 1 {
            "input contains"
        } else {
            "inputs contain"
        };
        let groups = counted(total_high, "group", "groups");
        let pointed = first
            .as_ref()
            .map(|(file, id)| format!(", e.g. {file} {id}"))
            .unwrap_or_default();
        let long = format!(
            "{traced_inputs} {noun} outlined text ({groups}{pointed}); only outlined glyphs \
             stretch, not real <text>. Fix: re-export without outlining, or do not stretch."
        );
        let short = format!(
            "{traced_inputs} {noun} outlined text ({groups}); only outlined glyphs stretch, not \
             real <text>. Fix: re-export without outlining, or do not stretch."
        );
        self.add(fit(&[long, short]));
        self.note(NOTE_TRACED);
    }

    /// Print every warning to stderr when `verbose` is set: the uniform
    /// `svg_grid: warning:` prefix, each on its own line, then the cause notes
    /// (one line each), then the uniform footer. Without `verbose` nothing is
    /// printed — successful runs keep stderr for errors only. The exit code is
    /// never affected and no output byte changes either way.
    ///
    /// W7 and W10 are the exceptions to the flag: "could not be rewritten, kept
    /// verbatim" means the output carries a number that did not follow the
    /// geometry, and "outlined text" is the glyph-outline necessary information
    /// from `INSTRUCTIONS.md`; both print even without `--verbose`, and every
    /// other code stays behind the flag. The classification uses the same [`classify`] the
    /// tests and `--check` use, so a line is selected by its real code, not by a
    /// second prefix table.
    ///
    /// The footer carries no count: the number of warnings is the number of lines
    /// above, and a one-warning run must not print `1 non-fatal warning(s)`
    /// (`ARCHITECTURE/warnings.md` §1 rule 3).
    pub fn emit(&self, verbose: bool) {
        let mut printed = false;
        for message in &self.messages {
            let line = format!("{WARNING_PREFIX}{message}");
            let (codes, _) = classify(&line);
            if verbose || codes.contains(&"W7") || codes.contains(&"W10") {
                eprintln!("{line}");
                printed = true;
            }
        }
        if verbose {
            for detail in &self.details {
                eprintln!("{NOTE_PREFIX}{detail}");
            }
            for note in &self.notes {
                eprintln!("{NOTE_PREFIX}{note}");
            }
        }
        if printed {
            eprintln!(
                "{WARNING_PREFIX}non-fatal warning(s) — the exit code and the output file are unchanged"
            );
        }
    }
}

/// `1 input` / `3 inputs`: a single offender is never written as `1 input(s)`
/// (`ARCHITECTURE/warnings.md` §1 rule 3). `singular`/`plural` include the verb
/// when the count is the subject of a sentence (`"input is"` / `"inputs are"`).
pub(crate) fn counted(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

/// Clip a detail row to `max` **characters** (not bytes), keeping a visible
/// ellipsis. Candidate rows are diagnostic, so a truncated reason list is still
/// useful; exceeding `MAX_LINE` is not.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The offender list, with the tail folded into `+N more` once `shown` entries
/// are printed (`shown == 0` keeps the count only).
pub(crate) fn fold(items: &[String], shown: usize) -> String {
    let mut list = items[..shown.min(items.len())].join("; ");
    if shown < items.len() {
        if !list.is_empty() {
            list.push_str("; ");
        }
        list.push_str(&format!("+{} more", items.len() - shown));
    }
    list
}

/// Compose the richest warning body that fits [`MAX_BODY`].
///
/// `detailed` and `plain` are the same offenders at two levels of detail, and
/// `tails` is the closing clause (a `Fix:` first, then shorter fallbacks). The
/// richest rendering that still lists every offender is tried first; the list is
/// folded into `+N more` only when no rendering fits. The last candidate is
/// returned as a last resort, so a pathological input can never break a line —
/// only at worst exceed the cap by its own tail.
pub(crate) fn assemble(
    head: &str,
    detailed: &[String],
    plain: &[String],
    tails: &[&str],
) -> String {
    assemble_within(head, detailed, plain, tails, MAX_BODY)
}

/// [`assemble`] with an explicit body budget: hard errors print under a longer
/// prefix (`svg_grid: invalid input: `), so they must fit [`MAX_ERROR_BODY`].
pub(crate) fn assemble_within(
    head: &str,
    detailed: &[String],
    plain: &[String],
    tails: &[&str],
    budget: usize,
) -> String {
    for shown in (0..=detailed.len()).rev() {
        for items in [detailed, plain] {
            for tail in tails {
                let body = format!("{head}{}{tail}", fold(items, shown));
                if body.chars().count() <= budget {
                    return body;
                }
            }
        }
    }
    format!(
        "{head}{}{}",
        fold(plain, 0),
        tails.last().copied().unwrap_or_default()
    )
}

/// Return the first candidate that fits [`MAX_BODY`], else the shortest one.
pub(crate) fn fit(variants: &[String]) -> String {
    fit_within(variants, MAX_BODY)
}

/// [`fit`] with an explicit body budget: hard errors print under a longer prefix
/// (`svg_grid: invalid input: `), so they must fit [`MAX_ERROR_BODY`].
pub(crate) fn fit_within(variants: &[String], budget: usize) -> String {
    if let Some(fitting) = variants
        .iter()
        .find(|candidate| candidate.chars().count() <= budget)
    {
        return fitting.clone();
    }
    variants
        .iter()
        .min_by_key(|candidate| candidate.chars().count())
        .cloned()
        .unwrap_or_default()
}
