# Living Systems Specification

Modules that are small systems with a state of their own: things that fall, wander, and fall into step. For players who want a patch that moves on its own, with a character they can learn.

- **Kind:** living specification.
- **Status:** Agreed (M3, Living systems batch, 2026-12-08). Implemented: Bounce, Brownian, Fractal Noise, and Coupled Phases.
- **Use case and requirements:** UC8 (a generative system left running), FR-LIB-01, NFR-SND-03, NFR-SND-04.
- **Background:** [coupled oscillators](../learn/coupled-oscillators.md), [repeatable randomness](../learn/repeatable-randomness.md), [block-size invariance](../learn/block-size-invariance.md). Ideas and where they came from: [living systems brainstorm](../research/2026-11-living-systems-brainstorm.md).
- **Issues:** [#995](https://github.com/brylie/LoomDSP/issues/995), [#996](https://github.com/brylie/LoomDSP/issues/996).
- **Code:** algorithms in `crates/loom-dsp/src/systems/` and `crates/loom-dsp/src/gradient_noise.rs`; modules in `crates/loom-modules/src/phys.rs`, `rand/fractal_noise.rs`, and `phase/coupled.rs`.

## Goal

A patch should be able to breathe on its own: a ball that bounces faster and settles, a slow drift that never quite repeats, four pulses that start apart and find one another. Each module here has one main control that a player can learn by ear, from still, to regular, to wild, and every random part repeats from its seed.

## Rules for system modules

1. **Exact arithmetic where it is cheap.** The algorithms use `f64` state and only `+`, `-`, `*`, `/`, `sqrt`, and `floor`, which IEEE 754 rounds the same way on every machine, so the same patch gives the same bits on Linux, macOS, Windows, and the web. Their reference tests compare at tolerance 0. Brownian takes one `exp` when a setting changes; it is not chaotic, so a last-bit difference does not grow, and its reference keeps the usual tolerance. *Why:* a module that is the same everywhere is a module a saved piece can rely on (NFR-SND-03).
2. **A bound for any input** (ADR-0037). Each section names its bound. A setting or input that is not a finite number moves nothing.
3. **Counted in frames,** never in blocks (hard rule 2). Every step is one frame, so any block size gives the same output.
4. **State is handed over on a swap** (ADR-0022). Every module's state is plain data that `copy_state` copies.
5. **One system per voice.** Each voice and each stereo side runs its own system. A seeded module takes its own stream for each voice and side, as Random does ([repeatable randomness](../learn/repeatable-randomness.md)).
6. **Angles come out as phases** (0 to 1), and **events come out as triggers.**
7. **Outputs are in fixed spans,** never scaled by the system's state, so a patch's ranges do not move as the system wanders.
8. **Algorithms live in `loom-dsp`** (ADR-0035). The modules add ports, parameter mapping, and guards.

## Bounce (MT-MOD-05)

`loom.phys.bounce`, Physics. A ball dropped from the top keeps a share of its height at each bounce, so its bounces come faster and faster until it rests.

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
5. **One light** flashes at each landing (panels.md, lights for one-sample triggers).
6. **Face:** none yet. It takes the Time trace archetype when that is built.

## Brownian (MT-MOD-08)

`loom.phys.brownian`, Physics. A particle in a box from -1 to 1 that wanders smoothly: random pushes change its velocity, and drag pulls the velocity back toward rest.

**Theory.** The velocity is an Ornstein-Uhlenbeck process (G. E. Uhlenbeck and L. S. Ornstein, "On the Theory of the Brownian Motion", Physical Review 36(5), 1930). Each frame takes the exact update of D. T. Gillespie, "Exact numerical simulation of the Ornstein-Uhlenbeck process and its integral", Physical Review E 54(2), 1996, equations 3.3 to 3.5a: `v <- a v + s sqrt(1 - a^2) n`, with `a = exp(-dt / glide)`, `s` the settled spread of the velocity, and `n` a random number with mean 0 and variance 1. So the velocity settles to the same spread at any sample rate. The position adds `v dt`, and the walls reflect it (first principles).

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | 0 | A rising edge puts the particle in the middle, at rest, and starts its pushes again from the seed. |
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

`loom.mod.fractal-noise`, Modulation source. Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge.

**Theory.** Gradient noise (K. Perlin, "An Image Synthesizer", SIGGRAPH 1985) gives a random slope at each whole number of its lattice and blends the two lines through the nearest points. The blend is `6t^5 - 15t^4 + 10t^3`, whose first and second derivatives are 0 at both ends (K. Perlin, "Improving Noise", ACM Transactions on Graphics 21(3), 2002, section 3), so the curve has no kink and no jump in curvature. It is 0 at every lattice point. Layers each twice as fast and half as tall add up to fractional Brownian motion.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | 0 | A rising edge goes back to the start of the curve. |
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

`loom.phase.coupled`, Phase. Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step, as fireflies and heart cells do.

**Theory.** The pulse-coupled model of R. E. Mirollo and S. H. Strogatz, "Synchronization of Pulse-Coupled Biological Oscillators", SIAM Journal on Applied Mathematics 50(6), 1990. Each phase `p` has a state `x = f(p)`, where `f` rises from `f(0) = 0` to `f(1) = 1` and curves downward (section 2.1). When a phase wraps it fires, and every other state rises by the pull, to at most 1 (equation 1.2). A state that reaches 1 fires at once, and the two act as one from then on: a group that fires together pushes with the pull times its size (section 3.3). For almost every start, all of them end up firing together (theorems 3.1 and 3.2). The paper's oscillators share one rate; here each has its own, so the pull must overcome their spread.

Here `f(p) = p (2 - p)`, so `p = 1 - sqrt(1 - x)`, which needs only exact arithmetic.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Reset | Gate in | 0 | A rising edge puts every phase at its seeded start. |
| Phase 1 to Phase 4 | Phase out | | Each phase, 0 to 1. |
| Fire 1 to Fire 4 | Trigger out | | Fires each time that phase wraps, on its own or pulled over. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Rate (`rate`) | 0.01 to 20 Hz, logarithmic | 1 Hz | The middle rate. |
| Spread (`spread`) | 0 to 1, shown as a percent | 0.2 | Phase `i` runs at Rate times `1 + Spread d_i`, with `d_i` from -1/2 to 1/2, seeded. |
| Pull (`pull`) | 0 to 0.5, shown as a percent | 0.1 | How far each firing raises the other states. |
| Seed (`seed`) | 1 to 65,535 | 1 | Picks each `d_i` and each start. In the inspector. |

Rules:

1. **A late phase moves most.** Because `f` curves downward, the same rise in state moves a phase near the end of its cycle further than one that has just fired. *Why:* this is what makes the group converge (Mirollo and Strogatz, section 3).
2. **A phase pulled to the top fires in the same frame,** and starts its next cycle at the smallest remainder of the phases that wrapped on their own that frame (the one nearest the wrap), so a group that fires together stays together. Each phase fires at most once per frame, so a frame takes at most four rounds.
3. **A phase that wraps on its own keeps what it ran past the wrap,** so with no pull each runs at exactly its rate.
4. **Four fixed phases, eight jacks.** *Why:* each can be patched apart. A polyphonic form with a count can follow.
5. **A new seed changes the rates at once; the phases move to their new starts only on a reset.** *Why:* turning the seed should not make the phases jump.
6. **Four lights,** one per phase, flash when it fires.
7. **Bound:** phases stay in 0 to 1.
8. **Face:** none yet. It takes the Phase ring with a hand for each phase when that form is built.

## Acceptance criteria

- [x] Each module renders the same at block sizes 1, 77, and 512, and matches its reference render (`crates/loom-modules/tests/reference.rs`: `bounce`, `brownian`, `fractal_noise`, `coupled_phases`). Bounce, Fractal Noise, and Coupled Phases compare at tolerance 0.
- [x] Bounce's arcs shrink by `sqrt(Keep)`, its peaks by Keep, and it rests when the series says (`loom-dsp` `systems::bounce` tests; `phys` tests).
- [x] Brownian's settled velocity spread is Speed within 5% at 44.1 and 48 kHz, and at 1 kHz with a 2 ms Glide, where only the exact update holds it; a direction lasts about Glide, and the walls hold it (`systems::brownian` tests).
- [x] Fractal Noise is 0 at lattice points, has no jump in slope or curvature there, stays in -1 to 1 at every layer count, and repeats from its seed with golden bits (`gradient_noise` tests).
- [x] Coupled Phases with no pull runs each phase at its own rate exactly; with pull, identical phases fall into step from 20 random starts, and different rates lock; a group that fires together stays together (`systems::pulse_coupled` tests; `phase::coupled` tests).
- [x] No module allocates, holds a non-finite value, or leaves an input's normal unread (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/normals.rs`).
- [x] Each has a help page in `docs/modules/`.

## Out of scope

- The modules of #995 and #996 not listed here (Attractor, Pendulum, Iterated map, Voronoi field, Escape-time fractal), which follow in their own changes with their own sections.
- Faces: Time trace and State space archetypes, and a Phase ring with four hands ([module faces](module-faces.md)).
- The Timebase trait's synced and phase-driven modes for Fractal Noise and Coupled Phases.
- The catalogue's "Proposed" parts: a cooling Brownian mode.
- A Push input on these modules (a candidate atom in the brainstorm).
