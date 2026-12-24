//! Custom elements: an element whose state, drawing, and input the app
//! gives, hosted by the runtime (ui-layer.md, section 9).
//!
//! A view places one with [`Element::custom`](crate::Element::custom) and
//! a key. The first layout that finds its UI ID asks the app to make its
//! state ([`App::make_custom`]), and the runtime keeps that state by the UI
//! ID across rebuilds and layouts. The first layout that does not find the
//! UI ID drops it. So the app decides how long the state lives by its
//! choice of key: one key for every level keeps it across level changes,
//! and a key that holds a session's number resets it on New or Open
//! (section 9, rule 1, "its state lasts").
//!
//! The state gets `&A`, the app, on each call, and builds whatever model it
//! needs from it there. Nothing is copied into the view (section 9, "the
//! model path"). `update` reads the state in the same turn through
//! [`Context::custom`](crate::Context::custom).

use crate::app::App;
use crate::paint::TextPainter;
use crate::view::Layer;
use kudelma_ui_core::{Cursor, IdKey, KeyEvent, Modifiers, Point, PointerEvent, Rect, UiId};
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::{Duration, Instant};

/// The least time between two builds of a custom element's nodes for live
/// values alone ([`Custom::live_version`]): a quarter second, so a meter
/// reaches a screen reader at most four times a second (ui-layer.md,
/// section 7, rule 7).
pub const LIVE_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) mod block;
mod frame;
#[cfg(feature = "gpu")]
mod gpu;
mod keys;
mod nodes;
mod paint;
// Its tests' fixture is shared with `pointer/holds/tests.rs`.
pub(crate) mod pointer;
mod ticks;

pub use frame::{FramePlan, FrameStep};
#[cfg(feature = "gpu")]
pub use gpu::{CustomGpu, Gpu, GpuFrame, Pass};

pub(crate) use paint::{Fresh, Kept, NoCustoms, PaintCustoms};

pub(crate) use nodes::NodeText;
pub use nodes::{AccessRequest, AccessValue, CustomNode, CustomNodes};

/// Which kind of custom element a view placed, so the app knows which
/// state to make for it ([`App::make_custom`]). An app with a meter and a
/// piano roll has two kinds. The name is the app's; the runtime only
/// compares it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CustomKind(&'static str);

impl CustomKind {
    /// A kind named `name`.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        self.0
    }
}

impl fmt::Debug for CustomKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CustomKind({:?})", self.0)
    }
}

/// The state of one custom element, which the runtime keeps by its UI ID.
///
/// It is `Any`, so `update` can read it back as its own type
/// ([`Context::custom`](crate::Context::custom)). Every method gets the app
/// to read: the element builds the model it needs there, inside the call,
/// borrowed and not copied (section 9, the model path). A part an element
/// does not use costs it nothing: each method has a default.
pub trait Custom<A: App>: Any {
    /// One input event, at `moment`. The element answers whether it used
    /// it ([`Used`]), and sends its messages through `out`: they run in the
    /// turn of this event, one update each, in order (section 9, rule 1,
    /// "its messages run in the same turn"). By default it uses nothing.
    fn event(&mut self, app: &A, event: &CustomEvent, moment: &Moment, out: &mut Out<'_, A::Message>) -> Used {
        let _ = (app, event, moment, out);
        Used::No
    }

    /// The pointer shape it wants with the pointer at `moment.pointer`:
    /// over it, or anywhere while it holds the capture, so a drag that
    /// leaves it keeps its shape (section 9, rule 1, "the cursor"). By
    /// default the plain arrow.
    fn cursor(&self, app: &A, moment: &Moment) -> Cursor {
        let _ = (app, moment);
        Cursor::Default
    }

    /// Focuses the part inside it at `rest`, the path under its UI ID, for
    /// a focus effect that named that part. Returns false when it has no
    /// such part, and the effect is dropped (section 9, rule 6). What it
    /// sends through `out` runs in this turn, as from [`Custom::event`], for
    /// an element whose part's focus is the app's to set. By default it has
    /// none.
    fn focus_inner(&mut self, app: &A, rest: &[IdKey], out: &mut Out<'_, A::Message>) -> bool {
        let _ = (app, rest, out);
        false
    }

