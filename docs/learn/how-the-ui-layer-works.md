# How the UI layer works

Why LoomDSP's window is driven by one loop that calls the app once per message, why the app asks for things instead of doing them, why nothing reads the clock, how a panel decides it must be built again, how the patch canvas fits in, how keyboard focus moves, and why a screen reader hears a meter at most four times a second.

- **Spec:** [UI layer](../design/ui-layer.md). This explainer teaches the ideas; the spec has the exact rules, and each section below links the part it explains.
- **Decision:** [ADR-0041](../adr/0041-own-ui-layer.md), our own UI layer on `winit`, `wgpu`, and AccessKit.
- **Code:** `crates/loom-ui-core` (plain types), `crates/loom-ui` (the runtime, layout, focus, the accessibility tree, painting, and the window shell), and `crates/loom-app` (the app on top). The example programs in `crates/loom-ui/examples` use no LoomDSP code: `countdown.rs` (a driver with no window), `layout.rs`, `focus.rs`, `field.rs`, `custom.rs`, `xy_pad`, and `window.rs`.

## Start from one key press

A musician has the filter's Cutoff knob focused on a tile and presses the Up arrow. This is what happens, in order:

| Step | Who | What happens |
|---|---|---|
| 1 | The window shell | `winit` reports the key. The shell turns it into a `loom-ui-core` `KeyEvent` and hands the runtime a `DriverEvent`, with the moment it arrived. |
| 2 | The runtime | It routes the key: Panic first, then an open question, then the focused element. The canvas holds the focus, so the canvas hears it. |
| 3 | The canvas | It works out the knob's next value and sends a message: "set Cutoff to 820 Hz". |
| 4 | The runtime | It calls the app's `update` once with that message. |
| 5 | The app | `update` changes the patch, records an undo step, and returns its effects. Here there are none. |
| 6 | The runtime | It asks each panel for its view model and compares it with the last one. The inspector's model changed, because it shows the value, so the inspector is built again. The toolbar's did not, so it is not. |
| 7 | The runtime | It tells the shell to draw one frame, because something visible changed. If a screen reader is listening, the Cutoff node's new value goes to it. |
| 8 | The shell | It lays the window out, draws the frame, and sleeps until the next event or deadline. |

That is one **turn**. Every change to the app, from a key, a click, a MIDI knob, a screen reader, a control channel script, or a timer, goes through the same steps. The rest of this page explains why each step is shaped the way it is.

## One message, one update

