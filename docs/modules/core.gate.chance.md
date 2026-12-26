# Chance

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Passes each trigger or gate to output A with a set chance, and to output B otherwise.

| | |
|---|---|
| ID | `core.gate.chance` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Gate |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | A trigger or gate. Each rising edge makes a new choice. |
| **Reset** (`reset`) | gate | transport reset | A rising edge restarts the choices from the seed. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **A** (`a`) | gate | unipolar | Carries the input when the choice was A, or stays high in Latch. |
| **B** (`b`) | gate | unipolar | Carries the input when the choice was B, or stays high in Latch. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Chance** (`chance`) | 0 to 1 (shown as 0% to 100%) | 50% | How likely each choice is to be A. At 0% it never is; at 100% it always is. |
| **Mode** (`mode`) | Follow or Latch | Follow | Follow: the chosen output carries the input. Latch: the chosen output stays high until the next choice. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the sequence of choices. The same seed gives the same choices. |

## Panel

9 by 3 grid units.

- Fork face
- Select: **Mode** (`mode`)
- Knob: **Chance** (`chance`)
- Light: **A** (`a`): High while output A is.
- Light: **B** (`b`): High while output B is.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use only **A** for a probability gate: at a chance of 75%, about three of every four hits pass. Use **A** and **B** together to split one rhythm into two parts that never play at once.

A trigger stays a trigger and a gate keeps its length, so Chance works on clocks and on note gates alike. For several choices from one clock, use several Chance modules, each with its own seed.

In **Latch**, the chosen output stays high until the next trigger. With a slow clock, such as one every four bars, Chance then picks whether a voice plays or rests for the whole phrase. Put a Slew after it to fade the voice in and out.

Put a bar clock on **Reset** to make a random pattern repeat. The same seed always gives the same choices.

## What the tile shows

A path leaves **Trigger** and forks to **A** and **B**. The way the last event took is lit, with the lamp beside its output, so you can see at a glance where each hit went. In Follow the light fades after the output goes low; in Latch the way stays lit until the next choice. The knob's hover text says which way its share names: "70% A".

## Example patch

A clock with some hits taken out, playing a short envelope on a sine wave.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Sometimes"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phase.ratio@1", params: {"multiply": 8}),
        PatchModule(id: 4, kind: "core.gate.chance@1", params: {"chance": 0.75}),
        PatchModule(id: 5, kind: "core.mod.envelope@1"),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (4, "trigger")),
        PatchCable(from: (4, "a"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (5, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
- [Random](core.mod.random.md)
