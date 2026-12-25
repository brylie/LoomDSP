# Vision

## Summary

Kudelma is an open-source modular audio environment written in Rust. It is a desktop application for musical experimentation and live performance. Users build instruments and effects by connecting small DSP modules on a visual canvas. They hide the wiring behind a custom front panel and play the result on stage with MIDI controllers.

Kudelma is built for Linux from day one, alongside the Mac. Windows support is experimental.

Kudelma is not a DAW. It is a grid for building **living musical systems**: patches that play, evolve, and arrange themselves through modulation, randomness, texture, sequencing, looping, and logic. Many of its ideas come from natural systems: growth, drift, populations, and the rules of cellular automata and chaos. Everything is a module, connected the same way: synths and effects, modulators, note effects, sequencers, loopers, and even arrangement (ADR-0011). Small modules each do one job, and larger devices are open sub-patches built from them.

Kudelma is also a place to learn modular sound design, and it is built to be played by everyone, including musicians who use a screen reader. The leanings behind these choices, such as creativity by constraint, are in the [design philosophy](philosophy.md).

A flagship example: a patch that plays group A's loops round robin, each twice, then hands over to group B after two rounds, then returns to A. A clip launcher cannot express this; in Kudelma it is ordinary patching with counters and selectors, and the same building blocks scale from loops to parts to whole songs ([use case UC8](personas-and-use-cases.md), [arrangement specification](../design/arrangement.md)).

People share their patches and modules, as with VCV Rack, so an ecosystem of creators grows around the core. A shared patch sounds the same on every computer. Exporting patches as plugins (CLAP, VST3) or standalone apps, and a web build, will come after living systems are proven ([roadmap](roadmap.md), "Later").

## The problem

Sound designers who want deep modular control face a split today:

1. **Modular environments** (Bitwig Grid, Reaktor, Max/MSP, VCV Rack) give deep control. But most are closed source, tied to one host, or hard to turn into a clean, shareable instrument.
2. **Plugin frameworks** (JUCE, iPlug2, Faust, Rust plugin frameworks) produce distributable plugins. But they require writing code, and the design loop is slow compared to patching.
3. **Live performance** with modular software is fragile. Complex patches cause CPU spikes, and editing during a show risks dropouts.

## The vision

> Patch it, play it live, then share it. All from one open-source tool.

A musician should be able to start from an empty canvas, build a system of sequencers, loopers, and modulation, give it a tidy panel, map it to a MIDI controller, and play it on stage without worry. The system keeps changing while they play, and the canvas shows what it is doing. When it is ready, they share the patch, and others can open it, play it, and learn from it.

## Priorities

1. **A working instrument for live performance.** Patching, MIDI controllers, front panels, presets, and stable audio come first.
2. **Encapsulation and panels.** These make large patches manageable and playable.
3. **Living systems.** Loopers, groups and next actions, counters and logic, scenes, sequencers, and modulators: patches that play and arrange themselves.
4. **Sharing.** Self-contained patch files, a patch library, and a module ecosystem, following VCV Rack.

**Kept out on purpose, for now: plugin and standalone export.** Generative live performance and plugin export pull in different directions. Plugins bring host integration, automation, several formats, and per-platform builds and signing. Doing both at once risks doing neither well. We revisit export after living systems are proven (roadmap, "Later").

## Product principles

Each principle includes its reason, so we can judge trade-offs later.

