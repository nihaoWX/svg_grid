//! Detector entry points, clustering/row evidence and canvas/group collection.

use std::collections::{HashMap, HashSet};

use crate::convert::dom::{Element, Node};

use super::font::{face_cap_ratio, find_font_hint, near_reference_size, near_standard_size};
use super::helpers::collect_ids;
use super::prefilter::{prefilter, prefilter_use, Prefilter};
use super::report::{Candidate, Cluster, Confidence, TracedReport};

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
