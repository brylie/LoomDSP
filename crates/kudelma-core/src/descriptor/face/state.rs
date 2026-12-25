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

/// How a face draws the path behind the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatePath {
    /// A flow's: a line through its points.
    Line,
    /// A map's in two dimensions, whose points are a set and not a path: a
    /// dot each, none joined.
    Dots,
    /// A map of one number on itself, each value against the next: from
    /// each point level to the diagonal, then upright to the next point. It
    /// shows how each value becomes the one after it.
    Stairs,
    /// No path: the point alone, over a shape that moves itself.
    Point,
}

/// A body of arms hinged end to end, whose tip is the point: what the face
/// reads to place every joint, as the tip alone does not say where the
/// joints before it are.
#[derive(Debug, Clone, Copy)]
pub struct StateArms {
    /// The two outputs it reads in place of the view's own.
    pub reads: [&'static str; 2],
    /// The joints from the pivot to the tip, in the view's coordinates, by
    /// the two values read. The tip is the view's own point. It runs on the
    /// telemetry thread, once a frame of the outputs.
    pub joints: fn([f32; 2]) -> [[f32; 2]; 3],
}

impl PartialEq for StateArms {
    /// Compares the visible form, as [`StateDraw`] does.
    fn eq(&self, other: &Self) -> bool {
        self.reads == other.reads
    }
}

/// One way to look at a system: the outputs it draws across and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateView {
    /// The output across.
    pub x: &'static str,
    /// The output up.
    pub y: &'static str,
    /// The values at the picture's edges, low then high, on both axes.
    pub frame: [f32; 2],
    /// How the path behind the point is drawn.
    pub path: StatePath,
    /// The arms it draws from its pivot to the point, if it is a body of
    /// them.
    pub arms: Option<StateArms>,
    /// How many cycles of [`StateDraw::rate`] the path behind the point
    /// shows.
    pub cycles: u16,
}

/// How a face draws one part of its still shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateLook {
    /// A faint line, where the path lies on the shape and must stand out.
    Faint,
    /// Faint dots, a map's set of points.
    Dots,
    /// A bright line: the rule itself, which a handle bends.
    Bright,
    /// A grey line that helps the eye, such as a diagonal.
    Guide,
    /// A line weaker than the signal, for a shape that moves all the time.
    Edge,
    /// A small dot each, in the full colour, for places that matter.
    Marks,
    /// The inside of a shape with no hollows, lit: its corners in order. It
    /// is drawn in a live picture only.
    Lit,
    /// A white line from the point now to what it is measured to.
    Reach,
    /// A dashed grey line from a handle to where the jacks move its point.
    Shift,
    /// A grey dot at that place, where the white dot is something else.
    Held,
    /// Dots from grey to white, each with an edge that keeps it clear over an
    /// image: the last places of an orbit, oldest first.
    Orbit,
}

/// One part of a still shape: points in the view's coordinates, and how
/// they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct StateRun {
    /// How it is drawn.
    pub look: StateLook,
    /// Its points, in order.
    pub points: Vec<[f32; 2]>,
}

/// What a live picture draws now.
#[derive(Debug, Clone, PartialEq)]
pub struct StateNow {
    /// The shape as it is now, in the view's coordinates, in order.
    pub runs: Vec<StateRun>,
    /// The path in the view's coordinates, oldest first. Its last is the
    /// point now. Empty draws no point.
    pub path: Vec<[f32; 2]>,
    /// The place its words name, where that is not the point now: the place
    /// an orbit starts from, not where the orbit is.
    pub named: Option<[f32; 2]>,
}

/// A picture made from the points of the module's own state
/// (telemetry.md, State probes), for a system whose shape moves.
#[derive(Debug, Clone, Copy)]
pub struct StateLive {
    /// How many points make one picture. The module gives them whole:
    /// always this many, from the first, at one time. A point it has no
    /// use for is not a number.
    pub points: usize,
    /// The picture, by the module's parameters and its points in the order
    /// the module gave them, without those that are not numbers. It runs on
    /// the control thread.
    pub draw: fn(&[f32], &[[f32; 2]]) -> StateNow,
}

/// The numbers a face's image is worked out from, whatever they mean to the
/// module. Two equal ones give the same image.
pub type ImageView = [f64; 7];