1. **Audio never glitches because of the UI.** Editing a patch during a performance must be safe. Reason: Kudelma is a live instrument. One dropout on stage destroys trust.
2. **Patch anything to anything.** Signals share one numeric format, one rate, and normalised ranges, in the spirit of Eurorack and Bitwig Grid. Types guide the user with colour but never block a connection. Reason: the creative value of modular comes from unexpected connections.
3. **Encapsulation is the main tool for managing complexity.** Any selection can collapse into a sub-patch with its own ports and panel. Reason: large patches become unreadable fast.
4. **The panel is a product, not a debug view.** Front panels should look finished enough to perform with and to ship. Modules, sub-patches, and patches all use the same panels, so a finished sub-patch works like a built-in module. Reason: a performer needs clear controls, and export is only useful if the result is pleasant to use.
5. **Rust end to end.** Engine, UI, file format, and export tooling are all Rust. Reason: one language and one type system across the whole stack. No bridge to JavaScript, no duplicated data model. See ADR-0005.
6. **Open standards, without being limited by them.** We use open formats (CLAP, VST3 now that its SDK is MIT, WAM2, WebGPU via wgpu, WASM) where they help. We do not shape the core architecture around the browser. Reason: open standards help the ecosystem, but the desktop live instrument is the main product.
7. **Patches are data, not code.** Loading a patch never runs arbitrary code. Reason: users will share patches. Safe sharing needs this guarantee.
8. **Everything is a module.** Modulators, note effects, sequencers, loopers, device-style processors, and arrangement logic are modules in the grid, not separate parts of the program. Reason: one way to connect things means anything can modulate, sequence, or process anything else, and every feature saves, undoes, and exports the same way. See ADR-0011.
9. **Polish worthy of the stage.** The patch canvas aims for the clarity and finish of Bitwig Studio's Grid: compact modules, clear cables, controls and live displays on the modules themselves (direct manipulation, ADR-0013). Reason: musicians judge an instrument by how it feels to play and to read at a glance. See ADR-0010.
10. **Permissive and AI-friendly.** Apache-2.0 code, only permissively licensed dependencies, and a preference for upstream communities that welcome AI-assisted contributions. Where no suitable crate exists, we build the primitive ourselves and publish it as a crate. See ADR-0006. Reason: Kudelma is built with heavy AI assistance, and we want to give back to the projects we depend on.
11. **Every decision teaches.** Kudelma is also a way to learn modular sound design, for musicians and for developers. When we settle how something works, we write down the theory behind it, not only the rule: what the signal is, why the obvious approach fails, and how Eurorack, VCV Rack, and Bitwig Grid handle it. These explainers live in [`docs/learn/`](../learn/README.md), linked from specifications and code. Reason: many people come to modular to learn, including the people who build Kudelma. A rule without its theory teaches nothing, and the next person who does not know the "why" will undo it.
12. **One design language.** Every panel, on a module, a sub-patch, or a front panel, is built from one shared set of widgets, and each widget looks and works the same everywhere. Modules declare what they control, and their panel follows from that; authors can choose another widget or a layout, but not a new look. Panels stay clean and minimal: one global theme, no images, and contrast that is checked once for every panel. A sub-patch's surface shows the same widgets as its inside, and any of them can be exposed. Reason: in many modular systems each module has its own design, so users must study every module before they can play it. Learning a knob or a curve editor once should be enough, on stage and when entering a sub-patch. See ADR-0024 and ADR-0025.
13. **Let players see how a sound is made.** A module's panel should help a musician predict what an edit will do and follow what happens when they play. A longer attack stretches the rise of an envelope. When two notes overlap, one can be rising while the other is already fading. Seeing both helps a learner connect the sound to the gesture and helps a performer understand a patch at a glance. [Module shapes and playing state](../design/visual-system.md#module-shapes-and-playing-state)

14. **Accessible from day one.** A musician who uses a screen reader can build, read, and play a patch. Every control has a name, a role, and a keyboard path in the same change that adds it, and colours are checked for contrast and colour vision. Reason: an instrument that leaves players out is not finished, and adding access later costs more than building it in. See ADR-0041 and [UC11](personas-and-use-cases.md).
15. **Same patch, same sound.** The same patch and input give the same output, bit for bit, on any computer and at any buffer size. Randomness is seeded. Reason: sharing and teaching depend on it, and a living system is only worth sharing if others hear what its maker heard.
16. **A module does one job, once.** More of something comes from copies or a sub-patch, and a familiar device ships as an open sub-patch of small modules. Reason: small modules are easier to learn, combine in more ways, and have no fixed count the player cannot change. See ADR-0017 and ADR-0081.
17. **Everyone's modular environment.** Kudelma aims to be capable, reliable, beautiful, and free, with no licence, paid tier, or pro version between a player and any module. We build in two steps. First comes a solid foundation of single-purpose modules that combine. Then come higher-order tools built on it: instruments and processors that join many capabilities behind one designed panel, which a player can often open to see how they work. Ideas come from the whole world of music tools. We learn what a kind of tool does by trying it and by reading what people say about it, then describe its purpose in plain terms and design our own from that and from published theory. We never read another tool's code, and we never copy its text, layout, control names, parameter set, or presets. Reason: modular sound design should be open to everyone, and respect for the people who make other tools means taking inspiration, not their work. See ADR-0018.
18. **Made for flow.** Kudelma helps a player get into a state of flow and stay there. A module shows what it does by shape, place, and movement, which the eye takes in at once. A link is drawn, not numbered. Progress shows on the thing that plays. A symbol that is a picture of its effect, or an exact value such as 19 ms, comes before a word, and a word stays where no symbol is clear. The full name is always in the hover text, at the focus, and for a screen reader. Reason: each label to read and each number to match takes attention from the music. Shapes also speak to players who do not read English. See ADR-0093.
19. **Linux is a first-class home.** Kudelma is built and tested on Linux from day one, and each release has a Linux download beside the Mac one. A feature is not finished if it works only on the Mac. Windows is experimental until someone has checked it on a real computer (ADR-0102). Reason: new sound software often leaves Linux musicians out, or reaches them last. They deserve new, playful and beautiful instruments as much as anyone.

## Goals (version 1.0)