    /// Hides the hover text it shows for the pointer, for an Escape: the
    /// runtime asks after its own hover text, before the key goes to the
    /// focus, so Escape hides it whatever has the focus (section 5, rule 11;
    /// WCAG 2.2, SC 1.4.13). Text it shows for the focus is its own to hide
    /// when it hears the Escape. Returns true when it hid some: the key is
    /// then taken and goes no further. By default it shows none.
    fn dismiss_hint(&mut self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// True while, with the runtime's focus on it, a popup of its own holds
    /// the keys, such as an open choice list: Escape then goes to it at
    /// once and hides no hover text first, as an open select or a menu of
    /// the runtime's takes it (section 5, rule 11). False by default.
    fn closes_on_escape(&self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// True while it draws a focus of its own, around the part inside it
    /// that has the focus, so the runtime draws no ring around the whole
    /// element. While it draws none, as with no part to focus, the runtime
    /// draws its ring, so a focus never shows nothing (WCAG 2.2, SC 2.4.7;
    /// section 6, rule 3). False by default.
    fn draws_own_focus(&self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// The path under its UI ID of the part inside it with the focus, while
    /// the runtime's focus is on it. The focused part's UI ID is the
    /// element's followed by this path, and that is what the app hears
    /// ([`App::focus_moved`]) and reads in its context. `None` when the
    /// element itself is focused, as by default.
    fn focused_inner(&self, app: &A) -> Option<Vec<IdKey>> {
        let _ = app;
        None
    }

    /// When it next needs a tick ([`CustomEvent::Deadline`]), worked out
    /// from the moments it was given, as a caret's next blink or a held
    /// key's next repeat. The runtime asks after each turn and wakes at the
    /// soonest deadline any element or the app gives (section 9, rule 4).
    /// After its tick it must give a later instant, or `None`: a deadline
    /// still due would wake the loop at once, every turn. A debug build
    /// panics on one; a release build leaves that element's deadline out
    /// of the schedule until it gives a later one, and still ticks it in
    /// a turn some other cause brings. `None`, the default, when it needs
    /// none.
    fn next_deadline(&self, app: &A) -> Option<Instant> {
        let _ = app;
        None
    }

    /// True while it moves and needs a tick each display refresh
    /// ([`CustomEvent::Frame`]), as a meter does while its level falls
    /// (section 9, rule 4). The runtime asks after each turn. By default it
    /// never animates.
    fn animating(&self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// Adds a node for each part inside it a user can reach, in its own
    /// focus order, with `bounds` where it is in the window (section 9,
    /// rule 3). Its own node comes from the [`Access`](crate::access::Access) the
    /// view gave it; these go under that one. The runtime asks after a
    /// layout that made it or moved it, after an event or tick that said
    /// its nodes changed ([`Out::nodes_changed`]), and after a turn in
    /// which [`Custom::access_version`] changed, and keeps them until it
    /// next asks. By default it has no inner parts.
    fn access(&self, app: &A, bounds: Rect, nodes: &mut CustomNodes) {
        let _ = (app, bounds, nodes);
    }

    /// A number that changes when what its nodes show changed with no
    /// event of its own, other than a live value: a part added or gone, a
    /// name, a place. The runtime asks after each turn and builds its nodes
    /// again at once when it differs from the last build's. It must be
    /// cheap, since it is asked every turn. By default 0, so only events
    /// and layouts rebuild them.
    fn access_version(&self, app: &A) -> u64 {
        let _ = app;
        0
    }

    /// A number that changes when only live values its nodes show moved:
    /// a meter's level, a light, a scope's trace (section 3, rule 7). The
    /// runtime builds the nodes again for it at most every
    /// [`LIVE_INTERVAL`], waking itself to build the last value, so a
    /// screen reader is never flooded and never left with a stale value
    /// (section 7, rule 7). It must be cheap, since it is asked every turn.
    /// By default 0, for an element with no live values.
    fn live_version(&self, app: &A) -> u64 {
        let _ = app;
        0
    }

    /// Carries out a screen reader's `request` on its own node (`rest`
    /// empty) or on the part at `rest`, sending its messages through
    /// `out`: they run in this turn. The runtime asks only while the
    /// element takes input and the node offers the action and is not off.
    /// Returns false when it does not carry it out, and the request goes
    /// on to [`App::accessibility_event`]. Focus never comes here: it
    /// reaches the app, whose focus effect reaches [`Custom::focus_inner`].
    fn access_action(
        &mut self,
        app: &A,
        rest: &[IdKey],
        request: &AccessRequest,
        out: &mut Out<'_, A::Message>,
    ) -> bool {
        let _ = (app, rest, request, out);
        false
    }

    /// Paints boxes and text with `painter`, at its place in its panel's
    /// paint order: over what was painted before it, its parent's
    /// background included, and under what is painted after it (section 9,
    /// rule 4). `bounds` is where it is in the window, and the painter is
    /// cut to them and to every clip around it. It needs no GPU, so it
    /// shows in captures, the headless recorder, and the web. It reads the
    /// app and sends nothing: a frame paints and runs no update. By
    /// default it paints nothing.
    fn paint(&self, app: &A, bounds: Rect, painter: &mut dyn TextPainter) {
        let _ = (app, bounds, painter);
    }

    /// Its GPU half, when it draws with its own pipelines too
    /// ([`CustomGpu`]). An element that does returns itself. By default it
    /// paints only.
    #[cfg(feature = "gpu")]
    fn gpu(&self) -> Option<&dyn CustomGpu<A>> {
        None
    }

    /// Its GPU half, to prepare: the same as [`Custom::gpu`].
    #[cfg(feature = "gpu")]
    fn gpu_mut(&mut self) -> Option<&mut dyn CustomGpu<A>> {
        None
    }
}

/// What a custom element hears.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CustomEvent {
    /// A key, while the runtime's focus is on it or inside it, or while
    /// nothing has focus and it is the window's home element
    /// ([`App::home`]). It hears presses and releases.
    Key(KeyEvent),
    /// Tab (`back` false) or Shift+Tab (`back` true) moved the focus onto
    /// it, so it can start at its first or its last part.
    Entered {
        /// True for Shift+Tab.
        back: bool,
    },
    /// A pointer event: inside its bounds, or anywhere while it holds the
    /// capture. Where the pointer is comes in the [`Moment`].
    Pointer(PointerEvent),
    /// The pointer left it, once: it moved off, a layer above took it, or
    /// it left the window (section 9, rule 1, "hover in and out").
    PointerLeft,
    /// Its capture ended with no release: the window lost the keys or was
    /// hidden, the app released it, or a layer above took the input, as
    /// an overlay that opens mid-drag does. The element undoes what the
    /// gesture began, where a release would finish it (section 9, rule 1,
    /// "when a capture ends").
    CaptureLost,
    /// A layout placed it for the first time, moved it, or changed its
    /// size, once, in the next turn (Brylie's decision, 2026-11-27). It
    /// may send messages, which run in this turn, as a deadline's tick
    /// does, and it comes before any [`CustomEvent::Deadline`] of the
    /// same turn. Its new bounds are in the [`Moment`]. *Why:* what it
    /// shows can depend on its size, as which lights a canvas shows or a
    /// waveform in a resized plugin window, and a layout runs outside a
    /// turn, so it could not send then.
    Placed,
    /// Its deadline came ([`Custom::next_deadline`]). It may send messages,
    /// which run in this turn, and must move its deadline on.
    Deadline,
    /// An animation frame, while it animates ([`Custom::animating`]). It
    /// may change its own state and ask for nothing else: a frame draws
    /// and runs no update, so it sends no message. A debug build panics on
    /// one. An element that needs a message from its animation asks for a
    /// deadline instead and sends it from the turn that deadline wakes. A
    /// release build runs what it sent on the next turn.
    Frame,
}

/// What a custom element did with an event. More answers may come, so a
/// match on it outside `kudelma-ui` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
#[non_exhaustive]
pub enum Used {
    /// It left the event, which goes on as if nothing of the runtime's
    /// were there. The element is still hovered.
    #[default]
    No,
    /// It took the event: nothing else hears it.
    Yes,
    /// It took the event and captures the pointer: it hears every pointer
    /// event first, wherever the pointer is, until every button is up or
    /// the capture is cancelled ([`CustomEvent::CaptureLost`]). Only a
    /// press can start a capture: to any other event, `Capture` counts as
    /// [`Used::Yes`].
    Capture,
}

/// The moment an event reaches a custom element: where the pointer and the
/// element are, the time, and the modifier keys. The runtime never reads
/// the clock: `now` is the driver's moment for the turn. It may gain
/// fields, so code outside `kudelma-ui` builds one with [`Moment::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Moment {
    /// The pointer in window logical pixels, or `None` outside the window.
    pub pointer: Option<Point>,
    /// The element's bounds in the window, in logical pixels, at the last
    /// layout.
    pub bounds: Rect,
    /// The driver's moment for this turn.
    pub now: Instant,
    /// The modifier keys held, as last reported.
    pub modifiers: Modifiers,
    /// How long the element's last frame took to prepare, building and
    /// uploading what it draws, as the host's clock measured it
    /// ([`GpuFrame::clock`](crate::GpuFrame)). `None` before its first
    /// measured frame, and from a host that measures none. The runtime
    /// reads no clock itself: the shell gives one. For an element that
    /// shares a frame budget among its parts (ui-layer.md, section 3,
    /// rule 9).
    pub frame: Option<FrameTime>,
}

/// How long one of an element's frames took to prepare, as the host's clock
/// measured it, and which frame it was: the number moves with each frame
/// measured, so an element takes each time once, even two that are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTime {
    /// Counts the element's measured frames, from 1.
    pub number: u64,
    /// How long building and uploading the frame took.
    pub took: std::time::Duration,
}

impl Moment {
    /// A moment with the pointer at `pointer`, the element at `bounds`,
    /// the time `now`, and `modifiers` held. The runtime builds every
    /// moment an element hears; outside `kudelma-ui`, a test that calls
    /// [`Custom::event`] or [`Custom::cursor`] directly builds one with
    /// this, as does a host that drives an element without the runtime.
    ///
    /// ```
    /// use kudelma_ui::Moment;
    /// use kudelma_ui_core::{Modifiers, Point, Rect, Size};
    /// use std::time::Instant;
    ///
    /// let bounds = Rect::new(Point::ORIGIN, Size::new(240.0, 240.0));
    /// let moment = Moment::new(Some(Point::new(120.0, 60.0)), bounds, Instant::now(), Modifiers::NONE);
    /// assert_eq!(moment.bounds, bounds);
    /// ```
    pub fn new(pointer: Option<Point>, bounds: Rect, now: Instant, modifiers: Modifiers) -> Self {
        Self {
            pointer,
            bounds,
            now,
            modifiers,
            frame: None,
        }
    }
}

/// Where a custom element sends its messages from one call, and asks for
/// a frame.
pub struct Out<'a, M> {
    sent: &'a mut Vec<M>,
    redraw: &'a mut bool,
    nodes_changed: &'a mut bool,
}

