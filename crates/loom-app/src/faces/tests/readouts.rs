//! Tests for where a face's readouts are painted: a label and its number
//! keep a measured space between them (module-faces.md, G8).

use super::*;
use loom_canvas::{Camera, CanvasInput, Still};
use loom_ui::paint::testing::{Painted, Recorder};
use loom_ui::paint::{Align, IconRun, Painter, Quad, Segment, TextRun, Typesetter};
use loom_ui_core::{Point, Rect, Size, TextMeasure, TextStyle};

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

    fn shadow(&mut self, shadow: loom_ui::paint::Shadow) {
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
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        if face.kind != loom_core::FaceKind::ResponseCurve {
            continue;
        }
        let values: [fn(&loom_core::ParamSpec) -> f32; 3] = [|p| p.min, |p| p.max, |p| p.default];
        for value in values {
            let mut app = crate::tests::app();
            let c = &mut app.session.controller;
            let module = c.add_module(d.id).unwrap();
            for spec in face
                .handle_params()
                .filter_map(|p| d.params.iter().find(|s| s.name == p))
            {
                c.set_param_named(module, spec.name, value(spec)).unwrap();
            }
            if d.param_index("bands").is_some() {
                // Crossover's High split shows with three bands.
                c.set_param_named(module, "bands", 1.0).unwrap();
            }
            app.commit();
            app.refresh_values();
            for (h, handle) in face.handles.iter().enumerate() {
                let tile = app.session.scene.module(module.0).expect("its tile").clone();
                let row_end = tile.widget_bounds(index).expect("its face").x + tile.widget_bounds(index).unwrap().width
                    - loom_style::DARK.faces.well.padding;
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
                for spec in handle.params().filter_map(|p| d.params.iter().find(|s| s.name == p)) {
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
                        ] if *a == spec.label && *b == words && label.align == Align::Left && number.style.tabular => {
                            Some((*label, *number))
                        }
                        _ => None,
                    });
                    let Some((label, number)) = pair else {
                        let shown: Vec<_> = texts.iter().filter_map(|p| p.as_text()).collect();
                        cut.push(format!("{what}: {shown:?}"));
                        continue;
                    };
                    assert_eq!(number.align, Align::Right, "{what}");
                    let number_start = number.anchor.x - (painter.width)(&words, number.style);
                    all.push(Readout {
                        label_end: label.anchor.x + (painter.width)(spec.label, label.style),
                        number_start,
                        number_end: number.anchor.x,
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

/// With the text the window draws, at every zoom, a number starts at least
/// one space after its label, at its smallest, its largest, and its first
/// value (module-faces.md, G8). The gaps only: how wide a word is differs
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
                gap >= readout.space - 0.01,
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
        let at_eleven = known.map_or_else(|| loom_canvas::text_width(words, LABEL_SIZE), |(_, width)| *width);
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
