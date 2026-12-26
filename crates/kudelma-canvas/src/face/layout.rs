//! Where each part of a face goes in its tile: the plot, the readouts and the
//! places on the plot (module-faces.md).

use super::*;

impl FaceLayout {
    /// The layout of a face in `rect`, at the Full step. A taps face keeps
    /// a row under its axis for the ticks' labels, as a transfer face does
    /// for its ends' labels, and a taps face leaves its readouts
    /// out under the size that holds them, where its words keep their
    /// values: each row past the first needs one row's height more
    /// (module-faces.md, The taps face, Readouts).
    pub fn new(rect: Rect, face: &FaceView) -> Self {
        let taps = matches!(face.archetype, Archetype::Taps { .. });
        let [width, height] = DARK.faces.min.taps_readouts;
        let rows = face.readout_rows_in(rect.width - 2.0 * WELL_PADDING);
        let height = height + f32::from(rows.saturating_sub(1)) * READOUT_ROW;
        let readout_rows = if taps && (rect.width < width || rect.height < height) {
            0
        } else {
            rows
        };
        let mut layout = Self {
            archetype: face.archetype,
            ..Self::sized(rect, face.legend_rows(), readout_rows, face.archetype.min_size())
        };
        // A taps face and a transfer face keep a row under the plot for
        // their axis's labels; a transfer face's clears a handle on its
        // floor too.
        let band = match face.archetype {
            Archetype::Taps { .. } => taps::LABEL_BAND,
            Archetype::Transfer { ends: true, .. } => transfer::LABEL_BAND,
            Archetype::Split => split::LABEL_BAND,
            Archetype::Slopes => slopes::LABEL_BAND,
            _ if face.frequency_axis() => FREQUENCY_BAND,
            _ => 0.0,
        };
        layout.plot.height = (layout.plot.height - band).max(0.0);
        // Over bars, the wave has the bars' own edges, and a row under it
        // for its words.
        if face.bars_below > 0 {
            let side = DARK.faces.levels.pad;
            layout.plot = Rect::new(
                Point::new(rect.x + side, rect.y + WELL_PADDING),
                Size::new(
                    (rect.width - 2.0 * side).max(0.0),
                    (rect.height - WELL_PADDING - DARK.faces.levels.words).max(0.0),
                ),
            );
        }
        if let Archetype::NumberLine { named: true } = face.archetype {
            layout.plot = number_line::band_plot(layout.plot, layout.well());
        }
        // A split face keeps a row over its plot too, for the tone's name.
        if matches!(face.archetype, Archetype::Split) {
            layout.plot.y += split::TOP_BAND;
            layout.plot.height = (layout.plot.height - split::TOP_BAND).max(0.0);
        }
        // A sweep face keeps a column left of its plot for its axis's labels.
        if matches!(face.archetype, Archetype::Sweep) {
            let column = sweep::label_column().min(layout.plot.width);
            layout.plot.x += column;
            layout.plot.width -= column;
        }
        if matches!(face.archetype, Archetype::Slice) {
            layout.plot.y -= DARK.faces.slice.raise;
        }
        if matches!(face.archetype, Archetype::Stems) {
            layout.plot = stems::plot(&layout);
        }
        // A signed taps face keeps a column left of its plot for the direct
        // sound, which has no place on a log axis.
        let direct = taps::direct_room(&layout);
        layout.plot.x += direct;
        layout.plot.width -= direct;
        // A plot starts under its face's title band, so no handle sits
        // under the mode or Loop (module-faces.md, The title band).
        // A handle at full level clears the band's controls, which are as
        // tall as a button and inset from the well's top by `space.row`,
        // by `band_clear`.
        if face.archetype.band() > 0 {
            let inset = if matches!(face.archetype, Archetype::Rows { .. }) {
                // Rows have no handles, and the squares over them fill
                // their band, with room at its foot.
                (layout.band_foot() - layout.plot.y).max(0.0)
            } else {
                let controls_bottom = DARK.chrome.space.row + DARK.canvas.controls.button_height;
                let top = controls_bottom + DARK.faces.band_clear + DARK.faces.handle.size * 0.5;
                (top - HANDLE_MARGIN).max(0.0)
            };
            layout.plot.y += inset;
            layout.plot.height = (layout.plot.height - inset).max(0.0);
            // Too short a plot under the band shows the line as text.
            if layout.plot.height < DARK.faces.min.band_plot {
                layout.fits = false;
            }
        }
        // A state space's two coordinates share one scale, so it is square,
        // in the middle of its room (module-faces.md, The shape form).
        if matches!(face.archetype, Archetype::StateSpace { .. }) {
            layout.plot = crate::trace::square_in(layout.plot);
        }
        // A transfer plot is read by its slopes, so it is square: the same
        // px per dB across and up, the 1:1 line at 45 degrees. It stands at
        // the left, and its words at its right, one fact a line
        // (module-faces.md, rule G8 on a transfer face).
        if matches!(face.archetype, Archetype::Transfer { .. }) && layout.plot.width > layout.plot.height {
            layout.plot.width = layout.plot.height;
            let x = layout.plot.x + layout.plot.width + DARK.faces.curve.words_gap;
            let right = layout.area.x + layout.area.width - WELL_PADDING;
            layout.words =
                (right > x).then(|| Rect::new(Point::new(x, layout.plot.y), Size::new(right - x, layout.plot.height)));
        }
        layout
    }

