# Stereo Cables Specification

How the engine decides which cables carry stereo, and what modules do with it, so a stereo chain is one row of modules instead of two.

- **Kind:** living specification.
- **Status:** Agreed and implemented ([#23](https://github.com/brylie/LoomDSP/issues/23)), except a slot that widens (ADR-0070), in rules 2, 5, 6, 7, 8, and 10, which is not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). Rules 25 to 27 (copy 1 takes copy 0's state) were added from the research in [#203](https://github.com/brylie/LoomDSP/issues/203), with [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md). Their module side, `Module::copy_state_from` on every built-in module, is built ([#229](https://github.com/brylie/LoomDSP/issues/229)); the engine calls it with #23. `ProcessContext` supplies the channel, and Noise mixes it into the seed when a right copy starts.
- **Decision behind it:** [ADR-0020](../adr/0020-inferred-channel-count.md), refining [ADR-0007](../adr/0007-polymorphic-signal-model.md), and [ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md) for a slot that widens. [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md) for the state of copy 1.
- **Use case and requirements:** FR-SIG-07, FR-SIG-01, FR-SIG-03, FR-CANVAS-12, NFR-RT-01
- **Background:** [Stereo cables](../learn/stereo-cables.md): why copies, how each signal type downmixes, why a downmix can cancel. [Hot patching](../learn/hot-patching.md): why a cold copy 1 clicks.
- **Prior art:** Eurorack patches stereo as two cables and dual modules. VCV Rack carries several channels on one cable and lets each module decide what to do with them. Bitwig Grid works in stereo by default. Named only to explain the trade-offs; the rules below are our own.
- **Issues:** #23, #203 (new paths without a cold start)
- **Code:** `crates/kudelma-core/src/descriptor.rs` (`Channels` in `descriptor/port.rs`), `compile.rs` (downmixes in `compile/inputs.rs`, the keys that carry state across swaps in `compile/keys.rs`), `module.rs`, and `engine.rs`; Stereo Join and Stereo Split in `crates/kudelma-modules/src/mix.rs`; the stereo tool in `mix/pan.rs` (with the strip it shares with the Stereo Mixer in `mix/strip.rs`), `mix/width.rs`, and `mix/mid_side.rs`.

## Goal

"I have a stereo source. I want to run it through a filter and a delay and hear both sides, without building the chain twice. And my modulation cables should not cost twice as much because somewhere in the patch there is stereo."

Example: a stereo source goes into a filter, then a shaper, then Audio Out. An LFO moves the filter cutoff. The filter and the shaper run once per side. The LFO and its cable stay mono.

## Behaviour

The player does nothing to make stereo happen. They patch as today.

| The player does | What happens |
|---|---|
| Patches a stereo output into a module's audio input | That module runs once per side. Its outputs become stereo, and so does everything downstream that passes audio on. |
| Patches a mono output into the same chain | Nothing changes. A mono chain stays mono and costs what it costs today. |
| Patches a stereo output into a control input, such as a cutoff | The control reads the average of the two sides, unless the module already runs per side for another reason. Then each side reads its own channel. |
| Removes the last stereo cable into a chain | The chain becomes mono again at the next compile. |

How the canvas shows a stereo cable is FR-CANVAS-12 (M2). See Open points.

## Rules

### Widths

1. **A cable carries one channel (mono) or two (stereo).** Nothing else. *Why:* FR-SIG-07 asks for stereo. More channels (surround, multichannel output) can extend the same rules later and are out of scope.

2. **A cable's width is the width of the output it comes from.** It is computed when the graph compiles and is never stored in a patch. The one stored fact it reads is the channel count of a slot that widens (rule 6), which belongs to the slot's data, not to a cable. Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). *Why:* the width follows from the graph, so storing it would only let it go stale. Old patches load and get the same widths.

### Declaring stereo behaviour

3. **Every port declares its channel behaviour** in a new required `PortSpec` field, `channels: Channels`, written in the struct literal like `range`:

   | Value | On an input | On an output |
   |---|---|---|
   | `Channels::PerChannel` | Stereo arriving here makes the module run once per channel. | As many channels as the module runs: mono, or stereo when copied. |
   | `Channels::Downmix` | Stereo arriving here does not make the module run per channel. | Not allowed. |
   | `Channels::Stereo` | The module reads both channels itself. | The module always writes two channels. |

   *Why required:* like the range, it is a choice the author should make on purpose. A default hidden in a builder would make every control input either too costly or wrong.

4. **The usual choice by signal type:** audio inputs are `PerChannel`. Modulation, pitch, phase, and gate inputs are `Downmix`. Outputs are `PerChannel`. An author may choose otherwise, for example a stereo-aware amplifier whose gain input should also run per channel, or the arithmetic modules (Add, Subtract, Multiply, Divide), whose `a` and `b` are `PerChannel` because they carry audio as often as control ([M1 modules](p1-modules.md#arithmetic-mt-math-01)). Generators such as oscillators and noise keep `PerChannel` outputs, so they stay mono. A generator declares a `Stereo` output only when its two sides differ by design, such as spread unison or noise that differs on each side. *Why:* audio is what players want in stereo. Control signals are almost always mono, and FR-SIG-07 says not to pay twice for them.

5. **A module with any `Stereo` port is never copied.** Its other inputs must be `Downmix`, and its other outputs are always mono. The registry rejects a descriptor that breaks this, one with `Downmix` on an output, and one with a slot that widens (rule 6) beside a `Stereo` port or beside another such slot (the last not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)). *Why:* a module that reads both channels itself has already decided how to handle them. Copying it would run its stereo logic twice.

### Inference

6. **A module runs as two copies when it has no `Stereo` port and at least one `PerChannel` input receives a stereo cable, or its slot that widens holds two channels.** Otherwise it runs as one instance. A buffer slot can be declared to widen ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md)); its width is the channel count written in its patch entry, not the audio there now, so it holds while the audio is missing or loading, and changes only when the player loads or clears the slot ([Buffer Reader](buffer-reader.md), rule 15). The slot that widens is not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). *Why:* these are the cases where per-channel processing is both wanted and possible. A stereo recording must give a stereo cable with nothing else patched.

