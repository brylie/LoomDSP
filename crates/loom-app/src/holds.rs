//! The buttons held down now, and what each press held.
//!
//! A press in momentary mode sets its module's transient hold, and the
//! release lets go of that same hold. The widget pressed may lead elsewhere
//! by then: undo can take its item off a panel, move it to another place
//! there, or remove the tile it was on. So a hold is found once, at the
//! press (panels.md, What a press on a button holds).

use crate::App;
use crate::canvas::View;
use crate::surface::WidgetIndex;
use loom_canvas::ControlPart;
use loom_core::{ButtonMode, ModuleId, WidgetKind};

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
}

impl App {
    /// The module and the hold parameter of the button `widget` of `tile`.
    fn hold_of(&self, tile: u32, widget: usize) -> Option<(ModuleId, usize)> {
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
        let Some((module, param)) = self.hold_of(tile, widget) else {
            return;
        };
        if !self.holds_down(module, param) {
            return;
        }
        let hold = Hold {
            view,
            tile,
            widget,
            module,
            param,
        };
        if !self.session.holds.contains(&hold) {
            self.session.holds.push(hold);
        }
    }

    /// A button comes up in `view`. With no press of its own noted, it lets
    /// go of nothing.
    pub(crate) fn release_button(&mut self, view: View, tile: u32, widget: usize) {
        self.release_holds(|_, hold| (hold.view, hold.tile, hold.widget) == (view, tile, widget));
    }

    /// Lets go of every button held in `view`, which goes away.
    pub(crate) fn release_view(&mut self, view: View) {
        self.release_holds(|_, hold| hold.view == view);
    }

    /// Lets go of each hold whose widget no longer leads to what it holds.
    pub(crate) fn release_lost_holds(&mut self) {
        self.release_holds(|app, hold| app.hold_of(hold.tile, hold.widget) != Some((hold.module, hold.param)));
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

    /// True while the hold parameter `param` of `module` is down.
    fn holds_down(&self, module: ModuleId, param: usize) -> bool {
        let node = self.session.controller.graph().node(module);
        node.is_some_and(|node| node.params[param] != node.descriptor.params[param].default)
    }
}

#[cfg(test)]
mod tests;
