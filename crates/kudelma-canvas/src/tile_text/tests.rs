use super::*;
use crate::scene::{HoverText, PanelView, PortShape, PortView, Scene, WidgetView};

fn port(label: &str) -> PortView {
    PortView {
        label: label.into(),
        hover: HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    }
}

fn widget(kind: WidgetViewKind, x: u8, y: u8, label: &str) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y,
        label: label.into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    }
}

fn module() -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 1,
        title: "Filter".into(),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(24.0, 36.0),
        inputs: vec![port("In"), port("Cutoff")],
        outputs: vec![port("Lowpass"), port("Bandpass")],
        panel: PanelView {
            width: 12,
            height: 8,
            widgets: vec![
                widget(WidgetViewKind::Knob { steps: 0 }, 0, 0, "Cutoff"),
                widget(WidgetViewKind::Knob { steps: 0 }, 3, 0, "Resonance"),
                widget(WidgetViewKind::LIGHT, 8, 0, "level"),
                widget(WidgetViewKind::TOGGLE, 0, 3, "Drive"),
                widget(
                    WidgetViewKind::Select {
                        icons: Vec::new(),
                        held: &[],
                        options: vec!["12".into(), "24".into()],
                        app: None,
                        name: crate::NameSide::Above,
                    },
                    3,
                    3,
                    "Slope",
                ),
                widget(
                    WidgetViewKind::Meter {
                        zero: 0.0,
                        clips: false,
                        strip: false,
                    },
                    9,
                    2,
                    "Out",
                ),
            ],
            ..PanelView::default()
        },
    }
}

fn items(module: &ModuleView) -> Vec<TextItem<'_>> {
    let mut items = Vec::new();
    for_each(module, &kudelma_style::DARK, |item| items.push(item));
    items
}

/// Port labels and their hover bounds follow the markers on resized tiles.
#[test]
fn resized_port_labels_follow_port_positions() {
    let mut module = module();
    module.size = Some((40, 30));
    for item in items(&module) {
        if let TextKind::Port(port) = item.kind {
            let point = if port.output {
                module.output_position(port.index)
            } else {
                module.input_position(port.index)
            };
            assert_eq!(item.anchor.y, point.y);
            let scene = Scene::new(vec![module.clone()], Vec::new());
            assert_eq!(
                port_label_at(&scene, &kudelma_style::DARK, item.bounds().center()),
                Some(port)
            );
        }
    }
}

/// A caption that fits its widget is centred on it. A longer one may
/// move toward empty space, but its centre stays over its widget.
#[test]
fn captions_are_centred_on_their_widgets() {
    // #92: a caption is centred on its widget, not anchored at the
    // widget's left edge.
    let module = module();
    for item in items(&module) {
        if let TextKind::Caption(index) = item.kind {
            let widget = module.widget_bounds(index).unwrap();
            let text = item.bounds();
            if text_width(&item.content, LABEL_SIZE) <= widget.width {
                assert!(
                    (text.center_x() - widget.center_x()).abs() < 1e-3,
                    "{}: text centre {} vs widget centre {}",
                    item.content,
                    text.center_x(),
                    widget.center_x()
                );
            } else {
                assert!(
                    (widget.x..=widget.x + widget.width).contains(&text.center_x()),
                    "{} moved off its widget",
                    item.content
                );
            }
        }
    }
}

/// A caption with empty space beside it grows into it instead of being
/// cut (#455). Resonance has a light on its right, whose caption is on
/// another line, and Cutoff's caption on its left, so it moves a little
/// right, toward the space, and stays over its knob.
#[test]
fn a_caption_grows_into_empty_space() {
    let module = module();
    let resonance = items(&module)
        .into_iter()
        .find(|item| item.kind == TextKind::Caption(1))
        .expect("the Resonance caption");
    let knob = module.widget_bounds(1).unwrap();
    assert_eq!(resonance.content, "Resonance");
    assert!(resonance.bounds().width > knob.width, "wider than its knob");
    assert!(resonance.anchor.x > knob.center_x(), "moved toward the space");
    assert!(resonance.anchor.x < knob.x + knob.width, "still over its knob");
}

#[test]
fn every_text_stays_inside_its_tile() {
    let module = module();
    let tile = module.bounds();
    for item in items(&module) {
        let text = item.bounds();
        assert!(
            text.x >= tile.x
                && text.x + text.width <= tile.x + tile.width
                && text.y >= tile.y
                && text.y + text.height <= tile.y + tile.height,
            "{:?} {:?} spills out of {tile:?}: {text:?}",
            item.kind,
            item.content
        );
    }
}