7. **Output widths:** a `Stereo` output is always stereo. A `PerChannel` output is stereo when its module runs as two copies, and mono otherwise. So a module with no inputs, such as an oscillator, is mono unless it declares a `Stereo` output, or its slot that widens holds two channels (rule 6; not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)). *Why:* stereo then flows only from modules that make it, as FR-SIG-07 asks.

8. **Widths are found with a work queue, to a fixed point.** Start with every module and output mono, and queue every module with a `Stereo` output. Mark every module whose slot that widens holds two channels as running as two copies, and queue it too (not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)). Take a module from the queue and apply rule 7 to its outputs. For each module those outputs feed, apply rule 6. If it now runs as two copies, mark it and queue it. Stop when the queue is empty. A module changes from mono to stereo at most once, so each module is queued at most once and each cable is followed at most once. The work is linear in modules plus cables. *Why:* inside a feedback loop the widths depend on each other, so a single pass in order is not enough. Repeating full passes until nothing changes would also be correct, but in the worst case costs modules times cables. Starting from mono means a loop is stereo only if stereo enters it, which is the smallest answer that is consistent.

9. **Unit delays follow the same rules.** `core.route.one-sample-delay` has a `PerChannel` input and output. A delay the compiler inserts takes the width of the cable it breaks. Each channel has its own delay state, carried across schedule swaps by its key and channel. When an existing mono delay gains a right channel, the new right delay starts with the left delay's held sample. If the delay is new and its old source was mono, both sides start from the source's last sample. *Why:* a delay is an ordinary per-channel module; treating it any other way would mix the sides inside a loop. Copying the held sample avoids a one-sample drop as the loop becomes stereo. The keys are types of their own in `crates/kudelma-core/src/compile/keys.rs`: `TapKey` for a delay, `SourceKey` for an output channel, and `FillKey` for a parameter fill. Each is one 64-bit number on the audio thread. That file documents the fields, their ranges, the reserved bits, and the order the merges rely on, and its tests check that two different things never share a key.

