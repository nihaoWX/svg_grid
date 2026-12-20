// Layout unit tests. They live outside `src/layout.rs` so both files stay under
// the 20 KB gate (R8); the module is declared from `src/lib.rs`.

use crate::layout::*;

/// Every grid below uses 100×80 panels (canvas aspect 1.25) and a 1000-wide
/// canvas with no margins or gaps, so the expected numbers stay readable.
const ASPECT: f32 = 1.25;

fn fit(count: usize, ncol: Option<usize>, nrow: Option<usize>) -> GridLayout {
    let aspects = vec![Some(ASPECT); count];
    compute_grid(GridSpec {
        count,
        nrow,
        ncol,
        width: 1000.0,
        height: None,
        margin: Margins::zero(),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap()
}

fn fit_default(count: usize) -> GridLayout {
    let aspects = vec![Some(ASPECT); count];
    compute_grid(GridSpec {
        count,
        nrow: None,
        ncol: None,
        width: 1000.0,
        height: None,
        margin: Margins::zero(),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap()
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn short_last_row_keeps_the_full_grid_cell_size() {
    // 5 panels in 2 columns → 3 rows (2 + 2 + 1).  The lone last-row panel
    // must not be stretched across the row: every cell is 500×400 and the
    // rows sit at y = 0 / 400 / 800.
    let grid = fit(5, Some(2), None);
    assert_close(grid.height, 1200.0);
    for (index, cell) in grid.cells.iter().enumerate() {
        assert_close(cell.width, 500.0);
        assert_close(cell.height, 400.0);
        assert_close(cell.x, if index % 2 == 0 { 0.0 } else { 500.0 });
        assert_close(cell.y, (index / 2) as f32 * 400.0);
    }
    // The first and last cells (the latter alone in its row) are identical,
    // and the last row starts in the left-most column.
    assert_close(grid.cells[4].width, grid.cells[0].width);
    assert_close(grid.cells[4].height, grid.cells[0].height);
    assert_close(grid.cells[4].x, grid.cells[0].x);
}

#[test]
fn short_last_row_is_measured_as_if_it_filled_all_columns() {
    // 5 panels in 3 columns → 2 rows (3 + 2).  Both rows share one height and
    // the two last-row cells keep the same width as the three above them.
    let grid = fit(5, Some(3), None);
    assert_close(grid.height, 533.333);
    for cell in &grid.cells {
        assert_close(cell.width, 333.333);
        assert_close(cell.height, 266.667);
    }
    assert_close(grid.cells[3].y - grid.cells[0].y, grid.cells[0].height);
    assert_close(grid.cells[4].y, grid.cells[3].y);
    assert_close(grid.cells[3].x, 0.0);
    assert_close(grid.cells[4].x, 333.333);

    // `--nrow 2` derives the same 3 columns and must land on the same grid.
    let by_row = fit(5, None, Some(2));
    assert_close(by_row.height, grid.height);
    for (left, right) in grid.cells.iter().zip(&by_row.cells) {
        assert_close(left.x, right.x);
        assert_close(left.y, right.y);
        assert_close(left.width, right.width);
        assert_close(left.height, right.height);
    }
}

#[test]
fn complete_rows_keep_the_exact_geometry_they_had_before() {
    // The fix only applies to the "row measured by its own panel count"
    // signal; grids whose rows are all complete must not move.  These are the
    // sizes the 100×80 / 1000-wide fixtures produced before D2.
    for (count, cols, expected_h) in [
        (4, 2, 800.0),
        (6, 2, 1200.0),
        (9, 3, 800.0),
        (16, 4, 800.0),
        (15, 5, 480.0),
    ] {
        let grid = fit(count, Some(cols), None);
        assert_close(grid.height, expected_h);
        let cell_w = 1000.0 / cols as f32;
        let cell_h = cell_w / ASPECT;
        for cell in &grid.cells {
            assert_close(cell.width, cell_w);
            assert_close(cell.height, cell_h);
        }
    }
}

#[test]
fn rel_heights_only_scale_the_shared_row_height() {
    // 5 panels in 2 columns with --rel-heights 1,1,2: the short last row is
    // twice the height of the rows above, but still one column wide.
    let aspects = vec![Some(ASPECT); 5];
    let grid = compute_grid(GridSpec {
        count: 5,
        nrow: None,
        ncol: Some(2),
        width: 1000.0,
        height: None,
        margin: Margins::zero(),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[1.0, 1.0, 2.0],
        aspects: &aspects,
    })
    .unwrap();
    assert_close(grid.height, 1600.0);
    assert_close(grid.cells[0].height, 400.0);
    assert_close(grid.cells[2].height, 400.0);
    assert_close(grid.cells[4].height, 800.0);
    assert_close(grid.cells[4].width, 500.0);
}

#[test]
fn rel_widths_are_ratios_and_do_not_change_the_derived_height() {
    // `1,2` and `2,4` are the same layout (ARCHITECTURE/layout.md §1).  The
    // height signal deliberately ignores the multipliers, so scaling every
    // weight must leave the canvas and the cells unchanged.
    let aspects = vec![Some(ASPECT); 4];
    let run = |rel_widths: &[f32]| {
        compute_grid(GridSpec {
            count: 4,
            nrow: None,
            ncol: Some(2),
            width: 1000.0,
            height: None,
            margin: Margins::zero(),
            auto_label_top: None,
            gap: 0.0,
            rel_widths,
            rel_heights: &[],
            aspects: &aspects,
        })
        .unwrap()
    };
    let unit = run(&[1.0, 2.0]);
    let doubled = run(&[2.0, 4.0]);
    // The absolute geometry is pinned as well: the multipliers may only
    // distribute the width, never feed the height signal.
    assert_close(unit.height, 800.0);
    assert_close(unit.cells[0].width, 1000.0 / 3.0);
    assert_close(unit.cells[1].width, 2000.0 / 3.0);
    assert_close(unit.cells[0].height, 400.0);
    assert_close(doubled.height, unit.height);
    for (left, right) in unit.cells.iter().zip(&doubled.cells) {
        assert_close(left.x, right.x);
        assert_close(left.width, right.width);
        assert_close(left.height, right.height);
    }
}

#[test]
fn a_cell_that_rounds_to_zero_pixels_is_rejected() {
    // `--rel-widths 1e-9,1` is positive, so the old gate accepted it and then
    // laid out a 0x60.8 cell: a panel that can never be drawn. Anything that
    // rounds to 0 px (< 0.5) must be a usage error naming the flag and the raw
    // token, and the message must spell the token the way the user typed it.
    let aspects = vec![Some(ASPECT); 2];
    let run = |rel_widths: &[f32], width: f32| {
        compute_grid(GridSpec {
            count: 2,
            nrow: None,
            ncol: Some(2),
            width,
            height: None,
            margin: Margins::zero(),
            auto_label_top: None,
            gap: 0.0,
            rel_widths,
            rel_heights: &[],
            aspects: &aspects,
        })
    };
    let error = run(&[1e-9, 1.0], 200.0).unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"invalid input: --rel-widths must leave a cell at least 1 px wide, got "1e-9""#
    );
    // The weight is a multiplier on the column's natural width, so the cell is
    // `200 * r / (r + 1)` px: 1e-3 → 0.2 px (rejected), 3e-3 → 0.6 px (kept).
    assert!(run(&[1e-3, 1.0], 200.0).is_err());
    let ok = run(&[3e-3, 1.0], 200.0).unwrap();
    assert!(
        ok.cells[0].width > 0.5 && ok.cells[0].width < 1.0,
        "a 0.6 px cell is drawable, got {}",
        ok.cells[0].width
    );
    // A tiny canvas collapses the cell even with uniform weights: then the
    // canvas flag is the culprit and is named instead. Wide panels (aspect
    // 0.5) keep the row tall enough that the *width* is what fails.
    let wide = vec![Some(0.5); 2];
    let error = compute_grid(GridSpec {
        count: 2,
        nrow: None,
        ncol: Some(2),
        width: 0.8,
        height: None,
        margin: Margins::zero(),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &wide,
    })
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"invalid input: --width must leave a cell at least 1 px wide, got "0.8""#
    );
}

#[test]
fn a_row_that_rounds_to_zero_pixels_is_rejected() {
    let aspects = vec![Some(ASPECT); 2];
    let run = |rel_heights: &[f32], height: Option<f32>| {
        compute_grid(GridSpec {
            count: 2,
            nrow: None,
            ncol: Some(1),
            width: 1000.0,
            height,
            margin: Margins::zero(),
            auto_label_top: None,
            gap: 0.0,
            rel_widths: &[],
            rel_heights,
            aspects: &aspects,
        })
    };
    let error = run(&[1e-9, 1.0], Some(100.0)).unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"invalid input: --rel-heights must leave a cell at least 1 px tall, got "1e-9""#
    );
    let error = run(&[], Some(0.4)).unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"invalid input: --height must leave a cell at least 1 px tall, got "0.4""#
    );
    // The natural (height-less) layout of a 1000-wide canvas is never degenerate.
    assert!(run(&[], None).is_ok());
}

#[test]
fn default_grid_is_the_near_square_cowplot_one() {
    // `cols = ceil(sqrt(n))`, `rows = ceil(n / cols)`; the last row may be short.
    for (count, expected) in [
        (1, (1, 1)),
        (2, (1, 2)),
        (3, (2, 2)),
        (4, (2, 2)),
        (5, (2, 3)),
        (6, (2, 3)),
        (7, (3, 3)),
        (8, (3, 3)),
        (9, (3, 3)),
        (10, (3, 4)),
        (11, (3, 4)),
        (12, (3, 4)),
        (13, (4, 4)),
        (14, (4, 4)),
        (15, (4, 4)),
        (16, (4, 4)),
        (17, (4, 5)),
    ] {
        assert_eq!(default_grid(count), expected, "count {count}");
    }
}

#[test]
fn default_grid_inherits_the_d2_row_geometry() {
    // 5 panels, no --ncol/--nrow → 2×3: equal 266.667-high rows, 333.333-wide cells.
    let five = fit_default(5);
    assert_close(five.height, 1600.0 / 3.0);
    assert_eq!(five.cells.len(), 5);
    for index in 0..5 {
        assert_close(five.cells[index].width, 1000.0 / 3.0);
        assert_close(five.cells[index].height, (1000.0 / 3.0) / ASPECT);
        assert_close(five.cells[index].height, 266.666_67);
        let row = index / 3;
        let column = index % 3;
        assert_close(five.cells[index].x, column as f32 * 1000.0 / 3.0);
        assert_close(five.cells[index].y, row as f32 * 266.666_67);
    }

    // 15 panels → 4×4: the full grid stays exactly as D2 pinned it.
    let fifteen = fit_default(15);
    assert_close(fifteen.height, 800.0);
    for cell in &fifteen.cells {
        assert_close(cell.width, 250.0);
        assert_close(cell.height, 200.0);
    }

    // 1 and 2 panels keep their old one-row geometry byte-for-byte in shape.
    let one = fit_default(1);
    assert_close(one.height, 800.0);
    assert_close(one.cells[0].width, 1000.0);
    assert_close(one.cells[0].height, 800.0);
    let two = fit_default(2);
    assert_close(two.height, 400.0);
    for cell in &two.cells {
        assert_close(cell.width, 500.0);
        assert_close(cell.height, 400.0);
    }
}

/// R70: margins are fractions of the canvas axis, not absolute units.
#[test]
fn percent_margins_scale_with_each_canvas_axis() {
    // Width 1000, 2 columns of aspect 1.25, default 1.2 % (0.012) margins, gap 0:
    // available_w = 1000 × (1 − 2·0.012) = 976; each natural column weight is the
    // first panel's aspect 1.25, so natural row height = 976 / 2.5 = 390.4;
    // H = 390.4 / (1 − 0.024) = 400; left/right = 12, top/bottom = 4.8.
    let aspects = vec![Some(ASPECT); 2];
    let grid = compute_grid(GridSpec {
        count: 2,
        nrow: None,
        ncol: Some(2),
        width: 1000.0,
        height: None,
        margin: Margins::percent(1.2),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap();
    assert_close(grid.height, 400.0);
    for (index, cell) in grid.cells.iter().enumerate() {
        assert_close(cell.width, 488.0);
        assert_close(cell.height, 390.4);
        assert_close(cell.x, if index == 0 { 12.0 } else { 500.0 });
        assert_close(cell.y, 4.8);
    }
    assert_eq!(Margins::default_percent(), Margins::percent(1.2));
    assert_eq!(Margins::percent(1.2).top, 0.012);

    // Explicit height: percentages apply to the given H (top = bottom = 7.2,
    // available_h = 600 − 2·7.2 = 585.6), while width still follows the 1.2 % rule.
    let aspects = vec![Some(ASPECT); 1];
    let grid = compute_grid(GridSpec {
        count: 1,
        nrow: None,
        ncol: Some(1),
        width: 1000.0,
        height: Some(600.0),
        margin: Margins::percent(1.2),
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap();
    assert_close(grid.height, 600.0);
    assert_close(grid.cells[0].x, 12.0);
    assert_close(grid.cells[0].y, 7.2);
    assert_close(grid.cells[0].width, 976.0);
    assert_close(grid.cells[0].height, 585.6);
}

#[test]
fn explicit_four_value_percent_margins_use_their_own_axis() {
    // 60,50,0,0 = top 60 %, right 50 %, bottom 0 %, left 0 %: on W=1000 the width
    // span is 500; a single aspect-1.25 row is 400 high, and H solves to
    // 400 / (1 − 0.6) = 1000 with top = 600. The four values do not have to sum
    // below 100: only each axis' pair matters.
    let aspects = vec![Some(ASPECT); 1];
    let grid = compute_grid(GridSpec {
        count: 1,
        nrow: None,
        ncol: Some(1),
        width: 1000.0,
        height: None,
        margin: Margins {
            top: 0.6,
            right: 0.5,
            bottom: 0.0,
            left: 0.0,
        },
        auto_label_top: None,
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap();
    assert_close(grid.height, 1000.0);
    assert_close(grid.cells[0].x, 0.0);
    assert_close(grid.cells[0].y, 600.0);
    assert_close(grid.cells[0].width, 500.0);
    assert_close(grid.cells[0].height, 400.0);
}

#[test]
fn auto_label_band_unions_with_the_percent_top_and_resolves_height() {
    // Auto letter band (absolute canvas units) applies only when no explicit
    // --plot-margin was given. Width 1000, 1 panel aspect 1.25, 1.2 % margins,
    // row span = 976 / 1.25 = 780.8.
    let run = |auto_label_top: Option<f32>| {
        let aspects = vec![Some(ASPECT); 1];
        compute_grid(GridSpec {
            count: 1,
            nrow: None,
            ncol: Some(1),
            width: 1000.0,
            height: None,
            margin: Margins::percent(1.2),
            auto_label_top,
            gap: 0.0,
            rel_widths: &[],
            rel_heights: &[],
            aspects: &aspects,
        })
        .unwrap()
    };
    // Band smaller than the percent top (1.2 % of 800 = 9.6): pure percent.
    let no_band = run(None);
    assert_close(no_band.height, 800.0);
    assert_close(no_band.cells[0].y, 9.6);
    let tiny_band = run(Some(5.0));
    assert_close(tiny_band.height, 800.0);
    assert_close(tiny_band.cells[0].y, 9.6);

    // Band larger than the percent top (40 > 9.6): H = (780.8 + 40) / (1 − 0.012),
    // top = 40, bottom = 1.2 % of H, and the cell keeps 780.8.
    let band = run(Some(40.0));
    let expected_h = (780.8 + 40.0) / (1.0 - 0.012);
    assert_close(band.height, expected_h);
    assert_close(band.cells[0].y, 40.0);
    assert_close(band.cells[0].height, 780.8);
    assert_close(band.cells[0].x, 12.0);

    // Explicit height: band only lifts the top to max(7.2, 40) = 40 and the row
    // gets the remaining 600 − 40 − 7.2 = 552.8.
    let aspects = vec![Some(ASPECT); 1];
    let explicit = compute_grid(GridSpec {
        count: 1,
        nrow: None,
        ncol: Some(1),
        width: 1000.0,
        height: Some(600.0),
        margin: Margins::percent(1.2),
        auto_label_top: Some(40.0),
        gap: 0.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap();
    assert_close(explicit.height, 600.0);
    assert_close(explicit.cells[0].y, 40.0);
    assert_close(explicit.cells[0].height, 552.8);
}

#[test]
fn percent_margins_fail_closed_when_no_area_is_left() {
    let run = |width: f32, height: Option<f32>, margin: Margins, gap: f32| {
        let aspects = vec![Some(ASPECT); 1];
        compute_grid(GridSpec {
            count: 1,
            nrow: None,
            ncol: Some(1),
            width,
            height,
            margin,
            auto_label_top: None,
            gap,
            rel_widths: &[],
            rel_heights: &[],
            aspects: &aspects,
        })
    };
    // Width axis: left + right >= 100 %.
    for margin in [
        Margins::percent(100.0),
        Margins::percent(50.0),
        Margins {
            top: 0.0,
            right: 0.6,
            bottom: 0.0,
            left: 0.5,
        },
    ] {
        let error = run(1000.0, None, margin, 0.0).unwrap_err();
        assert!(
            error.to_string().contains("--plot-margin")
                && error.to_string().contains("canvas width"),
            "{error}"
        );
    }
    // Height axis, both derived and explicit (left/right zero so the width axis
    // stays valid and the height rule is what fails).
    for height in [None, Some(600.0)] {
        for margin in [
            Margins {
                top: 1.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
            Margins {
                top: 0.5,
                right: 0.0,
                bottom: 0.5,
                left: 0.0,
            },
            Margins {
                top: 0.6,
                right: 0.0,
                bottom: 0.6,
                left: 0.0,
            },
        ] {
            let error = run(1000.0, height, margin, 0.0).unwrap_err();
            assert!(
                error.to_string().contains("--plot-margin")
                    && error.to_string().contains("canvas height"),
                "{error}"
            );
        }
    }
    // Width margin plus gap can still leave no area although each is small:
    // with 3 columns, two gaps of 500 leave 976 − 1000 < 0.
    let aspects = vec![Some(ASPECT); 3];
    let error = compute_grid(GridSpec {
        count: 3,
        nrow: None,
        ncol: Some(3),
        width: 1000.0,
        height: None,
        margin: Margins::percent(1.2),
        auto_label_top: None,
        gap: 500.0,
        rel_widths: &[],
        rel_heights: &[],
        aspects: &aspects,
    })
    .unwrap_err();
    assert!(
        error.to_string().contains("--plot-margin") && error.to_string().contains("--gap"),
        "{error}"
    );
}
