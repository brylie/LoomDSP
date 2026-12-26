use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// A lamp column's layout over `rows` port rows, one row high each.
fn layout(rows: usize) -> FaceLayout {
    layout_of(rows, false)
}

/// A key column's layout over twelve port rows, a key wide.
fn key_layout() -> FaceLayout {
    layout_of(12, true)
}

/// A column's layout over `rows` port rows, a key wide for `keys`.
fn layout_of(rows: usize, keys: bool) -> FaceLayout {
    let row = DARK.canvas.tile.row;
    let view = FaceView {
        archetype: Archetype::Lamps {
            outputs: true,
            first: 0,
            rows: rows as u8,
            keys,
            names: false,
        },
        width: 0,
        height: 0,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(
        Rect::new(
            Point::new(10.0, 40.0),
            Size::new(cell_width(keys, &DARK), row * rows as f32),
        ),
        &view,
    )
}

/// Each cell sits on its port's row: centred on the row's middle, a square
/// of the token's side.
#[test]
fn each_cell_is_centred_on_its_row() {
    let row = DARK.canvas.tile.row;
    let picture = LampPicture {
        rows: 8,
        cells: 8,
        keys: false,
        bare: 0,
        voices: false,
    };
    let cells = cells(&layout(8), &picture, &DARK);
    assert_eq!(cells.len(), 8);
    for (i, cell) in cells.iter().enumerate() {
        let middle = 40.0 + row * (i as f32 + 0.5);
        assert!(
            (cell.center_y() - middle).abs() < 0.01,
            "cell {i} at {}",
            cell.center_y()
        );
        assert_eq!(cell.width, cell.height);
        assert!(cell.width <= DARK.faces.lamp.cell);
    }
}

/// A port past the count has no cell, and the cells in use keep their
/// rows: the column never moves when the count changes.
#[test]
fn no_cell_past_the_count() {
    let all = cells(
        &layout(8),
        &LampPicture {
            rows: 8,
            cells: 8,
            keys: false,
            bare: 0,
            voices: false,
        },
        &DARK,
    );
    let four = cells(
        &layout(8),
        &LampPicture {
            rows: 8,
            cells: 4,
            keys: false,
            bare: 0,
            voices: false,
        },
        &DARK,
    );
    assert_eq!(four.len(), 4);
    assert_eq!(&all[..4], &four[..]);
}

/// The still picture draws one slot for each cell in use.
#[test]
fn the_still_picture_is_one_slot_per_cell() {
    let mut shapes = Vec::new();
    build(
        &layout(8),
        &LampPicture {
            rows: 8,
            cells: 3,
            keys: false,
            bare: 0,
            voices: false,
        },
        &DARK,
        &mut shapes,
    );
    assert_eq!(shapes.len(), 3);
}

/// Only lit cells are filled, in the light colour at their fill, with no
/// outline; a fade lights two in part.
#[test]
fn lit_cells_fill_in_the_light_colour() {
    let picture = LampPicture {
        rows: 8,
        cells: 4,
        keys: false,
        bare: 0,
        voices: false,
    };
    let mut live = LampsLive::default();
    live.fills[1] = 1.0;
    let marks = marks(&layout(8), &picture, &live, &DARK);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].fill(), packed(DARK.lamp_fill(1.0)));
    assert_eq!(marks[0].border_width(), 0.0);
    live.fills[0] = 0.25;
    live.fills[1] = 0.75;
    let marks = marks_of(&picture, &live);
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0].fill(), packed(DARK.lamp_fill(0.25)));
    assert_eq!(marks[1].fill(), packed(DARK.lamp_fill(0.75)));
}

/// A fill on a cell past the count, as when modulation raises the count,
/// draws its lit cell in that port's row, with no slot under it.
#[test]
fn a_fill_past_the_count_draws_its_cell_in_its_row() {
    let mut live = LampsLive::default();
    live.fills[6] = 1.0;
    let marks = marks_of(
        &LampPicture {
            rows: 8,
            cells: 4,
            keys: false,
            bare: 0,
            voices: false,
        },
        &live,
    );
    let all = cells(
        &layout(8),
        &LampPicture {
            rows: 8,
            cells: 8,
            keys: false,
            bare: 0,
            voices: false,
        },
        &DARK,
    );
    assert_eq!(marks.len(), 1);
    let place = all[6];
    assert_eq!(marks[0].rect(), [place.x, place.y, place.width, place.height]);
    let mut slots = Vec::new();
    build(
        &layout(8),
        &LampPicture {
            rows: 8,
            cells: 4,
            keys: false,
            bare: 0,
            voices: false,
        },
        &DARK,
        &mut slots,
    );
    assert_eq!(slots.len(), 4);
}

/// The marks of `live` over an eight-row column.
fn marks_of(picture: &LampPicture, live: &LampsLive) -> Vec<Shape> {
    marks(&layout(8), picture, live, &DARK)
}

/// The key column's picture: twelve keys.
const KEYS: LampPicture = LampPicture {
    rows: 12,
    cells: 12,
    keys: true,
    bare: 0,
    voices: false,
};