impl<M> Out<'_, M> {
    /// Sends `message`, to run in this turn after the messages sent before
    /// it.
    pub fn send(&mut self, message: M) {
        self.sent.push(message);
    }

    /// Asks for a frame, because what it draws changed and no message
    /// says so: a hover that lights it, or a drag that moves its knob.
    /// The turn draws once, however many times it was asked (section 9,
    /// rule 4).
    pub fn redraw(&mut self) {
        *self.redraw = true;
    }

    /// Says what its nodes show changed, so the runtime builds them again
    /// after this turn ([`Custom::access`]). A frame's redraw does not, so
    /// an element that animates rebuilds nothing for a screen reader until
    /// it says so.
    pub fn nodes_changed(&mut self) {
        *self.nodes_changed = true;
    }
}

/// When the custom elements next need a tick: their soonest deadline, and
/// whether one animates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Schedule {
    /// The soonest deadline any element gives.
    pub(crate) deadline: Option<Instant>,
    /// True when an element animates.
    pub(crate) frames: bool,
}

/// The custom elements' state, by UI ID, with where each was last laid out.
pub(crate) struct Customs<A: App> {
    elements: BTreeMap<UiId, Hosted<A>>,
    /// The messages elements sent and the turn has not taken yet.
    sent: Vec<A::Message>,
    /// The element that holds the pointer's capture, if one does.
    captured: Option<Capture>,
    /// The custom element last told of the pointer over it, until it is
    /// told the pointer left ([`CustomEvent::PointerLeft`]).
    hovered: Option<UiId>,
    /// True when an element asked for a frame ([`Out::redraw`]) and no
    /// turn has taken it yet.
    redraw: bool,
    /// The schedule the last turn gave the driver, so a call outside a
    /// turn that changes it wakes the loop for a turn that gives it again.
    planned: Schedule,
    /// True when an element said its nodes changed ([`Out::nodes_changed`])
    /// and they were not built again yet.
    nodes_changed: bool,
    /// True when a build outside a turn changed the nodes, so the next
    /// turn tells the app ([`App::access_changed`]).
    nodes_reported: bool,
    /// The elements that ticked for a deadline after this turn's updates,
    /// cleared at each turn's start: each ticks at most once there, so a
    /// turn ends (section 9, rule 4). It allocates on the UI thread only,
    /// never on the audio thread.
    pub(crate) ticked: BTreeSet<UiId>,
    /// A test's switch: a deadline that does not move past its tick is
    /// marked stuck, as in a release build, rather than panicking, so the
    /// release build's handling can be tested in a debug one.
    #[cfg(test)]
    pub(crate) let_stick: bool,
}

