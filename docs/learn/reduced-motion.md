# Reduced motion

A patch that plays is full of motion: a scope's trace scrolls, a spectrum flickers, a trigger light flashes, an LFO sweeps a knob's dot round. For some people that motion is not decoration but a problem. **Reduced motion** is the setting that stills it, without hiding anything the motion was telling you. This explainer teaches why it is needed, and why it works the way it does.

The spec is [module faces, Reduced motion](../design/module-faces.md#reduced-motion), and the setting is in [Preferences](../design/preferences.md#reduced-motion). The code is `kudelma-app/src/motion.rs`, with the pieces in `lights.rs`, `monitor.rs`, and `faces/ring.rs`.

## Who it is for

- **Vestibular disorders.** For people whose balance system is affected, large or constant motion on screen can cause dizziness, nausea, or a headache. A sweep that crosses the whole screen is the worst case.
- **Attention.** Something that moves on its own pulls the eye, again and again. For people with attention difficulties, a screen full of flickering meters makes it hard to work on one thing.
- **Seizures.** Fast flashing can trigger seizures in people with photosensitive epilepsy. A trigger light that flashes at 8 Hz flashes in the range to avoid.

Every major desktop system has a setting for this: Reduce motion on macOS, the animation effects setting on Windows, and the desktop portal's reduced-motion setting on Linux. Web pages read the same wish through the `prefers-reduced-motion` media feature. Kudelma follows the system by default, and Preferences can turn it on or off for the app alone.

## The rule: still, but nothing lost

WCAG 2.2, the web accessibility guidelines, asks for a way to pause, stop, or hide anything that moves on its own for more than five seconds (SC 2.2.2, Pause, Stop, Hide). Hiding is the easy answer, and the wrong one here: a musician needs to see that a signal is there, how loud it is, and where the cutoff went. So reduced motion keeps every value and changes only how it moves:

| What moves | With full motion | With reduced motion |
|---|---|---|
| A knob's live dot, a preview's dashed live shape, a light's brightness, a face's moving marks | Every frame | Steps every 250 ms, showing the value at each step |
| A trigger light | Flashes and fades over 120 ms | Lit for 250 ms, then dark, no fade |
| A filter face's dashed curve | It follows the values in use | A band instead: the range of the last second, as a still shape |
| A scope, a level history, an XY Scope, a spectrum | Moves with the signal | A still snapshot, at most once a second, labelled "1 s ago" |
| A level meter's bar | Rises and falls | The same |

## Why 250 ms

A step of 250 ms is four changes a second. That is slow enough that a value stops looking like motion and reads as a series of states, and fast enough that a player still sees a knob turned on a controller follow along. It is also the step at which the UI updates live values for a screen reader, so the two settings agree.

A fixed step works the same in every patch. A step of one beat, which sounds musical, would be one second at 60 BPM, a fifth of a second at 300 BPM, a twentieth of a second at 300 BPM in 4/16, and nothing at all with the transport stopped. So a ring the transport drives steps once per beat only when a beat lasts at least 250 ms, and every 250 ms otherwise.

## Why a trigger light holds

A trigger is one sample long ([Triggers and gates](triggers-and-gates.md)). With full motion its light flashes and fades over 120 ms, so a trigger at 4 per second is a visible blink. With reduced motion the light is simply on for 250 ms and then off. A trigger that comes again within the hold keeps it on, so a fast clock shows as a steady light rather than a flicker. A fade is itself motion, so there is none.

## Why the band is a range

With full motion, a filter's face draws a dashed curve at the values in use, so an LFO makes it sweep. Stepping that curve every 250 ms would still be motion: a whole line that jumps four times a second to a different place. Instead, the face keeps the lowest and highest cutoff of each quarter second, four quarters in a ring, and draws the band over all of them and the knob's own frequency. That is every place the cutoff reached in the last second, drawn still. A steady LFO gives a steady band, and a modulation that stops shrinks the band within a second as its quarters roll out of the ring.

The ring holds four pairs of numbers and never grows, so keeping it allocates nothing.

## Why snapshots say their age

A still trace could mean the signal stopped. So each snapshot is labelled "1 s ago", in a row under the picture (over it only where the picture is too small for a row), and its hover text and its description say why it is still: "Reduced motion is on. Change it in Preferences." A snapshot is never more than a second behind, so the label does not count up, which would be one more thing that moves.

## Why the meter keeps moving

A level meter's bar follows how loud the signal is, with a fall shaped so the eye can read it. That movement *is* the information, and it is slow and small. Stilling it would hide the one thing a meter is for. The level history beside it is different: it scrolls on its own, so it becomes a snapshot.

## Why the sound never changes

Reduced motion is a setting of the screen. Nothing of it reaches the engine: the same patch gives bit-identical audio with it on and off, and a test checks that. A player can turn it on in the middle of a performance without hearing a thing.

## Sources

- W3C, *Web Content Accessibility Guidelines (WCAG) 2.2*, Success Criteria 2.2.2 (Pause, Stop, Hide), 2.3.1 (Three Flashes or Below Threshold), and 2.3.3 (Animation from Interactions), with their Understanding documents.
- W3C, *Media Queries Level 5*, the `prefers-reduced-motion` media feature.
- Apple, *Human Interface Guidelines*, Accessibility: Motion.
