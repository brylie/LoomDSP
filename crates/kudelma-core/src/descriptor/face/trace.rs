//! What a time trace face needs from its module (module-faces.md, The time
//! trace): the signals it draws over the last seconds, how each looks, the
//! values its axis spans, and the dashed marks its settings make.

/// How many seconds every time trace shows, from its left edge to now at its
/// right: what the picture means, so part of the face, not a token
/// (module-faces.md, The time trace).
pub const TRACE_SECONDS: f32 = 2.0;

/// The most lines one time trace draws, marks included, so the face's data
/// stays small whatever a module names.
pub const MAX_TRACE_LINES: usize = 6;

/// Where a line of a time trace comes from: a port of the module. An input
/// is drawn from the output its cable comes from, and an unpatched one as a
/// flat line at its normal (ADR-0043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceFrom {
    /// An input of the module, by name.
    Input(&'static str),
    /// An output of the module, by name.
    Output(&'static str),
}

impl TraceFrom {
    /// The port's name.
    pub const fn port(self) -> &'static str {
        match self {
            Self::Input(name) | Self::Output(name) => name,
        }
    }
}

/// How a line of a time trace is drawn (module-faces.md, The time trace).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceLook {
    /// What goes in: faint, so the output reads over it.
    Faint,
    /// What comes out: bright, on top.
    Bright,
    /// A gate or a trigger: a lit bar in the lane under the plot, where it
    /// is high.
    Lane,
    /// What the input is measured against, such as Compare's B: dashed in
    /// the Modulation tint, so two inputs differ by line and lightness,
    /// never by hue (G24).
    Threshold,
}

/// One line of a time trace: where it comes from and how it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceLine {
    /// Its port.
    pub from: TraceFrom,
    /// How it is drawn.
    pub look: TraceLook,
    /// A parameter whose set value is added to the line, as Compare's
    /// Threshold is to B, so the line shows the level the module uses.
    pub plus: Option<&'static str>,
}

impl TraceLine {
    /// A faint line from an input.
    pub const fn input(name: &'static str) -> Self {
        Self {
            from: TraceFrom::Input(name),
            look: TraceLook::Faint,
            plus: None,
        }
    }

    /// A bright line from an output.
    pub const fn output(name: &'static str) -> Self {
        Self {
            from: TraceFrom::Output(name),
            look: TraceLook::Bright,
            plus: None,
        }
    }

    /// A bright line from an input: the signal a face is about when what
    /// comes out is only a gate in the lane, as Compare's A.
    pub const fn subject(name: &'static str) -> Self {
        Self {
            from: TraceFrom::Input(name),
            look: TraceLook::Bright,
            plus: None,
        }
    }

    /// A dashed threshold line from an input.
    pub const fn threshold(name: &'static str) -> Self {
        Self {
            from: TraceFrom::Input(name),
            look: TraceLook::Threshold,
            plus: None,
        }
    }

    /// The same line, with the set value of parameter `param` added.
    pub const fn plus(mut self, param: &'static str) -> Self {
        self.plus = Some(param);
        self
    }

    /// A lane under the plot from a port.
    pub const fn lane(from: TraceFrom) -> Self {
        Self {
            from,
            look: TraceLook::Lane,
            plus: None,
        }
    }
}

/// How a mark of a time trace is drawn (module-faces.md, The time trace).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkLook {
    /// A level a setting makes, such as one end of a range: dashed in the
    /// Modulation tint, as a threshold line is.
    Threshold,
    /// The edge of a band, such as a window's: a thinner, shorter dash in
    /// the tint.
    Edge,
    /// A band where the output holds or is high, filled faintly from
    /// `level` to `to`, with no edge of its own.
    Zone {
        /// The other side of the band, measured as `level` is.
        to: f32,
    },
    /// The span the output can reach, filled more faintly than a zone.
    Span {
        /// The other side of the span, measured as `level` is.
        to: f32,
    },
}

/// A mark on a time trace: a level or a band a setting makes, such as a
/// window's edges or the hold zone of hysteresis. It is flat, or, when it
/// follows a line, that line moved by `level`, as Compare's window follows
/// B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceMark {
    /// The value it marks, or how far from the line it follows.
    pub level: f32,
    /// The index in [`TraceDraw::lines`] of the line it follows, if any.
    pub follows: Option<usize>,
    /// How it is drawn.
    pub look: MarkLook,
}

impl TraceMark {
    /// A flat dashed level at `level`.
    pub const fn at(level: f32) -> Self {
        Self {
            level,
            follows: None,
            look: MarkLook::Threshold,
        }
    }