/// A held capture of the pointer.
#[derive(Debug, Clone, PartialEq)]
struct Capture {
    /// The element that holds it.
    id: UiId,
    /// Its layer, so a layer rising above it cancels it.
    layer: Layer,
    /// How many presses of each button are down: left, right, middle, and
    /// the rest together, since `Other` folds several buttons.
    held: [u8; 4],
}

/// One custom element, as the runtime keeps it.
struct Hosted<A: App> {
    kind: CustomKind,
    /// Its bounds in the window, in logical pixels, at the last layout.
    bounds: Rect,
    /// Its state, or `None` when the app made none for its kind.
    state: Option<Box<dyn Custom<A>>>,
    /// The access version and the bounds of its last node build, so the
    /// next is skipped while neither moved. `None` before the first.
    built: Option<(u64, Rect)>,
    /// The live version of its last node build, and the turn's moment then
    /// when a turn built them; a layout's build has no moment.
    live: Option<(u64, Option<Instant>)>,
    /// While a live change waits for the cap: when its build is due.
    live_due: Option<Instant>,
    /// The device and format it last prepared for, so a change tells it
    /// its GPU data is lost. `None` before its first prepare.
    #[cfg(feature = "gpu")]
    seen: Option<gpu::Seen>,
    /// A deadline it gave that did not move past its tick, which the
    /// schedule leaves out until it gives a later one.
    stuck: Option<Instant>,
    /// Its last measured prepare, which its moments carry.
    frame: Option<FrameTime>,
    /// A layout placed, moved, or resized it since its last
    /// [`CustomEvent::Placed`].
    placed: bool,
}