#[test]
fn port_labels_sit_on_their_rows_beside_their_ports() {
    let module = module();
    for item in items(&module) {
        let TextKind::Port(port) = item.kind else {
            continue;
        };
        let at = if port.output {
            module.output_position(port.index)
        } else {
            module.input_position(port.index)
        };
        assert_eq!(item.anchor.y, at.y, "{} on its port's row", item.content);
        let text = item.bounds();
        assert!(
            text.width <= module.label_width(port.output, port.index) + 1e-3,
            "{} fits its column",
            item.content
        );
        // Inputs read from the left edge, outputs end at the right edge.
        if port.output {
            assert!(text.x + text.width <= at.x);
        } else {
            assert!(text.x >= at.x);
        }
    }
}

#[test]
fn bars_sit_inside_their_text() {
    let module = module();
    for item in items(&module) {
        let (text, bar) = (item.bounds(), item.bar());
        assert_eq!((bar.x, bar.width), (text.x, text.width), "{}", item.content);
        assert!(bar.y > text.y && bar.y + bar.height < text.y + text.height);
        assert!(bar.width > 0.0 && bar.height > 0.0);
    }
}

#[test]
fn labels_are_found_under_the_pointer() {
    let scene = Scene::new(vec![module()], Vec::new());
    let module = &scene.modules()[0];
    let lowpass = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let mut label = None;
    for_each(module, &kudelma_style::DARK, |item| {
        if item.kind == TextKind::Port(lowpass) {
            label = Some(item.bounds());
        }
    });
    let label = label.unwrap();
    assert_eq!(
        port_label_at(&scene, &kudelma_style::DARK, label.center()),
        Some(lowpass)
    );
    // Empty panel space and the header are not labels.
    let knob = module.widget_bounds(0).unwrap();
    assert_eq!(port_label_at(&scene, &kudelma_style::DARK, knob.center()), None);
    assert_eq!(
        port_label_at(
            &scene,
            &kudelma_style::DARK,
            Point::new(module.bounds().center_x(), module.bounds().y + 2.0)
        ),
        None
    );
    assert_eq!(
        port_label_at(&scene, &kudelma_style::DARK, Point::new(-500.0, -500.0)),
        None
    );

    // A tile on top that covers the label but has no label there
    // itself: the label still hovers, as it is drawn above both.
    let mut cover = self::module();
    cover.id = 2;
    cover.inputs.clear();
    cover.outputs.clear();
    cover.position = Point::new(label.x - 60.0, label.y - 40.0);
    let overlapped = Scene::new(vec![self::module(), cover], Vec::new());
    assert!(overlapped.modules()[1].bounds().contains(label.center()));
    assert_eq!(
        port_label_at(&overlapped, &kudelma_style::DARK, label.center()),
        Some(lowpass)
    );
}

/// An input with a clock mark has its label moved right, clear of the
/// mark, and the label keeps within its column.
#[test]
fn a_clock_mark_moves_the_input_label_clear_of_it() {
    let plain = module();
    let mut marked = module();
    marked.inputs[1].follows_transport = Some(crate::scene::TransportSignal::BarPhase);
    fn label(m: &ModuleView, index: usize) -> TextItem<'_> {
        items(m)
            .into_iter()
            .find(|item| {
                item.kind
                    == TextKind::Port(PortRef {
                        module: 1,
                        output: false,
                        index,
                    })
            })
            .unwrap()
    }
    let (before, after) = (label(&plain, 1), label(&marked, 1));
    assert_eq!(
        after.anchor.x,
        before.anchor.x + kudelma_style::DARK.canvas.clock_mark.space
    );
    assert_eq!(after.anchor.x + after.width, before.anchor.x + before.width);
    // The mark's reach, from the `canvas.clock_mark` tokens: its short
    // hand to the right and half a hand to the left. It sits clear of both
    // the jack's activity ring and the label.
    let tokens = &kudelma_style::DARK.canvas.clock_mark;
    let (right, left) = (tokens.short, tokens.hand * 0.5);
    let mark = marked.clock_mark_centre(1).unwrap();
    let ring = kudelma_style::DARK.activity_ring(marked.inputs[1].shape) * 0.5;
    assert!(mark.x + right < after.bounds().x);
    assert!(mark.x - left > marked.input_position(1).x + ring);
    // The other input has no mark and keeps its place.
    assert_eq!(label(&marked, 0), label(&plain, 0));
    assert_eq!(marked.clock_mark_centre(0), None);
}