/// A key is `faces.keys.width` wide and a cell high, centred on its row,
/// one a row (module-faces.md, The lamp column, Keys).
#[test]
fn a_key_is_a_key_wide_and_a_cell_high() {
    let row = DARK.canvas.tile.row;
    let keys = cells(&key_layout(), &KEYS, &DARK);
    assert_eq!(keys.len(), 12);
    for (i, key) in keys.iter().enumerate() {
        assert_eq!((key.width, key.height), (DARK.faces.keys.width, DARK.faces.lamp.cell));
        assert!((key.center_y() - (40.0 + row * (i as f32 + 0.5))).abs() < 1e-3);
    }
}

/// A natural's key is the mid grey and a sharp's is the slot, so the five
/// sharps fall where a keyboard's black keys do: C#, D#, F#, G#, A#.
#[test]
fn naturals_are_grey_and_sharps_are_slots() {
    let mut shapes = Vec::new();
    build(&key_layout(), &KEYS, &DARK, &mut shapes);
    assert_eq!(shapes.len(), 12);
    let sharps: Vec<&str> = KEY_NAMES
        .iter()
        .enumerate()
        .filter(|(i, _)| is_sharp(*i))
        .map(|(_, name)| *name)
        .collect();
    assert_eq!(sharps, ["C#", "D#", "F#", "G#", "A#"]);
    for (i, shape) in shapes.iter().enumerate() {
        let natural = shape.fill() == packed(DARK.faces.keys.natural);
        assert_eq!(natural, !is_sharp(i), "key {}", KEY_NAMES[i]);
    }
}

/// Each name stands in its key: light while unlit, dark while lit, so the
/// lit state has a cue besides its colour.
#[test]
fn a_lit_keys_name_turns_dark() {
    let mut live = LampsLive::default();
    live.fills[4] = 1.0;
    let keys = cells(&key_layout(), &KEYS, &DARK);
    let names = key_names(&key_layout(), &KEYS, Some(&live), &DARK);
    assert_eq!(names.len(), 12);
    for (i, (name, at, colour)) in names.into_iter().enumerate() {
        assert_eq!(name, KEY_NAMES[i]);
        assert_eq!(at, keys[i].center());
        let want = if i == 4 {
            DARK.faces.keys.text
        } else {
            DARK.surfaces.text
        };
        assert_eq!(colour, want, "{name}");
    }
}

/// Square cells have no names.
#[test]
fn square_cells_have_no_names() {
    let picture = LampPicture {
        rows: 8,
        cells: 8,
        keys: false,
        bare: 0,
        voices: false,
    };
    assert!(key_names(&layout(8), &picture, None, &DARK).is_empty());
}

/// A lamp beside a jack is one cell, centred in its row, with its slot
/// drawn even while dark, and filled in the light colour by its brightness
/// (module-faces.md, A lamp beside one jack).
#[test]
fn a_port_lamp_is_a_slot_and_its_fill() {
    let area = Rect::new(Point::new(10.0, 40.0), Size::new(DARK.faces.lamp.cell, ROW));
    let dark = port_lamp(area, 0.0, &DARK);
    assert_eq!(dark.len(), 1, "a dark lamp still draws its slot");
    let lit = port_lamp(area, 0.6, &DARK);
    assert_eq!(lit.len(), 2);
    assert_eq!(lit[1].fill(), packed(DARK.lamp_fill(0.6)));
    assert_eq!(lit[1].border_width(), 0.0);
    let cell = DARK.faces.lamp.cell.min(ROW);
    let middle = area.center();
    assert_eq!(
        lit[1].rect(),
        [middle.x - cell / 2.0, middle.y - cell / 2.0, cell, cell]
    );
}

/// A cell that carries a voice is filled in a held voice's colour and holds
/// the voice's number, dark on it. The others stay slots with no number, and a
/// column of lights has none (module-faces.md, Voice numbers in the lamps).
#[test]
fn a_cell_with_a_voice_shows_its_number() {
    let picture = LampPicture {
        rows: 8,
        cells: 8,
        keys: false,
        bare: 0,
        voices: true,
    };
    let mut live = LampsLive::default();
    for (cell, voice) in [(0, 3), (1, 14)] {
        live.fills[cell] = 1.0;
        live.numbers[cell] = voice;
    }
    let shapes = marks_of(&picture, &live);
    assert_eq!(shapes.len(), 2);
    assert!(shapes.iter().all(|shape| shape.fill() == packed(DARK.roles.gate)));
    let cells = cells(&layout(8), &picture, &DARK);
    let text = DARK.faces.voices.text;
    assert_eq!(
        voice_numbers(&layout(8), &picture, Some(&live), &DARK),
        [
            ("3".to_string(), cells[0].center(), text),
            ("14".to_string(), cells[1].center(), text)
        ]
    );
    let size = crate::tile_text::LABEL_SIZE;
    assert!(crate::text_width("16", size) <= DARK.faces.lamp.cell, "two digits fit");
    let lights = LampPicture {
        voices: false,
        ..picture
    };
    assert!(voice_numbers(&layout(8), &lights, Some(&live), &DARK).is_empty());
}
