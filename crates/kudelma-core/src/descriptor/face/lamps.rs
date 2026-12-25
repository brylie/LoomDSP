//! What a lamp column needs from its module (module-faces.md, The lamp
//! column): which ports it stands beside, how many are in use, which are
//! lit, and how it says so.

use crate::descriptor::{DisplayKind, FaceDraw, FaceSpec, ModuleDescriptor, ModuleRole, Widget, WidgetKind};

/// Which cells a lamp column lights, from one display value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampLit {
    /// One port at most: the display value of the port in use, counted
    /// from 1, and 0 when none is. Step Select, the Selector.
    Port(&'static str),
    /// Any number of ports: a whole number whose bit k - 1 is set while
    /// cell k is lit. A display keeps its exact bits, so a mask is never
    /// blended. The Bits pair.
    Mask(&'static str),
}

impl LampLit {
    /// The display value it reads.
    pub const fn display(self) -> &'static str {
        match self {
            Self::Port(name) | Self::Mask(name) => name,
        }
    }
}

/// How many cells a lamp column has, and how they look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampCells {
    /// Square cells, as many as the whole-number parameter named here,
    /// which says how many ports are in use; a port past it has no slot.
    /// The column spans the parameter's top.
    Count(&'static str),
    /// Twelve keys, one for each note name from C to B, white for a
    /// natural and black for a sharp, each with its name inside. They are
    /// always in use. Notes to Gates (module-faces.md, The lamp column, Keys).
    Keys,
}

impl LampCells {
    /// The number of keys in a key column: the twelve note names.
    pub const KEYS: usize = 12;

    /// The count parameter, for square cells.
    pub const fn count(self) -> Option<&'static str> {
        match self {
            Self::Count(name) => Some(name),
            Self::Keys => None,
        }
    }
}

/// How a lamp column says what is lit, after its name and count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampWords {
    /// The lit port's name and what it does: "Gate 3 high." for the verb
    /// "high".
    Port(&'static str),
    /// A word and the lit cell's number: "State 2." for the word "State".
    Numbered(&'static str),
    /// The mask as a code, and the cells lit: "Code 5: bits 1 and 3
    /// high.", or "Code 0: no bits high."
    Code,
    /// The names of the notes lit, with no number: "Held: C, E, G.", or
    /// "Nothing held."
    Notes,
}

/// What a lamp column needs from its module: a cell beside each port of a
/// routed group, lit for the ones in use now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampsDraw {
    /// True for a column beside outputs, false beside inputs.
    pub outputs: bool,
    /// The index of the first routed port on its side. The group is the
    /// ports from here on, as many as the column's cells.
    pub first: usize,
    /// How many cells it has, and how they look.
    pub cells: LampCells,
    /// Which cells are lit, from a display value.
    pub lit: LampLit,
    /// For a module that fades between its ports: the display value of the
    /// port it fades from, counted from 1 and 0 when no fade runs, and the
    /// one of how far the fade has gone, from 0 to 1.
    pub fade: Option<(&'static str, &'static str)>,
    /// What the ports in use are, after the count in the spoken line:
    /// "steps" in "Step Select, 4 steps."
    pub noun: &'static str,
    /// How the spoken line says what is lit.
    pub words: LampWords,
    /// The words while no port is lit, as "Off: Enable is low.", or `None`
    /// for a module that always has one lit, or whose words say it.
    pub off: Option<&'static str>,
    /// True when the ports draw their labels beside the cells, for a module
    /// whose cells stand level with ports of another kind and would read as
    /// theirs, as State Machine's do (module-faces.md, The lamp column).
    pub names: bool,
}

impl LampsDraw {
    /// Every display value it reads, in a fixed order: the lit ports, then
    /// the fade's two.
    pub fn reads(&self) -> impl Iterator<Item = &'static str> + use<> {
        let fade = self.fade.map(|(from, mix)| [from, mix]);
        core::iter::once(self.lit.display()).chain(fade.into_iter().flatten())
    }
}

impl ModuleDescriptor {
    /// Checks a widget that stands on port `port`'s row: a meter shares the
    /// row, and anything else is a lamp beside the jack.
    pub(crate) fn check_beside(&self, widget: &Widget, port: &str) -> Result<(), String> {
        if widget.kind == WidgetKind::Meter {
            self.check_port_meter(widget, port)
        } else {
            self.check_port_lamp(widget, port)
        }
    }

