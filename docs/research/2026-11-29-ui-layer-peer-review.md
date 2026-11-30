# UI layer peer review

**29 November 2026 · main at `410eed38`**

An outside reviewer read the `loom-ui` runtime, its window shell, the canvas host, and the app's use of them, and sent a list of problems and open questions. This snapshot records each finding in our own words, what we found when we checked it against the code, and where it went. It is evidence, not a decision: the rules it led to are in the [UI layer specification](../design/ui-layer.md) and the other specifications named below.

Every finding was checked by reading the code at `410eed38`. Line numbers in the review were at that commit. The fixes came in two pull requests: [#965](https://github.com/brylie/LoomDSP/pull/965) (part A, live safety and the screen reader) and part B (the clipboard, input methods, the GPU device, and three costs and names).

## Findings fixed

| # | What the reviewer found | Verdict | Where it went |
|---|---|---|---|
| 1 | A full command queue could drop a Panic sent from the key, the button, or the control channel, while a MIDI Panic was matched in the engine and always got through | Confirmed | Part A. Panic is a flag the engine reads at each buffer start, apart from the queue ([panic](../design/panic.md), rule 1) |
| 2 | The runtime's own slider and scroll thumb kept dragging after the window lost the keys or was hidden, and the slider sent no end | Confirmed | Part A. Blur and hide end a drag as a lost pointer does (ui-layer.md, section 5, rule 16) |
| 3 | Cut deleted the modules, or a field's selected text, before the clipboard had taken the text, and a failed write was silent | Confirmed. Also issue #840 | Part B. A write answers accepted or refused, and cut deletes only after it is accepted ([clipboard](../design/clipboard.md#when-the-clipboard-does-not-take-the-text); ui-layer.md, section 8, rule 2) |
| 4 | A select's open list inside a modal, such as the device chooser in Preferences, was left out of the accessibility tree | Confirmed | Part A. The list is placed where its select is (ui-layer.md, section 7, rule 32) |
| 5 | A node kept from an earlier send kept its old bounds and relations in the incremental update, which a whole tree would not show | Confirmed | Part A. A held node keeps only what it reads out (section 7, rule 7) |
| 6 | A screen reader action that arrived late could reach a control another overlay now covered, and scroll actions had no check | Confirmed | Part A. One gate on every reader action: the input layer and the owner of the input (section 7, rule 24) |
| 7 | A meter or clip reading queued by the old patch's engine could latch on the new patch | Confirmed | Part A, with #966's watcher ledger: a delivery from a replaced engine is refused ([panels](../design/panels.md)) |
| 8 | An input method composition over a selection deleted the selection at once, so cancelling it still lost the text | Confirmed | Part B. The original text and selection are kept until the composition ends: a commit is one replacement, and a cancel restores them (section 8, rule 4) |
| 10 | Panel models were cloned into the view and compared with the last view twice per turn | Confirmed, the part we kept (10b) | Part B. Models are taken by value, and each is compared once a turn |
| 11 | A modulated knob off screen, or at far zoom, still woke the app and redrew the canvas | Confirmed | Part A. Live dots move only on tiles the canvas shows (section 3, rule 8) |
| 13 | A lost GPU device was never made again: the shell set the surface up again on the dead device | Confirmed | Part B. Surface loss and device loss are told apart, and a lost device is made again while the patch and audio carry on (section 2, rule 12) |
| 18 | The loop that lets custom elements settle after a turn's updates had no bound, so an element that made itself due again could spin a release build | Confirmed | Part A. Each element ticks at most once after a turn's updates (section 9, rule 4) |
| 19 | Display widgets that show the same value were told apart by a counter in their UI IDs | Confirmed | Part B. A display's ID names its kind, such as `display/meter/out` and `display/level_history/out` (section 4, rule 2) |
| 20 | The window shell copied the whole accessibility tree under its lock on every send | Confirmed | Part B. The tree is moved in and copied only when a screen reader needs a whole one |

## Findings recorded, not built

These are true at `410eed38` and are written into the specification as known gaps (ui-layer.md, section 9, "A contract for every app built on `loom-ui`", rule 3). No plugin or web driver exists yet to test a change against, so building them now would be a guess. The review also showed that rule 3 claimed more than it held: it said those drivers would need no change to the runtime or the `App` trait. It now says which gaps need one.

| # | Finding | Target |
|---|---|---|
| 9 | A text run always says left to right. This was already a documented limit, and it stays | All |
| 12 | A turn's answer has no word on whether a key was handled, which VST3 asks for on key down and key up; Tab past the editor and native pointer capture need the same | Plugin |
| 14 | The clipboard thread is one per process, background work runs on detached threads, and the native file chooser blocks: all assume the process outlives every editor | Plugin |
| 15 | The runtime and both `Moment` types take `std::time::Instant`, which a browser build cannot make, and the platform is fixed when the program is built | Web |
| 16 | The reviewer suggests the first web accessibility adapter be built in the web driver, from the tree, changes, and node IDs the runtime already gives | Web, added to [OQ-23](../product/open-questions.md#oq-23-accessibility-for-a-ui-drawn-in-a-browser-canvas) as an option |
| 17 | Before the SDK is published, the control callbacks should be narrower: the app's click handler tries 15 views in turn, and the meter example rounds its level in the model because live values hold only text | SDK |

## Advice that is not a finding

- **The renderer.** The reviewer advises keeping the instanced renderer the canvas uses (ADR-0010), and measuring a real case before adopting Vello for any of its drawing.
- **The tree send.** The reviewer advises measuring how long a whole accessibility tree takes to build and send on a large patch, since finding 20 copied one on every send. Part B removed the copy; the measurement is still worth taking before the tree grows.

## Questions the reviewer left open

These are not defects. They are cases the reviewer could not settle from the code, and they are worth a test or a by-hand check when the work they touch comes up:

- **Audio while editing.** Does editing the patch ever cause an audio underrun?
- **Tracing a patch without sight.** Can a blind musician follow a signal from a module, through its cables, to the output, with the screen reader alone?
- **Text at 200%.** Does every panel stay usable with the system's text scale at 200%?
- **Two views of one patch.** What happens when two views show the same patch and both are edited?
- **Real gestures.** Do gestures on real hardware behave as the event paths the tests drive?
