//! Tests for a face's readouts: how many rows a taps face gives them, and
//! where they are painted, a label and its number keeping a measured space
//! between them (module-faces.md, G8, The taps face, Readouts).

use super::*;
use kudelma_canvas::{Camera, CanvasInput, Still};
use kudelma_ui::paint::testing::{Painted, Recorder};
use kudelma_ui::paint::{Align, IconRun, Painter, Quad, Segment, TextRun, Typesetter};
use kudelma_ui_core::{Point, Rect, Size, TextMeasure, TextStyle};

/// A painter that records what it is given and measures text's width with
/// `width`, at the size it is drawn.
struct Measured<F> {
    /// What was painted.
    recorder: Recorder,
    /// How wide a piece of text is.
    width: F,
}

impl<F: FnMut(&str, TextStyle) -> f32> Painter for Measured<F> {
    fn text(&mut self, run: &TextRun<'_>) {
        self.recorder.text(run);
    }

    fn quad(&mut self, quad: Quad) {
        self.recorder.quad(quad);
    }

    fn segment(&mut self, segment: Segment) {
        self.recorder.segment(segment);
    }

    fn shadow(&mut self, shadow: kudelma_ui::paint::Shadow) {
        self.recorder.shadow(shadow);
    }

    fn icon(&mut self, icon: &IconRun) {
        self.recorder.icon(icon);
    }

    fn begin_layer(&mut self, clip: Rect) {
        self.recorder.begin_layer(clip);
    }

    fn end_layer(&mut self) {
        self.recorder.end_layer();
    }
}

impl<F: FnMut(&str, TextStyle) -> f32> TextMeasure for Measured<F> {
    fn measure(&mut self, text: &str, style: TextStyle, _: Option<f32>) -> Size {
        Size::new((self.width)(text, style), style.size * style.line_height)
    }
}

/// One readout as it is painted.
struct Readout {
    /// What it is of, for a failure's message.
    what: String,
    /// Where its label's text ends, in logical pixels.
    label_end: f32,
    /// Where its number's text starts.
    number_start: f32,
    /// Where its number's text ends.
    number_end: f32,
    /// The width of a space in its label's style.
    space: f32,
    /// The right end of its row.
    row_end: f32,
}

/// Every readout of every built-in response curve, with each handle's
/// values at their smallest, their largest, and as they come, as the canvas
/// paints it at `zoom` with text as wide as `width` says. Then the names of
/// those that are not painted whole.
fn painted(zoom: f32, mut width: impl FnMut(&str, TextStyle) -> f32) -> (Vec<Readout>, Vec<String>) {
    let (mut all, mut cut) = (Vec::new(), Vec::new());
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        if face.kind != kudelma_core::FaceKind::ResponseCurve {
            continue;
        }
        let values: [fn(&kudelma_core::ParamSpec) -> f32; 3] = [|p| p.min, |p| p.max, |p| p.default];
        // A handle whose second axis has a stand-in in another mode is painted
        // in both, the stand-in's own mode second.
        let stands_in = face.handles.iter().any(|handle| handle.instead.is_some());
        let passes = values
            .into_iter()
            .flat_map(|value| [(value, false), (value, true)])
            .filter(|&(_, other)| stands_in || !other);
        for (value, other) in passes {
            let mut app = crate::tests::app();
            let c = &mut app.session.controller;
            let module = c.add_module(d).unwrap();
            for spec in face
                .handle_params()
                .filter_map(|p| d.params.iter().find(|s| s.name == p))
            {
                c.set_param_named(module, spec.name, value(spec)).unwrap();
            }
            if let Some(bands) = d.param_index("bands") {
                // Crossover's High split shows with three bands, and the
                // Filter Bank's Spacing with two or more.
                c.set_param_named(module, "bands", d.params[bands].max).unwrap();
            }
            if other {
                // The comb's Depth shows in Notches.
                c.set_param_named(module, "form", 1.0).unwrap();
            }
            app.commit();
            app.refresh_values();
            for (h, handle) in face.handles.iter().enumerate() {
                // A handle with nowhere to stand has no readout, as Spacing's
                // while one band is in sight.
                let value = app.session.values.get(module.0, index).unwrap();
                if !value.face.as_ref().unwrap().handles[h].shown {
                    continue;
                }
                let tile = app.session.scene.module(module.0).expect("its tile").clone();
                let row_end = tile.widget_bounds(index).expect("its face").x + tile.widget_bounds(index).unwrap().width
                    - kudelma_style::DARK.faces.well.padding;
                let camera = Camera {
                    origin: tile.position,
                    zoom,
                };
                // A tile with the keyboard is drawn whole at any zoom, and EQ
                // shows the words of the handle the keyboard is on.
                let inside = face.handles.len() > 2;
                let still = Still {
                    camera,
                    focus: Some((module.0, index)),
                    handle: inside.then_some(h),
                    ..Still::default()
                };
                let mut painter = Measured {
                    recorder: Recorder::default(),
                    width: &mut width,
                };
                let model = app.canvas_model().still(still);
                let bounds = Rect::new(Point::ORIGIN, Size::new(4_000.0, 4_000.0));
                CanvasInput::still(&model, still, app.clock.now()).paint(&model, bounds, &mut painter);
                let node = app.session.controller.graph().node(module).unwrap();
                let hidden = if other { handle.across } else { handle.instead };
                for spec in handle
                    .params()
                    .filter(|&p| Some(p) != hidden)
                    .filter_map(|p| d.params.iter().find(|s| s.name == p))
                {
                    let words = value_words(spec, node.params[d.param_index(spec.name).unwrap()]);
                    let what = format!("{}: {} {words} at {zoom}", d.id, spec.label);
                    let texts: Vec<&Painted> = painter
                        .recorder
                        .painted
                        .iter()
                        .filter(|p| p.as_text().is_some())
                        .collect();
                    let pair = texts.windows(2).find_map(|pair| match pair {
                        [
                            Painted::Text { text: a, run: label },
                            Painted::Text { text: b, run: number },
                        ] if *a == spec.label && *b == words && label.align == Align::Left => Some((*label, *number)),
                        _ => None,
                    });
                    let Some((label, number)) = pair else {
                        let shown: Vec<_> = texts.iter().filter_map(|p| p.as_text()).collect();
                        cut.push(format!("{what}: {shown:?}"));
                        continue;
                    };
                    assert_eq!(number.align, Align::Left, "{what}");
                    all.push(Readout {
                        label_end: label.anchor.x + (painter.width)(spec.label, label.style),
                        number_start: number.anchor.x,
                        number_end: number.anchor.x + (painter.width)(&words, number.style),
                        space: (painter.width)(" ", label.style),
                        row_end: (row_end - camera.origin.x) * zoom,
                        what,
                    });
                }
            }
        }
    }
    (all, cut)
}