    /// Checks a light beside output `port`: it is a light, `port` is an
    /// output, no lamp column covers it, and no other lamp stands there
    /// (module-faces.md, The lamp column, A lamp beside one jack).
    fn check_port_lamp(&self, widget: &Widget, port: &str) -> Result<(), String> {
        if widget.kind != WidgetKind::Light {
            return Err(format!("only a light stands beside a jack, not beside `{port}`"));
        }
        let Some(index) = self.output_index(port) else {
            return Err(format!("a light stands beside an output: `{port}` is not one"));
        };
        if self.panel.widgets.iter().filter(|w| w.beside == Some(port)).count() > 1 {
            return Err(format!("one lamp beside `{port}`"));
        }
        let covered = self.panel.widgets.iter().filter_map(|w| match w.face_spec()?.draws {
            FaceDraw::Lamps(draw) if draw.outputs => Some(draw.first..draw.first + self.lamp_rows(draw)),
            _ => None,
        });
        for rows in covered {
            if rows.contains(&index) {
                return Err(format!("a lamp column covers `{port}`, so no light stands beside it"));
            }
        }
        Ok(())
    }

    /// Checks a meter in port `port`'s row: it meters that port, which is an
    /// output, or an input of the audio output module, and it stands alone
    /// in the other half of the row (module-faces.md, The meter in a port
    /// row).
    fn check_port_meter(&self, widget: &Widget, port: &str) -> Result<(), String> {
        if widget.bind() != port {
            return Err(format!("a meter in the row of `{port}` meters that port"));
        }
        let (across, index) = if let Some(index) = self.output_index(port) {
            (self.inputs.len(), index)
        } else if let Some(index) = self.input_index(port) {
            if !matches!(self.role, ModuleRole::AudioOutput(_)) {
                return Err(format!(
                    "`{port}` is an input, and only an audio output module meters its input"
                ));
            }
            (self.outputs.len(), index)
        } else {
            return Err(format!("a meter stands in a port's row: `{port}` is no port"));
        };
        if index < across {
            return Err(format!("the other half of the row of `{port}` holds a port"));
        }
        if self.panel.beside_ports {
            return Err("a panel beside the ports leaves no room for a meter in a port row".to_string());
        }
        if self.panel.widgets.iter().filter(|w| w.beside == Some(port)).count() > 1 {
            return Err(format!("one widget in the row of `{port}`"));
        }
        Ok(())
    }

    /// The most cells lamp column `draw` can have: its count's top, or
    /// twelve keys.
    fn lamp_rows(&self, draw: LampsDraw) -> usize {
        match draw.cells {
            LampCells::Count(name) => self.param_index(name).map_or(0, |i| self.params[i].max as usize),
            LampCells::Keys => LampCells::KEYS,
        }
    }

    /// Checks a lamp column: its ports, its count, and the displays it
    /// reads.
    pub(crate) fn check_lamps_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Lamps(draw) = face.draws else {
            return Ok(());
        };
        for name in draw.reads() {
            if !face.reads.contains(&name) {
                return Err(format!("a lamp column draws `{name}`, so it must read it"));
            }
            if self
                .display_index(name)
                .is_none_or(|i| self.displays[i].kind != DisplayKind::Level)
            {
                return Err(format!("a lamp column reads `{name}` as a level display"));
            }
        }
        let cells = match draw.cells {
            LampCells::Count(name) => {
                let Some(count) = self.param_index(name).map(|i| &self.params[i]) else {
                    return Err(format!("a lamp column counts by `{name}`: no such parameter"));
                };
                if !count.options.integer || count.min < 1.0 {
                    return Err(format!("a lamp column counts by `{name}`, a whole number from 1"));
                }
                count.max as usize
            }
            LampCells::Keys => {
                if !matches!(draw.lit, LampLit::Mask(_)) {
                    return Err("a key column is lit by a mask: any number of notes is held".to_string());
                }
                LampCells::KEYS
            }
        };
        let side = if draw.outputs {
            self.outputs.len()
        } else {
            self.inputs.len()
        };
        if draw.first + cells > side {
            return Err("a lamp column needs a port for each cell up to its count's top".to_string());
        }
        if matches!(draw.lit, LampLit::Mask(_)) && draw.fade.is_some() {
            return Err("a lamp column lit by a mask has no fade: a mask is never blended".to_string());
        }
        if !face.handles.is_empty() {
            return Err("a lamp column has no handles: its inputs move it".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