    /// A dashed band edge `offset` above the line at `line` (below for a
    /// negative one).
    pub const fn edge(line: usize, offset: f32) -> Self {
        Self {
            level: offset,
            follows: Some(line),
            look: MarkLook::Edge,
        }
    }

    /// A filled zone from `from` to `to` past the line at `line`.
    pub const fn zone(line: usize, from: f32, to: f32) -> Self {
        Self {
            level: from,
            follows: Some(line),
            look: MarkLook::Zone { to },
        }
    }

    /// A flat, faintly filled span from `from` to `to`.
    pub const fn span(from: f32, to: f32) -> Self {
        Self {
            level: from,
            follows: None,
            look: MarkLook::Span { to },
        }
    }

    /// The values it reaches past its line, or itself when flat: one for a
    /// level, both sides for a band.
    pub fn reach(&self) -> [f32; 2] {
        match self.look {
            MarkLook::Threshold | MarkLook::Edge => [self.level, self.level],
            MarkLook::Zone { to } | MarkLook::Span { to } => [self.level.min(to), self.level.max(to)],
        }
    }
}

/// The marks of a time trace, by the module's parameters, at most
/// [`MAX_TRACE_LINES`]. It runs on the control thread when a parameter
/// changes, never on the audio thread.
pub type TraceMarks = fn(&[f32]) -> Vec<TraceMark>;

/// The values at the bottom and top of a time trace's plot, by the module's
/// parameters. It runs on the control thread.
pub type TraceRange = fn(&[f32]) -> [f32; 2];

/// What a time trace face needs from its module (module-faces.md, The time
/// trace).
#[derive(Debug, Clone, Copy)]
pub struct TraceDraw {
    /// Its lines, drawn in this order, so a bright line goes after the faint
    /// ones it reads over. The registry checks each names a port.
    pub lines: &'static [TraceLine],
    /// The values its plot spans, from the parameters; `None` fits the plot
    /// to what the lines and marks reach, in the 1, 2, 5 steps of a bench
    /// scope, so it does not jump on every frame.
    pub range: Option<TraceRange>,
    /// Its marks, from the parameters.
    pub marks: TraceMarks,
}

impl TraceDraw {
    /// True when a line is drawn in the lane under the plot.
    pub fn has_lane(&self) -> bool {
        self.lines.iter().any(|line| line.look == TraceLook::Lane)
    }

    /// The registry's rules for a time trace on `d`'s panel: 1 to
    /// [`MAX_TRACE_LINES`] lines, each naming a port of `d`; something that
    /// comes out, bright or in its lane; a threshold only from an input; no
    /// handles; and the time trace kind (module-faces.md, The time trace).
    pub(crate) fn check(&self, d: &crate::ModuleDescriptor, face: &crate::FaceSpec) -> Result<(), String> {
        if self.lines.is_empty() || self.lines.len() > MAX_TRACE_LINES {
            return Err(format!(
                "a time trace draws 1 to {MAX_TRACE_LINES} lines, not {}",
                self.lines.len()
            ));
        }
        for line in self.lines {
            let found = match line.from {
                TraceFrom::Input(name) => d.inputs.iter().any(|p| p.name == name),
                TraceFrom::Output(name) => d.outputs.iter().any(|p| p.name == name),
            };
            if !found {
                return Err(format!("a time trace draws `{}`: no such port", line.from.port()));
            }
            if let Some(param) = line.plus
                && !d.params.iter().any(|p| p.name == param)
            {
                return Err(format!("a time trace adds `{param}` to a line: no such parameter"));
            }
        }
        let out = |line: &&TraceLine| matches!(line.from, TraceFrom::Output(_));
        if !self
            .lines
            .iter()
            .filter(out)
            .any(|line| matches!(line.look, TraceLook::Bright | TraceLook::Lane))
        {
            return Err("a time trace draws what comes out: an output, bright or in its lane".to_string());
        }
        if self
            .lines
            .iter()
            .filter(out)
            .any(|line| line.look == TraceLook::Threshold)
        {
            return Err("a time trace's threshold is an input it measures against".to_string());
        }
        if !face.handles.is_empty() {
            return Err("a time trace has no handles yet: its knobs set what it shows".to_string());
        }
        if face.kind != crate::FaceKind::TimeTrace {
            return Err("a time trace face is of the time trace kind".to_string());
        }
        Ok(())
    }
}

impl PartialEq for TraceDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units.
    fn eq(&self, other: &Self) -> bool {
        self.lines == other.lines && self.range.is_some() == other.range.is_some()
    }
}

/// No marks: a time trace with nothing marked.
pub fn no_marks(_: &[f32]) -> Vec<TraceMark> {
    Vec::new()
}
