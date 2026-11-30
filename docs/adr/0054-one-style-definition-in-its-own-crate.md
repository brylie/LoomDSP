# ADR-0054: One style definition in its own crate

- **Status:** Accepted
- **Date:** 2026-11-29
- **Related requirements:** NFR-OSS-09 (one style definition), NFR-OSS-10 (token export and gallery), NFR-UX-08 (accessibility floors), FR-PANEL-06 (global themes), FR-SIG-02 (a colour and a shape per signal type)
- **Related decisions:** [ADR-0025](0025-one-design-language-and-derived-panels.md) (one design language; themes are global), [ADR-0041](0041-own-ui-layer.md) (our own UI layer), [ADR-0051](0051-the-local-check-tests-only-what-a-change-can-reach.md) (the local check tests only what a change can reach), [ADR-0006](0006-dependency-and-licence-policy.md) (dependencies), [ADR-0055](0055-a-face-handle-steps-as-its-knob-twin.md) (a face handle steps as its knob twin, decided on the same day)
- **Supersedes:** [ADR-0052](0052-signal-colour-and-shape.md) in part: the Consequences line "`signal.rs`. `SignalType::colour` returns the new values, one per type". Everything else in it still holds. The handle step, settled by the same set of questions, is [ADR-0055](0055-a-face-handle-steps-as-its-knob-twin.md), which supersedes a sentence of ADR-0053.
- **Specification:** [Visual system, The style definition](../design/visual-system.md#the-style-definition) and [How the definition is built](../design/visual-system.md#how-the-definition-is-built)

## Context

The app's look is written in five places today:

- `crates/loom-canvas/src/theme.rs`: the canvas's `Palette`, the family header colours, and the WCAG contrast function.
- `crates/loom-app/src/style.rs`: the chrome's text sizes, palette tokens, button role tables, and the looks it builds for `loom-ui`.
- `SignalType::colour` in `crates/loom-core/src/signal.rs`: the five cable colours, as bytes, in the engine core.
- `HintStyle`'s `Default` in `crates/loom-ui/src/hint.rs`: a grey hover box, used when an app sets no look.
- `canvas.wgsl`: the colour and spacing of the canvas's dot grid, as numbers in the shader.

NFR-OSS-09 asks for one definition that holds every colour and size, so a restyle changes data and no other code. Its home has to meet these constraints:

- `loom-canvas` and `loom-app` both read it. `loom-app` depends on `loom-canvas`, and `loom-canvas` does not depend on `loom-core`.
- `loom-ui-core` and `loom-ui` know nothing about patches ([UI layer](../design/ui-layer.md), section 1, rule 1). Words such as Audio, Pitch, or module family are patch words.
- The engine core holds no UI colour, and the engine crates never depend on UI crates (AGENTS.md, hard rule 6).
- The web target is first class, so the definition must build for `wasm32-unknown-unknown`.
- Its tests must run in the local check whenever the code they guard changes (ADR-0051), and CI must refuse a definition that breaks a floor.

A smaller choice meets the definition here: a signal type's colour must live where the canvas can read it, which the engine core is not.

## Options considered

1. **Grow `loom-app/src/style.rs` to hold everything, and pass every value to the canvas.** No new crate. But the canvas cannot depend on the app, so it would keep a second copy of each default or take every value through its model by hand. The definition would also sit in a crate that needs `winit` and `wgpu`, so a web build or a plugin could not share it.
2. **Grow the canvas's `Palette` in `loom-canvas` to hold everything, and let the app read it.** The app already depends on the canvas. But the toolbar's and the dialogs' tokens would then live in the patch canvas's crate, which pulls in `wgpu`.
3. **Put it in `loom-ui`.** Every UI crate already depends on it. But role names such as Audio and Pitch are patch words, and `loom-ui` is a general toolkit meant to be published (FR-SDK-06).
4. **Put it in `loom-core`, next to `SignalType`.** The colour of a type would sit beside the type. But the engine core would hold UI data, and `loom-canvas` would have to depend on the engine core to read it.
5. **A new crate, `loom-style`, that depends only on `loom-ui-core`** (for `Color`). `loom-canvas` and `loom-app` depend on it. `loom-ui` does not: it takes every look from its host.

For the signal colours:

- **A. Remove `SignalType::colour`.** The definition holds the five signal colours by role name, and the app maps a `SignalType` to its role.
- **B. Keep `SignalType::colour`, returning the role colours.** There would be two copies of the five colours, or `loom-style` would have to read them from `loom-core`, which would bring the engine core into `loom-canvas` through it.

## Decision

Option 5, with A (Brylie, 2026-11-29, in answer to the M2.5 plan's questions B3 and B2, before the plan sign-off, as the plan recommended). The answer to the same card's question B4, how a face handle steps, is [ADR-0055](0055-a-face-handle-steps-as-its-knob-twin.md).

- **One crate, `crates/loom-style`.** It holds the one style value, `loom_style::DARK`: plain data in named groups, every token reachable by a path (`roles.audio`, `surfaces.tile`) and a kind, by one declarative macro, so tests and the token export (NFR-OSS-10) walk the same list. Its only dependency is `loom-ui-core`, so it builds for `wasm32-unknown-unknown`. The floors (NFR-UX-08) and the colour measures (contrast, ΔE, the colour-vision simulations) live in it too, as library code the tests and the export share.
- **Readers.** The canvas reads the style through its model, and its `Palette` goes. The app's `style.rs` keeps the functions that build `loom-ui` looks, and reads every value from `DARK`. `loom-ui` keeps no look of its own: every look is the host's.
- **A test refuses literals elsewhere.** It scans the sources of `loom-app`, `loom-canvas`, and `loom-ui`, and lives in `loom-app`, the one crate that depends on all three, so a change to any of them runs it in the local check (ADR-0051). Behaviour constants (timings, drag throw, arrow steps, zoom limits, hit slop) are not style; the test lists each by name with its reason.
- **A.** `SignalType::colour` leaves `loom-core`. The app maps each `SignalType` to its role in the definition.

*Why 5:* it is the only home that both the canvas and the app can read with no dependency on each other, on the engine, or on a window toolkit, and that keeps patch words out of `loom-ui`. *Why A:* one copy of each colour, in the one definition, and an engine core with no UI data; a light theme (FR-PANEL-06) changes signal colours without touching the engine.

## Consequences

- **New crate.** `crates/loom-style`, with `cargo deny check` passing before it is used (UI layer, section 1, rule 5). The wasm build task (`mise.toml`) builds it, and `loom-canvas`'s and `loom-app`'s dependency lists name it. `loom-ui-core` stays free of dependencies.
- **`theme.rs` goes.** `Palette`, the family colours, `contrast_ratio`, and `MIN_TEXT_CONTRAST` move to `loom-style`. The ΔE and colour-vision code, test-only today, becomes library code, because the export reports measured contrast and the nearest role.
- **`loom-ui` takes every look from its host.** `HintStyle` loses its `Default`, and `App::hint_style` has no default body. Its widget sizes (check box, radio mark, slider thumb and target, select marks) move into the looks the host fills. Its example programs, which do not use LoomDSP, write their own looks.
- **`signal.rs`.** `SignalType::colour` is removed. The app maps a type to its role (`signal_role` in `loom-app/src/scene.rs`, in place of `signal_colour`), the canvas's scene carries that role, and the canvas reads the role's colour from the style it is given. The visual system's first acceptance criterion tests the mapping.
- **The local check.** The literal test runs with `loom-app`'s tests, so a change to `loom-ui` or `loom-canvas` alone reaches it. Its ratchet list, the files still allowed size literals, shrinks with each M2.5 issue and is deleted with #949.
