# Randomness

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

All random modules take a seed, so a patch sounds the same each time it loads (NFR-SND-04).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-RAND-01 | Random | A new random value on each trigger, within a range. In walk mode it moves by small steps instead. Two unrelated values are two Randoms with different seeds (one output decided by Brylie on 2026-12-13, ADR-0081). Proposed: a pick among set values, each with its own chance, and a deal mode that gives every value once before any repeats; a walk with mostly small steps and rare long jumps; and a pool of values copied with random loss until one is left; and chance spread across a bar in stripes, likely in some places and never in others. | Seed, Smoothing | M2 | FR-LIB-12 | Built (`core.mod.random`); the proposed modes are not built |
| MT-RAND-02 | Sample and hold | Captures the input on a trigger and holds it, or follows the input while a gate is high. | | M1 | FR-LIB-04 | Built (`core.mod.sample-hold`) |
| MT-RAND-03 | Chance | Passes each trigger with a set probability, or sends it to output A or B by chance. One choice per module; more choices take more modules ([ADR-0081](../../adr/0081-a-module-does-its-job-once.md)). A Latch switch holds the chosen side high until the next trigger. Proposed: routing any signal, such as a phase, the same way. | Seed | M2 | FR-LIB-22 | Built (`core.gate.chance`, one lane, with Follow and Latch modes); routing other signals is proposed, not built |
| MT-RAND-04 | The box | Two inputs. While the box is closed, the output is a blend that drifts from one input toward the other. A look trigger settles it on one of them, by the odds at that moment, and two gates say which. A linked pair settles two outputs at once, always opposite or always alike. | Seed | M3 | New | Idea |
| MT-RAND-05 | Sharp or sure | One control trades how exactly a note's pitch is fixed against how exactly its time is fixed. | | M3 | New | Idea |
