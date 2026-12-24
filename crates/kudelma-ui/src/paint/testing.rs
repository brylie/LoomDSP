//! A test double for painting: a painter that records what it is given and
//! measures with a fixed width for each character.
//!
//! Built for this crate's tests, and for other crates' tests through the
//! `testing` feature, which only a dev-dependency turns on.

use super::*;

/// One thing a [`Recorder`] was given, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Painted {
    /// A piece of text, with its text copied.
    Text {
        /// The text.
        text: String,
        /// The rest of the run, with an empty text.
        run: TextRun<'static>,
    },
    /// A piece of text with spans over it, with its text and spans copied.
    Spans {
        /// The text.
        text: String,
        /// Its spans.
        spans: Vec<Span>,
        /// The rest of the run, with an empty text.
        run: TextRun<'static>,
    },
    /// A box.
    Quad(Quad),
    /// A straight mark.
    Segment(Segment),
    /// A soft shadow.
    Shadow(super::Shadow),
    /// An icon.
    Icon(super::IconRun),
    /// A layer began, cut to this rectangle.
    Begin(Rect),
    /// The layer ended.
    End,
}

impl Painted {
    /// The text, when this is a piece of text.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Painted::Text { text, .. } | Painted::Spans { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// A painter that keeps everything it is given, in order, and measures
/// every character as half the font size wide.
#[derive(Debug, Default)]
pub struct Recorder {
    /// What was painted, first to last.
    pub painted: Vec<Painted>,
}

impl Recorder {
    /// Every piece of text painted, in order.
    pub fn texts(&self) -> Vec<&str> {
        self.painted.iter().filter_map(Painted::as_text).collect()
    }
}

impl Painter for Recorder {
    fn text(&mut self, run: &TextRun<'_>) {
        self.painted.push(Painted::Text {
            text: run.text.to_string(),
            run: TextRun { text: "", ..*run },
        });
    }

    fn text_spans(&mut self, run: &TextRun<'_>, spans: &[Span]) {
        self.painted.push(Painted::Spans {
            text: run.text.to_string(),
            spans: spans.to_vec(),
            run: TextRun { text: "", ..*run },
        });
    }

    fn quad(&mut self, quad: Quad) {
        self.painted.push(Painted::Quad(quad));
    }

    fn segment(&mut self, segment: Segment) {
        self.painted.push(Painted::Segment(segment));
    }

    fn shadow(&mut self, shadow: super::Shadow) {
        self.painted.push(Painted::Shadow(shadow));
    }

    fn icon(&mut self, icon: &super::IconRun) {
        self.painted.push(Painted::Icon(*icon));
    }

    fn begin_layer(&mut self, clip: Rect) {
        self.painted.push(Painted::Begin(clip));
    }

    fn end_layer(&mut self) {
        self.painted.push(Painted::End);
    }

    /// A single-line field's parts placed by the fixed measure, as its
    /// text is, so a recording reads no font: the selection's and the
    /// composed text's boxes across their characters, the caret at its
    /// character's left edge, one line high, and the scroll a new field
    /// would take to keep the caret a margin inside its width.
    fn field_geometry(&mut self, field: &FieldText<'_>) -> Option<FieldGeometry> {
        let line = self.measure("", field.style, None).height;
        let mut x = |byte: usize| {
            self.measure(field.text.get(..byte).unwrap_or(field.text), field.style, None)
                .width
        };
        let mut boxes = |from: usize, to: usize| {
            let (left, right) = (x(from.min(to)), x(from.max(to)));
            (from != to).then(|| Rect::new(Point::new(left, 0.0), Size::new(right - left, line)))
        };
        let selection = boxes(field.anchor, field.focus).into_iter().collect();
        let preedit = field
            .preedit
            .and_then(|(from, to)| boxes(from, to))
            .into_iter()
            .collect();
        let caret_x = x(field.focus);
        let text_width = x(field.text.len());
        let margin = field.caret_margin;
        let scroll = if field.width <= 2.0 * margin {
            0.0
        } else {
            (caret_x - field.width + margin).clamp(0.0, (text_width + margin - field.width).max(0.0))
        };
        Some(FieldGeometry {
            scroll,
            text_width,
            selection,
            caret: (field.anchor == field.focus).then(|| Rect::new(Point::new(caret_x, 0.0), Size::new(1.0, line))),
            preedit,
        })
    }
}

/// Every character is half the font size wide, and a line is
/// `line_height` times the size high. Wrapping breaks after as many
/// characters as fit.
impl TextMeasure for Recorder {
    fn measure(&mut self, text: &str, style: TextStyle, wrap_width: Option<f32>) -> Size {
        let advance = style.size * 0.5;
        let characters = text.chars().count() as f32;
        let line = style.size * style.line_height;
        match wrap_width {
            Some(width) if characters * advance > width => {
                let per_line = (width / advance).floor().max(1.0);
                Size::new(per_line * advance, (characters / per_line).ceil() * line)
            }
            _ => Size::new(characters * advance, line),
        }
    }
}