impl<A: App> Default for Customs<A> {
    fn default() -> Self {
        Self {
            elements: BTreeMap::new(),
            sent: Vec::new(),
            captured: None,
            hovered: None,
            redraw: false,
            planned: Schedule::default(),
            nodes_changed: false,
            nodes_reported: false,
            ticked: BTreeSet::new(),
            #[cfg(test)]
            let_stick: false,
        }
    }
}

impl<A: App> Customs<A> {
    /// Starts a turn's ticks: every element may tick for its deadline once
    /// more after the turn's updates.
    pub(crate) fn start_turn(&mut self) {
        self.ticked.clear();
    }

    /// Keeps, makes, or drops each element's state after a layout that
    /// `found` these custom elements, each with its kind and its bounds in
    /// the window. An element found again with another kind is made again,
    /// since its old state is of the wrong type. It runs at layout,
    /// outside a turn, so [`App::make_custom`] gets `&A` only and sends
    /// nothing.
    pub(crate) fn settle(&mut self, found: Vec<(UiId, CustomKind, Rect)>, app: &A) {
        let mut kept = BTreeMap::new();
        // The elements this layout made a new state for. A capture or a
        // hover on one of them belonged to a state that is gone.
        let mut made = Vec::new();
        for (id, kind, bounds) in found {
            let hosted = match self.elements.remove(&id) {
                Some(hosted) if hosted.kind == kind => Hosted {
                    bounds,
                    placed: hosted.placed || hosted.bounds != bounds,
                    ..hosted
                },
                _ => {
                    made.push(id.clone());
                    let state = app.make_custom(&id, kind);
                    debug_assert!(
                        state.is_some(),
                        "the app made no state for the custom element {id:?} of {kind:?}"
                    );
                    Hosted {
                        kind,
                        bounds,
                        state,
                        stuck: None,
                        frame: None,
                        placed: true,
                        built: None,
                        live: None,
                        live_due: None,
                        #[cfg(feature = "gpu")]
                        seen: None,
                    }
                }
            };
            kept.insert(id, hosted);
        }
        self.elements = kept;
        // An element that left the layout, or came back as another kind,
        // is dropped mid-gesture and hears nothing (section 9, rule 1).
        let live = |id: &UiId| self.elements.contains_key(id) && !made.contains(id);
        if self.captured.as_ref().is_some_and(|capture| !live(&capture.id)) {
            self.captured = None;
        }
        if self.hovered.as_ref().is_some_and(|id| !live(id)) {
            self.hovered = None;
        }
    }

