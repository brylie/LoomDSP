//! The buttons and keys held down now, and what each press held.
//!
//! A press in momentary mode sets its module's transient hold, and the
//! release lets go of that same hold. The widget pressed may lead elsewhere
//! by then: undo can take its item off a panel, move it to another place
//! there, or remove the tile it was on. So a hold is found once, at the
//! press (panels.md, What a press on a button holds).
//!
//! A key of a Keys widget is held the same way, one hold per key. A
//! latched key is a hold of its own on the same parameter, so letting go of
//! the pointer or Space leaves it down; only another latch press, Backspace
//! or Delete, Panic, or its view or widget going away lets go of it
//! (panel-widgets.md, Keys).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::App;
use crate::canvas::View;
use crate::surface::WidgetIndex;
use kudelma_canvas::ControlPart;
use kudelma_core::{ButtonMode, ModuleId, WidgetKind};

/// One button held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hold {
    /// The view it was pressed in, its tile there, and its widget.
    view: View,
    tile: u32,
    widget: usize,
    /// The module it holds, and the hold parameter.
    module: ModuleId,
    param: usize,
    /// The key of a Keys widget, from C, or `None` for a button.
    key: Option<u8>,
    /// True for a latched key, which stays down after its press ends.
    latched: bool,
    /// The octave number a key sounds in, taken at its press: 4 for C4.
    /// Turning the octave never bends a held key (note-effects.md,
    /// Keyboard), so its name keeps this one. 0 for a button.
    octave: i8,
}

impl App {
    /// The module and the hold parameter of the button `widget` of `tile`,
    /// or of its key `key` when it is a Keys widget.
    fn hold_of(&self, tile: u32, widget: usize, key: Option<u8>) -> Option<(ModuleId, usize)> {
        if let Some(key) = key {
            let (module, keys, _) = self.keys_target(tile, widget)?;
            let param = keys.start + usize::from(key);
            return (param < keys.end).then_some((module, param));
        }
        let target = self.control_target(tile, WidgetIndex(widget), ControlPart::Main)?;
        let WidgetKind::Button { hold, .. } = target.kind else {
            return None;
        };
        let node = self.session.controller.graph().node(target.module)?;
        Some((target.module, node.descriptor.param_index(hold)?))
    }

    /// A button goes down in `view`.
    pub(crate) fn press_button(&mut self, view: View, tile: u32, widget: usize) {
        self.apply_button(tile, widget, ButtonMode::press);
        let Some((module, param)) = self.hold_of(tile, widget, None) else {
            return;
        };
        if !self.holds_down(module, param) {
            return;
        }
        self.note_hold(Hold {
            view,
            tile,
            widget,
            module,
            param,
            key: None,
            latched: false,
            octave: 0,
        });
    }

    /// Notes a hold, once.
    fn note_hold(&mut self, hold: Hold) {
        if !self.session.holds.contains(&hold) {
            self.session.holds.push(hold);
        }
    }

    /// A button comes up in `view`. With no press of its own noted, it lets
    /// go of nothing.
    pub(crate) fn release_button(&mut self, view: View, tile: u32, widget: usize) {
        self.release_holds(|_, hold| (hold.view, hold.tile, hold.widget, hold.key) == (view, tile, widget, None));
    }

    /// The module of the Keys widget `widget` of `tile`, its key holds, and
    /// its octave parameter. A Keys widget is only on a module's own panel.
    pub(crate) fn keys_target(&self, tile: u32, widget: usize) -> Option<(ModuleId, std::ops::Range<usize>, usize)> {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let node = self.session.controller.graph().node(module)?;
        let w = node.descriptor.panel.widgets.get(widget)?;
        let (keys, octave) = node.descriptor.keys_params(w)?;
        Some((module, keys, octave))
    }

    /// The octave number the keys of the Keys widget `widget` of `tile`
    /// play in now: 4 for C4 to B4.
    fn keys_octave(&self, tile: u32, widget: usize) -> i8 {
        let Some((module, _, octave)) = self.keys_target(tile, widget) else {
            return 4;
        };
        let node = self.session.controller.graph().node(module);
        4 + node.map_or(0.0, |node| node.params[octave].round()) as i8
    }

    /// Key `key` of a Keys widget goes down in `view`, by the pointer or by
    /// Space: its hold is set until [`App::release_key`].
    pub(crate) fn press_key(&mut self, view: View, tile: u32, widget: usize, key: u8) {
        let Some((module, param)) = self.hold_of(tile, widget, Some(key)) else {
            return;
        };
        // A latched key holds its place, in whatever octave it sounds: a
        // press there plays nothing new until the latch is let go
        // (panel-widgets.md, Keys, One hold per key place).
        let latched = |hold: &Hold| hold.latched && (hold.module, hold.param) == (module, param);
        if self.session.holds.iter().any(latched) {
            return;
        }
        let octave = self.keys_octave(tile, widget);
        self.set_param(module.0, param, 1.0);
        self.note_hold(Hold {
            view,
            tile,
            widget,
            module,
            param,
            key: Some(key),
            latched: false,
            octave,
        });
    }

    /// Key `key` comes up in `view`. A latched key stays down.
    pub(crate) fn release_key(&mut self, view: View, tile: u32, widget: usize, key: u8) {
        self.release_holds(|_, hold| {
            !hold.latched && (hold.view, hold.tile, hold.widget, hold.key) == (view, tile, widget, Some(key))
        });
    }

