//! Unit tests (unchanged behaviour; imports adapted to the module split).

use super::detect::{detect, detect_source};
use super::render;
use super::report::{Confidence, TracedReport};

fn source(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">{body}</svg>"#)
}

fn outline(id: &str, d: &str, fill: &str) -> String {
    format!(
        r#"<g id="{id}"><path d="{d}" style="fill: {fill}; stroke: #ffffff"/><path d="{d}" style="fill: {fill}"/></g>"#
    )
}

fn report(body: &str) -> TracedReport {
    detect_source(&source(body)).expect("source parses")
}

#[test]
fn pure_line_outline_is_a_high_confidence_candidate() {
    let d = "M 10 10 L 20 10 L 20 12 L 12 12 L 12 18 L 20 18 L 20 20 L 10 20 Z";
    let report = report(&outline("text_1", d, "#336699"));
    assert_eq!(report.candidates.len(), 1);
    assert_eq!(report.candidates[0].confidence, Confidence::High);
    assert!(report.candidates[0].reasons.contains(&"straight"));
    assert!(report.candidates[0].reasons.contains(&"id"));
    assert!(report.candidates[0].reasons.contains(&"dup-d"));
}

#[test]
fn bezier_outline_is_detected_too() {
    let d = "M 10 10 C 10 4, 20 4, 20 10 L 20 18 C 20 24, 10 24, 10 18 Z M 13 12 L 17 12 L 17 17 L 13 17 Z";
    let report = report(&outline("text_2", d, "#336699"));
    assert_eq!(report.candidates.len(), 1);
    assert_eq!(report.candidates[0].confidence, Confidence::High);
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
    assert_eq!(report.candidates[0].confidence, Confidence::High);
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
        assert_eq!(candidate.confidence, Confidence::Medium);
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