    /// True when a layout placed, moved, or resized an element that has
    /// not heard [`CustomEvent::Placed`] since.
    pub(crate) fn any_placed(&self) -> bool {
        self.elements.values().any(|hosted| hosted.placed)
    }

    /// True when `id` is a custom element's UI ID.
    pub(crate) fn is_custom(&self, id: &UiId) -> bool {
        self.elements.contains_key(id)
    }

    /// Gives `event` to the element `id` at `moment`. Its messages wait in
    /// [`Customs::take_sent`]. `Used::No` when no element has that UI ID or
    /// it has no state.
    pub(crate) fn tell(&mut self, app: &A, id: &UiId, event: &CustomEvent, moment: &Moment) -> Used {
        let Some(state) = self.elements.get_mut(id).and_then(|hosted| hosted.state.as_deref_mut()) else {
            return Used::No;
        };
        let mut out = Out {
            sent: &mut self.sent,
            redraw: &mut self.redraw,
            nodes_changed: &mut self.nodes_changed,
        };
        state.event(app, event, moment, &mut out)
    }

    /// Asks every element that `takes` to hide the hover text it shows, for
    /// an Escape ([`Custom::dismiss_hint`]). True when any hid some.
    pub(crate) fn dismiss_hints(&mut self, app: &A, takes: impl Fn(&UiId) -> bool) -> bool {
        let mut hid = false;
        for (id, hosted) in &mut self.elements {
            if takes(id)
                && let Some(state) = hosted.state.as_deref_mut()
            {
                hid |= state.dismiss_hint(app);
            }
        }
        hid
    }

    /// The custom element `id` is inside, other than itself: the one whose
    /// part it names.
    pub(crate) fn owner_of(&self, id: &UiId) -> Option<&UiId> {
        self.elements
            .keys()
            .find(|element| id.is_under(element) && id.keys().len() > element.keys().len())
    }

    /// Asks the element `id` to focus its part at `rest`. False when it has
    /// no state or no such part.
    pub(crate) fn focus_inner(&mut self, app: &A, id: &UiId, rest: &[IdKey]) -> bool {
        let Some(state) = self.elements.get_mut(id).and_then(|hosted| hosted.state.as_deref_mut()) else {
            return false;
        };
        let mut out = Out {
            sent: &mut self.sent,
            redraw: &mut self.redraw,
            nodes_changed: &mut self.nodes_changed,
        };
        state.focus_inner(app, rest, &mut out)
    }

    /// True when the element `id` draws a focus of its own now
    /// ([`Custom::draws_own_focus`]).
    pub(crate) fn draws_own_focus(&self, app: &A, id: &UiId) -> bool {
        self.state(id).is_some_and(|state| state.draws_own_focus(app))
    }

    /// True when the element `id` has a popup that Escape closes at once
    /// ([`Custom::closes_on_escape`]).
    pub(crate) fn closes_on_escape(&self, app: &A, id: &UiId) -> bool {
        self.state(id).is_some_and(|state| state.closes_on_escape(app))
    }

    /// The focused part's UI ID, when the runtime's focus is on the element
    /// `id`: the element's own, followed by the path it gives.
    pub(crate) fn focused_part(&self, app: &A, id: &UiId) -> UiId {
        let rest = self.state(id).and_then(|state| state.focused_inner(app));
        rest.into_iter().flatten().fold(id.clone(), UiId::with)
    }

    /// The pointer shape the element `id` wants at `moment`, or `None`
    /// when it has no state to ask.
    pub(crate) fn cursor(&self, app: &A, id: &UiId, moment: &Moment) -> Option<Cursor> {
        Some(self.state(id)?.cursor(app, moment))
    }

    /// The messages elements sent since the last call, in order.
    pub(crate) fn take_sent(&mut self) -> Vec<A::Message> {
        std::mem::take(&mut self.sent)
    }

    /// True when an element asked for a frame since the last call, which
    /// forgets it.
    pub(crate) fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// True when an element asked for a frame that no turn has taken yet.
    pub(crate) fn redraw_asked(&self) -> bool {
        self.redraw
    }

