# Living Systems Specification

Modules that are small systems with a state of their own: things that fall, wander, and fall into step. For players who want a patch that moves on its own, with a character they can learn.

- **Kind:** living specification.
- **Status:** Agreed (M3, Living systems batch, 2026-12-08). Implemented: Attractor, Bounce, Wandering Particle, Pendulum, Fractal Noise, Coupled Phases, Drifting Cells, Chaos Steps, and Escape-Time Fractal.
- **Use case and requirements:** UC8 (a generative system left running), FR-LIB-01, NFR-SND-03, NFR-SND-04.
- **Background:** [chaos and sensitivity](../learn/chaos-and-sensitivity.md), [coupled oscillators](../learn/coupled-oscillators.md), [repeatable randomness](../learn/repeatable-randomness.md), [block-size invariance](../learn/block-size-invariance.md). Ideas and where they came from: [living systems brainstorm](../research/2026-11-living-systems-brainstorm.md).
- **Issues:** [#995](https://github.com/brylie/LoomDSP/issues/995), [#996](https://github.com/brylie/LoomDSP/issues/996).
- **Code:** algorithms in `crates/kudelma-dsp/src/systems/` and `crates/kudelma-dsp/src/gradient_noise.rs`; exact sine and cosine in `crates/kudelma-dsp/src/exact.rs`; modules in `crates/kudelma-modules/src/chaos.rs`, `phys.rs`, `field.rs`, `pattern.rs`, `rand/fractal_noise.rs`, and `phase/coupled.rs`.

## Goal

A patch should be able to breathe on its own: a ball that bounces faster and settles, a slow drift that never quite repeats, four pulses that start apart and find one another. Each module here has one main control that a player can learn by ear, from still, to regular, to wild, and every random part repeats from its seed.

## Rules for system modules

1. **Exact arithmetic where it is cheap.** The algorithms use `f64` state and only `+`, `-`, `*`, `/`, `sqrt`, and `floor`, which IEEE 754 rounds the same way on every machine, so the same patch gives the same bits on Linux, macOS, Windows, and the web. Their reference tests compare at tolerance 0. Wandering Particle takes one `exp` when a setting changes; it is not chaotic, so a last-bit difference does not grow, and its reference keeps the usual tolerance. *Why:* a module that is the same everywhere is a module a saved piece can rely on (NFR-SND-03).
2. **A bound for any input** (ADR-0037). Each section names its bound. A setting or input that is not a finite number moves nothing.
3. **Counted in frames,** never in blocks (hard rule 2). Every step is one frame, so any block size gives the same output.
4. **State is handed over on a swap** (ADR-0022). Every module's state is plain data that `copy_state` copies.
5. **One system per voice.** Each voice and each stereo side runs its own system. A seeded module takes its own stream for each voice and side, as Random does ([repeatable randomness](../learn/repeatable-randomness.md)).
6. **Angles come out as phases** (0 to 1), and **events come out as triggers.**
7. **Outputs are in fixed spans,** never scaled by the system's state, so a patch's ranges do not move as the system wanders.
8. **Algorithms live in `kudelma-dsp`** (ADR-0035). The modules add ports, parameter mapping, and guards.
9. **A chaotic system's rate is on a grid** (agreed with the navigator, 2026-12-13, for [#1005](https://github.com/brylie/LoomDSP/issues/1005) and [#995](https://github.com/brylie/LoomDSP/issues/995)). A pitch that sets how fast a chaotic system runs is rounded to a whole number of 1/1024 semitones, and that number becomes hertz by whole octaves, which are exact, times a product of fixed constants (`systems::grid`). It uses no `exp2` or `powf`. Their reference renders compare at tolerance 0. *Why:* chaos grows any difference, so a rate that differs in its last bit between two machines, as `exp2` may, gives two different sounds after a while. Only `+`, `-`, `*`, and `/` round the same everywhere (rule 1). 1/1024 of a semitone is far below what an ear hears.
10. **A continuous system runs in fixed system-time steps** (`systems::flow`). The `Stepper` takes whole classical Runge-Kutta steps of one size (W. H. Press et al., *Numerical Recipes*, 3rd ed., 2007, section 17.1), and reads the path between the last two with a straight line, at most 64 steps a frame. *Why:* the path through the system is then the same at every sample rate and every speed, and only how fast it is read changes. A step per frame would make 44.1 and 48 kHz take different paths.

## Bounce (MT-MOD-05)

`core.phys.bounce`, Physics. A ball dropped from the top keeps a share of its height at each bounce, so its bounces come faster and faster until it rests.

**Theory (first principles, constant gravity).** A fall from height `H` takes a time proportional to `sqrt(H)`, and an arc that peaks at `H` lasts twice that. With the first fall taking time `T`, an arc that peaks at `H` lasts `2 T sqrt(H)`. Each bounce keeps the share `K` of the height, so each arc lasts `sqrt(K)` times the one before. The arcs form a geometric series, and the ball rests after `T (1 + 2 sqrt(K) / (1 - sqrt(K)))`.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Drop | Gate in | The play gate | A rising edge drops the ball from the top, even mid-bounce. |
| Height | Out, 0 to 1 | | The parabola of each arc: `H (1 - (2u - 1)^2)` for `u` from 0 to 1 through the arc; `1 - u^2` in the first fall. |
| Bounce | Trigger out | | Fires at each landing, the first fall's included. |
| End | Trigger out | | Fires once when the ball rests. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Fall (`fall`) | 10 ms to 10 s, logarithmic | 500 ms | The time of the first fall. |
| Keep (`keep`) | 0 to 0.95, shown as a percent | 0.6 | The share of height kept at each bounce. |

Rules:

1. **The play gate drops it.** *Why:* pressing play starts the ball with no cable, and a patch that loads does not start bouncing until the music does.
2. **The ball rests when the next arc would last less than 2 ms,** or when Keep is 0. *Why:* the series is infinite; arcs shorter than 2 ms are a buzz, not bounces.
3. **Time past a landing carries into the next arc,** so landings fall where the series says at any sample rate, to within one frame.
4. **Keep stops at 0.95,** so the whole bounce ends within 79 Fall times. **Bound:** height is in 0 to 1 by construction.
5. **One lamp** beside the Bounce jack flashes at each landing (panels.md, lights for one-sample triggers; [A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)).
6. **Face:** none yet. It takes the Time trace archetype when that is built.

## Wandering Particle (MT-MOD-08)

`core.phys.wandering-particle`, Physics. A particle in a box from -1 to 1 that wanders smoothly: random pushes change its velocity, and drag pulls the velocity back toward rest.

**Theory.** The velocity is an Ornstein-Uhlenbeck process (G. E. Uhlenbeck and L. S. Ornstein, "On the Theory of the Brownian Motion", Physical Review 36(5), 1930). Each frame takes the exact update of D. T. Gillespie, "Exact numerical simulation of the Ornstein-Uhlenbeck process and its integral", Physical Review E 54(2), 1996, equations 3.3 to 3.5a: `v <- a v + s sqrt(1 - a^2) n`, with `a = exp(-dt / glide)`, `s` the settled spread of the velocity, and `n` a random number with mean 0 and variance 1. So the velocity settles to the same spread at any sample rate. The position adds `v dt`, and the walls reflect it (first principles).

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | transport reset | A rising edge puts the particle in the middle, at rest, and starts its pushes again from the seed. |
| Position | Out, -1 to 1 | | Where the particle is. |
| Velocity | Out, -1 to 1 | | How fast it moves and which way, above 0 while rising; 1/3 is moving at Speed, and 1 is three times Speed, clamped. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Speed (`speed`) | 0.01 to 10, logarithmic | 0.2 | The settled spread of the velocity, in units of position per second. The box is 2 units wide. |
| Glide (`glide`) | 10 ms to 10 s, logarithmic | 500 ms | The drag's time: how long a direction lasts. |
| Seed (`seed`) | 1 to 65,535 | 1 | Picks the pushes. In the inspector. |

Rules:

1. **Walls, not a spring.** Past 1 the position comes back by its overshoot and the velocity turns round, and the same at -1. *Why:* the particle wanders the whole range evenly; a spring toward the middle would make it hover near 0.
2. **Velocity is signed.** *Why:* the direction, rising or falling, is the musical part. A Rectify gives the speed.
3. **`n` is the sum of four seeded uniform draws, scaled to variance 1.** *Why:* it needs only exact arithmetic, and it is bounded at about 3.5, so one push can never be huge.
4. **Bound:** the position is in -1 to 1 by the walls; the velocity is clamped to 10 times Speed.
5. **Face:** none yet. It takes the State space archetype when that is built.

## Fractal Noise (MT-MOD-10)

`core.mod.fractal-noise`, Modulation source. Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge.

**Theory.** Gradient noise (K. Perlin, "An Image Synthesizer", SIGGRAPH 1985) gives a random slope at each whole number of its lattice and blends the two lines through the nearest points. The blend is `6t^5 - 15t^4 + 10t^3`, whose first and second derivatives are 0 at both ends (K. Perlin, "Improving Noise", ACM Transactions on Graphics 21(3), 2002, section 3), so the curve has no kink and no jump in curvature. It is 0 at every lattice point. Layers each twice as fast and half as tall add up to fractional Brownian motion.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | transport reset | A rising edge goes back to the start of the curve. |
| Out | Out, -1 to 1 | | The curve. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Rate (`rate`) | 0.01 to 50 Hz, logarithmic | 0.5 Hz | How many new slopes the first layer takes per second. |
| Layers (`layers`) | 1 to 8, whole | 4 | How many layers are added. A number box on the tile. |
| Seed (`seed`) | 1 to 65,535 | 1 | Picks the curve. In the inspector. |

Rules:

1. **The sum is scaled to stay in -1 to 1.** One layer is at most 1/2, so the sum of the layers is divided by the sum of their heights and doubled.
2. **Every layer reads one position.** Layer `k` reads the first layer's position times `2^k`, which `f64` computes exactly, so the layers stay in step at any rate.
3. **The slopes come from the seed, the layer, and the lattice point,** mixed twice with the MurmurHash3 finaliser, as `Rng` mixes its seed.
4. **Free rate only.** The Timebase trait's synced and phase-driven modes are not built here; see Out of scope.
5. **Bound:** by construction. The curve repeats after 2^32 lattice points, over 2,700 years at 50 Hz.
6. **Face:** none yet. It takes the Time trace archetype when that is built.

## Coupled Phases (MT-PHASE-10)

`core.phase.coupled`, Phase. Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step, as fireflies and heart cells do.

**Theory.** The pulse-coupled model of R. E. Mirollo and S. H. Strogatz, "Synchronization of Pulse-Coupled Biological Oscillators", SIAM Journal on Applied Mathematics 50(6), 1990. Each phase `p` has a state `x = f(p)`, where `f` rises from `f(0) = 0` to `f(1) = 1` and curves downward (section 2.1). When a phase wraps it fires, and every other state rises by the pull, to at most 1 (equation 1.2). A state that reaches 1 fires at once, and the two act as one from then on: a group that fires together pushes with the pull times its size (section 3.3). For almost every start, all of them end up firing together (theorems 3.1 and 3.2). The paper's oscillators share one rate; here each has its own, so the pull must overcome their spread.

Here `f(p) = p (2 - p)`, so `p = 1 - sqrt(1 - x)`, which needs only exact arithmetic.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | transport reset | A rising edge puts every phase at its seeded start. |
| Phase 1 to Phase 4 | Phase out | | Each phase, 0 to 1. |
| Fire 1 to Fire 4 | Trigger out | | Fires each time that phase wraps, on its own or pulled over. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Rate (`rate`) | 0.01 to 20 Hz, logarithmic | 1 Hz | The middle rate. |
| Spread (`spread`) | 0 to 1, shown as a percent | 0.2 | Phase `i` runs at Rate times `1 + Spread d_i`, with `d_i` from -1/2 to 1/2, seeded. |
| Pull (`pull`) | 0 to 0.5, shown as a percent | 0.1 | How far each firing raises the other states. |
| Seed (`seed`) | 1 to 65,535 | 1 | Picks each `d_i` and each start. In the inspector. |

The panel is a [phase ring](module-faces.md#the-phase-ring-as-built) with a dot for each phase, 11 by 9 grid units, above the Rate, Spread, and Pull knobs. The display `together` is how many of the phases last fired within 0.1 ms of one another, 0 before the first.

Rules:

1. **A late phase moves most.** Because `f` curves downward, the same rise in state moves a phase near the end of its cycle further than one that has just fired. *Why:* this is what makes the group converge (Mirollo and Strogatz, section 3).
2. **A phase pulled to the top fires in the same frame,** and starts its next cycle at the smallest remainder of the phases that wrapped on their own that frame (the one nearest the wrap), so a group that fires together stays together. Each phase fires at most once per frame, so a frame takes at most four rounds.
3. **A phase that wraps on its own keeps what it ran past the wrap,** so with no pull each runs at exactly its rate.
4. **Four fixed phases, eight jacks.** *Why:* each can be patched apart. A polyphonic form with a count can follow.
5. **A new seed changes the rates at once; the phases move to their new starts only on a reset.** *Why:* turning the seed should not make the phases jump.
6. **Four lamps,** one beside each Fire jack, flash when it fires ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). *Why one per jack:* each Fire is its own output, not one set shown as one thing.
7. **Bound:** phases stay in 0 to 1.

## Drifting Cells (MT-MOD-09)

`core.field.drifting-cells`, Field. A plane divided into cells, one around each of a few seed points that wander slowly. A probe reads the plane: which cell it is in, and how far it is from that cell's edge. Unpatched, the probe sits still in the middle and the cells drift past it.

**Theory.** Each point of the plane belongs to its nearest seed point: a Voronoi diagram. S. Worley, "A Cellular Texture Basis Function", SIGGRAPH 1996, reads such a plane through F1 and F2, the distances to the nearest and the second-nearest seed. The edge between the nearest two cells is the line of points equally far from both seeds. The difference of the two squared distances changes linearly along the line between the seeds, so the distance from the probe to that edge is `(F2^2 - F1^2) / (2 |s2 - s1|)` (first principles). The plane runs from -1 to 1 each way and wraps at its edges, like the surface of a ring, so no cell is cut by a wall; every distance is measured the short way around.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| X, Y | In, -1 to 1 | 0 | Added to the X and Y settings: the probe. Values past -1 or 1 wrap around the plane, so a rising ramp sweeps on through the cells. |
| Reset | Gate in | transport reset | A rising edge puts every seed point back at its start. |
| Cell | Out, 0 to 1, stepped | | The nearest seed's number over Seeds less 1. |
| Edge | Out, 0 to 1 | | The distance to the edge between the nearest two cells, times the square root of Seeds, clamped at 1: 0 on an edge, near 1 in the middle of an average cell. |
| Cross | Trigger out | | Fires when the nearest seed changes, whether the probe moved or the cells did. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Seeds (`seeds`) | 2 to 16, whole | 8 | A number box on the tile. The first Seeds of 16 seeded points, so adding one keeps the others where they are. |
| Drift (`drift`) | 0.001 to 10 Hz, logarithmic | 0.05 | How fast the seed points wander: how many new random turns each takes per second. |
| X, Y (`x`, `y`) | -1 to 1 | 0 | Where the probe stands, with the jacks added. Knobs on the tile, and the face's handle. *Why:* a probe with nothing patched is then placed by hand, and a knob has room for a signed value with two decimals, which a number box does not. |
| Seed (`seed`) | 1 to 65,535 | 1 | Picks the starts and the wander. In the inspector. |

Rules:

1. **Each seed point wanders on gradient noise.** Each coordinate is a seeded start plus twice one layer of the same gradient noise as Fractal Noise, wrapped onto the plane. The noise clock moves Drift lattice points per second, counted in frames. *Why:* the wander is smooth, and a place is a function of the seed and the clock alone, so a reset or a copy repeats it exactly.
2. **Seed points have numbers that stay.** Seed point `k` takes its own noise layers, so changing Seeds adds or removes only the last ones.
3. **The edge is to the nearest two cells only.** *Why:* it is the classic F2 minus F1 reading, cheap and smooth inside a cell. Near a corner where three cells meet, another cell's edge can be a little closer.
4. **One stream word per voice and side,** from the module's streams, so each voice of a polyphonic patch has its own cells.
5. **One lamp** beside the Cross jack flashes at each crossing ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)).
6. **Bound:** every place and the probe are wrapped onto the plane, so every distance is at most the plane's half diagonal. A probe or Drift that is not a finite number reads as 0 or as the knob.
7. **Exact:** only `+`, `-`, `*`, `/`, `sqrt`, and `floor`, so the reference compares at tolerance 0.
8. **The panel** is 12 by 15: the face, 12 by 12; then Drift, Seeds, X, and Y in a row.
9. **Face:** a state space in its [shape form](module-faces.md#the-shape-form), with a live picture: the plane, X across and Y up, both -1 to 1.
   - **The cells** at 0.6 of their strength, as they drift, each with a dot on its seed point. The other cells have no shades. *Why:* only the probe's cell means something.
   - **The probe** is the white point, with its cell lit: Cell. A white line runs from it to the edge between the nearest two cells: Edge is its length.
   - **The handle** is X and Y. A dashed grey line runs from it to the probe when the jacks hold the probe elsewhere, the short way around the plane.
   - **What wraps is cut** at the picture's side and goes on at the other side, as the plane does.

## Pendulum (MT-MOD-07)

`core.phys.pendulum`, Physics. Two equal arms hinged end to end, swinging under gravity. Lifted a little, they swing almost regularly; lifted high, they tumble over the top and never repeat. Two releases a hair apart soon part ways ([chaos and sensitivity](../learn/chaos-and-sensitivity.md)).

**Theory (first principles, from the Lagrangian; the method is in H. Goldstein, C. Poole, and J. Safko, *Classical Mechanics*, 3rd ed., 2002, chapter 1).** With unit arms and masses, angles `a1` and `a2` from straight down, and `d = a1 - a2`, the accelerations solve `2 a1'' + cos(d) a2'' = -sin(d) w2^2 - 2 g sin(a1)` and `cos(d) a1'' + a2'' = sin(d) w1^2 - g sin(a2)`. Their determinant, `1 + sin^2(d)`, is never below 1, so they always solve. Small swings have two shapes with `w^2 = g (2 -+ sqrt 2)`; `g` is set so the slow one lasts one unit of system time. Friction subtracts `8 F w` from each acceleration, where `F` is the Friction setting, so every small swing fades by `e^(-4 F)` each slow swing. The `Stepper` runs it at 256 steps a slow swing (rule 10).

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Release | Gate in | The play gate | A rising edge lifts both arms by Lift and lets go, even mid-swing. |
| Angle 1 | Phase out | | The inner arm's angle: 0.5 hangs straight down, and 0 and 1 meet at the top. |
| Angle 2 | Phase out | | The outer arm's angle, the same way. |
| X | Out, -1 to 1 | | The tip across: the mean of the two arms' sines. |
| Y | Out, -1 to 1 | | The tip's height: -1 hanging straight down, 1 straight up. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Rate (`rate`) | 0.01 to 10 Hz, logarithmic | 0.5 Hz | Slow small swings per second. A larger swing takes longer, as a real one does. |
| Lift (`lift`) | 0 to 1, shown as a percent | 0.75 | How high both arms start, as a share of a half turn: 0 hangs, 50% holds them level, 100% holds them straight up. |
| Friction (`friction`) | 0 to 1, shown as a percent | 0 | 0 swings for ever; at 100% a small swing loses 98% of its size each swing. |

Rules:

1. **The play gate releases it,** and before a release it hangs at rest. *Why:* as Bounce, pressing play starts it with no cable.
2. **Sine and cosine are exact** (`kudelma_dsp::exact`): a reduction by `π/2` in three parts (W. J. Cody and W. Waite, *Software Manual for the Elementary Functions*, 1980, chapter 8) and Taylor series, from `+`, `-`, `*`, `/`, and `floor` only. Its reference renders compare at tolerance 0, and golden bits pin it. *Why:* the platform's `sin` and `cos` may differ in their last bit between machines, and chaos grows that into two different sounds (rule 1).
3. **Angles are never wrapped in the state.** They wrap only when read out as phases. *Why:* the `Stepper` reads between two steps with a straight line, so an angle wrapped in the state would sweep back round the whole circle for one step on every tumble.
4. **A release from straight up is nudged:** the outer arm starts 2^-10 of a radian further round. *Why:* straight up is a balance point, and both arms would stand there for a long time before rounding tipped them off; the nudge tips them off at once, the same way on every machine, and Lift keeps its whole range.
5. **Bound:** each arm's speed is held within 64 radians per unit of system time, far above the 28 a release from the top reaches. The outputs are sines, cosines, and phases, bounded by construction. A setting that is not finite moves nothing.
6. **The panel** is 12 by 15: the face, 12 by 12; then Rate, Lift, and Friction in a row, centred under it.
7. **Face:** a state space in its [shape form](module-faces.md#the-shape-form): the tip, X across and Y up. *Why:* the tip's path is the pendulum's character, and the arms show why it takes that path.
   - **The circle**, grey, is as far as the arms can reach.
   - **The arms** and the white bob show the pose now, hanging before the first release. The face reads Angle 1 and Angle 2, as the tip alone does not say where the elbow is.
   - **The path** is the tip's last 4 slow swings (`4 / Rate` seconds), enough for a tumble to fill the circle.
   - **The handle** is Lift: the place on the circle the arms are let go from, with a dashed line from the pivot. It is not the bob, which moves on its own.

## Attractor (MT-MOD-06)

`core.pattern.attractor`, Pattern. A point that moves on a strange attractor: Lorenz's flow (E. N. Lorenz, "Deterministic Nonperiodic Flow", 1963) or Hénon's map (M. Hénon, "A Two-Dimensional Mapping with a Strange Attractor", 1976). It never repeats and never leaves the shape. One control, Chaos, moves each system from a still point, through cycles, into chaos (S. H. Strogatz, *Nonlinear Dynamics and Chaos*, 2nd ed., 2015, chapters 9 and 12).

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Phase | Phase in | Its own phase at Rate | Drives the system. Lorenz moves on by 128 steps of 1/128 of its time per cycle of the phase; Hénon takes one step each time the phase wraps. A cable replaces the own phase. |
| Reset | Gate in | The transport's reset | A rising edge puts the point back at its start, so the same path plays from bar 1. |
| X | Out, -1 to 1 | | Lorenz's x / 20, or Hénon's x / 1.5. |
| Y | Out, -1 to 1 | | Lorenz's y / 30, or Hénon's y / 0.5. |
| Z | Out, -1 to 1 | | Lorenz's (z - 25) / 25. 0 for Hénon, which has two coordinates. |
| Side | Gate out | | High while x is above 0: which lobe Lorenz is on, or which half Hénon is in. |
| Step | Trigger out | | Fires at each local maximum of Lorenz's z, the sequence Lorenz studied, each peak setting the next (Lorenz 1963); or at each step of Hénon's map. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| System (`system`) | Lorenz, Hénon | Lorenz | A select list. |
| Rate (`rate`) | 0.01 to 20 Hz, logarithmic | 0.5 Hz | The own phase's rate. Ignored while Phase has a cable. |
| Chaos (`chaos`) | 0 to 1, shown as a percent | 1 | Lorenz's ρ from 14 to 28 (σ = 10, β = 8/3): below about 24.74 every path settles on one of two still points, and 28 is Lorenz's own chaotic setting. Hénon's `a` from 0.2 to 1.4 with `b = 0.3`: a still point below about 0.37, then cycles of 2, 4, and 8, then chaos, and 1.4 is Hénon's own setting. |

Rules:

1. **Lorenz runs in fixed steps** of 1/128 of its time with the `Stepper` (rule 10), and starts at (1, 1, 1), off the still point at the origin. A phase that moves more than half a cycle in one frame moves nothing, so a jump in a cable is not read as a run of steps.
2. **Hénon steps on a wrap** of the phase, so a clock's phase patched in steps it once per beat. A path that escapes (only possible at settings outside Chaos's range) starts again from (0, 0), as `systems::henon` does.
3. **A Chaos change takes effect at the next step.** *Why:* a change is a new system from the point where it is, as a turned knob on a real flow would be.
4. **Spans are fixed** (rule 7): they cover each system's attractor at full Chaos, and a value past them is held at -1 or 1.
5. **The panel** (12 by 18) has the face at the top, 12 by 12; then the System list, as wide as the face; then Rate and Chaos in a row. The Step lamp stands beside the Step jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)).
6. **Bound:** Lorenz's speed is bounded on its attractor, and the `Stepper` holds at the last good state if a step would leave the finite numbers. Settings that are not finite move nothing.
7. **Face:** a state space in its [shape form](module-faces.md#the-shape-form), which follows System. Each system's own picture is the one a player recognises from the books.
   - **Lorenz** draws X across and Z up, its two lobes seen from the side, with a path of 3 cycles of the phase, about 3 turns. The still shape is a stretch of the path from the module's start, and its mirror image. Where the point never settles, the stretch is 8 turns, chosen from 16,000 steps after the first 2,000: the 8 that end nearest to where they began and reach farthest out. The gap left, a few px at most, is spread over the stretch, so the shape is a closed line with no loose end. It is a sample of where the point goes, not every place: the path also runs a little outside it and into the open eyes. Where the point settles, the stretch is the way in, at most 12 turns. A point of the line stands wherever it has turned 10 degrees, or 4 degrees after a long straight piece. *Why 8 turns:* with the mirror they give both wings and their open eyes, and more turns lie so close that they fill in. *Why the mirror:* the equations stay the same when x and y change sign together, so at a low Chaos the point may settle on either lobe, and a still shape with one of them would leave the point off the picture. After a reset the point runs from the start to the shape within a turn.
   - **Hénon** draws X across and Y up, as dots, with its last 16 steps bright. The still shape is the points of 2,000 steps after the first 100, each place once. *Why leave out the first steps:* the map jumps in from its start, and those dots are not on the shape. In a cycle, the shape is the cycle's few dots.
   - **The place** in its words is the wing for Lorenz and the half for Hénon, as Side has it: right while x is above 0.

## Iterated map (MT-MOD-11)

`core.pattern.chaos-steps`, Pattern. The logistic map `x → r x (1 − x)` (R. M. May, "Simple Mathematical Models with Very Complicated Dynamics", *Nature* 261, 1976), one step per cycle of its phase. One control, Chaos, moves it from one settled value, through cycles of 2, 4, and 8, into chaos (S. H. Strogatz, *Nonlinear Dynamics and Chaos*, 2nd ed., 2015, chapter 10). The two-dimensional map is Attractor's Hénon; the catalogue's other Proposed rules are not built.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Phase | Phase in | Its own phase at Rate | The map takes one step each time the phase wraps, as Attractor's Hénon does. A cable replaces the own phase. |
| Reset | Gate in | The transport's reset | A rising edge puts the value back at Start. |
| Out | Out, 0 to 1 | | The value after the last step. It holds between steps. |
| Previous | Out, 0 to 1 | | The value before the last step. With Out it is one point of the return map, `x(n+1)` against `x(n)`. |
| Step | Trigger out | | Fires at each step. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Rate (`rate`) | 0.01 to 20 Hz, logarithmic | 2 Hz | The own phase's rate. Ignored while Phase has a cable. |
| Chaos (`chaos`) | 0 to 1, shown as a percent | 1 | `r = 2.8 + 1.2 × Chaos`. Below `r = 3` (about 17%) the value settles on `1 − 1/r`. From 3 it cycles through 2 values, from `1 + sqrt(6)` ≈ 3.449 (54%) through 4, from about 3.544 (62%) through 8, and from about 3.5699 (64%) it is chaotic (M. J. Feigenbaum, 1978). At 100%, `r = 4` covers the whole range. *Why not from 0:* below `r = 1` the map dies to 0, which is no use as a source. |
| Start (`start`) | 0 to 1 | 0.5 | Where Reset puts the value. `systems::logistic` keeps it 2^-32 off 0 and 1, where the map would stay for ever. |

Rules:

1. **Exact arithmetic only** (`*` and `-`), so every machine gives the same bits (rule 1). Its reference render compares at tolerance 0.
2. **A Chaos change takes effect at the next step**, as in Attractor.
3. **One phase reader.** Chaos Steps and Attractor read their phase with the same code in `chaos.rs`: a cable's phase if there is one, otherwise the own phase at Rate; a fall of more than half a cycle is a wrap.
4. **No slope outputs.** Whether the last step rose is a question for the Slope Detector, patched from Out. Previous is there for the return map, and it also gives a melody its last note.
5. **Panel** (12 by 15): the face, 12 by 12; then the Rate, Chaos, and Start knobs in a row, centred under it. The Step lamp stands beside the Step jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)).
6. **Face:** a state space in its [shape form](module-faces.md#the-shape-form), Previous across and Out up, framed 0 to 1. *Why the return map:* it is the standard picture of the logistic map (May 1976).
   - **The hump** is the map itself, `r x (1 − x)`, bright, over the grey diagonal where a value would be its own next.
   - **The staircase** is the last 32 steps: from each value level to the diagonal, then upright to the next. A settled value is one point, a cycle of 2, 4, or 8 is a closed path with that many corners on the hump, and chaos fills the square. *Why 32:* a cycle of 8 comes round four times.
   - **The handle** is a bar on the hump's top, for Chaos: pull it up and the hump grows, and the steps start to split. The top is `r / 4` high.
   - **Start** has no mark on the picture. It shows only at a reset.

## Escape-Time Fractal (MT-MOD-12)

`core.pattern.escape-time`, Pattern. A point on the plane, and the orbit of `z <- z^2 + c` that starts from it, one step at a time. Far outside the Mandelbrot set the orbit flies away at once; near its edge it wanders for a long time first; inside, it never leaves.

**Theory.** For the Mandelbrot set the orbit starts at `z = 0` and `c` is the point; for a Julia set it starts at the point and `c` is fixed (B. Mandelbrot, *The Fractal Geometry of Nature*, 1982). The escape radius is first principles, by the triangle inequality: once `|z| > 2` and `|z| >= |c|`, the next step gives `|z^2 + c| >= |z|^2 - |c| > 2|z| - |z| = |z|`, and the excess over 2 grows each step, so the orbit runs away. So the radius is 2 for the Mandelbrot set, whose orbit's first place is `c` itself, and the larger of 2 and `|c|` for a Julia set. The test `|z|^2 > r^2` needs no square root.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| X, Y | In, -1 to 1 | 0 | Added to the X and Y settings, and the sum held to -1 to 1: the point, as an offset from Centre, `c = middle + centre + (x, y) * 2 / zoom`, where `middle` is the set's own. |
| Count | Out, 0 to 1 | | The steps the last orbit stayed before the step that escaped, over Limit, so an escape is always below 1; exactly 1 if it reached Limit without escaping. 0 until the first orbit ends, then held until the next one ends. |
| Escape | Trigger out | | Fires when an orbit escapes. |
| Orbit X, Orbit Y | Out, -1 to 1 | | The orbit's place, `z / 2`, clamped: 1 is the escape circle's edge. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Set (`set`) | Mandelbrot, Rabbit, Dendrite, San Marco, Siegel disk, Own c | Mandelbrot | A select list. The four names are Julia sets with a fixed `c`: Rabbit `-0.12256 + 0.74486i`, the centre of the period-3 bulb (a root of `c^3 + 2c^2 + c + 1`); Dendrite `i`, where the orbit of 0 lands on a cycle of 2; San Marco `-0.75`, where the main cardioid meets the period-2 disc; Siegel disk `-0.39054 - 0.58679i`, the cardioid's edge at the golden-mean angle. Each is worked out from first principles and checked by a test. Own c is a Julia set with `c` from Julia X and Y. |
| Centre X, Centre Y (`centre_x`, `centre_y`) | -2 to 2 | 0, 0 | The middle of the view, counted from the set's own middle: `-0.5 + 0i` for Mandelbrot, and 0 for the Julia sets, which are the same turned half round. In the inspector. *Why:* every set then opens in the middle of its picture. Centre X still reaches all of the Mandelbrot set, as it covers -2.5 to 1.5. |
| Zoom (`zoom`) | 0.5 to 10,000, logarithmic | 1 | At 1 the inputs span 4 units each way, the whole Mandelbrot set. |
| Julia X, Julia Y (`julia_x`, `julia_y`) | -2 to 2 | -0.8, 0.156 | The fixed `c` of Own c. Shown only for Own c (ADR-0030), in the inspector. |
| Limit (`limit`) | 8 to 256, whole | 64 | The most steps an orbit takes. A number box on the tile. |
| Rate (`rate`) | 1 to 2,000 steps per second, logarithmic | 200 | At the default an orbit of 64 steps lasts about a third of a second, so a moving point gives a new Count several times a second. Slow rates make each orbit an audible walk. |
| X, Y (`x`, `y`) | -1 to 1 | 0 | Where the point is in the view, with the jacks added. Knobs on the tile, as on [Drifting Cells](#drifting-cells-mt-mod-09), and the face's handle. *Why:* a point with nothing patched is then placed by hand, and a drag moves the point and not the view. |

Rules:

1. **A new orbit starts from the point as it is when the last one ends,** by escaping or by reaching Limit. A Limit lowered mid-orbit ends the orbit, as inside, before its next step, so Count stays within 0 to 1. *Why:* a moving point is read one orbit at a time, so Count is always the count of one place.
2. **Steps are counted in frames.** Each frame owes `rate / sample_rate` steps; a fraction carries into the next frame, and a frame takes at most 4 steps. *Why:* the same count at any block size, and a bounded cost per frame.
3. **Count is held** between orbit ends, and starts at 0. *Why:* Count is a value to patch, not a pulse.
4. **The panel** (12 by 18): the face, 12 by 12; then the Set list and Limit; then Zoom, Rate, X, and Y. The Escape lamp stands beside the Escape jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). Centre and Julia X and Y stay in the inspector. *Why no Count readout:* the picture shows whether the point is inside, and the lamp when an orbit gets away. Count itself is in the face's words, and on its jack.
5. **A named set is a choice, not a write.** Picking Rabbit uses Rabbit's `c` and leaves Julia X and Y as they are. *Why:* one parameter holds the choice, so an undo or a modulated Set needs no second write.
6. **Bound:** an orbit is at most Limit steps, and every step starts inside the escape radius, so `|z|` stays below `r^2 + |c|`. A point or `c` that is not a finite number reads as 0.
7. **Exact:** only `+`, `-`, and `*` on the orbit, so the reference compares at tolerance 0.
8. **Face:** a state space in its [shape form](module-faces.md#the-shape-form), with a live picture over an image.
   - **The image** is the set in the view, `middle + centre` plus and minus `2 / zoom` each way: near black inside, and outside brighter the longer a point's orbit stays, by the root of its share of Limit. *Why the root:* most points escape within a few steps and would all look dark.
   - **The orbit** is its last 32 places as dots, and the white point is where it is now. The older dots go from 0.3 of the way from grey to white (`faces.state.orbit_near`) down to grey. *Why:* an orbit that goes round a few places would else show each of them as white, and white alone means now. A place outside the view is not drawn.
   - **The handle** is X and Y. A dashed grey line runs from it to a grey dot when the jacks hold the point elsewhere.
   - **Modulation** of Zoom, Centre, or Set moves the point and its orbit over the image, which stays at the settings.
   - **The words** name the point and say "Inside the set, Count 1" or "Outside the set, Count 0.03", as far as Limit tells.

## At audio rate

The [Chaotic source](oscillators.md#chaotic-source) (MT-SRC-04) plays Logistic, Hénon, and Lorenz from this page, with a stochastic wave, as a sound source. It keeps their arithmetic and their spans, and changes their Chaos ranges so no setting is a still point.

## Acceptance criteria

- [x] Each module renders the same at block sizes 1, 77, and 512, and matches its reference render (`crates/kudelma-modules/tests/reference/`: `attractor_lorenz`, `attractor_henon`, `iterated_map`, `bounce`, `brownian`, `pendulum`, `fractal_noise`, `coupled_phases`, `voronoi`, `escape_time`). All but Wandering Particle compare at tolerance 0.
- [x] Attractor's Lorenz settles on its still point at ρ = 14 and visits both lobes at 28, with each Step at a maximum of z; Hénon settles at `a = 0.2`, cycles with period 2 at 0.8, and stays on its attractor at 1.4; a phase cable drives it and a held phase stops it (`systems::attractor` tests; `chaos` tests).
- [x] Chaos Steps settles on `1 − 1/r` at Chaos 0, cycles through 2, 4, and 8 values past each doubling point, covers the range at full Chaos, steps once per wrap of its own phase or a cable, and gives the same output for any block size (`systems::iterated_map` tests; `chaos` tests).
- [x] Bounce's arcs shrink by `sqrt(Keep)`, its peaks by Keep, and it rests when the series says (`kudelma-dsp` `systems::bounce` tests; `phys` tests).
- [x] Pendulum's slow small swing lasts one unit of system time, energy holds within a part in a thousand with no friction and only falls with it, a release from the top falls, two releases 2^-30 apart part only when lifted high, and its phases move smoothly through a tumble (`systems::pendulum` tests). Exact sine and cosine are within 4.5e-16 of the platform's and match golden bits (`exact` tests).
- [x] Wandering Particle's settled velocity spread is Speed within 5% at 44.1 and 48 kHz, and at 1 kHz with a 2 ms Glide, where only the exact update holds it; a direction lasts about Glide, and the walls hold it (`systems::brownian` tests).
- [x] Fractal Noise is 0 at lattice points, has no jump in slope or curvature there, stays in -1 to 1 at every layer count, and repeats from its seed with golden bits (`gradient_noise` tests).
- [x] Coupled Phases with no pull runs each phase at its own rate exactly; with pull, identical phases fall into step from 20 random starts, and different rates lock; a group that fires together stays together (`systems::pulse_coupled` tests; `phase::coupled` tests). `together` counts a slip of a frame as in step, seldom counts phases that run free, at two sample rates, and is the same at any block size (`a_slip_of_a_frame_is_still_in_step`, `free_phases_seldom_count_as_in_step`, `how_many_are_in_step_is_the_same_at_any_block_size`).
- [x] Drifting Cells: the cell is the nearest seed by brute force; the edge is the distance to the bisector; seed points stay on the plane, wander smoothly, and repeat from the seed and the clock; Cross fires on each change of cell; Reset repeats the wander (`systems::voronoi` tests; `field` tests).
- [x] Escape-Time Fractal: c = 0, -1, and i stay inside; c = 1 escapes on the third step; the cusp is at 1/4; the Julia set of 0 is the unit circle; a large Julia constant widens the radius; a named set uses its own `c`; the Count readout says inside; steps carry and are capped at 4 per frame (`systems::escape_time` tests; `pattern` tests).
- [x] No module allocates, holds a non-finite value, or leaves an input's normal unread (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/normals.rs`).
- [x] Each has a help page in `docs/modules/`.

## Out of scope

- Faces: Time trace and State space archetypes, and a Phase ring with four hands ([module faces](module-faces.md)).
- The Timebase trait's synced and phase-driven modes for Fractal Noise and Coupled Phases.
- The catalogue's "Proposed" parts: a cooling Wandering Particle mode.
- A Push input on these modules (a candidate atom in the brainstorm).