    /// The foot of the title band, for a band that its controls fill.
    fn band_foot(&self) -> f32 {
        self.area.y + f32::from(self.archetype.band()) * DARK.canvas.tile.grid
    }

    /// Where a face too small for its picture writes its spoken line:
    /// `inner`, the area inside its padding, starting below its title
    /// band's controls when it has a band, as they stay on the face
    /// (module-faces.md, The title band).
    pub(crate) fn text_area(&self, inner: Rect) -> Rect {
        if self.archetype.band() == 0 {
            return inner;
        }
        let top = if matches!(self.archetype, Archetype::Rows { .. }) {
            self.band_foot()
        } else {
            self.area.y + DARK.chrome.space.row + DARK.canvas.controls.button_height + DARK.faces.band_clear
        };
        let top = top.max(inner.y);
        Rect::new(
            Point::new(inner.x, top),
            Size::new(inner.width, (inner.y + inner.height - top).max(0.0)),
        )
    }

    /// The layout of a face in `rect` at the Reduced step. A response curve
    /// draws no legend and no readouts there, so its graph takes their
    /// rows: a zoom step changes the detail, not the size, and the graph
    /// fills the box it keeps (module-faces.md, SVF's responses). Every
    /// other face keeps its Full layout.
    /// So does a measured one, whose trace lays out one plot at every step.
    pub fn reduced(rect: Rect, face: &FaceView) -> Self {
        match face.archetype {
            Archetype::ResponseCurve if face.measured => Self::new(rect, face),
            Archetype::ResponseCurve => Self::curve(rect, 0),
            Archetype::NumberLine { .. }
            | Archetype::Bar
            | Archetype::Lamps { .. }
            | Archetype::Parts { .. }
            | Archetype::Fork { .. }
            | Archetype::Voices
            | Archetype::Fan
            | Archetype::TimeTrace { .. }
            | Archetype::StateSpace { .. }
            | Archetype::Splits
            | Archetype::PhaseRing(_)
            | Archetype::Taps { .. }
            | Archetype::Chain
            | Archetype::ChordKeys
            | Archetype::Body { .. }
            | Archetype::Rows { .. }
            | Archetype::Contour { .. }
            | Archetype::Transfer { .. }
            | Archetype::Waveform
            | Archetype::Slice
            | Archetype::Stems
            | Archetype::Split
            | Archetype::Slopes
            | Archetype::Sweep
            | Archetype::Notes => Self::new(rect, face),
        }
    }

    /// The layout of a face in `rect` as it is drawn: at the Full step or at
    /// Reduced, and with a row for its snapshot's age where it shows one
    /// (`aged`; only a measured face has a snapshot).
    pub(crate) fn drawn(rect: Rect, face: &FaceView, full: bool, aged: bool) -> Self {
        let mut layout = if full {
            Self::new(rect, face)
        } else {
            Self::reduced(rect, face)
        };
        layout.plot = crate::trace::over_age_row(layout.plot, aged && face.measured);
        layout
    }

    /// The layout of a response curve with `readout_rows` rows of readouts
    /// in `rect`.
    pub fn curve(rect: Rect, readout_rows: u8) -> Self {
        Self::sized(rect, 0, readout_rows, MIN_SIZE)
    }

    /// The layout in `rect` of a face with `legend_rows` rows of legend,
    /// `readout_rows` rows of readouts, and a smallest size of `min`.
    fn sized(rect: Rect, legend_rows: u8, readout_rows: u8, min: [f32; 2]) -> Self {
        let row = f32::from(readout_rows) * READOUT_ROW;
        let legend = f32::from(legend_rows) * LEGEND_ROW;
        let plot = Rect::new(
            Point::new(rect.x + HANDLE_MARGIN, rect.y + HANDLE_MARGIN),
            Size::new(
                (rect.width - 2.0 * HANDLE_MARGIN).max(0.0),
                (rect.height - 2.0 * HANDLE_MARGIN - legend - row).max(0.0),
            ),
        );
        let readouts = (readout_rows > 0).then(|| {
            Rect::new(
                Point::new(rect.x + WELL_PADDING, rect.y + rect.height - WELL_PADDING - row),
                Size::new((rect.width - 2.0 * WELL_PADDING).max(0.0), row),
            )
        });
        let legend = (legend_rows > 0).then(|| {
            Rect::new(
                Point::new(
                    rect.x + WELL_PADDING,
                    rect.y + rect.height - WELL_PADDING - row - legend,
                ),
                Size::new((rect.width - 2.0 * WELL_PADDING).max(0.0), legend),
            )
        });
        Self {
            readout_rows,
            area: rect,
            plot,
            legend,
            readouts,
            words: None,
            fits: rect.width >= min[0] && rect.height >= min[1],
            archetype: Archetype::ResponseCurve,
        }
    }