/// A number's text item sits in its box and leaves room for a tempo, so
/// "120.0" is not cut (panel-widgets.md, Number).
#[test]
fn a_number_box_holds_a_tempo_whole() {
    let rect = Rect::new(Point::ORIGIN, Size::new(5.0 * GRID, 3.0 * GRID));
    let (anchor, _, width) = value_text_place(
        &WidgetViewKind::Number {
            key_step: 0.0,
            steps: 0,
            symbol: None,
            name: crate::NameSide::Above,
        },
        rect,
        &kudelma_style::DARK,
    )
    .unwrap();
    assert!(control_box(rect, crate::NameSide::Above, &kudelma_style::DARK).contains(anchor));
    assert_eq!(fit_label("120.0", width, LABEL_SIZE), "120.0");
    assert_eq!(
        value_text_place(&WidgetViewKind::TOGGLE, rect, &kudelma_style::DARK),
        None
    );
}

/// The header is the icon, the name, and POLY at the right, with no family
/// word. When room is short, POLY goes first; only then is the name cut
/// (round G, G3).
#[test]
fn the_header_drops_poly_before_it_cuts_the_name() {
    let kinds = |m: &ModuleView| -> Vec<(TextKind, String)> {
        items(m)
            .into_iter()
            .filter(|item| matches!(item.kind, TextKind::Title | TextKind::Badge))
            .map(|item| (item.kind, item.content.into_owned()))
            .collect()
    };
    let mut mono = module();
    mono.icon = Some("filters");
    assert_eq!(kinds(&mono), [(TextKind::Title, "Filter".to_string())]);
    let mut poly = mono.clone();
    poly.voices = 4;
    assert_eq!(
        kinds(&poly),
        [
            (TextKind::Title, "Filter".to_string()),
            (TextKind::Badge, POLY.to_string())
        ]
    );
    let badge = items(&poly).into_iter().find(|i| i.kind == TextKind::Badge).unwrap();
    assert_eq!(badge.align, Align::Right);
    assert_eq!(badge.size, kudelma_style::DARK.canvas.text.badge);
    assert!(badge.bounds().x + badge.bounds().width <= poly.bounds().x + poly.width());
    // On the narrowest tile, a name that leaves no room for the badge
    // keeps whole, and the badge goes.
    poly.panel.width = crate::scene::MIN_COLUMNS;
    poly.panel.widgets.clear();
    poly.title = "Filterbank Number Eleven".into();
    assert_eq!(
        kinds(&poly),
        [(TextKind::Title, "Filterbank Number Eleven".to_string())]
    );
    // A name too long for the header is cut with "…", with no badge.
    poly.title = "A very long module name indeed".into();
    let cut = kinds(&poly);
    assert_eq!(cut.len(), 1);
    assert!(cut[0].1.ends_with('…'), "{cut:?}");
}

/// Port labels, captions, a knob's value in place of its caption, options,
/// and box values are all set at `canvas.text.label`, 11 at 100% zoom; the
/// title at `canvas.text.title` and a badge at `canvas.text.badge`
/// (visual-system.md, Module anatomy).
#[test]
fn every_tile_text_takes_its_token_size() {
    let mut m = module();
    m.voices = 2;
    m.panel.width = 20;
    let text = &kudelma_style::DARK.canvas.text;
    for item in items(&m) {
        let want = match item.kind {
            TextKind::Title => text.title,
            TextKind::Badge => text.badge,
            _ => text.label,
        };
        assert_eq!(item.size, want, "{:?}", item.kind);
        let replaced = item.caption_replacement(&m, &kudelma_style::DARK, Some((0, "1.2 kHz")), None);
        if replaced.is_some() {
            assert_eq!(item.size, text.label);
        }
    }
    assert_eq!(text.label, 14.0, "the least text on a tile");
}

