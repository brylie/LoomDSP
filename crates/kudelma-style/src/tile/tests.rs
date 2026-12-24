use super::*;

/// A tile with no panel beside the ports keeps its old size: the opt-in
/// changes only the panels that ask for it.
#[test]
fn the_tile_size_is_unchanged_without_the_opt_in() {
    let size = (10, 4);
    assert_eq!(tile_size_of(1, 6, size, None), tile_size(1, 6, size.0, size.1));
    let beside = beside_columns(true, false);
    assert!(tile_size_of(1, 6, size, beside).height < tile_size_of(1, 6, size, None).height);
}

/// A tile is at least [`TILE_WIDTH`] wide, as wide as a wider panel with its margin, and
/// tall enough for the side with more ports, in whole grid units.
#[test]
fn a_tile_fits_its_ports_and_its_panel() {
    let small = tile_size(1, 1, 0, 0);
    assert_eq!(small.width, TILE_WIDTH);
    assert!(small.height >= HEADER + ROW + PADDING, "{small:?}");
    assert_eq!(tile_size(1, 3, 0, 0), tile_size(3, 1, 0, 0), "the side with more ports");
    let wide = tile_size(1, 1, MIN_COLUMNS + 4 - PANEL_MARGIN, 6);
    assert_eq!(wide.width, f32::from(MIN_COLUMNS + 4) * GRID);
    for height in [small.height, wide.height] {
        assert_eq!(height % GRID, 0.0, "whole grid units");
    }
}

/// A resized tile has its saved size, but never less than its panel needs
/// nor more than the most a tile grows to.
#[test]
fn a_resized_tile_stays_between_its_limits() {
    let least = tile_size(1, 1, 9, 5);
    assert_eq!(grown_size(least, (20, 24)), Size::new(20.0 * GRID, 24.0 * GRID));
    assert_eq!(grown_size(least, (1, 1)), least);
    assert_eq!(grown_size(least, (255, 255)), Size::new(64.0 * GRID, 64.0 * GRID));
}

/// A lamp beside a jack in the output column widens it by the fewest whole
/// grid units that hold the lamp's cell and the word gap: 2 units at
/// today's sizes (module-faces.md, A lamp beside one jack).
#[test]
fn a_port_lamp_widens_the_output_column_by_whole_units() {
    assert_eq!(beside_columns(false, true), None);
    assert_eq!(beside_columns(true, false), Some(BESIDE_COLUMNS));
    let wide = beside_columns(true, true).unwrap();
    let room = f32::from(wide - BESIDE_COLUMNS) * GRID;
    assert!(room >= DARK.port_lamp_room());
    assert!(room - GRID < DARK.port_lamp_room());
    assert_eq!(wide, BESIDE_COLUMNS + 2);
}
