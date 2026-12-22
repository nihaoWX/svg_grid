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

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::convert::affine::Affine;
use crate::convert::dom::{Element, Node};
use crate::convert::path::{flatten_path, segments, Subpath};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confidence {
    High,
    Medium,
}

impl Confidence {
    fn as_str(self) -> &'static str {
        match self {
            Confidence::High => "high",
            Confidence::Medium => "medium",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl BBox {
    fn from_points(points: &[(f32, f32)]) -> Option<Self> {
        let (mut min_x, mut min_y) = points.first().copied()?;
        let (mut max_x, mut max_y) = (min_x, min_y);
        for &(x, y) in &points[1..] {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let bbox = BBox {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        };
        (bbox.w.is_finite() && bbox.h.is_finite() && bbox.w > 0.0 && bbox.h > 0.0).then_some(bbox)
    }

    fn union(self, other: BBox) -> BBox {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.w).max(other.x + other.w);
        let bottom = (self.y + self.h).max(other.y + other.h);
        BBox {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
    }

    fn aspect(self) -> f32 {
        self.h / self.w
    }

    fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// One candidate group, ready to print.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub(crate) id: String,
    bbox: BBox,
    members: usize,
    fill: String,
    straight: bool,
    repeat: usize,
    shape: usize,
    confidence: Confidence,
    reasons: Vec<&'static str>,
}

impl Candidate {
    /// One candidate as a self-contained line (no file prefix). Never contains a
    /// `d` value: a glyph outline can be thousands of characters.
    pub(crate) fn detail(&self) -> String {
        let reasons = if self.reasons.is_empty() {
            "-".to_string()
        } else {
            self.reasons.join(",")
        };
        format!(
            "{} bbox={:.2}x{:.2} members={} fill={} straight={} closed=yes repeat={} shape=#{} conf={} reasons={}",
            self.id,
            self.bbox.w,
            self.bbox.h,
            self.members,
            self.fill,
            yes_no(self.straight),
            self.repeat,
            self.shape,
            self.confidence.as_str(),
            reasons,
        )
    }
}

#[derive(Debug, Clone)]
struct Cluster {
    instances: usize,
    average_height: f32,
}

/// Everything one input file's report needs. Nothing here is written back.
#[derive(Debug, Clone)]
pub(crate) struct TracedReport {
    pub(crate) candidates: Vec<Candidate>,
    clusters: Vec<Cluster>,
    estimated_font_sizes: Vec<f32>,
    font_note: Option<&'static str>,
}

impl TracedReport {
    pub(crate) fn high_count(&self) -> usize {
        self.candidates
            .iter()
            .filter(|candidate| candidate.confidence == Confidence::High)
            .count()
    }

    pub(crate) fn medium_count(&self) -> usize {
        self.candidates.len() - self.high_count()
    }

    /// Only high-confidence candidates are allowed to speak without
    /// `--verbose`: a medium verdict is exactly the "uncertain" case the
    /// instruction says must not be printed.
    pub(crate) fn high_candidates(&self) -> impl Iterator<Item = &Candidate> {
        self.candidates
            .iter()
            .filter(|candidate| candidate.confidence == Confidence::High)
    }
}

/// Parse `source` again and run the read-only detector.
///
/// The parse can only fail when the caller would already have failed before
/// conversion; callers treat an error as "report unavailable", never as a
/// conversion failure.
pub(crate) fn detect_source(source: &str) -> Result<TracedReport, String> {
    let root = crate::convert::dom::parse(source).map_err(|error| error.to_string())?;
    Ok(detect(&root))
}

/// Run the detector on an already-parsed tree.
pub(crate) fn detect(root: &Element) -> TracedReport {
    let canvas = canvas_size(root);
    let groups = collect_groups(root);
    let mut ids = HashMap::new();
    collect_ids(root, &mut ids);
    let font_hint = find_font_hint(root);
    let cap_ratio = font_hint
        .as_ref()
        .and_then(|hint| face_cap_ratio(&hint.family));

    let mut prefilters: Vec<Prefilter> = groups
        .iter()
        .filter_map(|group| prefilter(group, canvas))
        .collect();
    // `pdftocairo -svg` keeps each glyph in `<defs>` and paints it through
    // `<use xlink:href="#glyph-…">`; that is a strong structure even though the
    // visible group has no direct `<path>` child.
    prefilters.extend(
        groups
            .iter()
            .filter_map(|group| prefilter_use(group, &ids, canvas)),
    );

    // Cluster every group that passed the structural/geometric gate. Shape
    // repetition is independent of any external font, so it can promote a
    // group that has no id or duplicate copy.
    let fingerprints: Vec<u64> = prefilters.iter().map(|p| p.fingerprint).collect();
    let first_pass = cluster(&fingerprints);
    for (index, prefilter) in prefilters.iter_mut().enumerate() {
        if first_pass.instances[index] >= 2 {
            prefilter.reasons.push("shape-repeat");
            prefilter.strong = true;
        }
        if let (Some(hint), Some(ratio)) = (font_hint.as_ref(), cap_ratio) {
            let estimate = prefilter.bbox.h / ratio;
            if estimate > 0.0 && estimate.is_finite() {
                prefilter.font_size = Some(estimate);
                if near_standard_size(estimate) || near_reference_size(estimate, hint.size) {
                    prefilter.reasons.push("fontsize");
                }
            }
        }
    }

    // Row evidence needs the other prefiltered groups; calculate it once.
    for index in 0..prefilters.len() {
        let (baseline, same_height, spacing) = row_evidence(&prefilters, index);
        if baseline {
            prefilters[index].reasons.push("baseline");
        }
        if same_height {
            prefilters[index].reasons.push("height-band");
        }
        if spacing {
            prefilters[index].reasons.push("spacing");
        }
    }

    // Decide which prefilters are candidates.
    let mut kept: Vec<usize> = Vec::new();
    for (index, prefilter) in prefilters.iter_mut().enumerate() {
        dedup_reasons(&mut prefilter.reasons);
        let style = usize::from(prefilter.style_medium);
        let row = ["baseline", "height-band", "spacing"]
            .iter()
            .filter(|reason| prefilter.reasons.contains(reason))
            .count();
        let medium = style + row;
        let straight_bonus = usize::from(prefilter.straight);
        if prefilter.strong || medium + straight_bonus >= 2 {
            kept.push(index);
        }
    }

    // Re-cluster only the kept candidates so cluster ids and instance counts in
    // the report describe exactly the lines the reader can see.
    let kept_fingerprints: Vec<u64> = kept
        .iter()
        .map(|&index| prefilters[index].fingerprint)
        .collect();
    let final_clusters = cluster(&kept_fingerprints);

    let mut clusters: Vec<Cluster> = Vec::new();
    for (slot, &original) in kept.iter().enumerate() {
        let id = final_clusters.ids[slot];
        if clusters.len() < id {
            clusters.resize_with(id, || Cluster {
                instances: 0,
                average_height: 0.0,
            });
        }
        let cluster = &mut clusters[id - 1];
        cluster.instances += 1;
        cluster.average_height += prefilters[original].bbox.h;
    }
    for cluster in &mut clusters {
        if cluster.instances > 0 {
            cluster.average_height /= cluster.instances as f32;
        }
    }

    let mut candidates = Vec::with_capacity(kept.len());
    let mut estimated_font_sizes: Vec<f32> = Vec::new();
    for (slot, &original) in kept.iter().enumerate() {
        let prefilter = &prefilters[original];
        let shape = final_clusters.ids[slot];
        let repeat = final_clusters.instances[slot];
        if let Some(size) = prefilter.font_size {
            let rounded = (size * 10.0).round() / 10.0;
            if !estimated_font_sizes.contains(&rounded)
                && (near_standard_size(size)
                    || font_hint
                        .as_ref()
                        .is_some_and(|hint| near_reference_size(size, hint.size)))
            {
                estimated_font_sizes.push(rounded);
            }
        }
        candidates.push(Candidate {
            id: prefilter.id.clone(),
            bbox: prefilter.bbox,
            members: prefilter.members,
            fill: prefilter.fill.clone(),
            straight: prefilter.straight,
            repeat,
            shape,
            confidence: if prefilter.strong {
                Confidence::High
            } else {
                Confidence::Medium
            },
            reasons: prefilter.reasons.clone(),
        });
    }
    estimated_font_sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    TracedReport {
        candidates,
        clusters,
        estimated_font_sizes,
        font_note: match (&font_hint, cap_ratio) {
            (None, _) => Some("no reference <text>"),
            (Some(_), None) => Some("reference font not found on this system"),
            _ => None,
        },
    }
}

/// Render the human-readable report. `path` is only used as the prefix; no `d`
/// attribute is ever printed (a glyph outline can be thousands of characters).
pub(crate) fn render(path: &str, report: &TracedReport) -> String {
    let mut out = String::new();
    for candidate in &report.candidates {
        let _ = writeln!(out, "{path} {}", candidate.detail());
    }

    let instances: Vec<String> = report
        .clusters
        .iter()
        .map(|cluster| cluster.instances.to_string())
        .collect();
    let sizes: Vec<String> = report
        .clusters
        .iter()
        .map(|cluster| format!("{:.2}", cluster.average_height))
        .collect();
    let _ = writeln!(
        out,
        "{path} glyphs: distinct={} instances=[{}] sizes=[{}]",
        report.clusters.len(),
        instances.join(","),
        sizes.join(","),
    );

    let sizes: Vec<String> = report
        .estimated_font_sizes
        .iter()
        .map(|size| format!("{size:.1}"))
        .collect();
    let _ = write!(
        out,
        "{path}: candidates={} (high={} medium={}) estimated font sizes={{{}}}",
        report.candidates.len(),
        report.high_count(),
        report.medium_count(),
        sizes.join(", "),
    );
    if let Some(note) = report.font_note {
        let _ = write!(out, " ({note})");
    }
    let _ = writeln!(out);
    out
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

/// A group that passed the hard gates, before the confidence decision.
struct Prefilter {
    id: String,
    bbox: BBox,
    members: usize,
    fill: String,
    straight: bool,
    fingerprint: u64,
    /// The id or duplicate-copy evidence; shape repetition is added later.
    strong: bool,
    reasons: Vec<&'static str>,
    style_medium: bool,
    font_size: Option<f32>,
}

fn prefilter(group: &Element, canvas: Option<(f32, f32)>) -> Option<Prefilter> {
    if group.name != "g" || contains_text(group) {
        return None;
    }

    let mut paths: Vec<&Element> = Vec::new();
    for child in &group.children {
        match child {
            Node::Element(element) if element.name == "path" => paths.push(element),
            Node::Text(text) if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    if paths.is_empty() || paths.len() > MAX_PATHS_PER_GROUP {
        return None;
    }

    let mut unique_d: Vec<&str> = Vec::new();
    let mut seen_d: HashSet<&str> = HashSet::new();
    let mut bbox: Option<BBox> = None;
    let mut all_subpaths: Vec<Subpath> = Vec::new();
    let mut straight = true;
    let mut visible_fill = false;
    let mut colored_fill = false;
    let mut fill = String::from("#000000");
    let mut fill_from_path = false;

    for path in &paths {
        let d = path.attr("d")?;
        if has_dasharray(path) {
            return None;
        }
        let subpaths = flatten_path(d, 0.02, &Affine::IDENTITY).ok()?;
        if subpaths.is_empty() || subpaths.len() > MAX_SUBPATHS_PER_PATH {
            return None;
        }
        if !subpaths.iter().all(|subpath| subpath.closed) || !ends_with_close(d) {
            return None;
        }
        let points: Vec<(f32, f32)> = subpaths
            .iter()
            .flat_map(|s| s.points.iter().copied())
            .collect();
        if points.len() < MIN_POINTS {
            return None;
        }
        let path_bbox = BBox::from_points(&points)?;
        bbox = Some(match bbox {
            Some(current) => current.union(path_bbox),
            None => path_bbox,
        });

        if seen_d.insert(d) {
            unique_d.push(d);
            all_subpaths.extend(subpaths);
        }

        let path_segments = segments(d).ok()?;
        if path_segments.iter().any(|(command, _)| {
            matches!(
                command,
                b'C' | b'c' | b'S' | b's' | b'Q' | b'q' | b'T' | b't' | b'A' | b'a'
            )
        }) {
            straight = false;
        }

        let path_fill = paint(path, "fill");
        if is_visible_fill(&path_fill) {
            visible_fill = true;
            if !fill_from_path {
                fill = if path_fill.is_empty() {
                    String::from("#000000")
                } else {
                    truncate(&path_fill, 40)
                };
                fill_from_path = true;
            }
        }
        if is_colored_fill(&path_fill) {
            colored_fill = true;
        }
    }

    let bbox = bbox?;
    let aspect = bbox.aspect();
    if !aspect.is_finite() || !(MIN_ASPECT..=MAX_ASPECT).contains(&aspect) {
        return None;
    }

    // A single path painting half the canvas is a region or an image trace, not
    // a label. Multiple paths stay eligible: a label can be several contours.
    if paths.len() == 1 {
        if let Some((canvas_w, canvas_h)) = canvas {
            if bbox.w * bbox.h > HUGE_BBOX_FRACTION * canvas_w * canvas_h {
                return None;
            }
        }
    }

    // A white-only fill is the scatter-marker idiom in the fixtures. Black is
    // accepted (it is the SVG default fill); it just is not medium style evidence.
    if !visible_fill {
        return None;
    }

    let ratio = fill_ratio(&all_subpaths, bbox);
    if ratio > 0.92 {
        return None;
    }
    let unique_contours: usize = all_subpaths.len();
    if unique_contours == 1 && (0.8..=1.25).contains(&aspect) && ratio > SOLID_MARKER_RATIO {
        return None;
    }

    let duplicate = unique_d.len() < paths.len();
    let id_text = id_is_text_like(group);
    let mut reasons = Vec::new();
    if id_text {
        reasons.push("id");
    }
    if duplicate {
        reasons.push("dup-d");
    }
    if straight {
        reasons.push("straight");
    }
    let style_medium = colored_fill && paths.iter().all(|path| stroke_is_white_or_none(path));

    Some(Prefilter {
        id: group
            .attr("id")
            .map(str::to_string)
            .unwrap_or_else(|| "(anonymous)".to_string()),
        bbox,
        members: paths.len(),
        fill,
        straight,
        fingerprint: fingerprint(&unique_d, bbox),
        strong: id_text || duplicate,
        reasons,
        style_medium,
        font_size: None,
    })
}

/// A group that only paints glyphs through `<use xlink:href="#glyph-…">`.
/// The referenced definition is cloned into a synthetic group so the normal
/// geometric/style gates still decide whether it really looks like text.
fn prefilter_use(
    group: &Element,
    ids: &HashMap<&str, &Element>,
    canvas: Option<(f32, f32)>,
) -> Option<Prefilter> {
    if group.name != "g" || contains_text(group) {
        return None;
    }
    let mut uses = Vec::new();
    for child in &group.children {
        match child {
            Node::Element(element) if element.name == "use" => uses.push(element),
            Node::Text(text) if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    if uses.is_empty() || uses.len() > MAX_PATHS_PER_GROUP {
        return None;
    }

    let mut children = Vec::new();
    for use_element in uses {
        let href = use_element
            .attr("xlink:href")
            .or_else(|| use_element.attr("href"))?;
        let target = ids.get(href.strip_prefix('#')?)?;
        push_target_paths(target, &mut children)?;
    }

    let synthetic = Element {
        name: "g".to_string(),
        attrs: group.attrs.clone(),
        children,
    };
    let mut prefilter = prefilter(&synthetic, canvas)?;
    prefilter.strong = true;
    prefilter.reasons.push("use-glyph");
    Some(prefilter)
}

fn push_target_paths(target: &Element, out: &mut Vec<Node>) -> Option<()> {
    match target.name.as_str() {
        "path" => {
            out.push(Node::Element(target.clone()));
            Some(())
        }
        "g" => {
            if contains_text(target) {
                return None;
            }
            let before = out.len();
            for child in &target.children {
                match child {
                    Node::Element(element) if element.name == "path" => {
                        out.push(Node::Element(element.clone()));
                    }
                    Node::Text(text) if text.trim().is_empty() => {}
                    _ => return None,
                }
            }
            (out.len() > before).then_some(())
        }
        _ => None,
    }
}

fn collect_ids<'a>(element: &'a Element, ids: &mut HashMap<&'a str, &'a Element>) {
    if let Some(id) = element.attr("id") {
        ids.insert(id, element);
    }
    for child in &element.children {
        if let Node::Element(element) = child {
            collect_ids(element, ids);
        }
    }
}

fn contains_text(element: &Element) -> bool {
    for child in &element.children {
        if let Node::Element(element) = child {
            if matches!(element.name.as_str(), "text" | "tspan" | "textPath") {
                return true;
            }
            if contains_text(element) {
                return true;
            }
        }
    }
    false
}

fn ends_with_close(d: &str) -> bool {
    matches!(d.trim_end().chars().last(), Some('z' | 'Z'))
}

fn has_dasharray(path: &Element) -> bool {
    if let Some(value) = path.attr("stroke-dasharray") {
        let value = value.trim();
        return !value.is_empty() && value != "none";
    }
    if let Some(style) = path.attr("style") {
        if let Some(value) = declaration(style, "stroke-dasharray") {
            let value = value.trim();
            return !value.is_empty() && value != "none";
        }
    }
    false
}

fn declaration<'a>(style: &'a str, key: &str) -> Option<&'a str> {
    for part in style.split(';') {
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case(key) {
            return Some(value.trim());
        }
    }
    None
}

fn paint(element: &Element, key: &str) -> String {
    if let Some(style) = element.attr("style") {
        if let Some(value) = declaration(style, key) {
            return value.trim().to_string();
        }
    }
    element.attr(key).unwrap_or("").trim().to_string()
}

fn is_visible_fill(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    !matches!(
        value.as_str(),
        "none"
            | "transparent"
            | "#fff"
            | "#ffffff"
            | "white"
            | "rgb(255,255,255)"
            | "rgba(255,255,255,1)"
    )
}

fn is_colored_fill(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    is_visible_fill(&value)
        && !matches!(
            value.as_str(),
            "#000" | "#000000" | "black" | "rgb(0,0,0)" | "rgba(0,0,0,1)"
        )
}

fn stroke_is_white_or_none(path: &Element) -> bool {
    let value = paint(path, "stroke").to_ascii_lowercase();
    value.is_empty()
        || value == "none"
        || value == "transparent"
        || value == "#fff"
        || value == "#ffffff"
        || value == "white"
        || value == "rgb(255,255,255)"
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut result: String = value.chars().take(max.saturating_sub(1)).collect();
        result.push('…');
        result
    }
}

fn id_is_text_like(group: &Element) -> bool {
    if let Some(id) = group.attr("id") {
        let lower = id.to_ascii_lowercase();
        if word_prefix(&lower, "text")
            || word_prefix(&lower, "glyph")
            || word_prefix(&lower, "char")
        {
            return true;
        }
    }
    if let Some(label) = group.attr("inkscape:label") {
        let lower = label.to_ascii_lowercase();
        if lower.contains("text") || lower.contains("glyph") {
            return true;
        }
    }
    false
}

/// `text`, `text_1`, `text-1`, `text1`; but not `texture`.
fn word_prefix(value: &str, prefix: &str) -> bool {
    if value == prefix {
        return true;
    }
    let Some(rest) = value.strip_prefix(prefix) else {
        return false;
    };
    if let Some(rest) = rest.strip_prefix(['_', '-']) {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn fill_ratio(subpaths: &[Subpath], bbox: BBox) -> f32 {
    let mut inside = 0usize;
    for row in 0..FILL_GRID {
        for column in 0..FILL_GRID {
            let x = bbox.x + (column as f32 + 0.5) / FILL_GRID as f32 * bbox.w;
            let y = bbox.y + (row as f32 + 0.5) / FILL_GRID as f32 * bbox.h;
            if point_in_subpaths(x, y, subpaths) {
                inside += 1;
            }
        }
    }
    inside as f32 / (FILL_GRID * FILL_GRID) as f32
}

fn point_in_subpaths(x: f32, y: f32, subpaths: &[Subpath]) -> bool {
    let mut inside = false;
    for subpath in subpaths {
        let points = &subpath.points;
        if points.len() < 3 {
            continue;
        }
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let (xi, yi) = points[i];
            let (xj, yj) = points[j];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

/// A 64-bit FNV-1a over the normalised command/point sequence. The hash only
/// groups equal shapes; a collision merely merges two clusters.
fn fingerprint(paths: &[&str], bbox: BBox) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |value: i64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };

    for d in paths {
        let Ok(segments) = segments(d) else {
            continue;
        };
        let mut current = (0.0f32, 0.0f32);
        let mut start = (0.0f32, 0.0f32);
        let mut previous_cubic: Option<(f32, f32)> = None;
        let mut previous_quad: Option<(f32, f32)> = None;
        for (command, args) in segments {
            feed(i64::from(command));
            match command {
                b'M' | b'm' => {
                    if command == b'm' {
                        current = (current.0 + args[0], current.1 + args[1]);
                    } else {
                        current = (args[0], args[1]);
                    }
                    start = current;
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'L' | b'l' => {
                    let point = if command == b'l' {
                        (current.0 + args[0], current.1 + args[1])
                    } else {
                        (args[0], args[1])
                    };
                    current = point;
                    feed_point(&mut feed, point, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'H' | b'h' => {
                    let x = if command == b'h' {
                        current.0 + args[0]
                    } else {
                        args[0]
                    };
                    current = (x, current.1);
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'V' | b'v' => {
                    let y = if command == b'v' {
                        current.1 + args[0]
                    } else {
                        args[0]
                    };
                    current = (current.0, y);
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'C' | b'c' | b'S' | b's' | b'Q' | b'q' | b'T' | b't' => {
                    let relative = command.is_ascii_lowercase();
                    let offset = |x: f32, y: f32| {
                        if relative {
                            (current.0 + x, current.1 + y)
                        } else {
                            (x, y)
                        }
                    };
                    let (control1, control2, end) = match command {
                        b'C' | b'c' => (
                            offset(args[0], args[1]),
                            offset(args[2], args[3]),
                            offset(args[4], args[5]),
                        ),
                        b'S' | b's' => {
                            let control1 = previous_cubic
                                .map(|previous| {
                                    (2.0 * current.0 - previous.0, 2.0 * current.1 - previous.1)
                                })
                                .unwrap_or(current);
                            (control1, offset(args[0], args[1]), offset(args[2], args[3]))
                        }
                        b'Q' | b'q' => {
                            let control = offset(args[0], args[1]);
                            (control, control, offset(args[2], args[3]))
                        }
                        _ => {
                            let control = previous_quad
                                .map(|previous| {
                                    (2.0 * current.0 - previous.0, 2.0 * current.1 - previous.1)
                                })
                                .unwrap_or(current);
                            (control, control, offset(args[0], args[1]))
                        }
                    };
                    feed_point(&mut feed, control1, bbox);
                    feed_point(&mut feed, control2, bbox);
                    feed_point(&mut feed, end, bbox);
                    if matches!(command, b'C' | b'c' | b'S' | b's') {
                        previous_cubic = Some(control2);
                        previous_quad = None;
                    } else {
                        previous_quad = Some(control1);
                        previous_cubic = None;
                    }
                    current = end;
                }
                b'A' | b'a' => {
                    let end = if command == b'a' {
                        (current.0 + args[5], current.1 + args[6])
                    } else {
                        (args[5], args[6])
                    };
                    // Arc radii are included as raw values: arc-outlined fonts are
                    // rare, and an exact repeat still matches. The endpoint keeps
                    // translation/scale normalisation meaningful.
                    feed((args[0] * QUANT) as i64);
                    feed((args[1] * QUANT) as i64);
                    feed((args[2] * QUANT) as i64);
                    feed(i64::from(args[3] != 0.0));
                    feed(i64::from(args[4] != 0.0));
                    feed_point(&mut feed, end, bbox);
                    current = end;
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'Z' | b'z' => {
                    current = start;
                    previous_cubic = None;
                    previous_quad = None;
                }
                _ => {}
            }
        }
    }
    hash
}

fn feed_point(feed: &mut impl FnMut(i64), point: (f32, f32), bbox: BBox) {
    feed(((point.0 - bbox.x) / bbox.w * QUANT).round() as i64);
    feed(((point.1 - bbox.y) / bbox.h * QUANT).round() as i64);
}

struct FirstPass {
    ids: Vec<usize>,
    instances: Vec<usize>,
}

fn cluster(fingerprints: &[u64]) -> FirstPass {
    let mut map: HashMap<u64, usize> = HashMap::new();
    let mut ids = Vec::with_capacity(fingerprints.len());
    let mut instances = Vec::with_capacity(fingerprints.len());
    let mut counts: Vec<usize> = Vec::new();
    for &fingerprint in fingerprints {
        let id = *map.entry(fingerprint).or_insert_with(|| {
            counts.push(0);
            counts.len()
        });
        counts[id - 1] += 1;
        ids.push(id);
    }
    for id in &ids {
        instances.push(counts[id - 1]);
    }
    FirstPass { ids, instances }
}

fn dedup_reasons(reasons: &mut Vec<&'static str>) {
    let mut seen = HashSet::new();
    reasons.retain(|reason| seen.insert(*reason));
}

fn row_evidence(prefilters: &[Prefilter], index: usize) -> (bool, bool, bool) {
    let current = &prefilters[index];
    let mut baseline = false;
    let mut same_height = false;
    let mut spacing = false;
    for (other_index, other) in prefilters.iter().enumerate() {
        if other_index == index {
            continue;
        }
        let row_height = current.bbox.h.max(other.bbox.h);
        if (current.bbox.bottom() - other.bbox.bottom()).abs() <= 0.05 * row_height {
            baseline = true;
        }
        if (current.bbox.h - other.bbox.h).abs() <= 0.10 * row_height {
            same_height = true;
        }
        let vertical_center_current = current.bbox.y + current.bbox.h * 0.5;
        let vertical_center_other = other.bbox.y + other.bbox.h * 0.5;
        if (vertical_center_current - vertical_center_other).abs() <= 0.5 * row_height {
            let gap = if current.bbox.x < other.bbox.x {
                other.bbox.x - (current.bbox.x + current.bbox.w)
            } else {
                current.bbox.x - (other.bbox.x + other.bbox.w)
            };
            if gap >= 0.0 && gap < 1.5 * row_height {
                spacing = true;
            }
        }
    }
    (baseline, same_height, spacing)
}

fn canvas_size(root: &Element) -> Option<(f32, f32)> {
    if let Some(view_box) = root.attr("viewBox") {
        let values: Vec<f32> = view_box
            .split_whitespace()
            .filter_map(|part| part.parse::<f32>().ok())
            .collect();
        if values.len() == 4 && values[2] > 0.0 && values[3] > 0.0 {
            return Some((values[2], values[3]));
        }
    }
    let width = root.attr("width").and_then(plain_length)?;
    let height = root.attr("height").and_then(plain_length)?;
    (width > 0.0 && height > 0.0).then_some((width, height))
}

fn plain_length(value: &str) -> Option<f32> {
    let value = value.trim();
    let number = value.trim_end_matches("px");
    number.parse::<f32>().ok()
}

fn nearest_standard_size(value: f32) -> Option<f32> {
    FONT_SIZES.iter().copied().min_by(|a, b| {
        (value - *a)
            .abs()
            .partial_cmp(&(value - *b).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn near_standard_size(value: f32) -> bool {
    nearest_standard_size(value).is_some_and(|size| (value - size).abs() <= STANDARD_SIZE_TOLERANCE)
}

fn near_reference_size(value: f32, reference: f32) -> bool {
    reference > 0.0 && (value - reference).abs() <= REFERENCE_SIZE_TOLERANCE * reference
}

struct FontHint {
    family: String,
    size: f32,
}

fn find_font_hint(root: &Element) -> Option<FontHint> {
    let text = find_text(root)?;
    let style = text.attr("style").unwrap_or("");
    let family = text_family(text, style)?;
    let size = text_font_size(text, style)?;
    Some(FontHint { family, size })
}

fn find_text(element: &Element) -> Option<&Element> {
    if element.name == "text" {
        return Some(element);
    }
    for child in &element.children {
        if let Node::Element(element) = child {
            if let Some(found) = find_text(element) {
                return Some(found);
            }
        }
    }
    None
}

fn text_family(text: &Element, style: &str) -> Option<String> {
    let raw = declaration(style, "font-family")
        .map(str::to_string)
        .or_else(|| text.attr("font-family").map(str::to_string))?;
    for family in raw.split(',') {
        let family = family.trim().trim_matches(['\'', '"']).trim();
        if family.is_empty() || is_generic_family(family) {
            continue;
        }
        return Some(family.to_string());
    }
    None
}

fn is_generic_family(family: &str) -> bool {
    matches!(
        family.to_ascii_lowercase().as_str(),
        "serif"
            | "sans-serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-serif"
            | "ui-sans-serif"
            | "ui-monospace"
            | "ui-rounded"
            | "inherit"
            | "initial"
            | "unset"
            | "auto"
    )
}

fn text_font_size(text: &Element, style: &str) -> Option<f32> {
    let raw = declaration(style, "font-size")
        .map(str::to_string)
        .or_else(|| text.attr("font-size").map(str::to_string))?;
    let raw = raw.trim().to_ascii_lowercase();
    let number: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    let value = number.parse::<f32>().ok()?;
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    if raw.ends_with("pt") {
        Some(value * 4.0 / 3.0)
    } else if raw.ends_with("pc") {
        Some(value * 16.0)
    } else {
        Some(value)
    }
}

fn face_cap_ratio(family: &str) -> Option<f32> {
    let database = system_database();
    let query = fontdb::Query {
        families: &[fontdb::Family::Name(family)],
        weight: fontdb::Weight::NORMAL,
        stretch: fontdb::Stretch::Normal,
        style: fontdb::Style::Normal,
    };
    let id = database.query(&query)?;
    database
        .with_face_data(id, |data, face_index| {
            let face = ttf_parser::Face::parse(data, face_index).ok()?;
            let units = f32::from(face.units_per_em());
            if units <= 0.0 {
                return None;
            }
            let cap = face
                .capital_height()
                .filter(|height| *height > 0)
                .map(f32::from)
                .or_else(|| {
                    let glyph = face.glyph_index('H')?;
                    let bounds = face.glyph_bounding_box(glyph)?;
                    Some(f32::from(bounds.y_max - bounds.y_min))
                })?;
            let ratio = cap / units;
            (0.4..=1.2).contains(&ratio).then_some(ratio)
        })
        .flatten()
}

fn system_database() -> &'static fontdb::Database {
    static DATABASE: std::sync::OnceLock<fontdb::Database> = std::sync::OnceLock::new();
    DATABASE.get_or_init(|| {
        let mut database = fontdb::Database::new();
        for directory in system_font_dirs() {
            database.load_fonts_dir(directory);
        }
        database
    })
}

fn system_font_dirs() -> Vec<std::path::PathBuf> {
    let mut directories = vec![
        std::path::PathBuf::from("/usr/share/fonts"),
        std::path::PathBuf::from("/usr/local/share/fonts"),
        std::path::PathBuf::from("/System/Library/Fonts"),
        std::path::PathBuf::from("/Library/Fonts"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        directories.push(std::path::PathBuf::from(&home).join(".fonts"));
        directories.push(std::path::PathBuf::from(&home).join(".local/share/fonts"));
    }
    if let Ok(windows) = std::env::var("WINDIR") {
        directories.push(std::path::PathBuf::from(windows).join("Fonts"));
    }
    directories
}

fn collect_groups(element: &Element) -> Vec<&Element> {
    let mut groups = Vec::new();
    collect_groups_into(element, &mut groups);
    groups
}

fn collect_groups_into<'a>(element: &'a Element, groups: &mut Vec<&'a Element>) {
    if is_definition_container(&element.name) {
        return;
    }
    if element.name == "g" {
        groups.push(element);
    }
    for child in &element.children {
        if let Node::Element(element) = child {
            collect_groups_into(element, groups);
        }
    }
}

fn is_definition_container(name: &str) -> bool {
    matches!(
        name,
        "defs"
            | "clipPath"
            | "mask"
            | "pattern"
            | "marker"
            | "symbol"
            | "filter"
            | "linearGradient"
            | "radialGradient"
            | "style"
            | "script"
    )
}

#[cfg(test)]
mod tests {
    use super::{detect, detect_source, render};

    fn source(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">{body}</svg>"#)
    }

    fn outline(id: &str, d: &str, fill: &str) -> String {
        format!(
            r#"<g id="{id}"><path d="{d}" style="fill: {fill}; stroke: #ffffff"/><path d="{d}" style="fill: {fill}"/></g>"#
        )
    }

    fn report(body: &str) -> super::TracedReport {
        detect_source(&source(body)).expect("source parses")
    }

    #[test]
    fn pure_line_outline_is_a_high_confidence_candidate() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let report = report(&outline("text_1", d, "#336699"));
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].confidence, super::Confidence::High);
        assert!(report.candidates[0].reasons.contains(&"straight"));
        assert!(report.candidates[0].reasons.contains(&"id"));
        assert!(report.candidates[0].reasons.contains(&"dup-d"));
    }

    #[test]
    fn bezier_outline_is_detected_too() {
        let d = "M 10 10 C 10 4, 20 4, 20 10 L 20 18 C 20 24, 10 24, 10 18 Z M 13 12 L 17 12 L 17 17 L 13 17 Z";
        let report = report(&outline("text_2", d, "#336699"));
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].confidence, super::Confidence::High);
        assert!(!report.candidates[0].reasons.contains(&"straight"));
    }

    #[test]
    fn real_text_is_never_a_candidate() {
        let body = r#"<g id="text_10"><text x="10" y="20" style="font-size: 9px; font-family: 'DejaVu Sans'">N</text></g>"#;
        assert!(report(body).candidates.is_empty());
    }

    #[test]
    fn white_scatter_marker_is_not_a_candidate() {
        let d = "M 10 10 C 10 6, 14 6, 14 10 C 14 14, 10 14, 10 10 Z";
        let body = format!(
            r#"<g id="text_16"><path d="{d}" style="fill: #ffffff; opacity: 0.7; stroke: #000000"/><path d="{d}" style="fill: #ffffff"/></g>"#
        );
        assert!(report(&body).candidates.is_empty());
    }

    #[test]
    fn dashed_stroke_is_rejected() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = format!(
            r#"<g id="text_1"><path d="{d}" style="fill: #336699; stroke: #ffffff; stroke-dasharray: 2 1"/></g>"#
        );
        assert!(report(&body).candidates.is_empty());
    }

    #[test]
    fn primitive_group_is_rejected() {
        let body = r#"<g id="text_1"><circle cx="10" cy="10" r="5"/></g>"#;
        assert!(report(body).candidates.is_empty());
    }

    #[test]
    fn huge_single_path_is_rejected() {
        let d = "M 1 1 L 190 1 L 190 90 L 1 90 L 1 1 Z";
        let body = format!(r#"<g id="text_1"><path d="{d}" style="fill: #336699"/></g>"#);
        assert!(report(&body).candidates.is_empty());
    }

    #[test]
    fn high_fill_ratio_is_rejected() {
        // A many-vertex nearly solid shape: not a glyph outline.
        let mut d = String::from("M 10 10");
        for step in 0..40 {
            let angle = step as f32 / 40.0 * std::f32::consts::TAU;
            d.push_str(&format!(
                " L {:.2} {:.2}",
                15.0 + 5.0 * angle.cos(),
                15.0 + 5.0 * angle.sin()
            ));
        }
        d.push_str(" Z");
        let body = format!(r#"<g id="text_1"><path d="{d}" style="fill: #336699"/></g>"#);
        assert!(report(&body).candidates.is_empty());
    }

    #[test]
    fn use_referenced_glyph_is_a_strong_structure() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = format!(
            r##"<defs><g id="glyph-1"><path d="{d}" style="fill: #336699; stroke: #ffffff"/></g></defs><g id="text_1"><use href="#glyph-1" x="30" y="40"/></g>"##
        );
        let report = report(&body);
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].confidence, super::Confidence::High);
        assert!(report.candidates[0].reasons.contains(&"use-glyph"));
    }

    #[test]
    fn row_and_style_evidence_make_a_medium_candidate_without_a_text_like_id() {
        let first = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let second = "M 30 10 L 40 10 L 40 20 L 30 20 Z M 32 12 L 38 12 L 38 18 L 32 18 Z";
        let body = format!(
            r#"<g id="shape_a"><path d="{first}" style="fill: #336699; stroke: #ffffff"/></g><g id="shape_b"><path d="{second}" style="fill: #336699; stroke: #ffffff"/></g>"#
        );
        let report = report(&body);
        assert_eq!(report.candidates.len(), 2);
        for candidate in &report.candidates {
            assert_eq!(candidate.confidence, super::Confidence::Medium);
            assert!(candidate.reasons.contains(&"baseline"));
            assert!(candidate.reasons.contains(&"height-band"));
            assert!(candidate.reasons.contains(&"spacing"));
            assert!(!candidate.reasons.contains(&"id"));
            assert!(!candidate.reasons.contains(&"dup-d"));
            assert!(!candidate.reasons.contains(&"shape-repeat"));
        }
    }

    #[test]
    fn shape_repetition_clusters_and_promotes() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = format!(
            "{}{}",
            outline("text_1", d, "#336699"),
            outline("text_2", d, "#336699")
        );
        let report = report(&body);
        assert_eq!(report.candidates.len(), 2);
        assert_eq!(report.clusters.len(), 1);
        assert_eq!(report.clusters[0].instances, 2);
        assert_eq!(report.candidates[0].shape, 1);
        assert_eq!(report.candidates[1].shape, 1);
        assert_eq!(report.candidates[0].repeat, 2);
        assert!(report.candidates[0].reasons.contains(&"shape-repeat"));
    }

    #[test]
    fn subpath_count_and_aspect_are_hard_gates() {
        // Nine contours: word-like, not a glyph.
        let mut d = String::new();
        for index in 0..9 {
            let x = 10.0 + index as f32 * 3.0;
            d.push_str(&format!(
                "M {x} 10 L {} 10 L {} 18 L {x} 18 Z ",
                x + 2.0,
                x + 2.0
            ));
        }
        let body = format!(r#"<g id="text_1"><path d="{d}" style="fill: #336699"/></g>"#);
        assert!(report(&body).candidates.is_empty());

        // Wide one-word label: aspect 0.2 fails the glyph band.
        let wide = "M 10 10 L 60 10 L 60 20 L 10 20 L 10 10 Z";
        let body = format!(r#"<g id="text_1"><path d="{wide}" style="fill: #336699"/></g>"#);
        assert!(report(&body).candidates.is_empty());
    }

    #[test]
    fn report_never_prints_the_full_path_data() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = outline("text_1", d, "#336699");
        let report = report(&body);
        let text = render("panel.svg", &report);
        assert!(!text.contains(d));
        assert!(text.contains("text_1 bbox="));
        assert!(text.contains("glyphs: distinct=1 instances=[1]"));
        assert!(text.contains("candidates=1 (high=1 medium=0)"));
    }

    #[test]
    fn missing_reference_font_skips_font_corroboration_without_failing() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = outline("text_1", d, "#336699");
        let report = report(&body);
        assert_eq!(report.candidates.len(), 1);
        assert!(!report.candidates[0].reasons.contains(&"fontsize"));
        assert!(report.estimated_font_sizes.is_empty());
    }

    #[test]
    fn detect_and_render_are_deterministic() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let body = outline("text_1", d, "#336699");
        let first = render("a.svg", &detect_source(&source(&body)).unwrap());
        let second = render("a.svg", &detect_source(&source(&body)).unwrap());
        assert_eq!(first, second);
    }

    #[test]
    fn detect_does_not_mutate_the_tree() {
        let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
        let source = source(&outline("text_1", d, "#336699"));
        let root = crate::convert::dom::parse(&source).unwrap();
        let before = crate::convert::dom::serialize(&root);
        let _ = detect(&root);
        let after = crate::convert::dom::serialize(&root);
        assert_eq!(before, after);
    }
}
