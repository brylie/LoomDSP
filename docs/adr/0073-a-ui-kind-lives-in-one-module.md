# ADR-0073: A UI kind lives in one module, and the order between kinds lives in one table

- **Status:** Accepted
- **Date:** 2026-12-07
- **Related requirements:** NFR-UX-01, NFR-UX-06, NFR-OSS-08
- **Specification:** behaviour stays in the [UI layer specification](../design/ui-layer.md) and [panel widgets](../design/panel-widgets.md). The file layout, and how a kind's parts are written, go in [`docs/dev/architecture.md`](../dev/architecture.md) with the pilot.
- **Refines:** [ADR-0041](0041-own-ui-layer.md). It says how the UI crates hold their kinds of widget, gesture, and view. ADR-0041's one `Message` type and one `update` stay, and so does ADR-0021's view-model seam.

## Context

A kind is one member of a set that grows: a built-in widget in `loom-ui` (slider, select, radio, field), a control or a drag gesture on the canvas, a view or overlay in the app. Each kind has data (its configuration and state) and behaviour (layout, drawing, keys, screen reader actions, its accessible node, what it holds of the pointer).

The engine keeps a kind together. A module's file holds its static descriptor and its `impl Module`, and registry-wide tests (`crates/loom-modules/tests/param_glide.rs`, `tests/normals.rs`) fail when a module misses a hook. Adding a module touches one file and one registry line. The controller does the same for its state (ADR-0034): each part with its own rules is a typed part.

The UI crates keep a kind only partly together. The [workspace architecture review of 2026-12-07](../research/2026-12-workspace-architecture-review.md) found, at 003f13d64:

- In `loom-ui`, a built-in widget already has a module of its own for its configuration and its pure rules: `slider.rs` holds `Slider` and its key steps, and `select.rs` holds `Select`, its key mapping, and its type-ahead. The rest is outside it. The widget is a variant of `Kind` (`element.rs:293`, 19 variants), and its runtime glue sits in `runtime.rs` (key and action handlers), `layout.rs` (an `Option` on `Record`), `draw.rs`, and `window/order.rs` (`panel_nodes`). Its data has three lifetimes: configuration on the element, rebuilt with each view; the layout record, rebuilt with each layout; and state that lasts, held by the runtime (`Pointer.slide`, `Window.select`, `Runtime.typed`).
- On the canvas, a drag gesture is a variant of `Interaction` (`input.rs:1375`, 14 variants), matched in `press`, in the move and release arms of `handle` (981 lines), in `overlay.rs`, and in `grid_scroll.rs`. A canvas control is a variant of `WidgetViewKind`, and `WidgetViewKind::Knob` alone appears in 8 places in `controls.rs`.
- In the app, a `Message` variant (113 of them) is placed in up to five tables, four of which use a wildcard.

