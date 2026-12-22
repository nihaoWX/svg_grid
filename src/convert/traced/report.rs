//! Candidate/report data types and the human-readable report renderer.

use std::fmt::Write as _;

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
pub(super) struct BBox {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl BBox {
    pub(super) fn from_points(points: &[(f32, f32)]) -> Option<Self> {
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

    pub(super) fn union(self, other: BBox) -> BBox {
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

    pub(super) fn aspect(self) -> f32 {
        self.h / self.w
    }

    pub(super) fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// One candidate group, ready to print.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub(crate) id: String,
    pub(super) bbox: BBox,
    pub(super) members: usize,
    pub(super) fill: String,
    pub(super) straight: bool,
    pub(super) repeat: usize,
    pub(super) shape: usize,
    pub(super) confidence: Confidence,
    pub(super) reasons: Vec<&'static str>,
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
pub(super) struct Cluster {
    pub(super) instances: usize,
    pub(super) average_height: f32,
}

/// Everything one input file's report needs. Nothing here is written back.
#[derive(Debug, Clone)]
pub(crate) struct TracedReport {
    pub(crate) candidates: Vec<Candidate>,
    pub(super) clusters: Vec<Cluster>,
    pub(super) estimated_font_sizes: Vec<f32>,
    pub(super) font_note: Option<&'static str>,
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