- G1. Build instruments and effects from a core library of primitive modules, with sample-accurate feedback.
- G2. Play patches live with MIDI controllers, presets, and a locked performance mode, with no dropouts.
- G3. Collapse any part of a patch into a reusable sub-patch with its own front panel.
- G4. Share living systems: self-contained patch files that others can open, play, and learn from, and a growing library of community patches and modules.
- G5. Provide a documented module SDK so others can add DSP modules in Rust.
- G6. Publish reusable primitives (for example real-time helpers, DSP algorithms, and the canvas) as standalone crates.
- G7. Build the module library planned in the [module catalogue](module-catalogue.md): our own list of module types, from primitives to open abstractions, all as modules in one grid. Its breadth matches the best modular environments, but it is measured against our plan, not against another product.
- G8. Give musicians on Linux the same instrument as musicians on the Mac, in the same release.

Later goals, not scheduled: export patches as CLAP and VST3 plugins and standalone apps (ADR-0004), and run in the browser with WAM2 export. The strongest case for the browser is education: a teacher shares a link, and students start patching with no install.

## Non-goals (version 1.0)

- **A DAW.** No arranger of clips or tracks, no mixer, and no track list. Arrangement happens inside the grid: loopers with groups and next actions, counters and logic, scenes, and modulation curves (ADR-0011). Curves over a whole piece are drawn as lanes of an Automation module, in a dock along the bottom of the window, and reach the patch through its outputs (ADR-0077).
- **Plugin and standalone export.** Not in 1.0: they come once living systems are proven (see "Later goals"). They will ship; only their timing waits.
- **The browser as the primary interface.** A web build comes after 1.0, as a first-class target ([UI design goal 3](../design/ui-layer.md#design-goals)).
- **A JavaScript or webview UI.** See ADR-0005.
- **A general text-based DSP language.** We may import Faust later.
- **Running third-party plugins inside a patch.** This adds a large surface for crashes and licensing issues.
- **Cloud accounts, a hosted marketplace, or collaboration servers.** Sharing works through files first.
- **Mobile apps.**
- **Video or visual synthesis.**

## Success measures

These are first proposals. We revisit them with the feedback of the first players, in M3.5.

| Measure | Target for 1.0 |
|---|---|
| Time for a new user to build a playable subtractive synth from primitives, following the tutorial | Under 20 minutes |
| Reference patch (about 100 modules, 8 voices) at 48 kHz, 128-sample buffer | Under 25% of one core on the reference machine |
| Live soak test: 1 hour of playing, preset changes, and patch edits | Zero dropouts, no memory growth |
| MIDI controller latency (input event to audible change) | One audio buffer plus driver latency, no extra |
| Self-arranging set | A 30-minute set that arranges itself (loopers, groups, counters, scenes) runs live with zero dropouts |
| Sharing | A patch saved on one machine, with its loops and samples, opens and plays the same on another machine and platform |
| Access | A screen reader user builds the tutorial's subtractive synth and plays it, with no help from a sighted person |
| Community | At least one published crate used by another project |

## How we build it

- **AI-assisted development.** Planning and implementation lean heavily on AI tools. Docs, ADRs, and clear requirement IDs help both people and AI agents work from the same context.
- **Open backlog.** A public GitHub project with milestones per roadmap phase, so anyone can see what comes next and report issues against it. The project does not accept outside pull requests ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
- **Small, usable phases.** Each phase ends with something people can try. This keeps momentum and reduces burnout risk.
- **Specification first.** A feature is built from an agreed specification, and its theory goes in an explainer ([specs](../design/README.md#spec-first)).
- **Shared building blocks.** The DSP algorithms, the music theory, the UI layer, and the codecs are kept free of the patch and the engine, so other focused audio tools can use them later (G6).

## Prior art and inspiration

| Project | What we learn from it |
|---|---|
| Bitwig Grid | Polymorphic, colour-coded signals that all interoperate; phase-driven design; modulation built into every parameter; the reference for canvas polish and feel |
| Bitwig Studio modulators and devices | All in scope, but as modules in one grid |
| Bitwig Studio clip launcher | Loopers with groups and next actions. In Kudelma these are modules, so logic can drive them: for example, a counter that starts another group after N round-robin loops |
| Eurorack | Patch anything to anything; voltage conventions such as 1V per octave |
| NI Reaktor | Deep encapsulation, polished front panels |
| Max/MSP and RNBO | Patch-then-export workflow |
| Plogue Bidule | Plain, reliable graph patching for performance |
| VCV Rack and Cardinal | Open module ecosystem, and the sharing model we follow: people swap patches and modules |
| Faust | Whole-graph compilation for sample-accurate feedback |
| HexoDSP, FunDSP | Rust DSP building blocks and graph design |
| Elementary Audio | Graph diffing and reconciliation on the control thread |