These lists are kept by hand, and they have drifted. A rising layer ends a custom capture but not a slider drag (#1096). Two timer messages are missing from `keeps_patch`, so autosave never goes idle while audio is lost (#1097). The canvas select list types ahead one character at a time (`select_popup.rs:342`), while `loom-ui`'s builds a string from characters typed within 500 ms (`select.rs:330`), and the two specifications say different things (#1100). Each drift compiled, because a wildcard arm or an ordered chain does not fail when an entry is missing.

Some of the lists are not about one kind but about how kinds relate: which handler hears a key first, which layer takes the pointer, which hold wins, where focus goes when an overlay closes. These are order rules. Spread across files, the order is hard to see, and a handler placed one step too early can take keys with no error. One keymap (#494) has to reorder four such chains.

New kinds are coming: nine face archetypes (#951), the curve editor (#952), probe displays (#1003), and the web and plugin drivers (#911, #910), which must report and route the same kinds. Every kind added now pays the cost.

## Options considered

1. **Keep the central matches, and make them exhaustive.** Remove every wildcard so a missing case fails to compile. Pros: small, no new structure, finds missing cases. Cons: a kind's code stays spread over five files, and the author learns where to add it one compiler error at a time. Ordered chains, which caused the worst drifts, are not matches and gain nothing.
2. **A trait object for every kind.** Each kind implements a public trait like `Custom` (`custom.rs:83`) and is stored as `Box<dyn ...>`. Pros: one file per kind, and `Custom` already exists. Cons: the set of kinds becomes open, so nothing lists them and no test can loop over them. All sixteen of `Custom`'s methods have a default body, which is a wildcard in disguise: a kind that forgets one compiles. Dynamic dispatch and `Any` downcasts gain nothing for widgets the crate owns.
3. **One module per kind, one closed list of kinds, and the order between kinds in one table.** Each kind's data and behaviour, for all three lifetimes, sit in one module. One closed list names every kind, and the compiler or a kind test fails when a kind lacks a part. Each order rule is one central table with a test of its order. Pros: adding a kind is one module and one list entry; a test can loop over every kind, as the module registry tests do; order is written down once. Cons: the list has to be forwarded to each kind; migrating existing kinds takes many small pull requests.
4. **A new UI framework, an entity-component system, or a crate per layer.** Pros: a clean start. Cons: it rewrites code that works, throws away the headless harness and the accessibility work already proven, and a crate split pays off only after the boundaries inside the crate exist.

## Decision

Option 3. In `loom-ui`, `loom-canvas`, and `loom-app`, these four things hold:

1. **A kind lives in one module.** Its configuration, its layout data, its lasting state, and every part of its behaviour (layout, drawing, keys, screen reader actions, accessible node, and the pointer holds it starts) are in one file or one folder. Code outside the module only routes to it.
2. **One closed list names the kinds** of each set, as an enum, and every place that needs all of them goes through that list. A kind that lacks a part fails to compile or fails the kind test. No wildcard arm, and no default for a part that carries behaviour, may hide a missing one.
3. **A test loops over every kind** for the rules every kind keeps: an accessible name and role, keyboard operation, and an end to every hold it starts. Each kind gives the test a sample of itself, as each module gives the registry its descriptor.
4. **Each order rule between kinds lives in one table:** key routing, layers, pointer holds, and focus moves. The table is ordered data or one exhaustive `match`, never a chain spread across functions, and a test checks its order against the specification.

The app keeps one `Message` type and one `update` (ADR-0041). A view owns a nested message enum and the code that handles it, as `learn::Message` does, and `App::update` routes to it. How a message is classified (it keeps the patch, it runs in the background) is one exhaustive function.

How the parts are written (one trait, or one function per phase; a hand-written forwarding `match`, or a macro) is left to the pilot and to `docs/dev/architecture.md`. The public `Custom` trait stays as it is, for elements an app writes itself.

## Consequences

- **Adding a kind becomes one module and one list entry,** and the compiler and the kind test list what is missing. The face archetypes, the curve editor, and new canvas controls start in this shape.
- **Order becomes visible.** One keymap (#494) changes one table instead of four chains. The plugin driver (#910) can ask the key table whether a key was taken.
- **Existing kinds move in small pull requests,** one kind or one order table at a time, with no behaviour change, except where a drift is fixed and the spec says so. #1100 is the checklist. Nothing moves in a big rewrite.
- **A pilot comes first.** Move the select list (one kind, two copies that already differ) or the slider with the pointer-hold table (#1096) into the new shape. It settles how the three lifetimes sit in one module and how the parts are written. Record in `docs/dev/architecture.md` how many files it takes to add a widget before and after. If the shape does not pay, write a new ADR.
- **`WidgetViewKind` still mirrors `WidgetKind`** (ADR-0010). The canvas keeps no dependency on `loom-core`, so each canvas control module holds the view side only.
- **`docs/dev/architecture.md` and CONTRIBUTING.md** describe the layout and the steps to add a kind, in the same pull request as the pilot.
- **This is not a licence for new crates.** Kinds move into folders inside their crate. A crate split needs its own decision.
