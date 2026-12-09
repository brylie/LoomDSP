# ADR-0076: Level names, saved values, and parameter jacks

- **Status:** Accepted
- **Date:** 2026-12-08
- **Related requirements:** FR-FILE-01 (patch files), FR-MOD-03 (modulation), FR-LIB-11 (module text), FR-SDK-01 (third-party modules)
- **Refines:** [ADR-0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md), which left units, saved values, and jacks to this decision. [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md) (text carried by ports and parameters).
- **Related decisions:** [ADR-0007](0007-polymorphic-signal-model.md) (one kind of number on every cable), [ADR-0008](0008-patch-format-ron.md) (patch files), [ADR-0014](0014-modulation-without-cables.md) (assignments), [ADR-0043](0043-unpatched-means-normalled.md), [ADR-0066](0066-a-patched-phase-cable-always-wins.md)
- **Specification:** [Port and parameter text](../design/port-and-parameter-text.md#levels-and-saved-values), [Modulation, rule 12](../design/modulation.md#rules), [Modulation, Parameter mapping](../design/modulation.md#parameter-mapping)
- **Research:** [Module design audit](../research/2026-12-06-module-audit.md) (A-02, A-03, A-07, A-16, A-18, A-19; patterns 3 to 6)
- **Decided by:** the navigator, for the maintainer, before 0.1.0.

## Context

A saved value freezes with its name at the first release (AGENTS.md, hard rule 5). The audit found the same idea saved two ways:

- A share is saved 0 to 1 on most modules and 0 to 100 on Delay, Reverb, Clock, and the Bit Reducer (A-02). A hand-written 0.5 is half on one module and half a percent on the next.
- A level in dB is saved as a linear gain on the Amplifier, Mixer, and Audio In, and as dB on six effects' Output (A-03). A `"gain": -6.0` on the Amplifier is silence, and `loom check` says nothing.
- "Gain" names a level in dB on the Amplifier, a feedback coefficient on the All-Pass, and a 0 to 1 factor on Dynamics (A-18).
- What a cable into a parameter's jack adds is left to each module (modulation rule 12).

Nine module batches are starting now. Each needs these rules before its descriptors are written.

## Options considered

1. **Leave each module's choice, and write the unit on each help page.** No break. The traps stay in the file and the control channel, and each new module picks again.
2. **Save every value in the unit it reads in** (dB as dB, percent as 0 to 100). One idea of "what you see is saved". But a trim saved in dB cannot reach silence without a special value, the decibel mapping (Agreed, #99, #646) already stores a linear gain, and ADR-0007's signals are 0 to 1 and linear.
3. **Save by what the value is, show by how a player reads it.** A share is 0 to 1. A trim is a linear factor. A number that is itself in dB is dB. The descriptor decides the text. This is the audit's patterns 3 to 6.

## Decision

Option 3. The rules hold for the built-in modules and for third-party modules (FR-SDK-01).

### Names for level and gain

For the parameters of modules a player can add, the label says what the control is:

| Label | The control reads | Saved as | Used for |
|---|---|---|---|
| **Gain** | dB | a linear factor, decibel mapping | A fixed trim on a signal that passes through: Amplifier, Audio In. |
| **Level** | dB | a linear factor, decibel mapping; or dB, where the level is the module's result (Level Constant) | How loud a channel or a made signal is: a Mixer channel, Level Constant. |
| **Output** | dB | a linear factor, decibel mapping | The level after an effect's processing. Its top is +12 dB, and +24 dB on Dynamics, whose Output is its only make-up gain and whose defaults can cut 13.5 dB. |
| **Factor** | a plain number, may be negative | the number | A multiplier: Factor and Offset, Sum, Dynamics' factor output. |
| **Feedback** | a share, may be negative | -1 to 1 | A loop's own gain: Delay, All-Pass. |
| **Drive** | 0 to 1; its text may show the gain in dB | 0 to 1 | How hard a signal is pushed into a curve. |
| **Mix** | a share | 0 to 1 | The share of the processed signal. |

- **"Gain" never names a plain multiplier.** Gain, Level, and Output are one unit, dB, named by use, so a learner can tell a trim from a fader from an effect's last stage. An EQ band's "Low gain" is a boost or cut in dB and is a Gain.
- **An input jack carries a signal, not a control reading.** A level signal is a linear factor (ADR-0007), so the Amplifier's Level jack is linear while its Gain knob reads in dB.

### Values in the patch file

1. **A share of a whole is saved 0 to 1 (or -1 to 1 where it has a sign), and a descriptor may show it as a percent.** The percent is the saved value times 100. Only the saved range freezes. A percent past 100 is allowed only for a factor whose usual display is a percent, as a stereo width saved 0 to 2 would be shown 0 to 200%. The registry test lists each one by module and key, with its reason; none is built yet.
2. **A trim on a signal is saved as a linear factor and shown in dB** (the decibel mapping): Amplifier and Audio In Gain, Mixer Level, every effect's Output. It reaches silence at the bottom of its knob.
3. **A value that is itself a number of dB, not a trim, is saved in dB:** Level Constant's level, an EQ band's boost or cut, a threshold, a knee, a range of reduction. It is read as written.
4. **A parameter with a unit has no other scale in the file.** Seconds are seconds, hertz are hertz, and no value is saved in percent or milliseconds.
5. **When a saved value changes meaning, the module's version goes up** ([unknown modules](../design/unknown-modules.md)). An old file then opens the module as unknown and `loom check` fails, instead of loading a wrong number in silence. A renamed key already fails, as an unknown parameter.
6. **The help page gives the saved range, then how it reads,** such as "0 to 2 (shown as −∞ to +6.0 dB)" and "0 to 1 (shown as 0 to 100 %)".

### Names in the file

These add to ADR-0075's name rule.

- **A key splits where its label splits.** Words the label writes apart or with a hyphen are joined by an underscore (`low_cut`, `pre_delay`, `low_pass`). A word the label writes whole is whole in the key.
- **A key and its label use the same words.** A key spells its words out, as an ID does, except a short list of allowed short words: the acronyms of ADR-0075 (`lfo`, `svf`, `midi`, `adsr`), `mod`, and `freq`, and the symbol `q`. So "Phase mod" is `phase_mod`, and "Mid Q" is `mid_q`. A registry test checks every key against the list: a key word of four letters or fewer is on it, or on the test's list of whole short words, so a new clipped word is a visible decision.
- **Keys join words with underscores, and module IDs with hyphens.** *Why:* a key and an ID then never look alike, so a cable end such as `(3, "low_pass")` cannot be read as a module, and a search for an ID never hits a key. Do not change one to match the other.

### Jacks for parameters

A **parameter's jack** is an input that changes a parameter. It follows [modulation rule 12](../design/modulation.md#rules), made exact:

1. **It adds, after the assignments,** and the result is clamped to the parameter's range.
2. **It adds in the unit of the quantity:**
   - A frequency's jack takes pitch, 0.1 per octave, so equal steps are equal intervals. A full-swing LFO, ±1, moves it 10 octaves each way.
   - A time's jack adds seconds, on a straight line, even where the knob turns on a curve.
   - A share's jack adds in shares of 0 to 1: a jack at 0.25 adds 25 points to a percent knob. A dB parameter's jack adds dB.
   - Any other parameter's jack adds in the parameter's own unit.
3. **A jack that does anything other than add has a name of its own,** not the parameter's. A jack on a level multiplies by a linear factor, so it is named apart, as the Amplifier's Level is. An oscillator's Pitch sets the frequency, and Tune and Octave add to it.
4. **A gate jack on a switch decides over the switch while it is connected,** as Transport's Run does. This is a class of the switched inputs [ADR-0043](0043-unpatched-means-normalled.md) allows (decision 3): a gate input with the same key as an on and off parameter. While a cable is in it, the gate decides; pulled, the switch decides, read with `is_connected`. A module in the class needs no exception of its own, and the normals test knows the class. Transport's Run and Reset are its first members, and Mute's gate is the next.
5. **Phase, gate, and trigger inputs follow their own rules** (ADR-0043, ADR-0066), not this one.

## Consequences

- Two pull requests apply the rules to every built module. The first changes the keys and labels left over from ADR-0075, the saved values, and the help writer, and fixes audit finding A-19. The second fixes audit finding A-16. The module names follow in a third, which changes display text only. Each lists its breaks. No alias or migration (AGENTS.md, Project stage).
- Modules whose saved values change meaning go to version 2. Their help pages and reference names do not change.
- `.percent()` shows the value times 100. A surface control on a narrowed range, which shows its place in the range as a percent, uses its own flag.
- Registry tests check the key form, the label case, that no parameter has the unit "%", that a percent parameter is within -1 to 1, that a parameter labelled Gain, Level, or Output reads in dB, and that a dB parameter saved as dB is on the list of numbers of dB.
- After the first release a change of saved meaning needs a migration (ADR-0008), keyed by the module's version.

## Prior art

- **Eurorack** trims are attenuators: a knob scales a signal, and a CV input adds to the knob's setting, as rule 12 says.
- **The decibel fader** of a mixing desk reads dB and reaches −∞ at the bottom, as the decibel mapping does.
- **MIDI 1.0** sends a 14-bit pitch bend with its centre at 8192, so up and down are not the same size.
