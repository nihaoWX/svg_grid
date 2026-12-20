//! Options and result types for one conversion run.

use crate::convert::error::Finding;

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Only run the compatibility check and print a report; write nothing.
    pub check: bool,
    /// Print the (post-conversion) report to stdout.
    pub report: bool,
    /// Print the read-only text-outline (traced-text) report to stdout.
    pub report_traced: bool,
    /// Re-run conversion even if the input already looks converted.
    pub force: bool,
    /// Print the converter's non-fatal warnings to stderr. Off by default: a
    /// successful conversion keeps stderr for errors only.
    pub verbose: bool,
}

#[derive(Debug)]
pub enum Conversion {
    /// Input already is a *complete* conversion product → nothing to do.
    ///
    /// `svg` is `Some` when the input is a legacy product that still carries a
    /// `data-panel-box="main"` rect: it is canonicalized by stripping the box
    /// and the stripped document is the output (`None` = copy the input
    /// verbatim).
    AlreadyConverted { canvas: String, svg: Option<String> },
    /// Input contains elements the composer cannot rewrite.
    Incompatible(Vec<Finding>),
    /// Successfully converted.
    Converted(Box<Converted>),
}

#[derive(Debug)]
pub struct Converted {
    pub svg: String,
    pub report: Report,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub canvas: String,
    pub texts: usize,
    pub circles: usize,
    pub primitives: Vec<(String, usize)>,
}
