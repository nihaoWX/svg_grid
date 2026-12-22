//! R68: composed products carry `data-svg-grid-cell` wrappers and no panel
//! box; re-composing one must not auto-convert or scale anything twice.

use std::fs;
use std::path::PathBuf;

use svg_grid::{plot_grid, AlignMode, Margins, PlotGridSpec, SvgInput};

use crate::common::*;

#[test]
fn composed_product_has_no_panel_box_and_recomposes_idempotently() {
    // R68: a composed product carries `data-svg-grid-cell` wrappers and no
    // panel box. Feeding it back into plot-grid (1:1 canvas) must be accepted
    // without auto-conversion and must not scale the inner geometry twice.
    // R72: the svg_grid-* wrappers are recognized and reused, so re-composing
    // does not wrap a second panel/cell layer and keeps every id unique.
    let input = temp_path("r68_recompose_in.svg");
    let first = temp_path("r68_recompose_1.svg");
    let second = temp_path("r68_recompose_2.svg");
    fs::write(
        &input,
        r##"<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<g data-scale="xy"><rect x="10" y="10" width="40" height="30" fill="#3366cc"/></g>
<g data-scale="position"><circle cx="50" cy="40" r="3" fill="#000000"/></g>
</svg>"##,
    )
    .unwrap();
    let spec = |inputs: Vec<SvgInput>, output: PathBuf| PlotGridSpec {
        inputs,
        output_svg: output,
        output_svgz: None,
        width: 100.0,
        height: Some(80.0),
        nrow: None,
        ncol: Some(1),
        rel_widths: vec![],
        rel_heights: vec![],
        gap: 0.0,
        margin: Margins::zero(),
        auto_label_top: None,
        align: AlignMode::Panels,
        labels: None,
        normalize: None,
        font_families: None,
    };
    plot_grid(spec(vec![SvgInput::Path(input.clone())], first.clone())).unwrap();
    let once = fs::read_to_string(&first).unwrap();
    assert!(!once.contains("data-panel-box"), "{once}");
    assert!(once.contains(r#"data-svg-grid-cell="0""#), "{once}");

    plot_grid(spec(vec![SvgInput::Path(first.clone())], second.clone())).unwrap();
    let twice = fs::read_to_string(&second).unwrap();
    assert!(!twice.contains("data-panel-box"), "{twice}");
    assert_eq!(
        twice.matches(r#"data-svg-grid-cell="0""#).count(),
        1,
        "a reused svg_grid product is not wrapped in another cell layer: {twice}"
    );
    assert!(once.contains(r#"<g id="svg_grid-cell1">"#), "{once}");
    assert_eq!(
        twice.matches(r#"<g id="svg_grid-cell1">"#).count(),
        1,
        "the reused product keeps its original cell wrapper id: {twice}"
    );
    let panel_pos = twice
        .find(r#"<g id="svg_grid-panel1">"#)
        .unwrap_or(usize::MAX);
    let inner_pos = twice
        .find(r#"<g data-svg-grid-cell="0">"#)
        .unwrap_or(usize::MAX);
    assert!(
        panel_pos < inner_pos,
        "panel wrapper contains the cell root: {twice}"
    );
    let shapes = [
        r##"<g data-scale="xy">"##,
        r##"<rect x="10" y="10" width="40" height="30" fill="#3366cc"/>"##,
        r##"<g data-scale="position">"##,
        r##"<circle cx="50" cy="40" r="3" fill="#000000"/>"##,
    ];
    for shape in shapes {
        assert_eq!(
            twice.matches(shape).count(),
            1,
            "inner geometry appears once and is not scaled twice: {shape} in {twice}"
        );
    }
    assert!(
        !twice.contains("width=\"80\""),
        "inner rect must not be scaled twice: {twice}"
    );
    assert!(
        !twice.contains("cx=\"100\""),
        "inner circle must not be scaled twice: {twice}"
    );
    let mut ids: Vec<String> = twice
        .split("id=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next().map(str::to_string))
        .collect();
    let total = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), total, "ids must be unique: {twice}");

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(first);
    let _ = fs::remove_file(second);
}