/// A designed panel's labels and the titles of its frames are cut to their
/// room, a title in its frame's top row, and no caption grows over either.
/// A frame with no title has no text.
#[test]
fn a_designed_panels_labels_and_titles_have_their_room() {
    let mut module = module();
    let label = |text: &str, x, y, width| crate::scene::LabelView {
        x,
        y,
        width,
        centred: false,
        text: text.into(),
        before: 0,
        frames_before: 0,
        frame: None,
    };
    let frame = |title: &str, y| crate::scene::FrameView {
        x: 0,
        y,
        width: 6,
        height: 3,
        title: title.into(),
        widgets: 0..0,
    };
    module.panel.height = 20;
    module.panel.labels = vec![label("Mix", 0, 18, 2), label("A long label here", 3, 18, 4)];
    module.panel.frames = vec![frame("Filter", 10), frame("", 14)];
    let found = items(&module);
    let text = |kind| found.iter().find(|item| item.kind == kind);
    let mix = text(TextKind::Label(0)).expect("the label");
    assert_eq!(mix.content, "Mix");
    let room = module.label_bounds(0).unwrap();
    assert!(room.contains(mix.bounds().center()));
    assert_ne!(
        text(TextKind::Label(1)).expect("the long label").content,
        "A long label here"
    );
    // A centred label stands in the middle of its room.
    let mut centred = module.clone();
    centred.panel.labels[0].centred = true;
    let found_centred = items(&centred);
    let middle = found_centred
        .iter()
        .find(|item| item.kind == TextKind::Label(0))
        .unwrap();
    assert!((middle.bounds().center().x - room.center().x).abs() < 1e-3);
    assert!(mix.bounds().center().x < room.center().x);
    let title = text(TextKind::FrameTitle(0)).expect("the title");
    assert_eq!(title.content, "Filter");
    let border = module.frame_bounds(0).unwrap();
    assert!((title.bounds().center().y - (border.y + GRID * 0.5)).abs() < 1e-3);
    assert!(text(TextKind::FrameTitle(1)).is_none());

    // Resonance's caption is wider than its knob and moves toward the space
    // beside it, until a label takes that space.
    let wide = |module: &ModuleView| {
        items(module)
            .into_iter()
            .find(|item| item.kind == TextKind::Caption(1))
            .expect("the Resonance caption")
            .bounds()
    };
    module.panel.labels = vec![label("Beside", 6, 2, 3)];
    let taken = module.label_bounds(0).unwrap();
    let caption = wide(&module);
    assert!(caption.x + caption.width <= taken.x + 1e-3, "{caption:?} {taken:?}");
}

/// A step grid of `names`, one gate lane for each, 4 steps across, on a
/// panel of its own.
fn grid_of(names: &[&str]) -> ModuleView {
    let lanes = names
        .iter()
        .map(|name| crate::GridLaneView {
            label: (*name).into(),
            form: crate::LaneForm::Gates,
            kind: None,
        })
        .collect();
    let view = crate::GridView {
        layout: Default::default(),
        lanes,
        across: 4,
        steps: 4,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
    };
    let mut module = module();
    module.panel = PanelView {
        width: 11,
        height: 5,
        widgets: vec![widget(WidgetViewKind::Grid(Box::new(view)), 0, 0, "")],
        ..PanelView::default()
    };
    module
}

/// The same grid as the larger view draws it.
fn larger_grid_of(names: &[&str]) -> ModuleView {
    let mut module = grid_of(names);
    let WidgetViewKind::Grid(view) = &mut module.panel.widgets[0].kind else {
        panic!("a grid");
    };
    **view = view.enlarged();
    module
}

/// A grid of more than one lane names each in a column left of its cells,
/// level with its lane and cut with "…" to fit; a grid of one lane has no
/// column, since its caption names it.
#[test]
fn a_larger_grid_names_its_lanes_in_a_column() {
    let module = larger_grid_of(&["Kick", "Open hi-hat with a long tail"]);
    let rect = module.widget_bounds(0).unwrap();
    let names: Vec<_> = items(&module)
        .into_iter()
        .filter(|item| matches!(item.kind, TextKind::Option(0, _)))
        .collect();
    assert_eq!(names.len(), 2);
    assert_eq!(names[0].content, "Kick");
    assert!(names[1].content.ends_with('…'), "{} is cut", names[1].content);
    let column = f32::from(crate::data_view::LABEL_UNITS) * GRID;
    for (lane, item) in names.iter().enumerate() {
        assert_eq!(item.kind, TextKind::Option(0, lane));
        let text = item.bounds();
        assert!(
            text.x >= rect.x && text.x + text.width <= rect.x + column + GRID,
            "{} stays in the column",
            item.content
        );
        let cells = rect.y + 2.0 * GRID + lane as f32 * 2.0 * GRID;
        assert_eq!(item.anchor.y, cells + GRID, "level with its lane");
    }
    assert!(
        !items(&grid_of(&["Kick", "Snare"]))
            .iter()
            .any(|item| matches!(item.kind, TextKind::Option(..))),
        "a tile's rows have no names"
    );
    let alone = grid_of(&["Kick"]);
    assert!(
        !items(&alone)
            .iter()
            .any(|item| matches!(item.kind, TextKind::Option(..)))
    );
}

