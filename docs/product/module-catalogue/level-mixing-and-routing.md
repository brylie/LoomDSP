# Level, mixing, and routing

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

Modulation assignments already scale and offset any parameter (ADR-0014), so these modules are for shaping signals that feed several places or a switch.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-LEVEL-01 | Constant | Outputs a fixed value in a chosen unit: a plain number, decibels (as a level), or pitch. Built as one module per unit. Proposed: the sample rate as a value, for patches that work out their own coefficients. | Smoothing | M1 | FR-LIB-05 | Built (`core.math.constant`: a plain number; `core.level.constant`: decibels; `core.pitch.constant`: semitones; see [M1 modules](../../design/p1-modules.md#constant-family-mt-level-01)). Ratio is withdrawn from this entry; the sample rate value is proposed, not built |
| MT-LEVEL-02 | Amplifier | Scales a signal by a control signal, with linear or exponential response. | | M1 | FR-LIB-05 | Built (`core.level.amplifier`) |
| MT-LEVEL-03 | Scale | Multiplies by a factor from -10 to +10 (a negative factor inverts) and adds an offset, or maps one range onto another, including bipolar to unipolar and back. | | M1 to M3 | FR-LIB-05 | Built (`core.level.depth-offset` for factor and offset; `core.level.remap`, which maps one range onto another, [M1 modules](../../design/p1-modules.md#remap-corelevelremap)) |
| MT-LEVEL-04 | Slew | Limits how fast a signal can rise or fall, with separate times for each direction. | | M1 | FR-LIB-04 | Built (`core.level.slew`) |
| MT-LEVEL-05 | Clamp | Keeps a signal between a lower and an upper limit. | | M1 | FR-LIB-05 | Built (`core.level.clamp`) |
| MT-MIX-01 | Mixer | Sums several inputs, with level, pan, and mute per channel. At unity gain it is a quick merge. The mono Mixer has level and mute; the Stereo Mixer adds a pan per channel, a balance for a stereo input. | | M1 to M3 | FR-LIB-05 | Built (`core.mix.mixer`, `core.mix.stereo`) |
| MT-MIX-02 | Crossfade | Blends two signals by a control, with an equal-power or linear law. | | M1 | FR-LIB-05 | Built (`core.mix.crossfade`) |
| MT-MIX-03 | Stereo tool | Pans, sets width, converts between left/right and mid/side, and splits or joins channels. | | M1 to M3 | FR-SIG-07 | Built (`core.mix.stereo-join`, `core.mix.stereo-split`, `core.mix.pan`, `core.mix.width`, `core.mix.mid-side-split`, `core.mix.mid-side-join`, [stereo](../../design/stereo.md)) |
| MT-MIX-04 | Channel mixer (abstraction) | A mixer whose channels each have tone controls, a pan, and sends to shared effects, with a master section. | | M3 | New | Idea |
| MT-ROUTE-01 | Selector | Picks one of N inputs. It steps to the next on a trigger, jumps to the input a control value points at, or picks at random. | Seed, Smoothing | M2 | FR-LIB-30 | Built (`core.route.selector`) |
| MT-ROUTE-02 | Distributor | Sends one input to one of N outputs, with the same three ways to choose. | Seed | M3 | FR-LIB-30 | Built (`core.route.distributor`, [routing](../../design/routing.md)) |
| MT-ROUTE-03 | Mute | Silences a signal on a button or gate, with its own fade out and fade in times so it never clicks. | | M3 | New | Built (`core.route.mute`, [routing](../../design/routing.md)) |
| MT-ROUTE-04 | Matrix | Connects four inputs to four outputs with a level and a mute at each crossing, and rotates every input one output on a trigger. Example patches cover a plain multiple, a mutable multiple, and a rotating router, until module presets come. | | M3 | New | Built (`core.route.matrix`, [routing](../../design/routing.md)) |
| MT-ROUTE-05 | Send and receive | Passes a signal by name without a cable, on one level of the patch. The control thread joins a Send and a Receive of one name as a cable before the graph compiles ([ADR-0083](../../adr/0083-send-and-receive-are-cables-resolved-when-the-graph-compiles.md)). | | M3 | New | Built (`core.route.send`, `core.route.receive`, [spec](../../design/routing.md#send-and-receive-mt-route-05)) |
