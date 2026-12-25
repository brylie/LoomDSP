# Architecture

How Kudelma's code fits together, for people who want to change it. Read [AGENTS.md](../../AGENTS.md) for the hard rules and [CONTRIBUTING.md](../../CONTRIBUTING.md) for the build and review process. The reasons behind each design are in the [ADRs](../adr/README.md).

## Crates

```mermaid
flowchart BT
    rt[kudelma-rt<br/>real-time helpers]
    dsp[kudelma-dsp<br/>pure DSP algorithms]
    theory[kudelma-theory<br/>tunings and scales]
    midi[kudelma-midi<br/>short messages and clock math]
    codecs[kudelma-codecs<br/>audio file formats]
    core[kudelma-core<br/>module API, graph,<br/>compiler, engine]
    modules[kudelma-modules<br/>built-in modules]
    patch[kudelma-patch<br/>RON patch text]
    test[kudelma-test<br/>module test harness]
    analysis[kudelma-analysis<br/>measures recorded audio,<br/>reads and writes WAV files]
    host[kudelma-host-desktop<br/>audio and MIDI devices,<br/>patch and library loading]
    uicore[kudelma-ui-core<br/>geometry, colour,<br/>input events]
    ui[kudelma-ui<br/>UI runtime]
    style[kudelma-style<br/>the style definition]
    picture[kudelma-picture<br/>a patch as a picture]
    canvas[kudelma-canvas<br/>patch canvas widget]
    cli[kudelma-cli<br/>the kudelma tool]
    app[kudelma-app<br/>desktop app]
    lab[kudelma-lab<br/>the instrument lab]
    web[kudelma-web<br/>plays a patch in a web page]

    core --> rt & dsp & midi
    modules --> core & dsp
    patch --> core
    web --> core & modules & patch
    test --> core & analysis
    analysis --> core & dsp
    host --> core & patch & analysis & codecs
    picture --> core & patch & style & uicore
    cli --> modules & patch & host & analysis & picture & style & uicore
    canvas --> uicore & style
    ui --> uicore
    style --> uicore
    lab --> dsp & analysis
    app --> modules & patch & host & canvas & picture & style & uicore & dsp
```

