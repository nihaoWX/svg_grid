//! Dry-run detection of text that was converted to glyph outlines ("转曲").
//!
//! `convert` deliberately treats `<text>` differently from geometry: text is
//! wrapped in `data-scale="position"` (R71: its size follows the cell by the
//! geometric mean of sx,sy), while a glyph outline is just a `<path>` and
//! therefore lands in `data-scale="xy"` (each axis scaled independently, so an
//! anisotropic cell stretches it). On a uniform cell both now scale together;
//! on a stretched cell a converted `<text>` does not follow the exact axis
//! stretch while an outlined glyph does, so a figure whose labels were outlined
//! can still be silently distorted.
//!
//! This module is a **read-only observer**. It walks an already-parsed source
//! tree, returns a structured [`TracedReport`], and never mutates the tree or
//! the conversion result. [`detect_source`] parses the source a second time on
//! purpose: keeping the detection out of `pipeline::convert` means the
//! production conversion path cannot regress when the heuristic changes.
//!
//! The evidence classes are deliberately independent:
//!
//! * necessary prefilter: a group of a few closed `<path>` glyph outlines, one
//!   subpath per glyph part, a glyph-like aspect ratio, no real `<text>`;
//! * strong: an id/label that says "text", a duplicated fill/stroke copy, or a
//!   shape that repeats elsewhere in the same image;
//! * medium: row alignment, a common height band, tight horizontal spacing, or
//!   a coloured fill with a white/none stroke;
//! * corroborating: a font size estimated from the face's real cap-height.
//!
//! In-image shape clustering is the primary font-independent signal: two
//! occurrences of the same glyph in one image normally appear twice because the
//! same font rendered the same outline, while unrelated geometry rarely repeats
//! point-for-point. Font data is optional; when no reference `<text>` or no
//! system face can be read, the whole font-size item is skipped rather than
//! weakening the verdict.

//! R73: split into a module tree (no `include!`) so every file stays under the
//! 20000-byte gate (R8/R9); the public API is unchanged.

/// A single closed path is a glyph candidate only with some outline substance.
const MIN_POINTS: usize = 8;
/// Fill + stroke copy is the normal case; charts with a shadow may add one more.
const MAX_PATHS_PER_GROUP: usize = 3;
/// A glyph (or a short ligature) has a handful of contours, not a whole word.
const MAX_SUBPATHS_PER_PATH: usize = 8;
// 0.3 with a 1% numeric tolerance: legitimate multi-character labels in the
// fixtures land at 0.2986, while the ring labels they must not match are <=0.27.
const MIN_ASPECT: f32 = 0.28;
const MAX_ASPECT: f32 = 2.5;
/// Fingerprint quantisation: 1e-3 of the candidate's own bounding box.
const QUANT: f32 = 1000.0;
/// Common font sizes used by plotting tools, in CSS pixels.
const FONT_SIZES: [f32; 12] = [
    6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0,
];
const STANDARD_SIZE_TOLERANCE: f32 = 0.05;
const REFERENCE_SIZE_TOLERANCE: f32 = 0.10;
/// A near-solid, near-square shape is a marker/dot, not a glyph outline.
const SOLID_MARKER_RATIO: f32 = 0.74;
/// A path covering this much of the canvas is a region/background, not a glyph.
const HUGE_BBOX_FRACTION: f32 = 0.5;
/// Raster grid used to estimate how much of the bbox is painted.
const FILL_GRID: usize = 24;

mod detect;
mod fingerprint;
mod font;
mod helpers;
mod prefilter;
mod report;
#[cfg(test)]
mod tests;

pub(crate) use self::detect::detect_source;
pub(crate) use self::report::{render, TracedReport};