/// An image behind the shape, for a picture that no lines can draw: a
/// fractal's set (ADR-0107).
#[derive(Debug, Clone, Copy)]
pub struct StateImage {
    /// The numbers it is worked out from, by the module's parameters.
    pub view: fn(&[f32]) -> ImageView,
    /// How bright the place at these view coordinates is, from 1 to 255, or
    /// 0 for inside. It runs on the app's telemetry thread, once for each
    /// point of the image.
    pub at: fn(&ImageView, [f32; 2]) -> u8,
}

/// The still shape a system moves on, by the module's parameters, drawn in
/// this order. It runs the module's own arithmetic, on the control thread
/// when a parameter changes, never on the audio thread.
pub type StateShape = fn(&[f32]) -> Vec<StateRun>;

/// Where the point is, in words, by the module's parameters and the point:
/// "Left wing". Empty for a place with no name.
pub type StatePlace = fn(&[f32], [f32; 2]) -> String;

/// The points of a face's bright rule, by the module's parameters.
pub type StateRule = fn(&[f32]) -> Vec<[f32; 2]>;

/// Where a handle sits, by the module's parameters and the handle's index in
/// [`FaceSpec::handles`](crate::FaceSpec::handles), in the view's
/// coordinates.
pub type StateHandle = fn(&[f32], usize) -> [f32; 2];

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
    /// The bright line a handle bends, by the module's parameters, in the
    /// view's frame: the face draws it dashed at the values the module plays
    /// while modulation moves them. `None` for a shape that stays at the
    /// knobs' values, as one too costly to build at each frame.
    pub rule: Option<StateRule>,
    /// The picture of a system whose shape moves. Its views may then name
    /// inputs, and it has no use for `rate`. The still shape stands for it at
    /// the Reduced step.
    pub live: Option<StateLive>,
    /// The image behind the shape, if it has one.
    pub image: Option<StateImage>,
    /// The parameter that holds the system's rate, in Hz, which the path's
    /// length is counted in.
    pub rate: &'static str,
    /// The words for where the point is.
    pub place: StatePlace,
    /// Where its handles sit. `None` for a face with none.
    pub handle: Option<StateHandle>,
    /// Where a dashed line to its first handle starts, in the view's
    /// coordinates: the pivot of a body the handle lifts. The handle then
    /// moves round it, so it is a dot and not a bar.
    pub tether: Option<[f32; 2]>,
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
    /// one view, each of two outputs of `d` in a frame that runs up; a path
    /// whose length is counted in cycles of a parameter of `d`; a place for
    /// its handles exactly when it has some; and the state space kind
    /// (module-faces.md, The shape form).
    pub(crate) fn check(&self, d: &crate::ModuleDescriptor, face: &crate::FaceSpec) -> Result<(), String> {
        if self.views.is_empty() {
            return Err("a state space face names at least one view".to_string());
        }
        let arms = self
            .views
            .iter()
            .filter_map(|view| view.arms)
            .flat_map(|arms| arms.reads);
        for port in self.views.iter().flat_map(|view| [view.x, view.y]).chain(arms) {
            let moved = self.live.is_some() && d.inputs.iter().any(|p| p.name == port);
            if !moved && !d.outputs.iter().any(|p| p.name == port) {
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
        let mut frames = self.views.iter().map(|view| view.frame);
        if let Some(frame) = frames.find(|&[low, high]| !(low.is_finite() && high.is_finite() && low < high)) {
            return Err(format!("a state space face's frame runs up, not {frame:?}"));
        }
        if self.live.is_some_and(|live| live.points == 0) {
            return Err("a state space face's live picture is made from at least one point".to_string());
        }
        if self.tether.is_some() && self.handle.is_none() {
            return Err("a state space face's dashed line runs to a handle".to_string());
        }
        if self.handle.is_some() == face.handles.is_empty() {
            return Err("a state space face places its handles, and has some to place".to_string());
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
        self.views == other.views
            && self.rate == other.rate
            && self.handle.is_some() == other.handle.is_some()
            && self.tether == other.tether
            && self.image.is_some() == other.image.is_some()
            && self.live.map(|live| live.points) == other.live.map(|live| live.points)
    }
}

#[cfg(test)]
mod tests;