/// With the text the window draws, at every zoom, a number starts one space
/// after its label, beside it, at its smallest, its largest, and its first
/// value (module-faces.md, G8 and rule 8). The gaps only: how wide a word is differs
/// from one system to the next, so a readout may be cut here, and one that
/// is cut is not checked.
#[test]
fn a_readouts_number_starts_a_space_after_its_label() {
    let mut text = Typesetter::new();
    for zoom in [0.7, 1.0, 1.33, 2.0] {
        let (whole, _) = painted(zoom, |words, style| text.measure(words, style, None).width);
        assert!(!whole.is_empty(), "no readout is whole at {zoom}");
        for readout in whole {
            let gap = readout.number_start - readout.label_end;
            assert!(
                (gap - readout.space).abs() < 0.01,
                "{}: a gap of {gap}, and a space is {}",
                readout.what,
                readout.space
            );
        }
    }
}

/// The widths of the readouts' words on macOS at 11 px, the label first.
/// Noted here, so the test is the same on every system.
#[rustfmt::skip]
const MACOS_WIDTHS: &[(&str, f32)] = &[
    ("Cutoff", 28.24), ("High cut", 37.77), ("High freq", 41.15), ("High gain", 42.64),
    ("High split", 41.88), ("Low cut", 35.29), ("Low freq", 38.67), ("Low gain", 40.16),
    ("Low split", 39.40), ("Mid freq", 36.86), ("Mid gain", 38.34), ("Resonance", 50.28),
    ("+0.0 dB", 36.41), ("+24.0 dB", 42.93), ("−24.0 dB", 40.99), ("0.00", 21.80),
    ("0.20", 21.80), ("1.00", 21.80), ("10 Hz", 27.75), ("20 Hz", 27.75), ("40 Hz", 27.75),
    ("100 Hz", 34.27), ("120 Hz", 34.27), ("200 Hz", 34.27), ("800 Hz", 34.27),
    ("1.0 kHz", 35.19), ("2.0 kHz", 35.19), ("4.5 kHz", 35.19), ("8.0 kHz", 35.19),
    ("16.0 kHz", 41.71), ("20.0 kHz", 41.71), ("22.0 kHz", 41.71), (" ", 2.9),
];