    /// When the elements next need a tick, asked of each now.
    pub(crate) fn schedule(&self, app: &A) -> Schedule {
        let mut schedule = Schedule::default();
        for hosted in self.elements.values() {
            let Some(state) = hosted.state.as_deref() else {
                continue;
            };
            // A deadline that did not move past its tick is left out, so
            // the loop does not spin on it.
            if let Some(at) = state
                .next_deadline(app)
                .filter(|at| hosted.stuck.is_none_or(|stuck| *at > stuck))
            {
                schedule.deadline = Some(schedule.deadline.map_or(at, |soonest| soonest.min(at)));
            }
            // A live change held by the cap wakes the loop when it is due.
            if let Some(at) = hosted.live_due {
                schedule.deadline = Some(schedule.deadline.map_or(at, |soonest| soonest.min(at)));
            }
            schedule.frames |= state.animating(app);
        }
        schedule
    }

    /// Notes `schedule` as what the turn gave the driver.
    pub(crate) fn plan(&mut self, schedule: Schedule) {
        self.planned = schedule;
    }

    /// Takes away the state of the element `id`, as a release build leaves
    /// an element whose kind the app did not know.
    #[cfg(test)]
    pub(crate) fn empty(&mut self, id: &UiId) {
        if let Some(hosted) = self.elements.get_mut(id) {
            hosted.state = None;
        }
    }

    /// True when the element `id` draws with the GPU too.
    pub(crate) fn uses_gpu(&self, id: &UiId) -> bool {
        #[cfg(feature = "gpu")]
        {
            self.state(id).is_some_and(|state| state.gpu().is_some())
        }
        #[cfg(not(feature = "gpu"))]
        {
            let _ = id;
            false
        }
    }

    /// True when the element `id` draws with the GPU above the panels of
    /// `layer` too.
    pub(crate) fn above(&self, app: &A, id: &UiId, layer: Layer) -> bool {
        #[cfg(feature = "gpu")]
        {
            self.state(id)
                .and_then(|state| state.gpu())
                .is_some_and(|gpu| gpu.above(app) == Some(layer))
        }
        #[cfg(not(feature = "gpu"))]
        {
            let _ = (app, id, layer);
            false
        }
    }

    /// The state of the element `id` as its own type `S`, to change for a
    /// test.
    #[cfg(all(test, feature = "gpu"))]
    pub(crate) fn state_mut<S: 'static>(&mut self, id: &UiId) -> Option<&mut S> {
        let state: &mut dyn Any = self.elements.get_mut(id)?.state.as_deref_mut()?;
        state.downcast_mut()
    }

    /// The element that holds the capture.
    pub(crate) fn captured(&self) -> Option<&UiId> {
        self.captured.as_ref().map(|capture| &capture.id)
    }

    /// The state of the element with UI ID `id`.
    pub(crate) fn state(&self, id: &UiId) -> Option<&dyn Custom<A>> {
        self.elements.get(id)?.state.as_deref()
    }

    /// Where the element with UI ID `id` was at the last layout, in the
    /// window.
    pub(crate) fn bounds(&self, id: &UiId) -> Option<Rect> {
        self.elements.get(id).map(|hosted| hosted.bounds)
    }

    /// How long the element `id`'s last measured prepare took.
    pub(crate) fn frame(&self, id: &UiId) -> Option<FrameTime> {
        self.elements.get(id).and_then(|hosted| hosted.frame)
    }

    /// Notes how long the element `id`'s prepare took.
    #[cfg(feature = "gpu")]
    pub(crate) fn set_frame(&mut self, id: &UiId, took: std::time::Duration) {
        if let Some(hosted) = self.elements.get_mut(id) {
            let number = hosted.frame.map_or(1, |frame| frame.number + 1);
            hosted.frame = Some(FrameTime { number, took });
        }
    }
}

/// The custom elements' state as `update` reads it: by UI ID, as `Any`.
/// [`Context`](crate::Context) is generic over the message, not the app,
/// so it holds this in place of [`Customs`].
pub(crate) trait CustomLookup {
    /// The state of the element with UI ID `id`.
    fn state(&self, id: &UiId) -> Option<&dyn Any>;
}

impl<A: App> CustomLookup for Customs<A> {
    fn state(&self, id: &UiId) -> Option<&dyn Any> {
        Customs::state(self, id).map(|state| state as &dyn Any)
    }
}

#[cfg(test)]
mod tests;
