//! What a state space face needs from its module (module-faces.md, The
//! shape form): the two coordinates it draws, the still shape they move
//! on, and the length of the path behind the point.

use super::super::XyTrail;

/// The most points a state space face's path has, so a long window costs
/// what a short one does: a segment each, about a tenth of the time all
/// moving faces share (module-faces.md, The shape form, The path).
pub const STATE_PATH_POINTS: usize = 400;

/// How far the point moves from one kept point of the path to the next, on
/// a picture 2 wide: about 3 px at 100% zoom, too short to see a corner.
/// With [`STATE_PATH_POINTS`] the path is at most 10 long, which is about 3
/// turns of Lorenz's system.
pub const STATE_PATH_STEP: f32 = 1.0 / 40.0;

/// One way to look at a system: the outputs it draws across and up. Both
/// run from -1 to 1, the edges of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateView {
    /// The output across.
    pub x: &'static str,
    /// The output up.
    pub y: &'static str,
    /// True for a map, whose points are a set and not a path: each is a dot
    /// and none are joined.
    pub dots: bool,
    /// How many cycles of [`StateDraw::rate`] the path behind the point
    /// shows.
    pub cycles: u16,
}

/// The still shape a system moves on, by the module's parameters: each run
/// of points is one line, or one set of dots, in the view's coordinates. It
/// runs the module's own arithmetic, on the control thread when a parameter
/// changes, never on the audio thread.
pub type StateShape = fn(&[f32]) -> Vec<Vec<[f32; 2]>>;

/// Where the point is, in words, by the module's parameters and the point:
/// "Left wing". Empty for a place with no name.
pub type StatePlace = fn(&[f32], [f32; 2]) -> &'static str;

/// What a state space face draws in its shape form.
#[derive(Debug, Clone, Copy)]
pub struct StateDraw {
    /// Its views, of which the face draws one.
    pub views: &'static [StateView],
    /// Which view it draws, by the module's parameters: an index in
    /// `views`, held to the last.
    pub view: fn(&[f32]) -> usize,
    /// The still shape under the path.
    pub shape: StateShape,
    /// The parameter that holds the system's rate, in Hz, which the path's
    /// length is counted in.
    pub rate: &'static str,
    /// The words for where the point is.
    pub place: StatePlace,
}

impl StateDraw {
    /// The view it draws at these parameters.
    pub fn view_at(&self, params: &[f32]) -> StateView {
        self.views[(self.view)(params).min(self.views.len() - 1)]
    }

    /// How much of the past the path shows at these parameters.
    pub fn trail(&self, params: &[f32]) -> XyTrail {
        XyTrail {
            rate: self.rate,
            cycles: self.view_at(params).cycles,
        }
    }

    /// The registry's rules for a state space face on `d`'s panel: at least
    /// one view, each of two outputs of `d`; a path whose length is counted
    /// in cycles of a parameter of `d`; and the state space kind
    /// (module-faces.md, The shape form).
    pub(crate) fn check(&self, d: &crate::ModuleDescriptor, face: &crate::FaceSpec) -> Result<(), String> {
        if self.views.is_empty() {
            return Err("a state space face names at least one view".to_string());
        }
        for port in self.views.iter().flat_map(|view| [view.x, view.y]) {
            if !d.outputs.iter().any(|p| p.name == port) {
                return Err(format!("a state space face draws `{port}`: no such output"));
            }
        }
        if !d.params.iter().any(|p| p.name == self.rate) {
            return Err(format!(
                "a state space face counts its path in cycles of `{}`: no such parameter",
                self.rate
            ));
        }
        if self.views.iter().any(|view| view.cycles == 0) {
            return Err("a state space face's path is at least one cycle long".to_string());
        }
        if face.kind != crate::FaceKind::StateSpace {
            return Err("a state space face is of the state space kind".to_string());
        }
        Ok(())
    }
}

impl PartialEq for StateDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units.
    fn eq(&self, other: &Self) -> bool {
        self.views == other.views && self.rate == other.rate
    }
}

#[cfg(test)]
mod tests;