/// With macOS's widths, every readout of a built-in face is whole and ends
/// inside its row: none is cut (module-faces.md, G8).
#[test]
fn every_readout_is_whole_with_the_widths_of_macos() {
    let width = |words: &str, style: TextStyle| {
        let known = MACOS_WIDTHS.iter().find(|(text, _)| *text == words);
        let at_eleven = known.map_or_else(|| kudelma_canvas::text_width(words, LABEL_SIZE), |(_, width)| *width);
        at_eleven * style.size / LABEL_SIZE
    };
    let (whole, cut) = painted(1.0, width);
    assert!(cut.is_empty(), "cut: {cut:?}");
    assert!(!whole.is_empty());
    for readout in whole {
        assert!(
            readout.number_end <= readout.row_end + 0.01,
            "{} ends at {} in a row to {}",
            readout.what,
            readout.number_end,
            readout.row_end
        );
    }
}

/// A taps face counts the readouts it shows together, Time or Note with
/// Feedback on the Delay, at their widest short forms: on its panel they
/// share one row, and at 120 px wide each takes its own, so Feedback is
/// never cut after Note. The rows follow the width the face is drawn at,
/// so a face a designed panel makes narrow takes them too. Two rows need
/// one row's height more, so at 120 × 75 px the Delay leaves them out and
/// at 120 × 90 shows both (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_has_a_row_for_each_readout_that_does_not_share_one() {
    let padding = kudelma_style::DARK.faces.well.padding;
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        if face.kind != kudelma_core::FaceKind::Taps {
            continue;
        }
        let (width, _) = d.widget_size(&d.panel.widgets[index]);
        let lines = widest_readouts(d, face);
        let room = f32::from(width) * kudelma_canvas::GRID - 2.0 * padding;
        assert_eq!(readout_rows(d, face, width), 1, "{}: {lines:?}", d.id);
        let line = lines.join("   ");
        assert!(
            kudelma_canvas::text_width(&line, LABEL_SIZE) <= room,
            "{}: {line:?}",
            d.id
        );
    }
    let delay = &fx::delay::DELAY;
    let face = delay.face().expect("the Delay's face").1;
    let lines = widest_readouts(delay, face);
    assert_eq!(lines.len(), 2, "Note length or Time, and Feedback: {lines:?}");
    assert!(
        lines[0].starts_with("Note length ") && lines[0].ends_with(", held"),
        "{lines:?}"
    );
    assert!(lines[1].starts_with("Feedback "), "{lines:?}");
    // The worst case, "Note length 2 bars dotted, held", is wider than a
    // row at 120 px, so it wraps between its label and its value: two rows
    // for it and one for Feedback (module-faces.md, The taps face,
    // Readouts). Its label and its value each fit a row, so nothing is cut.
    assert_eq!(lines[0], "Note length 2 bars dotted, held");
    assert_eq!(readout_rows(delay, face, 8), 3);
    let narrow = 8.0 * kudelma_canvas::GRID - 2.0 * padding;
    let (label, value) = lines[0].split_at("Note length".len());
    for part in [label, value.trim_start(), lines[1].as_str()] {
        let wide = kudelma_canvas::text_width(part, LABEL_SIZE);
        assert!(wide <= narrow, "{part:?} is {wide} wide in {narrow}");
    }
    // The view at the panel's own size, drawn at 120 px wide, as a
    // designed panel gives it: the rows follow the drawn width, and the
    // readouts show only where the picture keeps at least its own minimum
    // height over them.
    let (index, _) = delay.face().expect("the Delay's face");
    let (width, height) = delay.widget_size(&delay.panel.widgets[index]);
    let view = view(delay, face, width, height, &delay.default_params());
    let grid = kudelma_canvas::GRID;
    let row = kudelma_style::DARK.faces.readout_row;
    let [_, picture] = kudelma_style::DARK.faces.min.taps;
    let mut seen = false;
    for rows in 4..=12 {
        let rect = kudelma_ui_core::Rect::new(
            kudelma_ui_core::Point::ORIGIN,
            kudelma_ui_core::Size::new(8.0 * grid, rows as f32 * grid),
        );
        let layout = kudelma_canvas::FaceLayout::new(rect, &view);
        let height = layout.readouts.map_or(0.0, |r| r.height);
        assert!(height == 0.0 || height == 3.0 * row, "{rows} rows: {height}");
        if height > 0.0 {
            seen = true;
            assert!(
                rect.height - height >= picture,
                "{rows} rows: the picture keeps {picture} px"
            );
        }
    }
    assert!(seen, "some height shows all three rows");
}