### What inputs read

10. **Each copy reads its own channel.** Copy 0 is the left channel and copy 1 is the right. In a slot that widens, copy 0 reads the audio's channel 0 and copy 1 its channel 1, from the one shared buffer (not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)).

    | Input | Cable | Module runs as one | Module runs as two copies |
    |---|---|---|---|
    | `PerChannel` or `Downmix` | none | its default | its default, both copies |
    | `PerChannel` or `Downmix` | mono | the cable | the cable, both copies |
    | `PerChannel` | stereo | (cannot happen, rule 6) | copy 0 left, copy 1 right |
    | `Downmix` | stereo | the downmix of rule 11 | copy 0 left, copy 1 right |
    | `Stereo` | none | its default on both channels | (never copied, rule 5) |
    | `Stereo` | mono | the cable on both channels | |
    | `Stereo` | stereo | left and right | |

    *Why:* once a module runs per channel, giving each copy its own side of every stereo input is free and keeps the image. A downmix is only for modules that stay mono.

11. **The downmix depends on the input's signal type.** The compiler gives each downmixed input a buffer, written just before the module runs (one sample at a time inside a feedback loop).

    | Signal type of the input | Downmix |
    |---|---|
    | Audio, modulation, pitch | The mean, `(left + right) / 2`. |
    | Gate | The maximum, `max(left, right)`. |
    | Phase | The mean the shorter way round the circle: `d = right - left`, wrapped into the range from -0.5 (included) up to 0.5 (not included), then `left + d / 2`, wrapped into 0 up to 1. |

    *Why:* for levels, a mono signal spread to both sides downmixes back to the same level. A sum would make it 6 dB louder, and taking the left side would drop the right without warning. For pitch, the mean is the pitch halfway between. For gates, the maximum is high when either side is high, which is what a player expects, and a gate open on one side keeps its full level: 1.0, where the mean gives 0.5. A gate input reads 0.5 as high ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)), but a module that passes the gate on or uses it as a level, a gate into an amplifier, would get half of it from a mean. For phase, the plain mean of 0.9 and 0.1 is 0.5, the far side of the circle; the shorter-way mean gives 0.0. When the sides are exactly half a cycle apart, the rule still gives one fixed answer, `left - 0.25` wrapped, so output stays deterministic. All three cost a few operations per sample, with no tables or branches that depend on history. The explainer shows the cases.

    The author writes only `Downmix`. The input's signal type picks the method, so a port's type and its downmix never disagree.

12. **A mono cable into a `Stereo` input costs nothing.** Both channels point at the same buffer. *Why:* no copy is needed, because inputs are read only.

### Copies

13. **Copy 0 is the module's existing instance.** It keeps its engine slot and its state when the module becomes stereo or mono again. Copy 1 is created on the control thread from the registry, reset, and given the module's current parameter values before the new schedule is sent. At the swap it takes copy 0's state, if the module can copy it (rules 25 to 27). When the module becomes mono, copy 1 is sent back to the control thread to be freed. *Why:* the audio thread must not allocate or free (hard rule 1). Keeping copy 0 means a chain that turns stereo keeps its left side's sound.

14. **Both copies get every `set_param` call.** Each copy keeps its own parameter smoothing. *Why:* a module has one set of controls, whatever its width.

15. **A copy can ask which channel it is.** `ProcessContext::channel()` returns 0 for a module that runs as one, or for copy 0, and 1 for copy 1. A module with a seed (the Seed trait) must mix the channel into its seed, also when it takes copy 0's state (rule 27). *Why:* without it, a copied noise source or random step generator gives the same values on both sides, which is mono in disguise. *Two exceptions* leave the channel out. A module whose randomness chooses a route, not a signal, leaves it out, so a stereo signal stays a matched pair: Selector and the [Distributor](routing.md#distributor-mt-route-02) ([ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md)). A module whose random value belongs to a voice leaves it out, so both sides of one voice get that value: Voice spread is the only one so far ([ADR-0045](../adr/0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md)).