/// A grid of one lane has its lane's name as its caption, centred in the
/// row under its cells, as a knob's caption sits under the knob.
#[test]
fn a_grid_of_one_lane_has_its_caption_under_its_cells() {
    let mut alone = grid_of(&["Scale"]);
    alone.panel.widgets[0].label = "Scale".into();
    let rect = alone.widget_bounds(0).unwrap();
    let caption = items(&alone)
        .into_iter()
        .find(|item| item.kind == TextKind::Caption(0))
        .expect("a caption");
    assert_eq!(caption.content, "Scale");
    let cells_end = rect.y + GRID + 2.0 * GRID;
    assert_eq!(caption.anchor.y, cells_end + GRID * 0.5, "in the row under the cells");
    assert_eq!(rect.y + rect.height, cells_end + GRID, "the grid's last row");
}

/// A value too wide for its box is shortened a step at a time, and a
/// frequency in kHz never loses its "k": 1.0 would read as 1 Hz
/// (panel-widgets.md, Number, Size).
#[test]
fn a_short_value_keeps_its_scale() {
    let short = |text: &str, room: &str| short_value(text, text_width(room, LABEL_SIZE) + 0.1, LABEL_SIZE).into_owned();
    assert_eq!(short("300 ms", "300 ms"), "300 ms", "whole where it fits");
    assert_eq!(short("300 ms", "300ms"), "300ms");
    assert_eq!(short("-12.0 dB", "-12.0"), "-12.0");
    assert_eq!(short("1.0 kHz", "1.0kHz"), "1 kHz", "a whole number keeps its space");
    assert_eq!(short("1.0 kHz", "1.0k"), "1.0k");
    assert_eq!(
        short("10.3 ms", "10ms"),
        "10ms",
        "a time keeps its unit before its decimals"
    );
    assert_eq!(short("0.53 ms", "0.5ms"), "0.5ms", "and keeps it to one figure");
    assert_eq!(short("Dark 100%", "Dark 100"), "Dark 100");
    assert_eq!(short("2 to 1", "2"), "2 to 1", "words are not a unit");
}

/// A symbol draws no caption, and its name stands over it, whole and centred,
/// while it has the focus or is held, as a touch holds it: a touch has no
/// hover (panel-widgets.md, Number, A symbol).
#[test]
fn a_symbols_name_shows_over_it_at_the_focus() {
    const LINES: crate::scene::SymbolLines = crate::scene::SymbolLines {
        rest: &[[0.0, 0.0], [1.0, 1.0]],
        lit: &[[0.0, 0.0], [0.5, 0.5]],
    };
    let mut tile = module();
    let mut attack = widget(
        WidgetViewKind::Number {
            key_step: 0.0,
            steps: 0,
            symbol: Some(LINES),
            name: crate::NameSide::Above,
        },
        0,
        5,
        "",
    );
    attack.hover.title = "Attack".into();
    tile.panel.widgets.push(attack);
    let index = tile.panel.widgets.len() - 1;
    let style = &kudelma_style::DARK;
    let caption = items(&tile)
        .into_iter()
        .find(|item| item.kind == TextKind::Caption(index))
        .expect("a place for the name");
    assert_eq!(caption.content, "", "no caption at rest");
    let rect = tile.widget_bounds(index).unwrap();
    let area = crate::controls::symbol_area(rect, style);
    assert_eq!(
        caption.anchor,
        Point::new(area.center_x(), area.center_y()),
        "over the symbol"
    );
    let shown = caption.caption_replacement(&tile, style, Some((index, "10 ms")), None);
    assert_eq!(shown.as_deref(), Some("Attack"), "its name, not its value");
    assert_eq!(caption.caption_replacement(&tile, style, None, None), None);
    assert_eq!(
        caption.caption_replacement(&tile, style, Some((0, "1 kHz")), None),
        None
    );
}

