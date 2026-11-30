# Colour roles and colour vision

Every cable and jack in LoomDSP has a colour, and every colour means one thing. This explainer shows why colour belongs to signals and state rather than to modules, how we measure whether two colours can be told apart, why a colour that passes for most people can fail for one player in twelve, and why every colour has a second cue that is not colour at all.

- **Decision:** [ADR-0052](../adr/0052-signal-colour-and-shape.md) (signal colour and shape) and [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md) (one style definition in its own crate).
- **Specification:** [Visual system, Signal colours and shapes](../design/visual-system.md#signal-colours-and-shapes) and [The style definition](../design/visual-system.md#the-style-definition).
- **Code:** the role colours in `crates/loom-style/src/dark/roles.rs`, the measures in `crates/loom-style/src/measure.rs`, and the floors and their tests in `crates/loom-style/src/floors.rs`.

## One colour, one meaning

A player looking at a patch asks first what each cable carries: sound, a slow control signal, a pitch, a gate, or a phase. So each of these five signal types has a colour: audio cyan, modulation blue, pitch orange-red, gate yellow, and phase violet. Some colours mean a state instead: the orange of a value you can turn, the pink of a modulation assignment, the blue of keyboard focus, the white of a selection, the red of a warning, and the green and grey of a lit and an unlit lamp. Twelve colours, twelve meanings. We call them **roles**.

A colour that means two things means neither. Before the design system of M2.5, audio and warnings shared one red, a pitch cable sat beside the orange of a knob's value, and each module family coloured its header, so headers competed with cables for the same hues. The design gives a module's family its name and an icon instead, and leaves colour for what moves through the patch: the role colours came with [#942](https://github.com/brylie/LoomDSP/issues/942), and neutral headers with their family icons come with [#944](https://github.com/brylie/LoomDSP/issues/944).

## Contrast: can you see it at all

A colour must first stand out from what it is drawn on. WCAG 2.2 measures this with the **contrast ratio** of two colours' relative luminance, how bright each looks:

- Each sRGB channel is turned back into linear light, then weighted by how sensitive the eye is to it: green counts most, blue least.
- The ratio is (lighter + 0.05) / (darker + 0.05). It runs from 1 (the same) to 21 (black on white).

WCAG asks for **4.5:1 for text** (success criterion 1.4.3) and **3:1 for a mark** that identifies a control or its state (1.4.11). Every role colour is at least 3:1 on the canvas, on a tile, and inside a face's well. Phase violet is the closest, at 3.08:1 on a tile: enough for a jack, too little for text. So a role that is drawn as text takes a lighter **tint** when its own colour is under 4.5:1. Phase text is `#C3A6EA`, 6.45:1 on a tile.

## Difference: can you tell two apart

Two colours can each stand out from the background and still look alike side by side. For that we measure the distance between them in **CIE Lab**, a colour space built so that equal distances look roughly equally different (CIE 1976). The distance is called **ΔE**. About 2.3 is the smallest difference most people notice with the two colours touching. Cables cross, jacks sit in a row, and the eye has to name a colour at a glance, not compare two patches, so we ask for much more: every pair of role colours is at least **ΔE 14** apart.

## Colour vision

About one man in twelve and one woman in two hundred sees colour differently. The eye has three kinds of colour cone, for long (red), medium (green), and short (blue) wavelengths. Without one kind, two colours that differ only along that axis look the same:

| Vision | Missing cone | What runs together |
|---|---|---|
| Protanopia | Long | Reds with greens and browns; reds look darker |
| Deuteranopia | Medium | Reds with greens, the most common case |
| Tritanopia | Short | Blues with greens, yellows with pinks; rare |

We cannot ask every player to look at every colour, so we simulate. Machado, Oliveira, and Fernandes (2009) give, for each kind, a 3 × 3 matrix that maps a colour, in linear light, to how that viewer sees it. We take each pair of role colours, simulate both for each vision, and measure ΔE again. **Every pair stays at least ΔE 14 apart in normal vision and in all three simulations.** The closest is 15.5: assignment pink and focus blue, as a viewer with protanopia sees them.

Why simulate in linear light? The matrices describe what the cones absorb, which is light, not the sRGB numbers on screen. Applied to the sRGB numbers directly, they give the wrong answer for mid-tones.

## The second cue

Distance in colour is not enough. Some players see no colour at all, a screenshot may be printed in grey, and a dim stage washes colour out. So in the design every role has a **second cue** that is not colour (NFR-UX-03): each signal type has its own jack shape (a circle, a diamond, a pill, a square, and a ring with a hand), a lamp is filled or a ring, focus is a ring with a gap, and a warning has a word and an icon. Some of these are built and some are on their way: the jack shapes come with [#943](https://github.com/brylie/LoomDSP/issues/943), which draws the five shapes where today a port is a round or a square marker, and the warning's icon with [#944](https://github.com/brylie/LoomDSP/issues/944); a lamp's fill and ring, the focus ring, and the warning's word are drawn already.

The second cue matters most where two roles are close in lightness, because in grey only lightness is left. Modulation blue and pitch orange are about ΔE 100 apart in normal vision, as different as two hues get, but their lightness is almost the same: a luminance ratio of 1.01. So the visual system lists every pair of role colours under 1.5:1 with where the two meet and the shape or line that tells them apart there. With today's colours that is 27 of the 66 pairs.

## Measured, not checked by eye

These rules are tests over the style definition, not things to remember. The definition holds every colour once, by role name, and the floors are numbers of their own, so a restyle can change any colour but CI refuses one that brings two roles closer than ΔE 14 in any vision, drops a mark under 3:1, or brings a new pair under 1.5:1 without naming its cue. A light theme, when it comes, is a second set of values checked by the same tests.

## How other systems do it

Hardware modules have no cable colours: a cable is whatever colour was in the drawer, and players often use their own code, such as one colour for audio and another for control voltage. Software environments differ. Some colour a cable by what it carries, so the colour is the signal's; others let the player pick each cable's colour, so the colour is a note the player writes. LoomDSP takes the first way for the five signal types, and keeps a palette of user colours apart from the roles for the second (FR-CANVAS-07).

## Further reading

- W3C, [Web Content Accessibility Guidelines 2.2](https://www.w3.org/TR/WCAG22/): relative luminance, contrast ratio, success criteria 1.4.1, 1.4.3, and 1.4.11.
- G. M. Machado, M. M. Oliveira, and L. A. F. Fernandes, "A Physiologically-based Model for Simulation of Color Vision Deficiency", IEEE Transactions on Visualization and Computer Graphics 15(6), 2009.
- CIE, Colorimetry, 3rd edition (CIE 15:2004): CIE 1976 L\*a\*b\* and the colour difference ΔE\*ab.
