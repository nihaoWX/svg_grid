//! `convert` — turn an R (`svglite` / `ggplot2`) SVG panel into the "tag
//! protocol" that `svg_grid plot-grid` consumes.
//!
//! This was a separate crate (`svg_grid_convert`, with its own binary) until R42;
//! it is now a module of the `svg_grid` library, reached through
//! `svg_grid::convert::…`. There is exactly one installed binary.
//!
//! The composer (`tools/svg_grid/src/transform.rs`) rewrites coordinates
//! primitive-by-primitive; it never offsets an outer `transform`. So an
//! external SVG has to be pre-tagged with:
//!
//! * `data-scale` groups: the composer rewrites each primitive using the
//!   *nearest* ancestor policy (or the primitive's own), defaulting to `none`
//!   (translate only, no scaling);
//! * a protocol product marker: a converted panel is a single root
//!   `<g data-scale="xy">` child, a composed figure carries
//!   `data-svg-grid-cell` wrappers. Legacy inputs may still carry a
//!   `<rect data-panel-box="main" x y width height/>`; it is accepted as
//!   compatibility input and stripped from every product (R68).
//!
//! This module guarantees three properties:
//!
//! 1. **fail closed, validation first** — the root element, the canvas box and
//!    the whole tree are validated *before* anything else happens. If the
//!    document cannot be safely rewritten (nested `<svg>`, `<symbol>`, a `<use>`
//!    that does not resolve, a transform the
//!    translator cannot bake, an `<image>` with rotation/skew,
//!    a `viewBox` that is not four whitespace-separated numbers, or a
//!    non-positive / non-numeric canvas), the conversion aborts with a per-node
//!    report and writes nothing. Validation is never short-circuited by the
//!    idempotency check.
//!
//!    Between the scan and the tag protocol runs a *translation* stage
//!    (`translate`) that rewrites the matplotlib dialect into the composer's
//!    vocabulary: `<g transform>`/affine transforms are baked into leaf
//!    coordinates, `<path>` becomes `<polyline>`/`<polygon>` (or a flattened
//!    multi-contour `<path>` when a fill has ≥3 subpaths), `<use>` is expanded
//!    (and unreferenced `<defs>` content dropped), and `<image>` transforms are
//!    baked into the bitmap.
//! 2. **geometry that scales, marks that do not** — panel/axis geometry (and the
//!    `<clipPath>` rectangles) get `data-scale="xy"`; every `<text>` and
//!    `<circle>` is wrapped *in place* in `data-scale="position"`. Under the
//!    R71 contract `position` scales `font-size`/`textLength` with the cell (so
//!    text grows with the figure) while point radius and `stroke-width` stay fixed.
//! 3. **idempotent, but only for a *complete* product** — an input that already
//!    is a conversion product (a single root `<g data-scale="xy">` child) or a
//!    composed product (`data-svg-grid-cell` wrappers) and has no incompatible
//!    node is reported as already converted (exit 0); if `--output` was given it
//!    is copied verbatim so a batch pipeline always produces the file the next
//!    stage expects. Legacy inputs that still carry a `data-panel-box="main"`
//!    rect **and** a `data-scale` grouping are accepted and canonicalized (the
//!    panel box is stripped). An input with a legacy panel box but *no*
//!    `data-scale` group, or a stray incomplete `data-scale`, is a half-finished
//!    product: it is a hard error (exit 1) unless `--force` is given.
//!
//! Target format details live in `ARCHITECTURE.md` and
//! `docs/single_cell/svg_grid_agent_usage.md`.

mod affine;
mod base64;
pub mod cli;
mod dom;
mod error;
mod finite;
mod geom;
mod options;
mod path;
mod pipeline;
mod scan;
mod self_check;
mod stroke;
mod tag;
pub(crate) mod traced;
mod transform;
mod translate;
mod units;
mod warnings;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests_finite;
#[cfg(test)]
mod tests_r67;

pub use cli::{run, run_in};
pub use dom::{Element, Node};
pub use error::{ConvertError, Finding};
pub use options::{Conversion, Converted, Options, Report};
pub use pipeline::convert;
pub use self_check::self_check;
