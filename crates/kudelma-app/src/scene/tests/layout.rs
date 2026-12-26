//! How controls sit on a tile: overlap, fit, focus rings, captions, and rows.

use super::*;
use kudelma_core::param;
use kudelma_modules::{dynamics, fx, mix};

/// For every combination of mode values, no two widgets the panel shows
/// overlap: a shared place holds one widget at a time (panels.md, A shared
/// place), and closing up never pushes one onto another.
#[test]
fn no_two_shown_widgets_overlap_for_any_mode_values() {
    let mut problems = Vec::new();
    let mut combinations = 0;
    for d in kudelma_modules::registry().iter() {
        for values in mode_values(d) {
            combinations += 1;
            let panel = panel_for(d, &values);
            let shown: Vec<&WidgetView> = panel.widgets.iter().filter(|w| !w.hidden).collect();
            for (i, a) in shown.iter().enumerate() {
                let (aw, ah) = a.size();
                for b in &shown[..i] {
                    let (bw, bh) = b.size();
                    let apart = a.x >= b.x + bw || b.x >= a.x + aw || a.y >= b.y + bh || b.y >= a.y + ah;
                    // A control in a face's title band stands on the face by
                    // design (module-faces.md, The title band).
                    let banded = |face: &WidgetView, w: &WidgetView, (ww, wh): (u8, u8)| match &face.kind {
                        WidgetViewKind::Face(view) => {
                            let band = view.archetype.band();
                            let (fw, _) = face.size();
                            band > 0
                                && w.x >= face.x
                                && w.x + ww <= face.x + fw
                                && w.y >= face.y
                                && w.y + wh <= face.y + band
                        }
                        _ => false,
                    };
                    if !apart && !banded(a, b, (bw, bh)) && !banded(b, a, (aw, ah)) {
                        problems.push(format!("{} at {values:?}: {} overlaps {}", d.id, a.label, b.label));
                    }
                }
                if a.x + aw > panel.width || a.y + ah > panel.height {
                    problems.push(format!("{} at {values:?}: {} is outside", d.id, a.label));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(
        combinations > kudelma_modules::registry().iter().count(),
        "{combinations}"
    );
}

/// The choices of every built-in select list and two-way box fit the box, so
/// the current choice is never cut (panels.md, Panel layout, principle 8). The room and
/// the size are the ones the tile draws the choice with. Each select is
/// checked in every combination of mode values that shows it, so one shown
/// only in another mode, such as the Delay's Interval, is checked too.
#[test]
fn every_select_choice_fits_its_box() {
    let mut checked = 0;
    let mut cut = std::collections::BTreeSet::new();
    let mut interval = false;
    for (d, values) in kudelma_modules::registry()
        .iter()
        .flat_map(|d| mode_values(d).into_iter().map(move |values| (d, values)))
    {
        let tile = tile_of(d, &values);
        for (index, w) in d.panel.widgets.iter().enumerate() {
            if !matches!(w.kind, WidgetKind::Select | WidgetKind::TwoWay) || tile.panel.widgets[index].hidden {
                continue;
            }
            let param = &d.params[d.param_index(w.bind()).unwrap()];
            let mut drawn = None;
            kudelma_canvas::for_each_tile_text(&tile, &kudelma_style::DARK, |item| {
                if item.kind == kudelma_canvas::TextKind::Value(index) {
                    drawn = Some((item.width, item.size));
                }
            });
            let (room, size) = drawn.unwrap_or_else(|| panic!("{}.{}: no value text", d.id, w.bind()));
            let delay_interval = param!(fx::delay::DELAY, "interval");
            interval |= delay_interval.is_of(d) && w.bind() == delay_interval.name();
            for choice in param.options.choices {
                checked += 1;
                let shown = kudelma_canvas::fit_label(choice, room, size);
                if shown != *choice {
                    cut.insert(format!("{}: `{choice}` is cut to `{shown}`", d.id));
                }
            }
        }
    }
    assert!(cut.is_empty(), "in its box: {cut:#?}");
    assert!(checked > 60, "{checked} choices");
    assert!(interval, "the Delay's Interval was checked in Shimmer");
}

/// The width of the widest text a number box shows, over 200 steps of its
/// parameter's range, its ends included.
fn widest_number(d: &kudelma_core::ModuleDescriptor, widget: usize, values: &[f32], size: f32) -> f32 {
    let param = d
        .control_param(&d.panel.widgets[widget], values)
        .expect("a number's parameter");
    let spec = d.spec_at(param, values).expect("a number's spec");
    (0..=200u8)
        .map(|step| spec.clamp(spec.denormalize(f32::from(step) / 200.0)))
        .map(|value| kudelma_canvas::text_width(&crate::param::format(&spec, value), size))
        .fold(0.0, f32::max)
}

/// The keyboard focus ring of a list, a number, or a knob covers no letter
/// of the control's own words, and none of a list or a number near it, on
/// every built-in panel, at one voice and at eight, at 100% and at 200%
/// (panels.md, Acceptance criteria: panel layout). So does the armed mark
/// inside it in MIDI learn. The ring may cover a
/// box's outline. It covers no letter of another control's caption. The text
/// in a list's or a number's box
/// stays inside the box's edge; a value under a symbol stays clear of the
/// ring stroke's inner edge.
#[test]
fn no_focus_ring_covers_a_letter() {
    let style = &kudelma_style::DARK;
    let mut rings = 0;
    let mut boxed_values = 0;
    for d in kudelma_modules::registry().iter() {
        for values in default_and_eight_voices(d) {
            let tile = tile_of(d, &values);
            let mut letters = Vec::new();
            kudelma_canvas::for_each_tile_text(&tile, style, |item| {
                let of = match item.kind {
                    kudelma_canvas::TextKind::Value(of) | kudelma_canvas::TextKind::Caption(of) => of,
                    _ => return,
                };
                let line = item.bounds();
                // A list's choice can be any of its names, and a number any
                // value of its parameter, cut to the room it has.
                let width = match (&tile.panel.widgets[of].kind, item.kind) {
                    (kudelma_canvas::WidgetViewKind::Select { .. }, kudelma_canvas::TextKind::Value(_)) => item.width,
                    (kudelma_canvas::WidgetViewKind::Number { .. }, kudelma_canvas::TextKind::Value(_)) => {
                        widest_number(d, of, &values, item.size).min(item.width)
                    }
                    _ => line.width,
                };
                let x = match item.align {
                    kudelma_ui::paint::Align::Left => item.anchor.x,
                    kudelma_ui::paint::Align::Center => item.anchor.x - width * 0.5,
                    kudelma_ui::paint::Align::Right => item.anchor.x - width,
                };
                let top = item.anchor.y - LETTERS.0 * item.size;
                // A list's value can be any of its names. A number's text is
                // digits and its unit, and a caption is the one it shows, so
                // both are read for a letter that hangs below the line.
                let number = matches!(
                    tile.panel.widgets[of].kind,
                    kudelma_canvas::WidgetViewKind::Number { .. }
                );
                let low = (matches!(item.kind, kudelma_canvas::TextKind::Value(_)) && !number)
                    || item.content.contains(['g', 'j', 'p', 'q', 'y', 'Q']);
                let height = (LETTERS.0 + if low { LETTERS.1 } else { LETTERS.2 }) * item.size;
                letters.push((
                    of,
                    matches!(item.kind, kudelma_canvas::TextKind::Value(_)),
                    item.content.to_string(),
                    kudelma_ui_core::Rect::new(Point::new(x, top), kudelma_ui_core::Size::new(width, height)),
                ));
            });
            for (of, value, text, letter) in &letters {
                let kind = &tile.panel.widgets[*of].kind;
                if !value
                    || !matches!(
                        kind,
                        kudelma_canvas::WidgetViewKind::Select { .. } | kudelma_canvas::WidgetViewKind::Number { .. }
                    )
                {
                    continue;
                }
                let (ring, _) = kudelma_canvas::focus_ring(kind, tile.widget_bounds(*of).unwrap(), style);
                let controls = &style.canvas.controls;
                // A five-digit number in a cell as wide as a knob, such as
                // EQ's 10000, may stand a pixel into the gap.
                let mut inside = ring.expand(1.0 - (controls.focus_box.gap + controls.body_edge));
                // A value under a symbol may run into the gap, but stays a
                // little clear of the stroke's inner edge (designer,
                // 2026-12-21).
                if matches!(kind, kudelma_canvas::WidgetViewKind::Number { symbol: Some(_), .. }) {
                    let side = style.chrome.focus.width + controls.symbol_clear;
                    inside.x = ring.x + side;
                    inside.width = ring.width - 2.0 * side;
                }
                boxed_values += 1;
                assert!(
                    letter.x >= inside.x
                        && letter.y >= inside.y
                        && letter.x + letter.width <= inside.x + inside.width
                        && letter.y + letter.height <= inside.y + inside.height,
                    "{}: `{text}` {letter:?} reaches the edge of its box, which leaves {inside:?}",
                    d.id
                );
            }
            for (index, widget) in tile.panel.widgets.iter().enumerate() {
                use kudelma_canvas::WidgetViewKind as K;
                if widget.hidden || !matches!(widget.kind, K::Select { .. } | K::Number { .. } | K::Knob { .. }) {
                    continue;
                }
                let Some(cell) = tile.widget_bounds(index) else {
                    continue;
                };
                let (ring, radius) = kudelma_canvas::focus_ring(&widget.kind, cell, style);
                rings += 1;
                for zoom in [1.0, 2.0] {
                    let width = style.chrome.focus.width / zoom;
                    let armed = style.canvas.learn_armed_width / zoom;
                    let mark = kudelma_canvas::armed_in_focus(&widget.kind, cell, style, 1.0 / zoom);
                    for (_, _, text, letter) in &letters {
                        assert!(
                            !band_meets(ring, radius, width, *letter),
                            "{} at {zoom}x: the ring of `{}` {ring:?} covers `{text}` {letter:?}",
                            d.id,
                            widget.label
                        );
                        let covers = match mark {
                            kudelma_canvas::ArmedInFocus::Ring(ring, radius) => {
                                band_meets(ring, radius, armed, *letter)
                            }
                            kudelma_canvas::ArmedInFocus::Ends(bars) => bars.iter().any(|bar| bar.intersects(*letter)),
                        };
                        assert!(
                            !covers,
                            "{} at {zoom}x: the armed mark of `{}` {mark:?} covers `{text}` {letter:?}",
                            d.id, widget.label
                        );
                    }
                }
            }
        }
    }
    assert!(rings > 100, "{rings} rings");
    assert!(boxed_values > 40, "{boxed_values} values in boxes");
}

/// A control on a face's title band keeps its focus ring inside the face,
/// above the top of a handle at full level, so the ring never covers the
/// plot, and clear of every other control on the band (module-faces.md, The
/// contour form).
#[test]
fn a_band_controls_ring_clears_the_plot_and_its_neighbours() {
    use kudelma_canvas::WidgetViewKind as K;
    let style = &kudelma_style::DARK;
    let overlap = |a: kudelma_ui_core::Rect, b: kudelma_ui_core::Rect| {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    };
    let mut checked = 0;
    for d in kudelma_modules::registry().iter() {
        for values in default_and_eight_voices(d) {
            let tile = tile_of(d, &values);
            let widgets = &tile.panel.widgets;
            let band: Vec<(usize, kudelma_ui_core::Rect)> = widgets
                .iter()
                .enumerate()
                .filter(|(_, w)| !w.hidden && w.kind.name_side() == kudelma_canvas::NameSide::OnFace)
                .filter_map(|(i, _)| tile.widget_bounds(i).map(|cell| (i, cell)))
                .collect();
            for &(index, cell) in &band {
                let (ring, _) = kudelma_canvas::focus_ring(&widgets[index].kind, cell, style);
                let name = &widgets[index].label;
                let (face, layout) = widgets
                    .iter()
                    .enumerate()
                    .find_map(|(i, w)| match &w.kind {
                        K::Face(view) => tile
                            .widget_bounds(i)
                            .filter(|f| f.x <= cell.x && f.y <= cell.y && f.x + f.width >= cell.x + cell.width)
                            .map(|f| (f, kudelma_canvas::FaceLayout::new(f, view))),
                        _ => None,
                    })
                    .expect("a band control stands on a face");
                assert!(
                    ring.x >= face.x
                        && ring.y >= face.y
                        && ring.x + ring.width <= face.x + face.width
                        && ring.y + ring.height <= face.y + face.height,
                    "{} {name}: {ring:?} in the face {face:?}",
                    d.id
                );
                let full = layout.handle_rect(kudelma_canvas::HandlePlace {
                    x: 0.0,
                    y: 1.0,
                    shown: true,
                    lifted: None,
                });
                assert!(
                    ring.y + ring.height <= full.y,
                    "{} {name}: {ring:?} reaches a full-level handle at {}",
                    d.id,
                    full.y
                );
                for &(other, other_cell) in band.iter().filter(|(i, _)| *i != index) {
                    let (other_ring, _) = kudelma_canvas::focus_ring(&widgets[other].kind, other_cell, style);
                    assert!(
                        !overlap(ring, other_ring),
                        "{} {name}: {ring:?} meets {}'s {other_ring:?}",
                        d.id,
                        widgets[other].label
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 2, "the Envelope's mode and Loop: {checked}");
}

/// The ring of a list and of a number stays inside its own cell, so it
/// covers no neighbour and not the edge of a selected tile, whose white edge
/// is 2 px inside the tile (ui-layer.md, section 6, rule 15). A control on
/// a face's title band keeps its ring inside the face (module-faces.md, The
/// contour form).
#[test]
fn a_box_ring_stays_in_its_cell_and_off_the_tiles_edge() {
    use kudelma_canvas::WidgetViewKind as K;
    let style = &kudelma_style::DARK;
    for d in kudelma_modules::registry().iter() {
        for values in default_and_eight_voices(d) {
            let tile = tile_of(d, &values);
            for (index, widget) in tile.panel.widgets.iter().enumerate() {
                if widget.hidden || !matches!(widget.kind, K::Select { .. } | K::Number { .. }) {
                    continue;
                }
                let Some(cell) = tile.widget_bounds(index) else {
                    continue;
                };
                let (ring, _) = kudelma_canvas::focus_ring(&widget.kind, cell, style);
                let inside = |outer: kudelma_ui_core::Rect| {
                    ring.x >= outer.x
                        && ring.y >= outer.y
                        && ring.x + ring.width <= outer.x + outer.width
                        && ring.y + ring.height <= outer.y + outer.height
                };
                // A control on a face's title band stands in the face's well,
                // inset from its edges, so its ring keeps inside the face: it
                // may reach into the band's clearance below the band's cell.
                let within = if widget.kind.name_side() == kudelma_canvas::NameSide::OnFace {
                    tile.panel
                        .widgets
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| matches!(w.kind, K::Face(_)))
                        .filter_map(|(i, _)| tile.widget_bounds(i))
                        .find(|face| face.x <= cell.x && face.y <= cell.y && face.x + face.width >= cell.x + cell.width)
                        .expect("a band control stands on a face")
                } else if let kudelma_canvas::NameSide::InPortRow(row) = widget.kind.name_side() {
                    // In a port row with no output, so its ring may reach
                    // into the room of the jack that is not there.
                    tile.port_row(true, row)
                } else {
                    cell
                };
                assert!(inside(within), "{} {}: {ring:?} in {within:?}", d.id, widget.label);
                assert!(
                    inside(tile.bounds().expand(-2.0)),
                    "{} {}: {ring:?} off the tile's edge",
                    d.id,
                    widget.label
                );
            }
        }
    }
}

/// A focused control shows its value in its caption's place, and every
/// value it can have shows whole there and meets no other caption, in every
/// mode of every built-in panel: no level is
/// cut (panels.md, Panel layout, principle 8).
#[test]
fn a_focused_value_shows_whole() {
    let mut cut = std::collections::BTreeSet::new();
    let mut checked = 0;
    let mut shown = std::collections::BTreeSet::new();
    for d in kudelma_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            let captions = captions_of(&tile);
            for caption in &captions {
                let widget = &tile.panel.widgets[caption.widget];
                if !widget.is_control() || !widget.value_replaces_caption() {
                    continue;
                }
                let Some(param) = d.control_param(&d.panel.widgets[caption.widget], &values) else {
                    continue;
                };
                shown.insert((d.id, d.params[param].name));
                // A value that reads in dB by a choice is tried in every
                // choice's span, as the widest text is measured.
                let spec = d.spec_at(param, &values).expect("a control's parameter");
                for spec in spec.each_db_span() {
                    checked += check_values(d, &tile, caption.widget, &spec, &mut cut);
                }
            }
        }
    }
    assert!(checked > 10_000, "{checked} values");
    // A control hidden at the defaults, and a level.
    let range = param!(dynamics::DYNAMICS, "range");
    assert!(shown.contains(&(range.descriptor().id, range.name())), "{shown:?}");
    assert!(cut.is_empty(), "controls whose values are cut: {cut:?}");
}

/// A modulation dot stands clear of the tile's edge and of every caption,
/// on every control of every built-in panel (panels.md, Panel layout).
#[test]
fn a_modulation_dot_is_clear_of_the_edge_and_the_captions() {
    let style = &kudelma_style::DARK;
    let controls = &style.canvas.controls;
    let reach = controls.modulation_dot;
    let edge = style.canvas.tile.edge;
    let mut dots = 0;
    let mut faults = Vec::new();
    for d in kudelma_modules::ALL {
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let tile = tile_of(d, &values);
        let mut letters = Vec::new();
        kudelma_canvas::for_each_tile_text(&tile, style, |item| {
            if matches!(item.kind, kudelma_canvas::TextKind::Caption(_)) {
                let line = item.bounds();
                let top = item.anchor.y - LETTERS.0 * item.size;
                let size = kudelma_ui_core::Size::new(line.width, (LETTERS.0 + LETTERS.2) * item.size);
                letters.push((
                    item.content.to_string(),
                    kudelma_ui_core::Rect::new(Point::new(line.x, top), size),
                ));
            }
        });
        for (index, widget) in tile.panel.widgets.iter().enumerate() {
            if widget.hidden || !widget.is_control() || matches!(widget.kind, WidgetViewKind::Face(_)) {
                continue;
            }
            let cell = tile.widget_bounds(index).unwrap();
            let dot = kudelma_canvas::modulation_dot_centre(&widget.kind, cell, style);
            dots += 1;
            let right = tile.bounds().x + tile.width() - edge;
            if dot.x + reach + edge > right + 0.01 {
                faults.push(format!("{} {}: at the edge", d.id, widget.label));
            }
            for (text, line) in &letters {
                let near = Point::new(
                    dot.x.clamp(line.x, line.x + line.width),
                    dot.y.clamp(line.y, line.y + line.height),
                );
                if (near.x - dot.x).hypot(near.y - dot.y) < reach {
                    faults.push(format!("{} {}: on `{text}`", d.id, widget.label));
                }
            }
        }
    }
    assert!(dots > 100, "{dots} dots");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The caption of a number, a readout, and a select list stands over the
/// middle of its box when it is no wider than its cell, on every built-in
/// panel (panels.md, Panel layout, principle 7). A joined box's caption
/// stands over the middle of it and the box to its right together
/// (panel-widgets.md, Joined boxes).
#[test]
fn the_caption_of_a_box_stands_over_it() {
    let mut boxes = 0;
    for d in kudelma_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            kudelma_canvas::for_each_tile_text(&tile, &kudelma_style::DARK, |item| {
                let kudelma_canvas::TextKind::Caption(index) = item.kind else {
                    return;
                };
                let widget = &tile.panel.widgets[index];
                let boxed = matches!(
                    widget.kind,
                    WidgetViewKind::Number { .. } | WidgetViewKind::Readout { .. } | WidgetViewKind::Select { .. }
                );
                let mut cell = tile.widget_bounds(index).unwrap();
                if widget.joined.is_some() {
                    let next = tile.widget_bounds(index + 1).unwrap();
                    cell.width = next.x + next.width - cell.x;
                }
                // In a port row the caption stands before the box.
                let in_row = matches!(widget.kind.name_side(), kudelma_canvas::NameSide::InPortRow(_));
                if in_row || !boxed || kudelma_canvas::text_width(&widget.label, item.size) > cell.width {
                    return;
                }
                boxes += 1;
                let off = (item.anchor.x - cell.center_x()).abs();
                assert!(off < 0.01, "{} {}: {off} off", d.id, widget.label);
            });
        }
    }
    assert!(boxes > 50, "{boxes} boxes");
}

/// Every row of controls is centred in its panel, as near as the grid
/// allows: the room at its two ends differs by one unit at most. A number
/// one grid row below knobs is part of their row ([`row_of`]).
/// [`ROWS_OFF_CENTRE`] names the others (panels.md, principle 7). A label
/// beside a row, such as a row heading, is part of it. It reads
/// the panel as declared, with every control shown: a row with a hidden
/// control is centred again as the tile is laid out, which principle 5's
/// tests check.
#[test]
fn every_row_is_centred() {
    let mut off = Vec::new();
    for d in kudelma_modules::ALL {
        // A widget with no size stands on its port rows, not on the grid,
        // as part cells do (module-faces.md, The part cells).
        let on_grid = |w: &&kudelma_core::Widget| d.widget_size(w) != (0, 0);
        for widget in d.panel.widgets.iter().filter(on_grid) {
            let y = row_of(&d.panel, widget);
            let row: Vec<_> = d
                .panel
                .widgets
                .iter()
                .filter(on_grid)
                .filter(|w| row_of(&d.panel, w) == y)
                .collect();
            let bottom = row.iter().map(|w| w.y + d.widget_size(w).1).max().unwrap();
            let lowest = row.iter().map(|w| w.y).min().unwrap();
            let headings = d.panel.labels.iter().filter(|l| (lowest..bottom).contains(&l.y));
            let left = row
                .iter()
                .map(|w| w.x)
                .chain(headings.clone().map(|l| l.x))
                .min()
                .unwrap();
            let right = (row.iter().map(|w| w.x + d.widget_size(w).0))
                .chain(headings.map(|l| l.x + l.width))
                .max()
                .unwrap();
            let room = d.panel.width - right;
            if left.abs_diff(room) > 1 {
                off.push((d.id, y));
            }
        }
    }
    off.sort_unstable();
    off.dedup();
    let mut expected = ROWS_OFF_CENTRE.to_vec();
    expected.sort_unstable();
    assert_eq!(off, expected, "rows that are not centred");
}

/// The Mixer's faders stand over their mutes (panels.md, A given size).
#[test]
fn the_mixers_faders_stand_over_their_mutes() {
    let d = &mix::MIXER;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    for strip in 0..4 {
        let (fader, mute) = (
            tile.widget_bounds(strip).unwrap(),
            tile.widget_bounds(strip + 4).unwrap(),
        );
        assert_eq!(fader.center_x(), mute.center_x());
        let kind = &tile.panel.widgets[strip].kind;
        let (ring, _) = kudelma_canvas::focus_ring(kind, fader, &kudelma_style::DARK);
        assert_eq!(ring.center_x(), fader.center_x());
        assert!(ring.x > 2.0 && ring.x + ring.width < tile.width() - 2.0, "{ring:?}");
    }
}

/// No built-in tile cuts a port label or caption, and no two pieces of
/// text on a tile overlap or touch, now that labels may grow into empty space
/// beside them (#455). Resonance, Band-pass, High-pass, Hysteresis,
/// Controller, Smoothing, and Semitones were cut before.
#[test]
fn no_built_in_tile_text_is_cut_or_overlaps() {
    let registry = kudelma_modules::registry();
    let mut problems = Vec::new();
    for (d, values) in registry
        .iter()
        .flat_map(|d| mode_values(d).into_iter().map(move |values| (d, values)))
    {
        let module = ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 0,
            title: d.name.to_string(),
            hover: kudelma_canvas::HoverText::default(),
            choice_icon: None,
            icon: Some(d.family.icon()),
            position: Point::ORIGIN,
            inputs: d
                .inputs
                .iter()
                .map(|spec| port_view(spec.label, spec, d, &[], kudelma_core::Width::MONO))
                .collect(),
            outputs: d
                .outputs
                .iter()
                .map(|spec| port_view(spec.label, spec, d, &[], kudelma_core::Width::MONO))
                .collect(),
            panel: panel_for(d, &values),
        };
        let mut boxes: Vec<(String, kudelma_ui_core::Rect, bool)> = Vec::new();
        kudelma_canvas::for_each_tile_text(&module, &kudelma_style::DARK, |item| {
            if item.content.ends_with('…') {
                problems.push(format!("{} at {values:?}: {} is cut", d.id, item.content));
            }
            let text = item.bounds();
            // At least one unit apart side by side, so two labels never
            // read as one.
            let spaced = kudelma_ui_core::Rect {
                x: text.x - 1.0,
                width: text.width + 2.0,
                ..text
            };
            for (other, b, _) in &boxes {
                if spaced
                    .intersection(*b)
                    .is_some_and(|i| i.width > 0.01 && i.height > 0.01)
                {
                    problems.push(format!("{} at {values:?}: {} touches {other}", d.id, item.content));
                }
            }
            let caption = matches!(item.kind, kudelma_canvas::TextKind::Caption(_));
            boxes.push((item.content.to_string(), text, caption));
        });
        kudelma_canvas::for_each_tile_text(&module, &kudelma_style::DARK, |mut item| {
            let kudelma_canvas::TextKind::Caption(index) = item.kind else {
                return;
            };
            let widget = &module.panel.widgets[index];
            if !widget.value_replaces_caption() {
                return;
            }
            // An unusually long value exercises the full available width
            // regardless of the parameter's default or a user-defined range.
            // Its plate may cover the captions beside it while it has the
            // focus, but no other text (designer, 2026-12-21).
            item.content = item.fit_value(&module, &kudelma_style::DARK, "100000000000.0 kHz");
            let value = item.value_plate(&module, &kudelma_style::DARK, &item.content);
            for (name, bounds, _) in boxes.iter().filter(|(_, _, caption)| !caption) {
                if value
                    .intersection(*bounds)
                    .is_some_and(|i| i.width > 0.01 && i.height > 0.01)
                {
                    problems.push(format!(
                        "{} at {values:?}: the value for {} overlaps {name}",
                        d.id, widget.label
                    ));
                }
            }
        });
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn toggles_and_select_lists_use_whole_values() {
    let on = param("on", 0.0, 1.0, 0.0, "").integer();
    assert_eq!(control_value(WidgetKind::Toggle, &on, 1.0, &[]), 1.0);
    assert_eq!(control_position(WidgetKind::Toggle, &on, 1.0), 1.0);
    let slope = param("slope", 1.0, 4.0, 1.0, "").integer();
    let select = WidgetKind::Select;
    assert_eq!(control_value(select, &slope, 2.0, &[]), 3.0);
    assert_eq!(control_position(select, &slope, 3.0), 2.0);
    assert_eq!(control_value(select, &slope, 9.0, &[]), 4.0);
}

/// The target report (visual-system.md, Module anatomy, Pointer targets;
/// #495 Part 2): every pointer target of every built-in module, and of the
/// `test.` modules for the widgets no built-in uses, is at least 24 × 24 px
/// at 100% zoom: each port's row, control, piece of a control, badge, and
/// grip. The list of exceptions is empty. Each tile lays out in the
/// anatomy's order: header, port rows, panel. Run with `--nocapture` to
/// print the table.
#[test]
fn every_pointer_target_is_at_least_24_px() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (_dir, all_modules) = crate::all_modules_tests::all_modules_file();
    let mut rows = Vec::new();
    for (patch, test_modules) in [(all_modules, false), (root.join("examples/dev/test-widgets.ron"), true)] {
        let mut args = crate::tests::app_args();
        args.patch = Some(patch);
        args.test_modules = test_modules;
        let app = crate::App::new(args);
        let scene = &app.session.scene;
        for m in scene.modules() {
            rows.extend(targets_of(scene, m));
            // The anatomy's order, top to bottom: the header, the port
            // rows, then the panel (visual-system.md, Module anatomy).
            // A panel beside the ports starts under the inputs, left of
            // the output column (panels.md, Beside the ports).
            let top = m.position.y + kudelma_canvas::HEADER;
            let rows = if m.panel.beside_ports { m.inputs.len() } else { m.rows() };
            let rows_end = top + rows as f32 * kudelma_canvas::ROW;
            let column = m.position.x + m.width() - m.output_column();
            for i in 0..m.panel.widgets.len() {
                // A lamp column stands on its ports' rows, beside their
                // jacks, and so do a lamp beside one jack and a meter in a
                // port row (module-faces.md, The lamp column; The meter in a
                // port row).
                let lamps = matches!(
                    &m.panel.widgets[i].kind,
                    kudelma_canvas::WidgetViewKind::Face(face)
                        if matches!(
                            face.archetype,
                            kudelma_canvas::Archetype::Lamps { .. }
                                | kudelma_canvas::Archetype::Fork { .. }
                                | kudelma_canvas::Archetype::Parts { .. }
                        )
                ) || matches!(
                    m.panel.widgets[i].kind,
                    kudelma_canvas::WidgetViewKind::Light { beside: Some(_), .. }
                        | kudelma_canvas::WidgetViewKind::PortMeter { .. }
                );
                if let Some(rect) = m.widget_bounds(i).filter(|_| lamps) {
                    assert!(rect.y >= top, "{}: widget {i} under the header", m.title);
                    continue;
                }
                // A number beside an input stands in that port's row
                // (panels.md, Beside an input).
                if let kudelma_canvas::NameSide::InPortRow(row) = m.panel.widgets[i].kind.name_side() {
                    let (rect, port) = (m.widget_bounds(i).expect("shown"), m.port_row(false, row));
                    assert!(rect.x >= port.x + port.width, "{}: widget {i} on the input", m.title);
                    continue;
                }
                if let Some(rect) = m.widget_bounds(i) {
                    assert!(rect.y >= rows_end, "{}: widget {i} above the port rows", m.title);
                    if m.panel.beside_ports {
                        assert!(
                            rect.x + rect.width <= column,
                            "{}: widget {i} in the output column",
                            m.title
                        );
                    }
                }
            }
            // Every port row is under the header and above the panel; beside
            // the ports the outputs run down beside the panel instead.
            let inputs = (0..m.inputs.len()).map(|i| m.port_row(false, i));
            for row in inputs {
                assert!(row.y >= top && row.y + row.height <= rows_end, "{}", m.title);
            }
            for row in (0..m.outputs.len()).map(|i| m.port_row(true, i)) {
                let end = if m.panel.beside_ports {
                    m.position.y + m.height()
                } else {
                    rows_end
                };
                assert!(row.y >= top && row.y + row.height <= end, "{}", m.title);
                if m.panel.beside_ports {
                    assert!(row.x >= column, "{}: an output row in the panel", m.title);
                }
            }
        }
    }
    let small: Vec<String> = rows
        .iter()
        .filter(|t| t.hit.width < kudelma_canvas::TARGET || t.hit.height < kudelma_canvas::TARGET)
        .map(|t| format!("{}: {} is {} × {}", t.tile, t.what, t.hit.width, t.hit.height))
        .collect();
    println!("| Tile | Target | Width | Height |\n|---|---|---|---|");
    for t in &rows {
        println!("| {} | {} | {} | {} |", t.tile, t.what, t.hit.width, t.hit.height);
    }
    assert!(small.is_empty(), "targets under 24 px:\n{}", small.join("\n"));
}

/// The Matrix's crossing grid heads its rows with its inputs and its
/// columns with its outputs, and names each cell for its crossing, with no
/// free labels beside it (panel-widgets.md, Crossing grid).
#[test]
fn the_matrix_grid_names_its_rows_columns_and_cells() {
    let d = &kudelma_modules::route::MATRIX;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    assert!(tile.panel.labels.is_empty(), "the grid's headings are its own");
    let view = tile
        .panel
        .widgets
        .iter()
        .find_map(|w| match &w.kind {
            kudelma_canvas::WidgetViewKind::Crossings(view) => Some(view),
            _ => None,
        })
        .expect("a crossing grid");
    assert_eq!(view.rows, ["In 1", "In 2", "In 3", "In 4"]);
    assert_eq!(view.columns, ["Out 1", "Out 2", "Out 3", "Out 4"]);
    assert_eq!(view.names[view.cell(1, 2)], "In 2 to out 3");
}

/// No value of a built-in number is cut, none reads at another scale for
/// want of room, a time keeping its "ms" and a frequency its "k", and none
/// drops its unit, but an octave's "−10 oct" and "+10 oct" at its range's
/// ends (panel-widgets.md, Number, Size).
#[test]
fn no_number_loses_its_scale() {
    let style = &kudelma_style::DARK;
    let mut checked = 0;
    let mut wrong = std::collections::BTreeSet::new();
    for d in kudelma_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            kudelma_canvas::for_each_tile_text(&tile, style, |item| {
                let kudelma_canvas::TextKind::Value(of) = item.kind else {
                    return;
                };
                if !matches!(
                    tile.panel.widgets[of].kind,
                    kudelma_canvas::WidgetViewKind::Number { .. }
                ) {
                    return;
                }
                let Some(param) = d.control_param(&d.panel.widgets[of], &values) else {
                    return;
                };
                let spec = d.spec_at(param, &values).expect("a number's spec");
                for step in 0..=200u8 {
                    let value = spec.clamp(spec.denormalize(f32::from(step) / 200.0));
                    let text = crate::param::format(&spec, value);
                    let shown = kudelma_canvas::short_value(&text, item.width, item.size);
                    let scaled = !(text.ends_with("ms") && !shown.ends_with("ms"))
                        && !(text.ends_with("kHz") && !shown.contains('k'));
                    // A unit dropped for want of room is the last step:
                    // none of these does (designer, 2026-12-21).
                    // An octave at its range's ends, "−10 oct" and "+10
                    // oct", may show "−10" and "+10": the box's place says
                    // "lowest" or "highest", and the hover and the inspector
                    // give the unit (designer, 2026-12-21). No other value
                    // may.
                    let allowed = spec.name == "octave" && (text == "\u{2212}10 oct" || text == "+10 oct");
                    // A value that is not a bare number never shows as one
                    // ("+100%" as "+100"), and a cut value is never kept:
                    // "+6…" has lost its unit though it is not a bare
                    // number. A value with a spaced unit shows it, or "k"
                    // for "kHz".
                    let bare = |t: &str| t.trim_start_matches(['+', '\u{2212}']).parse::<f64>().is_ok();
                    let unit = text.split_once(' ').map(|(_, unit)| unit);
                    let unit_kept = allowed
                        || (bare(&text) || !bare(&shown))
                            && !shown.contains('\u{2026}')
                            && unit.is_none_or(|unit| shown.ends_with(unit) || unit == "kHz" && shown.ends_with('k'));
                    if !scaled || !unit_kept || kudelma_canvas::text_width(&shown, item.size) > item.width {
                        wrong.insert(format!("{} {}: {text} shows as {shown}", d.id, spec.name));
                    }
                    checked += 1;
                }
            });
        }
    }
    assert!(checked > 1_000, "{checked} values");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The Transport's beats and beat unit are joined boxes: one caption,
/// "Time", centred over both, none over the unit list, and "/" centred in
/// the gap between the boxes, level with their text, inside neither box
/// (panel-widgets.md, Joined boxes).
#[test]
fn the_time_signature_reads_as_one_value() {
    let d = &kudelma_modules::transport::TRANSPORT;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    let index = |name: &str| d.panel.widgets.iter().position(|w| w.binds(name)).unwrap();
    let (beats, unit) = (index("beats"), index("beat_unit"));
    let (left, right) = (tile.widget_bounds(beats).unwrap(), tile.widget_bounds(unit).unwrap());
    let mut captions = Vec::new();
    let mut marks = Vec::new();
    kudelma_canvas::for_each_tile_text(&tile, &kudelma_style::DARK, |item| match item.kind {
        kudelma_canvas::TextKind::Caption(at) if at == beats || at == unit => {
            captions.push((at, item.content.to_string(), item.anchor));
        }
        kudelma_canvas::TextKind::Joiner(at) => marks.push((at, item.content.to_string(), item.anchor)),
        _ => {}
    });
    let time = captions.iter().find(|(at, ..)| *at == beats).unwrap();
    assert_eq!(time.1, "Time");
    let middle = (left.x + right.x + right.width) * 0.5;
    assert!((time.2.x - middle).abs() < 0.5, "{} against {middle}", time.2.x);
    assert!(
        captions.iter().all(|(at, text, _)| *at != unit || text.is_empty()),
        "{captions:?}"
    );
    assert_eq!(marks.len(), 1, "{marks:?}");
    let (at, mark, place) = &marks[0];
    assert_eq!((*at, mark.as_str()), (beats, "/"));
    assert!(place.x > left.x + left.width * 0.5 && place.x < right.x + right.width * 0.5);
    assert!(place.y > time.2.y, "under the caption");
}

/// While a handle that moves two settings is held, both controls show their
/// values in their captions' places: every value of each shows whole within
/// its own control's width, so neither covers the other, on every built-in
/// face in every mode (module-faces.md, A handle is a hit target). A number
/// box, as the EQ's frequencies are, always shows its value and keeps its name.
#[test]
fn both_values_of_a_held_handle_show_whole() {
    let style = &kudelma_style::DARK;
    let mut cut = std::collections::BTreeSet::new();
    let mut shown = std::collections::BTreeSet::new();
    for d in kudelma_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            let faces = tile.panel.widgets.iter().filter_map(|widget| widget.face());
            for handle in faces.flat_map(|face| &face.handles) {
                let twins: Vec<usize> = handle.axes.iter().map(|axis| axis.twin).collect();
                let &[first, second] = twins.as_slice() else {
                    continue;
                };
                if first == second {
                    continue;
                }
                kudelma_canvas::for_each_tile_text(&tile, style, |item| {
                    let kudelma_canvas::TextKind::Caption(index) = item.kind else {
                        return;
                    };
                    if !twins.contains(&index) || !tile.panel.widgets[index].value_replaces_caption() {
                        return;
                    }
                    let param = d
                        .control_param(&d.panel.widgets[index], &values)
                        .expect("a twin's parameter");
                    let spec = d.spec_at(param, &values).expect("its spec");
                    let cell = tile.widget_bounds(index).expect("a shown control").width;
                    for step in 0..=200u8 {
                        let value = spec.clamp(spec.denormalize(f32::from(step) / 200.0));
                        let text = crate::param::format(&spec, value);
                        let active = [(first, text.as_str()), (second, text.as_str())];
                        let text = item
                            .caption_replacement(&tile, style, &active, None)
                            .expect("a value for its caption");
                        if text.contains('…') || kudelma_canvas::text_width(&text, item.size) > cell {
                            cut.insert((d.id, spec.name, text.into_owned()));
                        }
                    }
                    shown.insert((d.id, spec.name));
                });
            }
        }
    }
    for param in [
        param!(kudelma_modules::filter::SVF, "cutoff"),
        param!(kudelma_modules::filter::SVF, "resonance"),
        param!(kudelma_modules::pattern::ESCAPE_TIME, "x"),
        param!(kudelma_modules::pattern::ESCAPE_TIME, "y"),
    ] {
        assert!(shown.contains(&(param.descriptor().id, param.name())), "{shown:?}");
    }
    assert!(cut.is_empty(), "values that do not fit: {cut:?}");
}

/// The hover text of a handle that moves two settings says both names and
/// both values on one line. At their longest values the line fits the widest
/// hover text, on every built-in face in every mode, so it wraps only on a
/// narrow canvas (module-faces.md, A handle is a hit target).
#[test]
fn a_two_setting_handles_hover_line_fits_its_box() {
    let hover = &kudelma_style::DARK.canvas.hover;
    let room = hover.max_width - 2.0 * hover.padding;
    let mut wide = std::collections::BTreeSet::new();
    let mut measured = std::collections::BTreeSet::new();
    for d in kudelma_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            let faces = tile.panel.widgets.iter().filter_map(|widget| widget.face());
            for handle in faces.flat_map(|face| &face.handles) {
                let [first, second] = handle.axes.as_slice() else {
                    continue;
                };
                if first.twin == second.twin {
                    continue;
                }
                // Each setting at the value whose name and number are widest.
                let longest = [first, second].map(|axis| {
                    let widget = &d.panel.widgets[axis.twin];
                    let param = d.control_param(widget, &values).expect("a twin's parameter");
                    let spec = d.spec_at(param, &values).expect("its spec");
                    let title = tile.panel.widgets[axis.twin].hover_title();
                    let name = if title.is_empty() { &axis.label } else { title };
                    (0..=200u8)
                        .map(|step| {
                            let value = spec.clamp(spec.denormalize(f32::from(step) / 200.0));
                            format!("{name} {}", crate::param::format(&spec, value))
                        })
                        .max_by(|a, b| {
                            let width = |text: &str| kudelma_canvas::text_width(text, hover.text);
                            width(a).total_cmp(&width(b))
                        })
                        .expect("a value")
                });
                let line = longest.join(", ");
                if kudelma_canvas::text_width(&line, hover.text) > room {
                    wide.insert((d.id, line));
                }
                measured.insert(d.id);
            }
        }
    }
    for id in [
        kudelma_modules::eq::EQ.id,
        kudelma_modules::filter::formant::FORMANT.id,
        kudelma_modules::filter::SVF.id,
    ] {
        assert!(measured.contains(id), "{measured:?}");
    }
    assert!(wide.is_empty(), "lines wider than {room} px: {wide:?}");
}