16. **Displays and modulation live values come from copy 0.** *Why:* the module has one panel. Copy 0 always exists, so lights do not jump when the module changes width.

### Modulation

17. **Modulation assignments never make a module run per channel.** A stereo source into a module that runs as one gives the mean, because a parameter has no signal type. Into a module that runs as two copies, each copy gets its own side, and a mono source gives both copies the same. *Why:* modulating a parameter from a stereo source is rare, and doubling the target for it would surprise the player. The rule mirrors `Downmix` inputs.

### API

18. **Stereo ports have their own accessors.** `PortIo::stereo_input(index)` returns `[&[f32]; 2]` and `PortIo::stereo_output(index)` returns `[&mut [f32]; 2]`. `PortIo::input`, `output`, and `split` are unchanged and, used on a `Stereo` port, give the left channel. *Why:* mono modules keep exactly the code they have. Only modules that opted in to stereo see two buffers. `PortIo::is_stereo_input(index)` is true while a stereo cable reaches a `Stereo` input, and false for a mono cable or none. When a mono cable takes a stereo one's place, it is false from the new schedule's first call, while the right side still fades to the left ([live patching](live-patching.md), rule 9). *Why:* a module that treats the widths differently, such as the [Stereo Mixer](p1-modules.md#stereo-mixer-coremixstereo), whose pan becomes a balance, must know the cable, and can glide over the same fade. Comparing the two sides would take a correlated stereo source for mono.

19. **The compile report lists the width of every output.** *Why:* the canvas needs it to draw stereo cables (FR-CANVAS-12), and the inspector to show it.

### Audio Out, telemetry, and display

20. **Audio Out has one `Stereo` input, `in`,** in place of `left` and `right`. A mono cable plays on both sides, through rule 12. *Why:* one stereo cable to the output is the natural end of a stereo chain. The mono case behaves as before, and costs nothing.

21. **Stereo Join and Stereo Split are the first stereo modules,** built in M1 from MT-MIX-03. Stereo Join takes two mono inputs (`Stereo` output). Stereo Split takes one `Stereo` input and has a mono output per side. *Why:* with one stereo input on Audio Out, a player with separate left and right signals needs Stereo Join. Stereo Join is also the smallest module that makes stereo, so the feature can be heard and tested. Stereo Split gives back the case that a downmix cannot: reading one side on purpose.

22. **A meter on a stereo output shows both channels. A scope and a spectrum show the mean of the two sides,** the same downmix rule 11 gives audio, whatever the output's type. *Why:* level is where the sides most often differ, and a player checks it per side. A scope trace is for shape, and one trace is easier to read. A scope of a signal whose sides are opposite shows a flat line, like any downmix (see the explainer). To see one side, probe a Stereo Split output.

23. **A port's hover text says "Stereo" when its cable is stereo,** until FR-CANVAS-12 (M2) draws stereo cables. *Why:* the player needs some way to see a width the engine chose for them.

### The stereo tool (MT-MIX-03)

Stereo Join and Stereo Split are in rule 21. The stereo tool has four more modules. Each has a `Stereo` port, so none is ever copied (rule 5), and a mono cable into a stereo input costs nothing (rule 12). **Status:** Agreed, M3 (navigator, 2026-12-08), [#992](https://github.com/brylie/LoomDSP/issues/992).

**Pan** `core.mix.pan`: places a sound between left and right.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0). `pan` (modulation, downmixed, default 0): added to the knob |
| Output | `out` (`Stereo`) |
| Parameters | `pan`: −1 (left) to 1 (right), default 0, read as "L 40%", "Centre", and "R 40%", as on the Stereo Mixer, smoothed as a position over 5 ms, with its glide reported |
| Panel | One knob |

- **One strip of the [Stereo Mixer](p1-modules.md#stereo-mixer-coremixstereo), alone.** A mono cable is panned with the constant-power law, `left = cos θ`, `right = sin θ`, `θ = (pan + 1)·π/4` (C. Roads, *The Computer Music Tutorial*, MIT Press, 1996), so each side is −3 dB at the centre and a sound panned across keeps its loudness. A stereo cable is balanced: at the centre both sides pass at unity, and turning one way lowers the far side by `cos(pan·π/2)`. When the cable's width changes, the gains glide from one law to the other over the cable's 5 ms fade, as on the Stereo Mixer (rule 18). The two modules share the strip in code.
- **The `pan` jack** adds to the knob after the assignments, in the knob's unit, and the sum is clamped to −1 to 1. A jack value that is not finite is left out. *Why a jack:* an LFO on it is an auto-pan that keeps its loudness, as a tremolo in stereo needs; a linear pan would dip 3 dB at the centre.
- The knob's hover text says "Pan for a mono cable, balance for a stereo cable."

**Width** `core.mix.width`: makes a stereo sound narrower or wider.

| | |
|---|---|
| Input | `in` (audio, `Stereo`, default 0) |
| Output | `out` (`Stereo`) |
| Parameters | `width`: 0 to 2, default 1, shown as 0% to 200%, smoothed over 5 ms, with its glide reported |
| Panel | One knob |

- **It scales the side part and keeps the mid part.** With `w` the width, `left' = left·(1 + w)/2 + right·(1 − w)/2` and `right' = right·(1 + w)/2 + left·(1 − w)/2`. This is `mid + w·side` and `mid − w·side`, with mid `(L + R)/2` and side `(L − R)/2`, written so that a width of 1 gives the input back exactly. A width of 0 gives the mean on both sides, the downmix of rule 11. Above 1 the sound widens.
- **A mono cable has no side part,** so Width passes it unchanged at any setting.
- **The mid part never changes,** so a centred lead stays where it is while the sides move. There is no loudness correction. Sources: the sum and difference form of a stereo pair (A. D. Blumlein, British patent 394,325, 1931; U. Zölzer (ed.), *DAFX*, 2nd ed., Wiley, 2011, the chapter on spatial effects).
- *Why 0 to 2 shown as a percent:* 100% means "as it came in", the usual reading of a width control.

**Mid/Side Split** `core.mix.mid-side-split` and **Mid/Side Join** `core.mix.mid-side-join`: turn a stereo cable into its mid and side parts, and back.

| | Mid/Side Split | Mid/Side Join |
|---|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) | `mid`, `side` (audio, downmixed, default 0) |
| Outputs | `mid`, `side` | `out` (`Stereo`) |
| Parameters | none | none |

- **Split:** `mid = (L + R)/2`, `side = (L − R)/2`. **Join:** `L = mid + side`, `R = mid − side`. A Split then a Join gives the input back within one rounding step.
- *Why the factor 1/2, not 1/√2:* the mid is then the same mean a stereo cable downmixes to (rule 11), so the mid of a mono source is the source itself.
- *Why two mono cables, as Stereo Split and Stereo Join have, not mid and side on one stereo cable:* a stereo cable means left and right everywhere else. A meter, a downmix, or Audio Out would read mid and side as sides. Two mono cables say what they carry, and any mono module can work on one part, such as a filter on the side only.

**Faces:** levels, for all four, when that archetype is built ([module faces](module-faces.md), [#951](https://github.com/brylie/LoomDSP/issues/951)). The explainer is [Mid and side](../learn/stereo-cables.md#mid-and-side).

### Cost

24. **A patch with no stereo source compiles to the same schedule as before this feature.** Same module operations, buffers, and instances, and no width checks inside `process`. The only extra work is the inference pass on the control thread. *Why:* FR-SIG-07's reason for existing. Most patches are mono, and most cables carry control signals.

### State of copy 1

25. **Copy 1 takes copy 0's state at the swap.** `Module` gets an optional method, `fn copy_state_from(&mut self, other: &dyn Module) -> bool`, whose default returns `false`. At the swap that first runs copy 1, after its parameters are set and before it first processes, the engine calls `copy1.copy_state_from(copy0)`. A module that implements it downcasts `other` to its own type (through `Module::as_any`, provided for every module by a blanket implementation), copies every field that changes while it runs, including parameter smoothing, and returns `true`. It returns `false` when `other` is another type. *Why:* measured with the Multimode Filter and the same signal on both sides, a cold copy 1 is off by -2 to -24 dB for 1 to 20 ms, and a crossfade only scales that down. Copied state makes the right side bit-identical to the left. See the [live patching spec](live-patching.md), rule 6, and ADR-0022.

26. **`copy_state_from` follows the rules for `process`:** no allocation, no locks, no waiting. Buffers are copied into the ones copy 1 already has, which have the same size because both copies were built with the same `ModuleConfig`. Copy 1 starts from reset only when the method returns `false`. Every built-in module with state implements it. *Why:* it runs on the audio thread (hard rule 1). A module that skips it still works, with a cold right side.

27. **A seeded module re-derives its random state when it copies.** It copies everything else, then sets its random generator from its seed mixed with its channel (rule 15), as `reset` would. *Why:* a copied generator would play the left side's numbers on the right, which is mono in disguise. The result is still deterministic, because the swap lands on a known frame. *The two exceptions* (rule 15) copy their state as it is. Selector and the Distributor copy their generator, so a new right side carries on making the left side's picks. Voice spread copies its offset, which comes from the seed and the voice, so both sides already agree.

## Acceptance criteria

- [x] Given a patch with no `Stereo` output anywhere, when it compiles, then its schedule has the same number of module operations, buffers, and instances as on the main branch before this change, and the engine benchmark shows no regression beyond noise.
- [x] Given a stereo test source into a filter into Audio Out, when the patch runs, then the filter runs as two copies, and each side matches a mono filter fed that side alone.
- [x] Given a stereo cable into an audio, modulation, or pitch `Downmix` input of a module that runs as one, then the input reads exactly `(left + right) / 2`.
- [x] Given a stereo cable into a gate `Downmix` input, with left 1.0 and right 0.0, then the input reads 1.0 (high).
- [x] Given a stereo cable into a phase `Downmix` input, with left 0.9 and right 0.1, then the input reads 0.0. With left 0.25 and right 0.75, it reads 0.0, every run.
- [x] Given a mono cable into a `Stereo` input, then both channels read the same buffer, and no downmix or copy buffer is added.
- [x] Given a feedback loop that no stereo cable enters, then every cable in it stays mono.
- [x] Given a feedback loop whose modules pass audio on through `PerChannel` inputs, and one stereo cable into a `PerChannel` input in the loop, then every module in the loop runs as two copies, every cable in it is stereo, and it compiles.
- [x] Given the same mono loop, and a stereo cable only into a `Downmix` input in the loop (such as a filter cutoff), then the loop stays mono, and that input reads the downmix of rule 11.
- [x] Given a long chain built so that stereo reaches modules in the reverse of the order they are stored, then inference visits each module and cable at most once.
- [x] Given a stereo chain, when the stereo cable is removed and the patch recompiles, then copy 1 of each module is freed on the control thread, copy 0 keeps its state, and the `no_alloc` tests pass.
- [x] Given a copied module, when it is run through the module test harness, then its output is identical at block sizes 1, 77, and 512.
- [x] Given a copied seeded module, other than the exceptions of rule 15 (Selector, the Distributor, and Voice spread), then its left and right outputs differ, and both are the same on every run.
- [x] Given a Selector on a stereo signal, loaded as stereo or turning stereo while it plays, then both sides make the same picks, unless a stereo modulation source is assigned to one of its parameters.
- [x] Given each example patch, updated to Audio Out's `in` port, when it loads, then it gives bit-identical output to the patch before this change.
- [x] Given a mono cable into Audio Out, then both sides of the device output carry it.
- [x] Given two mono signals through Stereo Join and then Stereo Split, then each Stereo Split output is bit-identical to the signal that went in on that side.
- [x] Given a probe on a stereo output, then the meter reports each channel, and the scope shows `(left + right) / 2`.
- [x] Given a stereo cable into a port, when the player hovers it, then the hover text says "Stereo". (Manual check.)
- [x] Given a descriptor with `Downmix` on an output, or a module with a `Stereo` port and a `PerChannel` input, then the registry rejects it.
- [x] (Rules 25 to 27.) Given a running Multimode Filter that turns stereo, with the same signal on both sides, then its right output is bit-identical to its left from the first frame after the swap, and the `no_alloc` tests pass.
- [x] (Rules 25 and 26.) Given each built-in module with state, except seeded modules covered by rule 27, other than the exceptions of rule 15, which are covered here (Selector, the Distributor, and Voice spread), when the harness runs it for N frames, copies its state into a new instance, and runs both on, then both outputs are bit-identical from frame N. (`Harness::check_copy_state`, `kudelma-modules/tests/copy_state.rs`; no allocation in `no_alloc.rs`. The engine calls it at the schedule swap.)
- [x] (Rule 27.) Given a seeded module that turns stereo, other than the exceptions of rule 15 (Selector, the Distributor, and Voice spread), then its left and right outputs differ after the swap, and are the same on every run.
- [x] (Stereo tool.) Pan: a mono cable follows the constant-power law and a stereo cable the balance, the law glides over the cable fade, the `pan` jack adds after the assignments and is clamped, and the Stereo Mixer's reference render is bit-identical after the strip it shares moved out. Tests: `stereo_tools::pan_*`, `the_pan_jack_adds_and_is_clamped`, and the shared strip's glide in `stereo_mixer::a_change_of_width_glides_over_the_cable_fade`; references `pan`, `stereo_mixer`.
- [x] (Stereo tool.) Width: a width of 1 is bit-identical, 0 is the mean on both sides, a mono cable is unchanged at any width, and the mid never changes. Tests: `stereo_tools::width_*`, `a_mono_cable_is_unchanged_at_any_width`; reference `width`.
- [x] (Stereo tool.) Mid/Side Split then Join gives the input back within one rounding step, and the mid of a mono source is the source. Tests: `mid_side_split_then_join_round_trips`, `the_mid_of_a_mono_source_is_the_source`; reference `mid_side`.

### Verification notes

The compiler, engine, module, no-allocation and UI tests cover the cases above. On 2026-11-01, a rendered stereo cable into Audio Out showed “Stereo” in the input hover text. All six example patches were rendered on the same machine with the pre-change commit `fe663f9` and with this implementation, at 48 kHz for one second with note 60; each pair of 32-bit float WAV files was byte-identical. The mono timing comparison is in [the benchmark report](../benchmarks/2026-11-01-stereo-mono.md).

## Out of scope

- **More than two channels** (surround, multichannel interfaces). The rules extend, but nothing needs them yet.
- **Polyphony** (FR-SIG-08, M2). Voice count is another dimension, decided with voice allocation.
- **Choosing a width by hand,** such as forcing a cable mono. A player who wants that patches through a downmix input or a stereo tool.
- **Mid/side cables.** Mid/side is a conversion a module does ([the stereo tool](#the-stereo-tool-mt-mix-03)), not a cable width.
- **Other stereo modules,** such as a stereo reverb. Each follows the catalogue. The Stereo Mixer is in [p1-modules.md](p1-modules.md#stereo-mixer-coremixstereo). Stereo Join and Stereo Split (rule 21) and the stereo tool are in scope.
- **Cable styles for stereo** (FR-CANVAS-12, M2).

## Open points

1. **Copy 1 starts from reset** (closed). When a cable change makes a running chain stereo, the right side starts cold, so a filter or delay can click or sound different for a moment. Settled by #203: rules 25 to 27 (copy state from copy 0) and ADR-0022. A crossfade was measured and rejected: it does not help when copy 1 settles slower than the fade.
