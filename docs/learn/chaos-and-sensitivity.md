# Chaos and sensitivity

Why some simple systems never repeat, why a tiny change grows into a different path, and what that means for a patch that must sound the same every time. For musicians who use Pendulum and the other chaotic modules, and developers who build them.

- **Kind:** explainer.
- **Used by:** [living systems](../design/living-systems.md) (Pendulum, rules 1, 9, and 10).
- **Related:** [Repeatable randomness](repeatable-randomness.md), [Phase and cycles](phase-and-cycles.md), [Block-size invariance](block-size-invariance.md).
- **Code:** `crates/kudelma-dsp/src/systems/pendulum.rs`, `flow.rs`, and `crates/kudelma-dsp/src/exact.rs`.

## Regular, and then not

Hang one arm from a hinge and give it a push: it swings back and forth with a steady beat. Hang a second arm from the end of the first and the picture changes. Lifted only a little, the pair still swings almost regularly, a slow sway with a faster wobble riding on it. Lift them high and let go, and the outer arm flips over the top, then the inner one, in an order that never comes round the same way twice.

Nothing random happens here. The same equations push the arms at every moment. A system that follows fixed rules and still never repeats is called **chaotic** (S. H. Strogatz, *Nonlinear Dynamics and Chaos*, 2nd ed., 2015, chapters 9 and 10).

## A hair's breadth grows

The mark of chaos is **sensitivity**: two starts that differ by a hair soon move apart, and the gap grows by about the same factor in each stretch of time, until the two paths have nothing in common. E. N. Lorenz found it in 1963 when a weather model, restarted from numbers rounded to three places, drew a completely different forecast.

| Release | Two starts a billionth of a radian apart |
|---|---|
| Low (a gentle swing) | Stay a billionth apart. The swing is regular, so a small gap stays small. |
| High (a tumble) | Part within a few swings and never meet again. |

So low releases are predictable and calm, and high releases are wild. Lift on Pendulum moves between the two with one knob.

## Why this matters for a patch

Kudelma promises that the same patch gives the same sound, bit for bit, on every machine. A chaotic system tests that promise hard, because it grows any difference, even one in the last of 53 bits of a number.

Two things can make two machines differ:

- **Functions that are not fixed by the standard.** IEEE 754 fixes how `+`, `-`, `*`, `/`, and the square root round, but not `sin`, `cos`, or `exp`. Each platform's library may give a different last bit. So Pendulum computes its own sine and cosine from the five fixed operations (`kudelma_dsp::exact`), and every machine walks the same path.
- **Steps that depend on the sample rate.** If a system took one step per sample, a 44.1 kHz render and a 48 kHz render would take different steps and soon draw different paths. So a continuous system takes steps of a fixed size in its own time, and only how fast those steps are read depends on the sample rate (the `Stepper`).

With both, a saved patch with a pendulum in it plays the same tumble on a laptop, in a browser, and in a plugin, years later.

## Hearing it

Patch Pendulum's Angle 2 into a quantiser and then an oscillator's pitch, and set Rate to about 0.5 Hz.

1. Set Lift to 20% and press play. The melody rocks back and forth, nearly the same each time.
2. Set Lift to 90% and press play again. The melody wanders, with sudden runs where the outer arm flips over the top.
3. Press stop and play again at 90%. The same wild melody plays again, note for note: chaos, but not chance.