| Crate | Job | Rules |
|---|---|---|
| `kudelma-rt` | Small real-time helpers: denormal flushing, parameter smoothing. | No dependencies on the rest. |
| `kudelma-dsp` | Pure DSP algorithms with no ports or graph (ADR-0035, [spec](../design/dsp-algorithms.md)). Modules wrap them. | No dependency that reaches users, no `unsafe`, and no allocation after `new`, each enforced by a check. Same real-time rules as `kudelma-core`. |
| `kudelma-theory` | Music theory with no ports or graph: tunings and scales today, chords and voice leading as modules need them (ADR-0067, [theory catalogue](../product/theory-catalogue.md)). Plain values of fixed size, so a host builds them on its control thread and reads them on its audio thread. | The same checks as `kudelma-dsp`: no dependency that reaches users, no `unsafe`, no panics, and no allocation when read. Portable. |
| `kudelma-midi` | Encodes and decodes short MIDI messages and measures clock intervals from caller-supplied timestamps ([MIDI clock](../design/clock.md#midi-clock)). | Portable, with no dependencies or device I/O. |
| `kudelma-codecs` | Reads and writes audio file formats: FLAC, and reading WAV (ADR-0061, [spec](../design/audio-codecs.md)). Bytes in, samples out, one block at a time, and back. | Portable. No dependency that reaches users, no `unsafe`, and nothing that could panic, each enforced by a check. |
| `kudelma-core` | The `Module` trait, the editable `Graph`, the compiler, the `Engine` that runs on the audio thread, and the `Controller` that edits it. `offline` plays an engine from a loop with MIDI events at set frames, for `kudelma render`, the app's runs without a device, and the render tests. | Portable: builds for WebAssembly. No threads, files, or audio APIs. |
| `kudelma-modules` | Every built-in module, plus integration tests and benchmarks. The `test-modules` feature adds `test_modules`, modules with IDs under `test.` for tests and `kudelma-app --test-modules`. | Same as `kudelma-core`. |
| `kudelma-patch` | Turns patches into RON text and back, migrates them, flattens sub-patch definitions into the flat graph (`flatten.rs`, [sub-patches](../design/sub-patches.md)), applies them to a `Controller`, and keeps the editor's sub-patch hierarchy beside the flat graph (`hierarchy.rs`, ADR-0039): paths, ports, instances, boundary cables, and the inverse of flattening that saves a nested file. Library items and linked sub-patches are in `library.rs`: a patch file becomes a definition and back, linked copies are refreshed when a patch loads, read through the `Library` trait the caller implements. The rules that place tiles with no saved position are in `placement.rs` ([automatic placement](../design/auto-placement.md)), given each tile's size and sources in the caller's units. It opens no files. The app and CLI load patch files and resolve library links through `kudelma-host-desktop`. The app saves patch files. Slots (`slot.rs`, `hierarchy/slots.rs`, [sub-patches](../design/sub-patches.md#slots)): a slot module's part is an ordinary module of its level that the editor hides; the flattener routes the slot's role ports and parameters to the part, and a swap adds the new part and one hidden swap fade per role output, wired by `sync`, until the app finishes the fade. Roles themselves are data in `kudelma-core` (`role.rs`), declared on module descriptors and checked by the registry. Modes (`modes.rs`, `hierarchy/modes.rs`, ADR-0040): the flattener runs a stack's inside once per copy and adds hidden modules for a mode (a Sum or Stereo spread sum per output, a Member module and a Select per output for a select, a constant for a spread's hidden assignments); copies past the first and those modules are implied, on paths with a reserved step, and `sync` rebuilds them from the flattener, so the editor shows and edits copy 0 alone. A mapping on copy 0 carries the other copies as MIDI followers (`Controller::set_midi_followers`). | Same as `kudelma-core`. |
| `kudelma-test` | The module test harness: renders one module, checks block-size invariance, and compares with reference WAV files. Also `TempDir`, the folder guard that every crate's tests use. | Desktop only, for tests. Only `dev-dependencies` use it, so it never ships. |
| `kudelma-analysis` | Measures recorded audio: peak, clipping, the largest step, and DC. `kudelma analyze` and the app's audio QA tests use the same functions ([audio QA](../design/audio-qa.md)). Reads WAV files (`read_wav`, and `read_float_wav`, which refuses any format but 32-bit float) and writes them (`write_wav`, and `WavFile` for audio that is not all there yet), so the recorder, `kudelma render`, and the reference renders write one format. `tone` measures a musical note: its pitch, harmonics, partials, decay, onset, and loudness, for tests and the [instrument lab](../design/instrument-lab.md). `review` compares one sound with another and writes the private listening page of the [acoustic review](acoustic-review.md): the windowed measurements, the readers that bring every file to 48 kHz, the page, the sound map, and the list of reference recordings with the check of the shared folder that holds them (`references`). | Reads and writes WAV files, so it is not portable. `tone` uses no files, and `mise run wasm` builds the crate for the lab's page. |
| `kudelma-host-desktop` | Connects the engine to audio devices (cpal) and MIDI devices (midir). Schedules MIDI clock output against audio playback time on a worker thread. For development, can also play it from a timer with no device (`AudioOutput::clock`, the app's `--fake-audio`), so live values and lights move, play it only when a test steps a tape (`AudioOutput::stepped`), and record it to a WAV file across many streams (`Recorder`). The app and CLI share `patch_file::load` for reading patch files and `patch_file::FolderLibrary` for resolving library links. `audio_file` reads audio files, and `audio_folder` writes the folder of audio next to a patch. Both use the patch types and the `Library` trait from `kudelma-patch`. | Desktop only. The only crate that knows about audio APIs. |
| `kudelma-ui-core` | Plain types for the UI layer ([UI layer](../design/ui-layer.md), ADR-0041): geometry and colour (`Point`, `Vector`, `Size`, `Rect`, `Color`), input events (`Event`, `PointerEvent`, `KeyEvent`, `Key`, `Modifiers`, `ScrollDelta`), how text is set and measured (`TextStyle`, `Weight`, `TextMeasure`), and identity: `UiId`, a path of `IdKey`s, and `IdTable`, which gives each one an accessibility node ID. | No dependencies at all: no UI toolkit and no Kudelma crate, so other tools can use it. A test holds it to that. |
| `kudelma-ui` | The UI runtime ([UI layer](../design/ui-layer.md), section 2): the `App` trait (one message type, one `update`), `Effects` as plain values, the `Driver` trait, the `Waker` that other threads wake the loop with, and `Runtime::handle`, one turn per event. A turn runs one update per message, carries out its effects, compares each panel's model with the last, and draws only when something visible changed. Test it with `headless::Harness`, a driver for tests that answers dialogs only as a test says and panics naming any other. Elements, layout, and hit-testing (`element.rs`, `layout.rs`, `hit.rs`): a panel builds a tree of `Element`s keyed by UI ID, `Layout` places it with `taffy` and gives each keyed element's bounds by UI ID, and `Layout::hit` finds the element under a point, with no GPU. Layout measures text through `kudelma_ui_core::TextMeasure`, which Parley's `kudelma_ui::paint::Typesetter` implements. Panels compose through slots (`window.rs`): the runtime keeps one `Layout` per panel, the driver calls `Runtime::lay_out` before it draws, and `Runtime::bounds` and `Runtime::hit` read the whole window. Panels draw from that layout (`draw.rs`): `Runtime::paint` paints a layer's panels into a painter, each element's box and text, cut to its clips and its slot, which hit-testing cuts the same way; the shell lends the panels to its layers through `Parts::panels`. The runtime's layers take the pointer from the top down (`pointer.rs`, spec section 5, rule 10): Overlays and Question, then Canvas and Panels. A click reaches the app through `App::clicked`, and the runtime's focus through `App::focus_moved`. Focus moves among the elements in reading order (`window/order.rs`), and keys follow the order of spec section 6, rule 6. `examples/focus.rs` shows focus and the tree with no Kudelma code. A custom element (`custom.rs`, `custom/`) is an element whose state, input, drawing, and nodes the app gives, as the patch canvas does. The runtime builds the whole accessibility tree from the panels' and the custom elements' nodes and keeps the one `IdTable` (`access_tree.rs`), and keeps values that move while audio plays in a live value table (`live.rs`), so they repaint and rebuild nothing. The window shell (`kudelma_ui::shell`, `shell.rs`, `shell/`), behind the `shell` feature, which is on by default, is a `winit` loop that drives the runtime, hands each frame to the app's `shell::Layers` to draw (`examples/window.rs`), and owns the screen reader's adapter (`shell/access.rs`). Painting (`paint.rs`, `paint/`): text set with Parley, boxes and glyphs in layers, the glyph atlas, and `PaintRenderer` behind the `gpu` feature, which the canvas draws its text with. | Depends on `kudelma-ui-core`, `taffy`, which only `layout.rs` names, and the text and painting crates (Parley, `fontique`, `swash`, `etagere`, `bytemuck`); names no window toolkit outside its shell, and only `wgpu` in its two GPU halves, the paint renderer (`paint/gpu.rs`) and a custom element's (`custom/gpu.rs`); and never reads the clock: the driver passes the time in. `tests/purity.rs` checks these. |
| `kudelma-style` | The one style definition ([visual system](../design/visual-system.md#the-style-definition), ADR-0054): every colour the app and the canvas draw, as one plain value, `Style`, in named groups, with `DARK` written one file per group. Every token has a path and a kind, and `Style::visit` walks them. `measure` holds the WCAG contrast ratio, CIE76 ΔE, and the colour-vision simulations; `floors` holds the accessibility floors as data and checks; `uses` names each colour's use and what it is checked on; `export` writes every token to `docs/design/style-tokens.json` in the W3C Design Tokens format; `limits` holds the motion limits the canvas and the app read; `tile` gives a module tile's size from its ports and its panel's grid size, for the canvas and for code with no GPU, and `text` estimates how wide a text is and cuts a label to fit. `module_icon` finds a module's own icon by its ID, in a table that `build.rs` makes from the SVG files in `icons/`. | Depends on `kudelma-ui-core` alone and builds for WebAssembly. `kudelma-ui` does not depend on it: a general toolkit takes every look from its host. |
| `kudelma-picture` | A patch as a still picture ([patch library](../design/patch-library.md#the-picture)): `Level` reads the tiles and connections of a level, `layout` gives each tile a column and a height and each line its way, `Drawing` turns that into squares, lines, and text in pixels, and `describe` says the structure in words. `Tight` is icons view's layout, the player's places tightened, and `Drawing::placed` draws it with the same lines ([zoom to icons](../design/zoom-to-icons.md)). `kudelma-cli` writes a drawing as SVG (`svg.rs`), for `kudelma picture` and `kudelma library build`, and `kudelma-app` hands one to the canvas as its icon map. `the_picture_has_the_modules_of_the_canvas` in `kudelma-app` checks it against the canvas for every library patch. | Draws with no GPU and opens no files. Portable. Depends on `kudelma-core`, `kudelma-patch`, `kudelma-style`, and `kudelma-ui-core` alone, which `it_depends_on_no_drawing_code` checks. |
| `kudelma-canvas` | The patch canvas, in two parts with no UI toolkit in either: input and drawing. `input` is plain code: `CanvasInput` keeps the lasting state and takes one `kudelma-ui-core` event at a time (`CanvasInput::handle` takes the `Event` and the `Moment` it arrived in: the pointer, the canvas's bounds, and the time), `CanvasModel` is its view model for one frame, the answer is a `Reaction` (events to report, whether the input was used, whether to redraw), and `next_deadline` says when the canvas next needs to wake. Drawing is plain code too: `CanvasRenderer` (`gpu.rs`) draws a `CanvasFrame` into a `wgpu` render pass the host gives it, and `CanvasInput::paint` hands text and floating boxes to a `TextPainter` from `kudelma_ui::paint`. A `TextPainter` also measures text, so the canvas names no text renderer. Its geometry and colours, and those of the app's canvas code, are `kudelma-ui-core` types (`Point`, `Vector`, `Size`, `Rect`, `Color`). Every colour comes from the style the model borrows (`CanvasModel::style`); the scene holds signal roles, never colours, and each cache and GPU upload keys on the style, so a new style reaches every built tile. The app hosts the canvas as a `kudelma-ui` custom element (`kudelma-app/src/canvas.rs`) and draws its frame in the root panel's paint (`drawing.rs`). `tests/purity.rs` checks that the input code never reads the clock and that the crate takes `kudelma-ui` without its window shell. | Knows nothing about the engine. It draws a `Scene` and reports gestures. |
| `kudelma-cli` | The `kudelma` command: list modules, check, render, play, stress-test, measure WAV files, compare sounds on a listening page (`kudelma review`, which also plays every acoustic instrument through the engine, [acoustic review](acoustic-review.md)), draw a patch's picture, write the patch library's data, and act as a virtual MIDI controller for tests. `kudelma modules --markdown` writes the module help pages in `docs/modules/` ([help pages](../design/help-pages.md)). | |
| `kudelma-app` | The desktop app: canvas, inspector, audio, MIDI. | Owns the application state. |
| `kudelma-lab` | The [instrument lab](../design/instrument-lab.md): plays, shows, and measures a sound algorithm alone. Its library is one `Player` and the measurements, which the `kudelma-lab` command and the page both run, the page as WebAssembly (`page.rs` holds the calls). `serve.rs` serves the page to this computer only, and `rebuild.rs` builds it again when a source file changes. `sketch/` holds instruments that have no specification yet. `study.rs` holds the command's fixed study of the violin and the marimba against audited recordings (`fit`, `map`, `drive`, [acoustic review](acoustic-review.md)). | A developer tool that never ships. No crate depends on it. Its code need not be real-time safe. |
| `kudelma-web` | Plays one patch in a web page ([web player](../design/web-player.md)). `Player` reads a patch's text, holds both halves of the engine, and turns controls; `page.rs` holds the calls the site's audio worklet makes. The Pages workflow builds it, with the `web` profile. | Portable. Depends on the engine, the modules, and the patch file alone. No crate depends on it. |

`mise run wasm` also builds `kudelma-lab`'s library, for its page, and `kudelma-web`, for the website. Of the UI crates, `kudelma-style` and `kudelma-picture` build for WebAssembly (the `mise.toml` wasm build); `kudelma-ui`, `kudelma-canvas`, and `kudelma-app` are built for the desktop today, though every target is first class for the UI layer ([UI layer](../design/ui-layer.md#design-goals)). The engine crates never depend on UI or device crates. That keeps the same engine usable in the app, the command-line tool, tests, a future plugin, and the browser (NFR-PORT-02).

### Portable crates

The portable crates are `kudelma-core`, `kudelma-dsp`, `kudelma-codecs`, `kudelma-modules`, `kudelma-patch`, `kudelma-picture`, `kudelma-rt`, `kudelma-theory`, and `kudelma-web`. `mise run wasm` builds them for `wasm32-unknown-unknown`. That build cannot catch a file, process, thread, or clock call, because `std` builds those there as stubs that fail only when they run. So `mise run portable` (`scripts/check-portable.sh`) looks for them in these crates' `src`. It skips test files (`tests.rs`, `*_tests.rs`, and files under a `tests` folder), since test code never builds for `wasm32-unknown-unknown`. `mise run same-bits` builds the integration tests of `kudelma-dsp` and `kudelma-core` for `wasm32-wasip1`, runs their `same_bits` modules under wasmtime so the exact functions and the parameter mappings are checked to give the same bits there. The file I/O lives outside them: the desktop host reads patch files and audio files (`kudelma-host-desktop/src/patch_file.rs`, `audio_file.rs`) and writes the audio beside a patch (`audio_folder.rs`), and the app saves patches (`kudelma-app/src/patch_file.rs`).

## Threads

Why the audio thread must never allocate, lock, or wait: [Real-time safety](../learn/real-time-safety.md). Why loops run one sample at a time: [Feedback loops and the unit delay](../learn/feedback-loops.md).

```mermaid
flowchart LR
    subgraph ui[UI thread]
        app[App] --> controller[Controller<br/>owns the Graph]
    end
    subgraph midi[MIDI threads]
        ports[MIDI inputs]
    end
    subgraph audio[Audio thread]
        engine[Engine<br/>runs the Schedule]
    end
    subgraph watchers[App watcher threads]
        monitor[Telemetry thread<br/>monitor.rs]
        lights[Light watcher<br/>lights.rs]
        learn[Learn watcher<br/>learn.rs]
    end
    controller -- "commands: new schedule,<br/>new module, parameter" --> engine
    engine -- "garbage: old schedules,<br/>removed modules" --> controller
    engine -- "telemetry queues:<br/>meters, scope samples" --> monitor
    engine -- "display value table" --> lights
    engine -- "MIDI feedback table" --> learn
    monitor & lights & learn -- "messages, only<br/>on visible change" --> app
    ports -- "notes and control<br/>changes (SharedMidi)" --> engine
    app -- "Hold note" --> engine
```

The commands, the garbage, and the telemetry go through bounded, lock-free, single-producer single-consumer queues (`rtrb`). The display values and the MIDI feedback are tables of atomics that the audio thread writes and a watcher reads. MIDI input goes through `SharedMidi`, below. The audio thread never allocates, frees, locks, or waits (ADR-0001, NFR-RT-01). Memory is allocated on the UI thread, moved to the audio thread inside a command, and moved back as garbage to be freed.

Telemetry for live views also leaves the audio thread through three bounded queues: one for meter readings, one for scope samples, and one for chunks of paired samples. The app asks to watch an output port with `Controller::add_probe`. When a telemetry queue is full, the engine drops the new message and counts it; it never waits (NFR-RT-07). Details are in the [telemetry specification](../design/telemetry.md).

The patch transport (tempo, time signature, running, position) lives in the engine, not in the schedule, so editing the patch never moves it ([ADR-0015](../adr/0015-one-transport-per-patch.md)). The controller changes it with commands, applied at buffer starts. At the start of each block the engine fills one shared buffer per transport signal that some unconnected input follows, such as bar phase. Details are in the [clock and transport specification](../design/clock.md).

The patch's tuning and scales come the same way, without cables ([ADR-0033](../adr/0033-one-scale-and-tuning-per-patch.md)). The compiler builds one `ScaleTables` from the Scale and Tuning module with the lowest ID, and the schedule carries it. The module's `scale` output holds the active scale for each frame. A module whose `scale` setting is Patch gets a follow edge from the Scale and Tuning module, so it runs after it and reads the new scale on the trigger's sample with `ctx.scale_at(i)`. A loop through the follow edge is broken on a cable or an assignment, never on the edge. A data edit to the scales sends new tables in the same command as the data. Details are in the [scale and tuning specification](../design/scale-and-tuning.md).

MIDI inputs and the Hold note button share one queue through a mutex (`SharedMidi`). Only the sending threads take that lock. The audio thread reads the queue without one.

The last stage of every block is the output safety stage: a DC blocker, a limiter at -1 dBFS, and a fade-in, before the final clip to -1 to 1 (ADR-0019, `kudelma-core/src/safety.rs`). Cables inside the patch are never clipped. Details are in the [output safety specification](../design/output-safety.md).

## Live data from the engine

The UI shows four kinds of live data. Each leaves the audio thread without a lock or an allocation (FR-VIS-04), and each takes the path that suits it.

| Data | How it leaves the engine | Who reads it in the app |
|---|---|---|
| Meter readings, scope samples, and paired samples, from port probes | Three bounded queues (`kudelma-core/src/telemetry.rs`). Every reading counts, so they queue. When a queue is full, the new message is dropped and counted. | The telemetry thread (`crates/kudelma-app/src/monitor.rs`). It drains the queues about 30 times a second, turns readings into falling levels, and wakes the UI only when a meter level moves by one of 256 steps, or when a scope's line moves by more than half a pixel at the size it is drawn. |
| Display values, such as the light for a gate | A latest-value table (`kudelma-core/src/display.rs`): up to 4 atomic floats per module slot (`MAX_DISPLAYS`), allocated once with the engine. The engine stores after each block, through `Module::displays`. | The light watcher (`crates/kudelma-app/src/lights.rs`). It reads the lights on screen through a `DisplayReader` about 30 times a second, and wakes the UI only when a light's brightness moves by one of 256 levels. `Controller::display` reads one value on the UI thread. |
| Live values of modulated parameters, for the dot on a knob | A latest-value table like the one for display values (`kudelma-core/src/live.rs`), with one cell per modulated parameter. | The UI thread, every frame, but only while audio runs and at least one assignment is on. |
| MIDI control changes that move mapped parameters | A feedback table of atomics (`kudelma-core/src/midi_map.rs`), one entry per MIDI control. The engine applies the mapping itself, then records the value with a sequence number. | The learn watcher (`crates/kudelma-app/src/learn.rs`), about every 15 ms. When a control change arrives, the app calls `Controller::sync_midi`, which copies the new values into the graph, so the screen shows and saves what plays. |

Why two kinds of path: a meter needs every reading to compute levels, so it uses a queue. A light or a knob dot needs only the latest value, so a table is enough, and a table can never fill up. In a table, each slot or cell also stores who owns it, and a reader checks the owner before and after reading. So a module in a reused slot never shows the values of the module that was there before.

Every message to the app wakes the loop and runs an update, and one that changes what a panel or the canvas shows draws a frame (the canvas compares what its model shows after each update, `kudelma-app/src/canvas.rs`). That is why the watchers run on their own threads and send a message only when something on screen changes: an idle patch wakes rarely and draws nothing.

A screen edit and a MIDI control change on the same parameter can race. The controller changes the graph at once, but the engine applies the edit at its next buffer. So a screen edit on a mapped parameter carries an edit token, and the engine records when it applied it, in the same sequence as control changes. `Controller::sync_midi` then applies a control change only if the engine received it after the edit. Details are in the [MIDI learn specification](../design/midi-learn.md).

## Life of an edit

What happens when you drag a cable from an oscillator to a filter:

1. **Canvas.** `kudelma-canvas` hit-tests the ports under the drag and publishes `CanvasEvent::Connect { from, to }`. It does not change anything itself.
2. **App.** `kudelma-app` handles the event and calls `Controller::connect`, then `Controller::commit`.
3. **Compile.** `commit` compiles the graph into a new `Schedule` (`kudelma-core/src/compile.rs`): one buffer per output, feedback loops found with Tarjan's algorithm, loops run one sample at a time, and a one-sample delay (the 1-Sample Delay module, `core.route.one-sample-delay`) inserted where a loop has none (ADR-0002). The compile report gives each loop's sorted module IDs and its execution order. Modules with no path to the audio output, a probe, a light, or a modulated knob are left out and keep their state ([live patching, rule 8](../design/live-patching.md), FR-GRAPH-09).
4. **Swap.** The schedule goes to the engine through the command queue. The engine switches to it at the start of its next buffer. Module instances keep their state, so sound continues without a click or gap. An input whose cable changed holds its last value and ramps to the new signal over 5 ms (live patching, rule 9). A phase cable change fades what the phase drives instead: the compiler walks from the module whose phase input changed, along its output cables and on through phase inputs, and adds every audio, modulation, and pitch input it reaches, and the assignments those modules are the source of, to the fades of that swap (`FadePlan::new` in `compile/fades.rs`). The controller keeps the `Wiring` the last schedule was compiled from; the next compile compares it with the new graph and gives each changed input channel a fixed slot and buffer. Every assignment onto a continuous parameter has a contribution ramp slot in every schedule, planned or not. At the swap the engine copies only values (held value, blend, position, each source's last contribution) from the old schedule, read from its `reads` table and fills, never pointers. A source whose settings differ from what its old runtime played, as an undo of a depth change brings back, blends from the old setting. Commands start setting ramps outside a swap: `UpdateAssignment` only writes the settings, and after the whole command batch the engine starts a ramp in each slot whose settings really changed (`cable_fade::start_setting_ramps`), so a batch that ends where it began changes nothing. A fade still running at the next swap carries over: the controller keeps the fades of the last schedule until `EngineStats::cable_fades_settled` reaches its generation. A fill kept only for a contribution that is ramping out stays in the schedule until the next swap, and gives its knob no live dot.
5. **Redraw.** The app rebuilds its `Scene` from the graph and the compile report (dashed cables show inserted delays). The new scene has a new generation number, so the canvas rebuilds its GPU data once.

The same path carries every structural edit: add, remove, connect, disconnect. Parameter changes skip the compiler and go straight to the engine as one command.

Data changes skip it too. The control thread builds the new data, such as audio from a file, and sends it in one command. The engine swaps it in at the start of a buffer and sends the old data back to be freed ([module data](../design/module-data.md#reaching-the-audio-thread)).

## Drawing the canvas

`kudelma-canvas` is the patch canvas the app hosts as a `kudelma-ui` custom element. The app's element (`CanvasElement`, `kudelma-app/src/canvas.rs`) feeds `CanvasInput` the element's events and moments, and syncs it with the app after each update. The [Panel pane](../design/panels.md#the-panel-pane) is a second such element (`View::Pane`), on a scene of one panel: what each view shows, and where its events go, is in `kudelma-app/src/canvas/view.rs` ([ADR-0059](../adr/0059-the-panel-pane-hosts-a-second-canvas.md)). Its design goal is that drawing cost follows the number of things on screen, not the number of pixels, because the Retina display on the reference laptop has about 5 million of them ([ADR-0010](../adr/0010-own-patch-canvas.md), [benchmarks](../benchmarks/p1-canvas.md)).

| Piece | File | Notes |
|---|---|---|
| Scene | `scene.rs` | Modules, ports, and cables in world coordinates. Built by the app. Each change gets a new generation number. Also does hit-testing. |
| Camera | `camera.rs` | Pan and zoom. Converts between world and screen positions. |
| GPU data and renderer | `gpu.rs` | Turns a scene into instances: one rounded rectangle per tile, header, and port, and one entry per cable. `CanvasRenderer` owns the pipelines and buffers. It uploads a build only when its key changes: the generations and the style's fingerprint (`BuildKey`, `needs_upload`). `prepare` takes the wgpu device and queue, a `CanvasFrame` from `CanvasInput::frame`, and a `Target`; `draw` takes the render pass, whose viewport the host set. It does not own the window, the surface, or the frame. |
| Shaders | `canvas.wgsl` | The canvas draws with one set of wgpu pipelines, from one shader module: `kudelma_ui::paint::SHADER` (`paint.wgsl`: the globals, the shape stage, and the glyph stage) followed by `canvas.wgsl`, so the shared part exists once. Rounded rectangles shade only their own pixels. Cables are cubic Bezier curves, drawn as thin triangle strips built in the vertex shader. Pan and zoom change one small uniform buffer, which also holds the opacity of cables that are not in focus. |
| Panel controls | `controls.rs` | Knobs, toggles, select lists, buttons, lights, and meters on tiles. Their live values live in `PanelValues`, which has its own generation number and its own GPU buffers. Turning a knob or a light changing rebuilds only these buffers, never the tiles, ports, or cables. |
| Input and painting | `input.rs` and `input/` | `CanvasInput`, the canvas's lasting state, and `CanvasModel`, its view model for one frame. `handle.rs` handles pointer and key events, `panel_input.rs` panel controls and their keys, `select_popup.rs` and `typed_field.rs` the open choice list and value field, and `hover_text.rs` what the pointer is over. `focus.rs` holds keyboard focus as one `FocusState`: nothing, or one control in one mode (browsing, inside a range, a list open, or a value being typed). A widget with its own keyboard adds a `FocusMode` variant. The value field shares its typed-text rules with the inspector through `TypedDraft` (`draft.rs`). `overlay.rs` builds the per-frame overlay: selection and hover outlines, and the cables of selected and hovered modules in front. `frame.rs` builds the `CanvasFrame` the renderer draws, from caches rebuilt only when their source changes. `paint.rs` paints tile text, the choice list, the typed field, and hover text into a `TextPainter`; text too small to read is skipped. `CanvasInput::paint_list` records the frame's boxes and glyphs in layers, in the order painted. `event.rs` holds `CanvasEvent`. |
| Painting and text | `kudelma-ui`'s `paint.rs` and `paint/` | The canvas paints through `kudelma_ui::paint`, which panels will draw with too. `Painter` takes text runs, boxes, and layers in the order they appear: a later piece is over an earlier one. `TextMeasure` says how large a piece of text is, and a `TextPainter` does both, so what is measured is what is drawn. `Typesetter` sets text with Parley (`system-ui`) and keeps each layout while frames use it; one font scan per process. `ListPainter` records a frame's boxes and glyphs as a `PaintList`, in layers and batches in call order. The atlas rasterises glyphs with `swash` into a coverage page and a colour page, frees unused glyphs when full, then grows, and at its largest size skips and counts. `PaintRenderer` draws the list last, each layer with its clip as a scissor, and returns its counts, which the canvas adds to its frame stats. |

Without the app's Measure toggle, the window redraws only when something changes.

Shader names must not be reserved words in Metal or HLSL, because wgpu's translator does not always rename them (the `shader_names` test lists them).

## How the app handles a message

Every message goes through one entry point, `App::update` in `crates/kudelma-app/src/lib.rs`, which returns `kudelma_ui::Effects`. The app runs inside our own runtime, `kudelma_ui::Runtime`, which calls `update` once per message and carries out its effects right after it ([UI layer](../design/ui-layer.md), section 2). The runtime runs on `kudelma-ui`'s `winit` shell, which owns the event loop and the window; the app implements `kudelma_ui::App` (`runtime_app.rs`), builds its window as a root panel of the runtime's (`chrome.rs`) with the canvas as a custom element in it (`canvas.rs`), and draws each frame through the shell's layers (`layers.rs`, `drawing.rs`). The runtime routes every event inside its turn, and what the window shows now (the canvas's place and camera, its typed field, the focused field) an update reads from its context (`window_now.rs`). A message the player sends through another part, such as a menu item's Enter, is posted for the next turn as its own update (`App::post`). A native dialog is an effect, and its answer is a later turn's message; `dialogs.rs` holds what waits on it. It owns the work that crosses workflows, in a fixed order: frame accounting, a safety change the engine's queue refused, telling autosave to look again, handing the message to its workflow, running the idle engine and retrying a waiting commit, and quitting cleanly. Each step is listed in its doc comment.

A workflow's messages go to a named handler, next to its view, that puts the effects it needs on the app (`App::effect`), and posts any message for the next turn (`App::post`): `inspector_message` (`inspector.rs`), `modulation_message` (`modulation.rs`), `learn_message` (`controls.rs`), `matrix_message` and `matrix_key_message` (`matrix.rs`), `browser_message`, `control` for the control channel, and `file_action` for `Message::File(FileAction)`, which the toolbar, the shortcuts, and the window's close request all send. The rest go to `App::handle`. There is no event bus and no second application state.

The app's state has three levels, by how long it lives:

- **`App`** holds what lasts for the whole run: the rig, the control channel, the overlays, and the alerts. What belongs to the machine (the preferences file, devices, MIDI inputs) is a `settings::Rig` that outlives each engine ([preferences](../design/preferences.md)).
- **`session::PatchSession`** holds what belongs to the open patch: the controller, the sub-patch hierarchy and the level the canvas shows (with one camera per level), layout, selection, edits, canvas caches, and in `session.engine` the stream and the telemetry reader. New and Open build a new session and swap it in (`App::replace`), so nothing is copied by hand. `PatchSession::start` is the only way to build one.
- **Owned parts** (#466) hold state with rules of its own, in the pattern of [ADR-0034](../adr/0034-controller-flat-api-typed-parts.md): each part keeps its fields private, has its own small API and sometimes a nested `Message`, and `App` coordinates the parts with the controller, undo, and the status bar.

`PatchSession` is a holder, not a part. Its fields are `pub(crate)` plain paths, because `App`'s methods borrow two of them at once, as in `self.session.engine.live.sync(&mut self.session.controller, ...)`. To add a field, decide how long it lives. A test in `file_commands/tests.rs` names every field of `App` and of the session, so a new one does not compile until it says whether a new patch keeps it.

| Part | Owns | Messages |
|---|---|---|
| `learn::Learn` (`learn.rs`) | Whether MIDI learn is on, the armed parameter, and what the canvas shows | `Message::Learn(learn::Message)` |
| `overlays::Overlays` (`overlays.rs`, on `App`) | What is open over the canvas: one `Overlay` panel, with the licence chooser, help, and a question as ordered slots above it | Each overlay has its own `Message`; see [Who has the input](#who-has-the-input) |
| `document::Document` (`document.rs`) | The patch's name and file, what the title and the save dialog show, the saved content that tells unsaved work apart, and whether a recovery copy is up to date | File commands stay `Message::File(FileAction)`, handled by `App::file_action`, because saving also needs the graph, undo, and dialogs |
| `document::RunFiles` (`document.rs`, on `App`) | The run's recovery folder, the bundled-examples rule, and writing the recovery copy of a `Document` | `Message::Autosave` |
| `gestures::Gestures` (`gestures.rs`) | Modulation gestures in progress: the open **Add modulation** list, an output dragged onto an inspector row and the row under it, an arc drag's picked assignment, and a placeholder label being typed | `Message::Inspector`, `Message::Modulation`, and canvas messages; the finished edit goes through undo in `App` |
| `stream::Stream` (`stream.rs`) | The stream that plays the engine, or the idle engine when none does, its callback counters, load, and stall check, the device label, the sample rate, how this run plays (`Playback`: a device, `--fake-audio`, or `--no-audio`), and the output safety mode | Audio watcher and preferences messages; building engines and choosing devices stay in `App` and `settings::Rig` |
| `input_session::InputSession` (`input_session.rs`, in `settings::Rig`) | The audio input stream and its drift tracker, whether it is off, waiting, or open, the retry time, a lost named device, and which input messages have been shown | `App::sync_audio_input` gives it a `Demand`, and the input watcher's events call that sync; it writes the status line through `Alerts` |
| `alerts::Alerts` (`alerts.rs`) | The status line, the stats bar's dropout and input drift warnings, and problems reported once: a full live-value table, and a recording that stopped early | None of its own: every workflow writes the status line through `say` and `append` |

`App` itself keeps only what coordinates the parts. `lib.rs` holds the `App` struct, `Message`, `update`, `handle`, and the live-value and probe sync that run after each change. The rest of `impl App` is split by workflow, one block per file, and each block works through the parts' methods:

| File | What it coordinates |
|---|---|
| `boot.rs` | Building the app at start, loading a patch into a new engine (`Loaded::read`), and what a new session needs from the app (`settle_session`) |
| `session.rs` | The fields of a session, and attaching audio and MIDI to a loaded patch (`PatchSession::start`) |
| `file_commands.rs` | Save, Save As, New, Open, and replacing the patch |
| `editing.rs` | Undo steps, commits to the engine, and the clipboard commands |
| `controls.rs` | Turning controls, ranges, buttons, modulation assignments, depth drags, and arming MIDI learn |
| `saving.rs` | Saves of the patch and to the library, which wait for the audio files that are made off the UI thread, and what goes on after them |
| `whole_audio.rs` | Opening a patch, adding a library item, and swapping a part, which wait for a check of the audio files that is off the UI thread |
| `audio_data.rs` | Loading audio into data slots, converting it for another sample rate, and the audio a patch names. One job at a time, off the UI thread |
| `canvas_events.rs` | What each `CanvasEvent` does to the patch |
| `watching.rs` | The watcher threads (audio, input, lights, telemetry, MIDI, the control channel), started and stopped by the app's state |
| `timers.rs` | The periodic checks and the frames that run `update`, as deadlines kept by the app's state |
| `subscriptions.rs` | What the runtime hands the app about the window: window events such as a close request or a dropped file (`window_message`), help's keys, and the lights on screen the telemetry watches |
| `runtime_app.rs` | The app as a `kudelma_ui::App`: the view, and what the runtime hands it (clicks, focus, fields, keys, window events, screen reader requests, the canvas element) |
| `chrome.rs` | The window's root panel: the toolbar, the breadcrumb, the canvas's slot, the right column, and the stats bar |
| `sidebar.rs` | Opening and closing the sidebar, the right column, and which parts are its, so a closed one is left out of the layout and the stops |
| `view.rs` | What the toolbar's disabled buttons say. It reads state and changes nothing |
| `stats_bar.rs` | The stats bar, drawn by `kudelma-ui` from `bars.rs`'s model: its panels, what a click on it does, and its focus stops |

The selection is not a part: the canvas, inspector, matrix, clipboard, undo, and snapshot all read it, so it stays a plain field of the session, as the graph stays shared in `Controller`.

### Who has the input

[`input_owner.rs`](../../crates/kudelma-app/src/input_owner.rs) decides which keys and clicks go where.

- **`App::input_owner()` says who has the input.** It reads `Overlays::owner`: the top layer the view draws. To add a panel, add a variant to `Overlay`. The compiler then points to `Overlays::owner` and `App::overlay_key`. The canvas, the clipboard keys, and key handling follow.
- **The canvas gets one `CanvasFocusPolicy`,** built by `App::canvas_focus_policy` from who has the input, the matrix, and the app's text fields. It says which keys and presses are the canvas's own.
- **The app owns the arrow-key undo group** (`ArrowGroup` in `edits.rs`, [undo spec](../design/undo.md)). The canvas reports arrow steps, key-ups, and what ends a group, and reads the group back through its view to wake at the 500 ms deadline.
- **The runtime routes every event, in one fixed order** ([UI layer](../design/ui-layer.md), section 6, rule 6): Panic, which is always heard (`App::always_key`), then the open question, the focused element or field, the open overlay's keys (`App::overlay_key`), the canvas as the window's home element, and last the app's shortcuts for a key nothing took (`App::unclaimed_key`). A pointer event goes to the Overlays and Question layers first, then to the Canvas and Panels layers (section 5, rule 10). `key_order_tests.rs` checks the order step by step.
- **Window events, such as a close request or a dropped file,** reach the app through `App::window_event` (`runtime_app.rs`, `subscriptions.rs`).

The real window, the control channel's pointer commands (`pointer.rs`), and the headless `Ui` all hand the runtime the same `DriverEvent`s, so a test sees what the app does.

## View models for app panels

An app panel that needs tests gets a plain-data view model: a small struct built from app state, which both the window and the UI snapshot read. Then a test of `App::ui_snapshot()` checks what the user sees. We add models one panel at a time; there is no framework ([ADR-0021](../adr/0021-plain-data-view-models-and-keyed-identity.md)).

The inspector is the example (`crates/kudelma-app/src/inspector.rs`, added in PR #219):

1. **Define the model.** Plain structs and enums with `Debug`, `Clone`, `PartialEq`, and `Serialize`: `Inspector`, `ModuleRows`, `ParamRow`, and so on. Hold what the user reads (labels, value text, slider positions), not widgets. Mark fields that only the widgets need, such as IDs for messages, with `#[serde(skip)]`.
2. **Build it from state.** One method on `App`, here `App::inspector_model()`. All the decisions go here: what is shown in learn mode, which sources are greyed out, how a value is formatted.
3. **Draw it.** A function from the model to a panel's `Element` tree, here `App::inspector_panel` in `inspector/panel.rs`, which reads `self.inspector_model()`. Keep it to layout and styling, with no decisions, so nothing the user sees escapes the model.
4. **Snapshot it.** Add the model to `UiSnapshot` in `snapshot.rs`. `kudelma-app --dump-ui` then prints it as JSON too.
5. **Test it.** Build an `App`, change its state, and compare `app.ui_snapshot().inspector` with the expected value.

Widget identity: `kudelma-ui` keeps widget state (a scroll offset, a field's caret, an open list, a custom element such as the canvas) by UI ID, never by position, so a row keeps its state when rows are added or removed around it ([UI layer](../design/ui-layer.md), section 4; ADR-0021). Key each element by what it shows, such as a module ID or a parameter name.

## The kind registry

Every kind of element in `kudelma-ui` is listed once, in `crates/kudelma-ui/src/kind.rs` (ADR-0073). To see all the kinds, read its `kinds!` call. To see everything about one kind (its configuration, layout, drawing, keys, and lasting state), open the module its line names. Each line gives the kind's variant, its data, and its module.

The registry has two sections, one per family, because the kinds do two different jobs:

- **Widgets**, which the runtime runs itself: the slider (`slider.rs`, with its lasting state in `slider/sliding.rs`), the select (`select.rs`), the number box (`number_box.rs`), a check box's mark (`check.rs`), a select's V or an option's tick (`glyph.rs`), an icon (`icon.rs`), and a drawing (`drawing.rs`). Their parts are `paint`, `key_first` and `key` (a key at the key route's early and later steps), `step` (a screen reader's Increment and Decrement), `press`, and `grabs` (a press on it is never a drag source's drag). A kind that only draws writes its other parts with one line, `draws_only!(Data)`.
- **Blocks**, which lay out or hold others: the flows (a row, a column, a stack, a space, and a check box's row, in `flow.rs`), a text (`text.rs`), a text field (`field/block.rs`), a scroll container (`layout/scroll.rs`), a slot for another panel (`slot.rs`), and a custom element (`custom/block.rs`). Their part is `grow`: the node the layout adds for them, which takes their data with no copy, and what the layout keeps of them (`layout::Grow`).

Every kind gives `arrange` (how it arranges its children: `layout::Arrange`) and, for tests, `sample`. The macro builds, from the one list: `Kind`, which an `Element` holds and its constructors in `element.rs` fill in; `Widget` and `Block`, each with one forwarding `match` per part of its family; `Kind::arrange`; and `Kind::split`, which hands a kind's data to its family as the layout adds it. A module that lacks a part does not compile, and the generated code has no wildcard arm. `layout.rs` names no kind. The layout record holds the element's `Widget`, and `Window::widget_of` finds it by UI ID.

A widget's part never calls the runtime. It reads `Cx` and writes `Effect`s, such as a slider's report for the app, opening a select's list, or asking the app to open a number box for typing, and the runtime carries them out after it returns (`Panels::apply`). So a part can be tested with no runtime. A key part hears the whole press (`KeyPress`: the key, its modifiers, and its text).

What a kind does not decide stays with the runtime:

- **The order.** Every input event goes through one ordered table, `KEY_ROUTE` in `crates/kudelma-ui/src/runtime/key_route.rs`, one step at a time until a step takes it (ADR-0073, rule 4; ui-layer.md, section 6, rule 6). Each step says which of the spec's steps it is and whether it runs while an input method composes text in a field; `Runtime::key_step` is what each step does, in one exhaustive `match`, and `key_route/tests.rs` checks the order against the spec. Widgets take keys at two of its steps: `WidgetFirst` (`Runtime::widget_key_first`), before hover text, Tab, and the keys an element around the focus takes first, where a select's keys come (section 6, rule 12); and `Widget` (`Runtime::widget_key`), after activation, where a slider's come. A screen reader's action reaches a widget at one place in the chain of actions (`Runtime::widget_action`). A field's keys, a scroll container's, and a custom element's are steps of the table too (`Field`, `Scroll`, `ScrollAround`, `FocusedCustom`). Each step's arm finds the focus, works out its gate, and calls the kind's own code, which decides: `Window::field_key` in `field/keys.rs` (whether the field takes input, its editor's call for a key or an input method's event, and the caret it shows), `Window::scroll_key` and `Window::scroll_key_around` in `window/scroll.rs` (a focused container takes a scroll key even when it cannot move; one around the focus takes it only when it moved), and `Window::key_to_focused` in `custom/keys.rs`. The runtime carries out what a field's `KeyUse` asks of the driver and the app: the clipboard, the paste, and the app's `FieldEvent`s. A scroll container's code is in two files, `layout/scroll.rs` for its place in the layout and `window/scroll.rs` for its keys, wheel, and reveal.
- **Whether it hears the event.** The runtime works out whether the element is turned off, and whether it is in the layer that takes input, and passes both in `Cx::gate`, or to a block's key code as a `Gate`. Each kind weighs them as its rules say: a slider and a field need both for a key, a select and a scroll container only the layer, and a press on a slider or a select only whether it is turned off. A slider turned off still takes a screen reader's step and does nothing.
- **Lasting state.** A slider's drag and its group of keys live in `Pointer::slide`, and a select's type-ahead in `Window::typed`, beside its open list in `Window::select`. They outlast one layout. A part reaches them through `Cx::lasting`. A field's editor (`Window::fields`), a scroll container's offset (on its layout record), and a custom element's state (`Runtime::customs`) are kept apart in the same way, and are reached by their own code, not yet through a part.
- **What only one kind has.** The select's open list is a panel of its own, closed when its select goes, moves, or loses the focus (`Runtime::check_select`), and its options take a screen reader's Click. That stays in the runtime and `select.rs`'s list code, with `select_action`, which also takes the select's Expand, Collapse, Increment, and Decrement. `Window::select_of` reads a select's widget with how much of it shows, for those.
- **The element's role.** The constructors in `element.rs` set an element's role and its config. A check box's activation goes by its row's `CheckBox` role, as for a switch, so the mark only draws.

A new kind with no lasting state is its module, one line in `kinds!`, and its constructor in `element.rs`. The compiler points to every part the module lacks. The tests in `kind/tests.rs` and `widget/tests.rs` reach it through `Kind::samples`, `Widget::samples`, and `Block::samples` with no change.

A kind with lasting state also needs an owner for that state, a field in `Lasting` to reach it, and calls at the moments its state ends: a focus move, a pointer release, a lost window. A kind that must hear keys at another place in the route is a new step in `KEY_ROUTE` and its arm in `Runtime::key_step`.

## The accessibility tree

A screen reader reads the window through an accessibility tree, built with AccessKit ([UI layer spec](../design/ui-layer.md), section 7). The runtime builds the whole tree (`kudelma-ui`'s `access_tree.rs`) from the nodes each element gives, so it says what the panels and the canvas show, and cannot say something the screen does not show. The app's side is `kudelma-app/src/a11y.rs` and its folder `a11y/`.

- **Panels** give their nodes from their elements (`Element::access`, `kudelma-ui`'s `access.rs`): the toolbar, the breadcrumb, the tabs, the inspector, the matrix, the Outline, the stats bar, and every overlay. Their parts are keyed by UI ID, so the runtime's layout places them, and the tree and the control channel's `locate` read the same place.
- **The canvas** gives its tiles, controls, ports, value field, and patch map as a custom element's nodes (`Custom::access`, `canvas/access.rs`), built from `UiSnapshot`. `a11y/tree.rs` holds the UI IDs of its parts and what each widget is. It has no platform code, so it builds and is tested on every OS. The canvas is a focus target that Tab passes over: it holds the runtime's focus while it has a part to hold the keys (`App::canvas_takes_focus`), so the tree reports the focused tile, control, value field, or port.
- **`panel_actions.rs`** says what each part of the inspector and the matrix does, as plain data: the messages each action sends, by the part's UI ID. The inspector builds its parts' actions in `inspector/access.rs` from the model its view draws, and its UI IDs are in `inspector/ids.rs`. The matrix's UI IDs are in `matrix/access.rs`: its assignments are a list of rows, each keyed by its `AssignmentId`. Every overlay gives its own nodes from its panel: the menus over the canvas share one plain-data model, with their keys, in `menus.rs`; the module browser and Your patches each own a plain-data model (`browser.rs`, `patches.rs`), kept up to date in their `update` and read by their view and the UI snapshot; and Preferences and the licence chooser build their plain-data model fresh each time it is asked for (`settings/model.rs`, `Chooser::model`), since Preferences shows the audio stream's state, which changes with no message.
- **`a11y/actions.rs`** turns a screen reader's request that reaches the app into ordinary messages, the same ones the pointer sends. Undo, autosave, and MIDI feedback then need nothing extra. The runtime carries out a text field's text actions itself, and gives a request on a canvas part to the canvas.
- **The screen reader's adapter** is `kudelma-ui`'s window shell's (`shell/access.rs`), on every platform. The runtime hands it the tree, and the app hears the screen reader through `App::accessibility_event` (`runtime_app.rs`).

Every node is named by a UI ID (`kudelma_ui_core::UiId`): a path of keys taken from what the element shows, such as the canvas, a module ID, the kind `param`, and a parameter name, written `canvas/4/param/cutoff`. The runtime's one table (`kudelma_ui_core::IdTable`) gives each UI ID its AccessKit node ID. An ID keeps its number while its element exists, and a number is never used for another element, because a screen reader keeps its place by it.

The tree is built only while a screen reader listens, after something it reports may have changed, and only the nodes that differ from the last send go out. Live values, such as a meter's reading or the stats bar's load, go at most every 250 ms (`kudelma_ui::LIVE_INTERVAL`), and nothing runs on a timer at rest.

## Signals

Every cable is `f32` at the sample rate. Signal types are hints only: any output can be patched to any input ([ADR-0007](../adr/0007-polymorphic-signal-model.md), [port ranges](../design/port-ranges.md)). Pitch is 0.1 per octave, and 0.0 is middle C. For Eurorack users, 1.0 is 10 V. A gate input goes high above 0.2 and low below 0.1, and holds its state between ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)). Gates, triggers, and how an input reads them are in [Triggers and gates](../learn/triggers-and-gates.md) (`signal::trigger`, `signal::EdgeDetector`, `signal::GateReader`). Cables are never clipped: the engine clips only the final output, after [output safety](../design/output-safety.md). When nothing reaches an input, it reads its `PortSpec` default ([unpatched means normalled](../learn/normals.md)).

## Describing a module

A module is a `static` `ModuleDescriptor` plus a struct that implements `Module`. `Module::process` reads its inputs and parameters and writes its outputs through a `PortIo`, one block at a time. The descriptor is plain data, written with named fields. The descriptor types live in `crates/kudelma-core/src/descriptor.rs` and its submodules: `port.rs`, `param.rs`, `display.rs`, `panel.rs`, `data.rs` for data slots ([module data](../design/module-data.md)), `format.rs` for value text, and `lint.rs` for the label and description checks. This is Clock Divide's descriptor, shortened; the full one is in `crates/kudelma-modules/src/logic.rs`:

```rust
pub static DIVIDE: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.divide",
    version: 1,
    name: "Clock Divide",
    category: "Clock",
    family: Family::TimeAndRhythm,
    description: "Fires on the first clock after a reset, then once every Division clocks, so a fast clock makes slower rhythms. Offset makes each firing later.",
    inputs: &[
        PortSpec {
            name: "clock",
            label: "Clock",
            signal: SignalType::Gate,
            description: "The clock to count.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        // ...
    ],
    outputs: &[/* ... */],
    params: &[
        ParamSpec {
            name: "division",
            label: "Division",
            description: "How many clocks make one firing.",
            min: 1.0,
            max: 64.0,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        // ...
    ],
    role: ModuleRole::Dsp(|_| Box::new(Divide::new())),
    panel: Panel::new(/* columns, rows, widgets */),
    displays: &[/* ... */],
    data: &[],
    roles: &[],
};
```

Names (`id`, port and parameter `name`) are stable IDs that patch files store. Labels and descriptions are text for people and can change at any time (ADR-0016). `kudelma-modules` checks at compile time that none is empty: `const _: () = kudelma_core::assert_documented(ALL);`. See [port and parameter text](../design/port-and-parameter-text.md).

An unconnected input reads its `default`: a fixed value, a transport signal such as `PortDefault::BarPhase`, or `PortDefault::OwnPhase`. The engine fills the first two, so the module reads the same slice with or without a cable. For an own phase the engine feeds zeros, and the module runs its own phase while its phase input reads its default (`io.uses_default` on that input, which is also true for a voice past a narrower cable), with the shared code in `crates/kudelma-modules/src/own_phase.rs` ([ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md), [oscillators](../design/oscillators.md)). A module reads the transport inside `process` with `ctx.transport()`, and takes the position at a frame with `TransportInfo::position_at(i)`, so the result is the same at any block size ([clock and transport](../design/clock.md)).

### Naming a module, port, or parameter in code

Rust code names a module by its descriptor, never by its ID string, and a port, parameter, data slot, or display through a macro that looks it up when the code is built ([ADR-0080](../adr/0080-code-names-modules-ports-and-parameters-through-their-descriptors.md)):

```rust
use kudelma_core::{input, output, param};
use kudelma_modules::{filter, osc};

let oscillator = controller.add_module(&osc::OSCILLATOR)?;
let svf = controller.add_module(&filter::SVF)?;
controller.connect_ports(oscillator, output!(osc::OSCILLATOR, "out"), svf, input!(filter::SVF, "in"))?;
controller.set(svf, param!(filter::SVF, "cutoff"), 0.25)?;
```

- A wrong name is a build error, so renaming a port or parameter in its descriptor breaks every use in code. A module keeps an index with `const CUTOFF: usize = param_index!(SVF, "cutoff");`.
- A key carries its descriptor. `connect_ports`, `set`, and the [module test harness](../design/module-test-harness.md) refuse a key of another module type.
- Code that visits every port or parameter uses `descriptor.input_keys()`, `param_keys()`, and so on.
- Strings stay only at the edges, where a name comes from outside the program: the patch loader, the control channel, what a user types, and modules registered while the app runs. Their calls (`add_module_by_kind`, `connect_named`, `set_param_named`, `Registry::get`, the `*_index` lookups) are on Clippy's `disallowed_methods` list in the root `clippy.toml`. Edge code allows them with `#[allow(clippy::disallowed_methods)]` and a comment that names the edge.
- Where code needs the kind text, as a patch file holds it, it uses `descriptor.kind()`, which gives `"core.filter.multimode@2"`.
- A name that many module types share, read by code that works on any module (`voices`, `seed`, the Transport role's `run`, the own-phase ports, the taps face's displays), has one constant in `kudelma_core::shared_names`. A test in `kudelma-modules/src/tests/shared_names.rs` checks that every module using one gives it the kind the generic code expects.
- The structure modules that `kudelma-core` and `kudelma-patch` build themselves (the cable fades, the Swap fade, the spread source, a sub-patch's ports) are named by constants in `kudelma_core::cable_fade`, `kudelma_patch::modes`, and `kudelma_patch::subpatch`, since those crates cannot depend on `kudelma-modules`. `every_structure_name_is_on_its_module` in `kudelma-modules` checks each one against its descriptor.
- A file that reads names from data all through (the patch reader in `kudelma-patch`, the app's panel readers, and the app code that saves names) allows the edge calls for the whole file with `#![allow(clippy::disallowed_methods)]` and a comment that says why. Other edge code allows them per function.
- Two ast-grep rules, run by `mise run names` and in the quick checks, keep string names from coming back. One refuses a module ID literal such as `"core.filter.multimode"` in Rust code outside a descriptor's `id:` field and the listed edge files. The other refuses a string literal passed to a name lookup (`param_index`, `output_ref`, and the rest) outside tests.
- A test that needs an ID no module has (a misspelt one, an old version, kind text to parse) keeps it as a literal on a line marked `// ast-grep-ignore: module-id-literal`, with its reason in a comment above.
- Descriptors are `static`, never `const`: the controller tells module types apart by address.

## Where to start

| You want to | Start here |
|---|---|
| Add a module | `crates/kudelma-modules/src/` (copy a similar module), then `lib.rs`. See CONTRIBUTING.md. |
| Change how the graph runs | `crates/kudelma-core/src/compile.rs` (one child module per step in `compile/`) and `engine.rs`. Read ADR-0001 and ADR-0002 first. |
| Add a `Controller` method | The group it belongs to, in `crates/kudelma-core/src/controller/` (modules, cables, assignments, params, midi, transport, displays, audio, data). The API stays one flat list; each group is its own `impl Controller` block, shown as a section in the API docs. State with rules of its own is a typed part with private fields (`Slots`, `MidiSync`, `Probes`, `LiveValues`); a helper that two groups need goes in `controller.rs` ([ADR-0034](../adr/0034-controller-flat-api-typed-parts.md)). |
| Change the patch format | `crates/kudelma-patch/src/lib.rs`. During the early alpha the format stays at version 1, and a change may stop old files from loading: update the example patches in the same change ([AGENTS.md](../../AGENTS.md#project-stage-before-10)). In 0.x releases, add a migration where it is cheap, and otherwise list how to move a patch by hand; from 1.0.0, add a migration and never break old files (ADR-0008, ADR-0097). |
| Change how the canvas looks or responds | `crates/kudelma-canvas/src/`. Keep per-frame work small. |
| Add a panel, button, or setting to the app | The window is drawn in `crates/kudelma-app/src/view.rs`, panels have their own files (`inspector.rs`, `matrix.rs`), and preferences live in `settings.rs` and `settings/`. A new message goes in the `Message` of its group, or in `Message` in `lib.rs` if it has none, and its handler in the file of the workflow it belongs to. |
| Support another audio or MIDI case | `crates/kudelma-host-desktop/src/lib.rs`. |

## Tests

| What | Where |
|---|---|
| Module behaviour | Unit tests next to each module, using `kudelma_core::testing::run` (or `run_with_transport`). |
| Each module against a reference render, at block sizes 1, 77, and 512 | `crates/kudelma-modules/tests/reference.rs` and one file per module set in `tests/reference/`, with `kudelma-test`. The renders are the WAV files beside them. |
| No allocation on the audio path, including telemetry | `crates/kudelma-modules/tests/no_alloc.rs` (debug builds). |
| Every port and parameter has a label and a description | Compile time, `assert_documented(ALL)` in `crates/kudelma-modules/src/lib.rs`. |
| Module help pages match the descriptors | `committed_pages_are_current` in `crates/kudelma-cli/src/help_pages.rs`. Regenerate with `mise run help-pages`. |
| Transport and default inputs, including no allocation | `crates/kudelma-core/tests/transport.rs`, `transport_no_alloc.rs`. |
| Same output at any buffer size, bit-identical runs | `crates/kudelma-modules/tests/`. |
| Patch loading and round trips | `crates/kudelma-patch`. |
| Canvas logic and shaders | `crates/kudelma-canvas` (hit-testing, camera, geometry, shader validation). Input is tested by calling `CanvasInput` directly, with a `Moment` the test gives. |
| Layout and parameter mapping in the app | `crates/kudelma-app`. |
| The library and linked sub-patches, as the app meets them, in a temporary library folder | `crates/kudelma-app/src/library_tests.rs`. |
| A message and the turns it posts, with no window | `App::send` (`crates/kudelma-app/src/dialogs/fake.rs`) runs a message and the turns it posts, answers file dialogs from `files::fake`, and runs work inline. |
| The app's engine with no audio device | The app keeps the engine idle, and a test runs it with `App::process(frames)`. |
| Pointer and key events reaching the right widget in the app view | `crates/kudelma-app/src/ui_test.rs`: the headless `Ui` harness hands real events to the app's `kudelma_ui::Runtime`, as the window does, with a driver of its own (`ui_test/driver.rs`), and finds ports, controls, and text by name. It lays out with the window's `Typesetter`, so event tests need no GPU; a capture draws the window offscreen with wgpu (`offscreen.rs`). A test in `crates/kudelma-app/tests/` can import it (`kudelma_app::ui_test::Ui`) through the `test-ui` feature, with what the crate makes public: `Ui::headless`, `tap_key`, and `snapshot_json`. The fake dialogs and folders are off there, so `tap_key` refuses command shortcuts; test those with `Ui::open` in a unit test. `Ui::open` opens a copy of the example patch in a folder of its own, and a test build refuses to save into the repository's `examples` folder (`patch_file.rs`), so no test can rewrite a shipped patch. A test reads the app with `ui.app()` and sets up state with `ui.app_mut()`. It moves the focus with a focus effect or a click, never by setting the app's copy of focus, because the runtime keeps the focus. |
| What a screen reader reads and does in the app view | `crates/kudelma-app/src/ui_test/a11y.rs`: `Ui::a11y_tree()` gives the accessibility tree, with nodes found by accessible name, a path of names, or a UI ID, and `Ui::a11y_action` and `Ui::a11y_set_value` act on a node as a screen reader's request does ([UI layer spec](../design/ui-layer.md), section 10, rule 4). |
| Audio file formats: the standard's examples, other programs' files, every rule, changed files, and memory | `crates/kudelma-codecs/tests` ([spec](../design/audio-codecs.md)). |
| Engine speed, and the speed of the codecs | `cargo bench -p kudelma-modules`, `cargo bench -p kudelma-codecs`. |

CI runs all of them on Linux. macOS is tested in CI from 1.0.0, and by the local check on a Mac before each release until then; Windows runs no tests in CI, and the release workflow only builds and starts the app there (ADR-0102) ([What CI checks](../../CONTRIBUTING.md#what-ci-checks)). The full list of CI jobs is in CONTRIBUTING.md.