The app has one message type and one `update` function, and nothing else changes its state ([spec, section 2, rule 1](../design/ui-layer.md#rules)). This is the Elm architecture: a program is a model, an `update` that turns a message and a model into a new model, and a `view` that shows the model.

*Why:* undo, autosave, the unsaved mark, the control channel, and the tests all need to see every change. If a button's callback could change state directly, each of them would have to hook every callback, and one would always be missed. With one door, they stand at the door.

A message that causes more work does not call `update` again. It returns effects, and any message an effect produces waits for the next turn (rule 5). *Why:* a chain of updates inside one turn is hard to predict. When a menu item's Enter both closes the menu and opens a dialog, the order is written down as two turns, not hidden in a call stack.

## Effects are values

The app never opens a file dialog, writes the clipboard, or starts a thread itself. `update` returns an `Effects` value that says "open a file dialog", "write this text to the clipboard", or "run this work off the UI thread", and the driver carries it out ([spec, Effects](../design/ui-layer.md#effects)).

*Why:* a value can be read. A test looks at the effects an update returned and checks them, runs them, or refuses them. The headless test driver panics, naming the effect, when a test did not say how to answer it, so no test passes by quietly skipping a dialog (rule 3). A dialog's answer comes back as a message on a later turn, so `update` never waits for a person to click.

A future, or an async task, would hide all of this: the test would have to poll it, and could not tell a dialog from a network call. A plain value has nothing to hide.

## The runtime never reads the clock

Every event comes with the moment it happened, given by the driver, and `update` reads the time from its context ([spec, section 2, rule 11](../design/ui-layer.md#rules)). Outside its window shell, which reads the clock to pass the moment in, no code in `loom-ui` calls `Instant::now`, and `tests/purity.rs` checks it. The canvas's input code follows the same rule.

*Why:* time is an input. A double-click is two clicks less than a set time apart, and a held-key repeat or an undo group that closes after 500 ms depends on time too. When the runtime reads the clock itself, a test of those is slow and fails when the machine is busy. When time is passed in, a test says "now it is 400 ms later" and runs in no time. The app's test harness keeps a clock of its own for this.

The runtime does not sleep either. A turn returns `Next`: whether to draw, whether more messages wait, whether to send animation frames, and the next deadline. The driver decides how to wait. A `winit` loop waits on the window system, a test does not wait at all, and a plugin host will wait in its own idle callback. That is why one runtime serves all three ([spec, section 2, rule 9](../design/ui-layer.md#rules)).

## Deadlines instead of timers

Some things must happen at a time, not because of an event: the device list is checked while no device plays, autosave runs, a MIDI learn mark fades. Each is a **deadline** the app works out from its state after every update (`timers.rs`): "while no device plays, check again in 250 ms". The runtime wakes the loop at the earliest one ([spec, section 2, rule 8](../design/ui-layer.md#rules)).

*Why:* a timer that runs whether or not it is needed wakes the computer for nothing, and a timer someone forgets to stop keeps running. A deadline computed from state stops by itself when the state no longer asks for it. And a deadline that changes nothing visible draws nothing, so the loop can wake without the window redrawing.

## Panels, models, and what gets built again

The window is a set of **panels**: the toolbar, the canvas, the inspector, the stats bar, each overlay. Each panel has a view model, plain data built from the app's state ([ADR-0021](../adr/0021-plain-data-view-models-and-keyed-identity.md)), and a function that turns the model into a tree of **elements**: rows, buttons, sliders, text.

After each turn the runtime compares every panel's model with the one it had. Only a panel whose model changed is built again ([spec, section 3](../design/ui-layer.md#3-change-and-cost-model)). The comparison is plain equality: the model types derive `PartialEq`.

*Why compare models and not track every read:* some UI systems record which values each part read, and rebuild exactly the parts that read a changed value. That is precise but adds a layer of machinery everywhere. At LoomDSP's size, a turn compares a few dozen models, which is cheap beside building and drawing them, and the code stays plain structs and plain functions ([research](../research/2026-11-ui-change-propagation.md)).

What an element remembers between builds, such as whether the pointer is over it, a field's caret, or a list's scroll offset, is **widget state**. The runtime keeps it by the element's **UI ID**, never by its position in the tree ([spec, section 4](../design/ui-layer.md#4-identity)). A UI ID is a path of keys taken from what the element shows: the inspector's Cutoff row is `inspector/4/param/cutoff`, module 4's parameter named `cutoff`.

*Why not by position:* if state followed position, removing the second of five rows would hand the second row's scroll offset, focus, and screen reader node to what used to be the third. Keys taken from content follow the content.

## Layout

A panel's elements are laid out with flexbox's rules, through the `taffy` crate, which only `layout.rs` names ([spec, section 5, rule 5](../design/ui-layer.md#rules-3)). Edges round to whole logical pixels. Layout needs no GPU, so a test can ask where a button is without drawing anything.

*Why flexbox:* it is a layout model many people already know from the web, and its defaults (rows, columns, grow, shrink, wrap) cover every panel the app has. *Why whole pixels:* a line edge that falls between two pixels is drawn as two half-bright lines, which looks blurred.

Layout runs when the driver asks, before it draws or reads a place, never inside a turn. *Why:* text sizes come from the typesetter, which the driver holds. The same typesetter lays out and paints, so what is measured is what is drawn, and the test harness uses it too, so a test's coordinates are the window's.

## The patch canvas is a custom element

Most of the window is panels of standard elements. The patch canvas is different: it draws hundreds of tiles and cables with its own GPU pipelines, keeps its own scene and camera, and handles its own pointer gestures. It is a **custom element** ([spec, section 9](../design/ui-layer.md#9-custom-elements)): an element whose state, input, drawing, and screen reader nodes the app supplies.

The runtime still treats it as one element of the window. It lays it out in its slot, routes the pointer to it in layer order, gives it the keys while it has focus, wakes it at its deadlines, and cuts the window's paint list at its place, so what is painted before it is under it and what is painted after is over it.

Three ideas make this work:

- **The element gets the app on every call.** When the canvas handles an event, ticks, paints, or builds its nodes, the runtime hands it `&App`, and it builds the model it needs right there. *Why:* the canvas's model borrows from the app's patch, and copying it into the view would cost a copy of the scene on every frame. A borrow in the call needs no thread and no loop of ours, so it works the same when a plugin host calls us from its own callbacks.
- **Its messages run in the same turn.** A drag sends "move this tile" on every pointer move. If those waited a turn, the next move would be routed against a tile that has not moved yet.
- **Its state lasts by its UI ID.** The canvas keeps one UI ID at every level of a nested patch, so opening a sub-patch keeps its GPU buffers and input state. A key that included the session number would reset the canvas on New or Open; the choice of key is the choice of lifetime.

A pointer **capture** means that once a drag starts on the canvas, every pointer event goes to the canvas until the button is up, even when the pointer is over the inspector. *Why:* a cable is dragged from a port on the canvas to a row in the inspector, and the canvas must see the whole drag to draw it. The capture ends with a cancel, not a release, when the window loses focus or an overlay opens over it, so no gesture is left half done.

The cable dragged across the window is drawn twice in a frame: once in the canvas, and once above the panels, cut to the window, not to the canvas ([spec, section 9, rule 8](../design/ui-layer.md#rules-7)). That is how it shows over the inspector it is dragged to.

## Focus and the keyboard

One element has keyboard focus at a time, or none does. Tab and Shift+Tab move it through **focus stops** in reading order: by layer from the top, then panel by panel as the user sees them, top to bottom and left to right, then element by element ([spec, section 6](../design/ui-layer.md#6-focus-and-the-keyboard)). *Why reading order:* a keyboard user should be able to guess where Tab goes next from what they see, not from the order the code happened to build things.

A key goes through a fixed order of owners, written in the spec as steps (section 6, rule 6): Panic, which is always heard; an open question, which takes every other key; a panel that asks to hear some keys before the element inside it, such as a list whose search field has focus; the focused element; the open overlay; the canvas; and last the app's shortcuts. The first owner that takes the key stops it. *Why one written order:* when the order is spread across widgets and listeners, a change in one place silently changes which part hears a key. One list makes "Cmd+Z in a name field undoes the typing, not the patch" a rule a test can check step by step (`key_order_tests.rs`).

The canvas is a **focus target**: an element that can hold the focus, but that Tab passes over, like an HTML element with `tabindex="-1"`. It holds the focus exactly while it has a part to hold the keys: a selected tile, a focused control, a port the outline follows. Inside, it moves the focus among its tiles and controls itself, and its arrow keys move a tile or turn a knob. With nothing focused, the canvas is the window's **home element**, so Delete and the arrows still work on the patch.

*Why the canvas holds the focus at all:* a screen reader announces what has the focus. When the canvas kept its own focus outside the runtime's, the screen reader heard "window" while the musician turned a knob. Now the tree reports the knob.

Every key binding the app adds must work on a laptop without function keys, so a binding to F1 or Page Down also has a binding with no Fn key ([spec, section 6, rule 13](../design/ui-layer.md#rules-4)): help opens with Cmd+/ (Ctrl+/ off a Mac) as well as F1.

## The accessibility tree

A screen reader does not see pixels. It reads a tree of **nodes**, each with a role (button, slider, text field), a name, a value, and the actions it accepts. LoomDSP builds that tree with AccessKit, which hands it to VoiceOver, Narrator, or Orca ([spec, section 7](../design/ui-layer.md#7-the-accessibility-tree)).

The runtime builds the whole tree (`access_tree.rs`). Each element says what it is through its `Access`; each custom element gives nodes for its parts, as the canvas does for tiles, knobs, and ports. The runtime places them in drawing order under the window's node, and hides what lies under an open dialog. A screen reader's action, such as "increment" on a slider, becomes the same message a key or a click would send. So undo, autosave, and MIDI feedback need nothing extra.

Each node has a number, which AccessKit needs, and the screen reader keeps its place by it. The runtime's one table, `IdTable`, gives each UI ID a number, keeps it while the element exists, and never gives a used number to another element. *Why never reuse:* if a removed knob's number went to a new button, a screen reader that was on the knob would suddenly be on the button and say nothing about the change.

The tree is built only while a screen reader listens, only after something it reports may have changed, and only the nodes that differ from the last send go out. *Why:* a full tree of a large patch is thousands of nodes. Building it on every frame for nobody would cost the CPU that the audio thread may need on stage.

## Live values

Some values change at display rate while audio plays: a meter's reading, a light, a scope's trace, the stats bar's load. They are **live values** ([spec, section 3, rule 7](../design/ui-layer.md#rules-1)).

On screen, a live value must not rebuild its panel. The runtime keeps the latest text of each in a **live value table**, by the UI ID of the element that shows it (`live.rs`). The app writes a value with `Effects::live_text`; the element reads the table when it paints. A new load reading repaints the stats bar's number and builds nothing.

For a screen reader, a live value is sent at most every 250 ms across the whole window (`LIVE_INTERVAL`), and the last value is always sent once the meter stops. Do the arithmetic: a patch with 20 meters moving at 60 frames a second would send 1,200 value changes a second. macOS posts a notification for each changed value, so the screen reader would be flooded. Four updates a second is still faster than speech, and a value read under the screen reader's cursor is never more than a quarter second old. *Why not only the focused meter:* a screen reader can read any node without moving the focus there, and AccessKit does not say where its cursor is, so every live node must stay roughly current.

## Testing it without a window

The app's `Ui` harness (`crates/loom-app/src/ui_test.rs`) runs the app in the same runtime the window uses, with a driver of its own on `loom_ui::headless` ([spec, section 10](../design/ui-layer.md#10-test-harness-and-control-channel)). It sends real pointer and key events, and finds ports, controls, and text by name, not by pixel. Effects run in memory: the clipboard is a string, background work runs inline and in order, and a dialog the test did not answer panics, naming it.

*Why the same runtime:* a test harness with its own event handling would test itself. Routing, focus, the key order, and the canvas's capture are exactly where bugs hide, so the test goes through them.

The control channel (`--control`) does the same for an agent or a script driving the running app: each scripted pointer or key step is a `DriverEvent` the shell hands the runtime as it hands a real one ([control channel](../design/control-channel.md)).

## Where this came from

LoomDSP first used Iced, a general Rust GUI toolkit, for its window and widgets ([ADR-0009](../adr/0009-ui-stack-iced.md)). Iced was a fine start, but it changed its API often, gave no accessibility tree, and owned the event loop, which a plugin inside a DAW cannot allow. [ADR-0041](../adr/0041-own-ui-layer.md) chose a layer of our own, and the [plan](../dev/leaving-iced-plan.md) moved the app over in phases, one view at a time, with Iced and our runtime side by side until the last view moved (phase 4, 2026-11). The rules above were designed from what LoomDSP needs, not from Iced's design.

## Further reading

- [UI layer spec](../design/ui-layer.md): every rule this page explains.
- [Reading a patch by ear](reading-a-patch-by-ear.md): how the patch outline and the canvas's nodes let a screen reader user find their way around a patch.
- [Architecture](../dev/architecture.md#how-the-app-handles-a-message): how the app's `update` is organised.
- [How a UI layer decides what changed](../research/2026-11-ui-change-propagation.md): the research behind comparing models.