    /// Latches key `key`, or lets go of its latch if it has one (Shift-click,
    /// Enter, or a screen reader's click).
    pub(crate) fn latch_key(&mut self, view: View, tile: u32, widget: usize, key: u8) {
        let latch = |hold: &Hold| hold.latched && (hold.tile, hold.widget, hold.key) == (tile, widget, Some(key));
        if self.session.holds.iter().any(latch) {
            self.release_holds(|_, hold| latch(hold));
            return;
        }
        let Some((module, param)) = self.hold_of(tile, widget, Some(key)) else {
            return;
        };
        // Noted first, so the refresh the change brings draws it latched.
        let octave = self.keys_octave(tile, widget);
        self.note_hold(Hold {
            view,
            tile,
            widget,
            module,
            param,
            key: Some(key),
            latched: true,
            octave,
        });
        self.set_param(module.0, param, 1.0);
    }

    /// Lets go of every latched key of the Keys widget `widget` of `tile`
    /// (Backspace or Delete).
    pub(crate) fn unlatch_keys(&mut self, tile: u32, widget: usize) {
        self.release_holds(|_, hold| hold.latched && (hold.tile, hold.widget) == (tile, widget));
    }

    /// Lets go of every latched key, as Panic ends every note.
    pub(crate) fn unlatch_every_key(&mut self) {
        self.release_holds(|_, hold| hold.latched);
    }

    /// The keys of `module` latched now, a bit per key from its first hold
    /// `first`.
    pub(crate) fn latched_keys(&self, module: ModuleId, first: usize) -> u16 {
        self.session
            .holds
            .iter()
            .filter(|hold| hold.latched && hold.module == module)
            .filter_map(|hold| hold.param.checked_sub(first))
            .filter(|&key| key < kudelma_core::KEYS_IN_WIDGET)
            .fold(0, |bits, key| bits | 1 << key)
    }

    /// Lets go of every button held in `view`, which goes away.
    pub(crate) fn release_view(&mut self, view: View) {
        self.release_holds(|_, hold| hold.view == view);
    }

    /// Lets go of each hold whose widget no longer leads to what it holds.
    pub(crate) fn release_lost_holds(&mut self) {
        self.release_holds(|app, hold| {
            app.hold_of(hold.tile, hold.widget, hold.key) != Some((hold.module, hold.param))
        });
    }

    /// Ends the holds `ends` picks, and lets go of what no other press
    /// still holds.
    fn release_holds(&mut self, ends: impl Fn(&Self, &Hold) -> bool) {
        let holds = std::mem::take(&mut self.session.holds);
        let (ended, kept): (Vec<_>, Vec<_>) = holds.into_iter().partition(|hold| ends(self, hold));
        self.session.holds = kept;
        for hold in ended {
            let target = (hold.module, hold.param);
            let elsewhere = self
                .session
                .holds
                .iter()
                .any(|kept| (kept.module, kept.param) == target);
            if !elsewhere && self.holds_down(hold.module, hold.param) {
                let node = self.session.controller.graph().node(hold.module);
                if let Some(rest) = node.map(|node| node.descriptor.params[hold.param].default) {
                    self.set_param(hold.module.0, hold.param, rest);
                }
            }
        }
    }

    /// Writes what every Keys widget shows into the panel values: the keys
    /// held from their parameters, the latched ones from the holds, and
    /// the name of the C its octave starts on. Octave 0 plays C4 to B4
    /// (note-effects.md, Keyboard). A value that did not change is left, so
    /// the canvas uploads nothing new.
    pub(crate) fn fill_keys(&mut self) {
        let mut shown = Vec::new();
        for (id, node) in self.session.controller.graph().nodes() {
            for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
                let Some((keys, octave)) = node.descriptor.keys_params(w) else {
                    continue;
                };
                let held = node.params[keys.clone()]
                    .iter()
                    .enumerate()
                    .filter(|&(_, &value)| value >= 0.5)
                    .fold(0u16, |bits, (key, _)| bits | 1 << key);
                let now = 4 + node.params[octave].round() as i32;
                // A held key keeps the octave it was pressed in.
                let mut sounding = [now as i8; kudelma_core::KEYS_IN_WIDGET];
                for hold in self.session.holds.iter().filter(|hold| hold.module == id) {
                    if let Some(key) = hold.key.filter(|&key| usize::from(key) < sounding.len()) {
                        sounding[usize::from(key)] = hold.octave;
                    }
                }
                let value = kudelma_canvas::KeysValue {
                    held,
                    latched: self.latched_keys(id, keys.start),
                    c_name: format!("C{now}"),
                    octave: now,
                    sounding,
                };
                let tile = crate::surface::drawn_tile(&self.session.hierarchy, id.0);
                shown.push((tile, widget, value));
            }
        }
        for (tile, widget, keys) in shown {
            let now = self.session.values.get(tile, widget);
            if now.and_then(|v| v.keys.as_ref()) == Some(&keys) {
                continue;
            }
            let next = kudelma_canvas::WidgetValue {
                keys: Some(keys),
                ..now.cloned().unwrap_or_default()
            };
            self.session.values.set(tile, widget, next);
        }
    }

    /// True while the hold parameter `param` of `module` is down.
    fn holds_down(&self, module: ModuleId, param: usize) -> bool {
        let node = self.session.controller.graph().node(module);
        node.is_some_and(|node| node.params[param] != node.descriptor.params[param].default)
    }
}

#[cfg(test)]
mod tests;