/// Under a symbol, whose box is narrow, a value keeps the space before its
/// unit and gives up decimals first, "50 ms" and "1.0 Hz", down to two
/// significant figures or to the whole number of a value of 1 or more,
/// "−6 dB", or "+0 dB" for a zero; below that it closes up, "−12dB", so
/// no number reads as another (panel-widgets.md, Number, Size; designer, 2026-12-20).
#[test]
fn a_value_under_a_symbol_keeps_the_space_before_its_unit() {
    const LINES: crate::scene::SymbolLines = crate::scene::SymbolLines {
        rest: &[[0.0, 0.0], [1.0, 1.0]],
        lit: &[[0.0, 0.0], [0.5, 0.5]],
    };
    let rect = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let kind = WidgetViewKind::Number {
        key_step: 0.0,
        steps: 0,
        symbol: Some(LINES),
        name: crate::NameSide::Above,
    };
    let (_, _, width) = value_text_place(&kind, rect, &kudelma_style::DARK).unwrap();
    let short = |text| short_value(text, width, LABEL_SIZE).into_owned();
    // Fewer decimals keep the space, down to two significant figures.
    assert_eq!(short("50.0 ms"), "50 ms");
    assert_eq!(short("1.00 Hz"), "1.0 Hz");
    assert_eq!(short("50 Hz"), "50 Hz");
    // "−12 dB" closes up in this box, by the same order (designer, 2026-12-21).
    assert_eq!(short("\u{2212}12.4 dB"), "\u{2212}12dB");
    // A value of 1 or more may drop to its whole number, with the space.
    assert_eq!(short("\u{2212}6.0 dB"), "\u{2212}6 dB");
    // A zero has no figures to lose, so it keeps its unit whole.
    assert_eq!(short("+0.0 dB"), "+0 dB");
}

mod number_fit;
mod widths;

/// A text's box follows its alignment and, for a text that stands in for
/// it, that text and anchor: a right-aligned caption ends at its anchor,
/// so a focused value's plate hides it only where the plate meets its
/// letters (panels.md, Labels use empty space before they are cut).
#[test]
fn a_caption_box_follows_its_alignment_and_its_stand_in() {
    let item = TextItem {
        kind: TextKind::Caption(0),
        content: Cow::Borrowed("Sync"),
        anchor: Point::new(100.0, 50.0),
        align: Align::Right,
        size: LABEL_SIZE,
        width: 200.0,
    };
    let own = item.bounds();
    assert!((own.x + own.width - 100.0).abs() < 1e-4, "{own:?} ends at its anchor");
    let learned = item.bounds_of("Learned name", Point::new(60.0, 50.0));
    assert!((learned.x + learned.width - 60.0).abs() < 1e-4, "{learned:?}");
    assert!(
        (learned.width - text_width("Learned name", LABEL_SIZE)).abs() < 1e-4,
        "{learned:?} is the stand-in's width"
    );
}

/// A readout with a status line draws its caption, its text, and its status
/// each on a row of its own in a cell of three rows, as Send's "Name" does,
/// and no caption in a cell of two (panel-widgets.md, Readout, Status line).
#[test]
fn a_status_readout_has_a_row_for_its_caption() {
    let lines = |rows: u8| {
        let kind = WidgetViewKind::Readout {
            lines: 0,
            width: 12,
            height: 3,
            status: true,
            strip: false,
        };
        let mut name = widget(kind, 0, 0, "Name");
        name.given_size = Some((12, rows));
        let mut tile = module();
        tile.panel = PanelView {
            width: 12,
            height: rows,
            widgets: vec![name],
            ..PanelView::default()
        };
        let top = tile.widget_bounds(0).unwrap().y;
        let line = |wanted: TextKind| {
            let items = items(&tile);
            let item = items
                .iter()
                .find(|item| item.kind == wanted && !item.content.is_empty());
            item.map(|item| (item.anchor.y - top) / GRID)
        };
        [TextKind::Caption(0), TextKind::Value(0), TextKind::Status(0)].map(line)
    };
    let lift = kudelma_style::DARK.canvas.controls.box_text_lift / GRID;
    let caption = 0.5 - kudelma_style::DARK.canvas.controls.box_caption_lift / GRID;
    assert_eq!(lines(3), [Some(caption), Some(1.5 - lift), Some(2.5)]);
    assert_eq!(lines(2), [None, Some(0.5 - lift), Some(1.5)]);
}