    /// The world point at `x` across and `y` up the axes, each from 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.plot.x + x.clamp(0.0, 1.0) * self.plot.width,
            self.plot.y + (1.0 - y.clamp(0.0, 1.0)) * self.plot.height,
        )
    }

    /// The centre of a handle at `place`: its point, or over it where it is
    /// lifted. The mark, the press target, and the focus ring are round it.
    pub fn handle_centre(&self, place: HandlePlace) -> Point {
        let point = self.handle_point(place);
        place
            .lifted
            .map_or(point, |side| handle::lifted(point, self.plot, side))
    }

    /// How a lifted handle at `place` stands now: for [`Lift::Upright`], the
    /// side it is on, and else its own way.
    pub fn handle_side(&self, place: HandlePlace) -> Option<Lift> {
        place
            .lifted
            .map(|lift| handle::side(self.handle_point(place), self.plot, lift))
    }

    /// The point a handle moves: on a phase ring, by its phase and its
    /// radius; else by its place on the axes.
    pub fn handle_point(&self, place: HandlePlace) -> Point {
        match self.archetype {
            Archetype::PhaseRing(_) => phase_ring::handle_centre(self, place),
            Archetype::Taps { .. } => taps::handle_centre(self, place),
            Archetype::Waveform => wave::handle_centre(self, place),
            Archetype::Body { round: true } => body::handle_centre(self, place),
            Archetype::Sweep => sweep::handle_centre(self, place),
            Archetype::Notes => notes::handle_point(self, place),
            Archetype::ResponseCurve
            | Archetype::Bar
            | Archetype::Lamps { .. }
            | Archetype::Parts { .. }
            | Archetype::Fork { .. }
            | Archetype::Voices
            | Archetype::Fan
            | Archetype::TimeTrace { .. }
            | Archetype::StateSpace { .. }
            | Archetype::Splits
            | Archetype::NumberLine { .. }
            | Archetype::Chain
            | Archetype::ChordKeys
            | Archetype::Body { round: false }
            | Archetype::Slice
            | Archetype::Stems
            | Archetype::Rows { .. }
            | Archetype::Contour { .. }
            | Archetype::Split
            | Archetype::Slopes
            | Archetype::Transfer { .. } => self.at(place.x, place.y),
        }
    }

    /// Where `x`, a place across the world, stands along the axis that a
    /// handle's `x` is read on: a share of the plot's width, or on a round
    /// skin of the skin's width from its left rim. The inverse of
    /// [`Self::handle_point`] across, so a handle with a track stays under
    /// the pointer.
    pub fn handle_share(&self, x: f32) -> f32 {
        self.handle_share_along(x)
    }

    /// Where `y`, a height in the world, stands along the axis that an
    /// upright handle's `y` is read on: a share of the plot's height from
    /// its bottom. The inverse of [`Self::at`] up, so an upright handle with
    /// a track stays under the pointer, as a hi-hat's top plate does.
    pub fn handle_share_up(&self, y: f32) -> f32 {
        (self.plot.y + self.plot.height - y) / self.plot.height.max(f32::EPSILON)
    }

    /// [`Self::handle_share`]'s working.
    fn handle_share_along(&self, x: f32) -> f32 {
        let (from, width) = match self.archetype {
            Archetype::Body { round: true } => body::handle_span(self),
            _ => (self.plot.x, self.plot.width),
        };
        (x - from) / width.max(f32::EPSILON)
    }

    /// Slot `index` of the legend: two to a row, by rows, in output order.
    pub fn legend_slot(&self, index: usize) -> Option<Rect> {
        let legend = self.legend?;
        let width = legend.width / LEGEND_COLUMNS as f32;
        Some(Rect::new(
            Point::new(
                legend.x + (index % LEGEND_COLUMNS) as f32 * width,
                legend.y + (index / LEGEND_COLUMNS) as f32 * LEGEND_ROW,
            ),
            Size::new(width, LEGEND_ROW),
        ))
    }

    /// The well as it is drawn: the area, less its inset at each side.
    pub(crate) fn well(&self) -> Rect {
        let (rect, inset) = (self.area, DARK.faces.well.inset);
        Rect::new(
            Point::new(rect.x + inset, rect.y),
            Size::new((rect.width - 2.0 * inset).max(0.0), rect.height),
        )
    }

    /// A handle's drawn square.
    pub fn handle_rect(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_SIZE)
    }

    /// The square round a handle that takes a press: at least 24 px at 100%
    /// zoom (visual-system.md, the floors).
    pub fn handle_target(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_TARGET)
    }
}
