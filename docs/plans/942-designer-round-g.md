# M2.5 designer questions, round G

The navigator compared the design board (the Design canvas, boards SvfTile, SvfSpec, Anatomy, Main, FaceSpec, Faces, Knob, Envelope, Phase, Arithmetic, JacksIcons, ColorRoles, Reference, Answers) with the Agreed specification on 2026-12-01. These are the places where a board draws something the spec does not say, or says differently. Each has the navigator's recommendation. Please answer by number; "as recommended" is a fine answer.

**Answered 2026-12-01:** the answers are in `docs/plans/942.md`, section 3, "Round G answers".

Rounds D, E, and F are in `docs/plans/942.md`, section 3. Issues #942, #943, #948, and #944 are built. These questions block #945 (G1 to G7), #946 (G8 to G17), and #947 (G18 to G26).

## #945: the tile's anatomy

**G1. Are SvfSpec's sizes literal at 100%?**
- SvfSpec says its tile is drawn at 100%: text 11 px, rows 26 px, jack 12 px. At that scale the SVF tile is 230 px wide, its header 36 px high, a knob 40 px across (track radius 15, stroke 3; depth arc radius 18.5; body radius 10), and its corners are 10 px.
- The spec says tiles grow by about 11/9 so text meets the 11 px floor. That gives a header of about 27 px and a knob of about 28 px.
- So the board's tile is larger than the 11/9 growth, by about a third for knobs and header.
- **Question:** are the board's header, knob, radius, and spacing the M2.5 targets, or does everything except text, rows, and jacks keep today's proportions grown by 11/9?
- *Navigator's recommendation:* take the board's header height (36), corner radius (10), and port label metrics, which cost little room. Grow the knob by 11/9 (about 28 px), not to 40, so a patch stays compact (principle 9). Say so if the 40 px knob matters.

**G2. A tile at the header-and-jacks step.** SvfTile draws the tile closed up to its header, its port rows, and an 8 px strip, with no face or knobs.
- *Recommendation:* the tile keeps its full bounds and draws them empty, so nothing moves or overlaps when the player zooms, and hit-testing stays the same. If you want it to close up, say how its neighbours keep their places.

**G3. The family word in the header.** The boards differ:
- SvfTile: "FILTER · POLY", in capitals with 0.04 em spacing, 11 px weight 500, `#9AA3AE`, right-aligned.
- Anatomy and Main: "Filter", "Source", "Envelope".
- Phase: "Time"; Arithmetic: "Logic and math".
- The spec says the family name ("Filters and effects").

Which word, which case, what separates it from a badge, and what happens when the name, the word, and a badge do not fit (for example "Phase Wrap and Fold", "Level and routing", "POLY")?
- *Recommendation:* the family's short word (one per family, which you name), in `SMALL` sentence case, right-aligned, `text_dim`, " · " before a badge. When space runs short, the word goes first and the name is cut last. The accessible name keeps the full family name.

**G4. A hover mark on the header (the drag handle).** Main darkens the header to `#22262C` under the pointer. The spec has none.
- *Recommendation:* no hover mark, since the pointer is already there and the header is not a button. Or a 1.5 px `control_edge` outline, as a port row has, if you want one.

**G5. Where a port label starts.**
- The boards start it 14 px (SvfTile) or 12 px (Anatomy) from the tile's edge, at rest 11 px, weight 500, `#C5CBD3`.
- The spec's row-mark box starts 2 px past the jack's activity ring. For a square jack that puts the focus ring's inner edge at 15.3 px, so a 14 px label would cross it.
- *Recommendation:* the label starts 2 px inside the focus ring's inner edge for each shape, worked out from the same formula. Its resting colour is `#C5CBD3`, weight 500.

**G6. Row mark corners and the hover outline's inset.** JacksIcons draws the focus ring with radius 3, the hover outline with radius 2, and hover alone 5.5 px in. The spec puts hover alone on the 2 px box, with corners "the row's less 2".
- *Recommendation:* focus radius 3, hover radius 2. Hover alone stays on the spec's 2 px box, so the two marks share one box and hover never looks like a thinner focus. Say if the 5.5 px inset was deliberate.

**G7. The tile's shadow.** Main and SvfTile have `0 8px 20px rgba(0,0,0,.35)`. The spec says only that it adds depth.
- *Recommendation:* take it as a token.

## #946: the face's foundation and the response curve

**G8. Readouts under the face.** The SVF face shows "1.2 kHz" on the left and "Q 0.40" on the right, 11 px `#A3ABB5`. Anatomy adds "+0.1 = ×2". The spec lists no readouts on the face, and the knob below says "Resonance", not "Q".
- *Recommendation:* in M2.5, show readouts only where a face's handle sets a value, using the parameter's label ("Resonance 0.40"), so the words match the knob.

**G9. The cutoff line.** An orange dashed vertical line (1.5 px, dash 3 3) runs the face's height through the handle.
- *Recommendation:* keep it, since orange means "you can edit this" and the line shows where the handle's value is. Its tokens: 1.5 px, dash 3 3.

**G10. The handle.**
- A filled orange circle, 10 px across, with no edge. The spec says only "a round mark", and its press margin depends on the size.
- *Recommendation:* 10 px, with the grey handle edge (`#9AA0AD`, 1.5 px) that every handle has since #948, so it reads on the well and on the curve.

**G11. The band's opacity.** The pink band is at 22% (20% on Anatomy).
- *Recommendation:* 22%.

**G12. The grid.**
- The board draws three lines at quarter widths in `#2F3239` (1.2:1 on the well). The spec says an octave grid, about 10 lines.
- *Recommendation:* an octave grid, as decoration (no contrast floor), at the board's colour.
- Or: three lines, if the octave grid is too busy at the face's size.

**G13. The curve's stroke.**
- *Recommendation:* 2 px, and 3 px while the face has the focus, as the board draws it.

**G14. Where the response is named.** The board names it at the curve's end ("Lowpass", as E15 said). F7 and the spec say "at its pass band".
- *Recommendation:* F7 stands (at the pass band), since a highpass's pass band is on the right and a bandpass's in the middle.

**G15. The white for "now".** Faces draw the current value in `#EEF0F2`, close to the text colour, not the selection white (`#F4F6F8`).
- *Recommendation:* a `faces.now` token, `#EEF0F2`. #947 uses it too.

**G16. The well.**
- Radius 6, padding 6, margin 2 10 0, drawing area 198 × 62 on SvfTile; 8 and 8 on Phase and Arithmetic.
- *Recommendation:* radius 6, padding 6 (SvfTile is the newer board).

**G17. Numbers on the decimal point.**
- The boards use a monospaced face, and Q12 asked that numbers line up on the decimal point.
- *Recommendation:* tabular figures in the system font where the font has them, with no monospaced face. Numbers are not aligned on the point in M2.5.

## #947: the number line and the phase ring

**G18. The two rings' colours.**
- Several of the board's colours are under the 3:1 floor for marks on the well:
  - the input arc `#56407A` is 1.76:1;
  - the input hand `#6E4D9C` is 2.34:1;
  - the track `#3A2F4F` is 1.24:1.
- The output arc is `#9154F2`, 8 px with round caps, and the output hand is white, 2.5 px. The rings have radius 64 and 44, strokes 6 and 8, in a 150 px box.
- *Recommendation:* the input ring is the Phase tint (`#C3A6EA`) at a thinner stroke, 4 px, and the output ring full Phase violet at 8 px. They differ by width and lightness. The track is decoration.

**G19. The hand's colour.** It is white on the two-ring faces and Phase Trigger, and violet on Euclidean Rhythm.
- *Recommendation:* white everywhere, as "now".

**G20. Phase Trigger.**
- The fire mark at the wrap is Gate yellow, 4 px, though the board's note says white. A lamp of radius 16 sits in the ring's centre, off at `#2A2F36`.
- *Recommendation:* the fire mark in Gate yellow (the trigger is a gate signal). The lamp takes `light_on` and `light_off` like every light.

**G21. Euclidean Rhythm's steps.**
- Dots are 12 px and the current step 16 px, white with a violet edge. Hits are Gate yellow. Rests have a `#4A515B` edge, about 1.9:1.
- *Recommendation:* hits filled Gate yellow; rests hollow with a `text_dim` edge (3:1 or better); the current step larger and white.

**G22. Phase Wrap and Fold.**
- The board draws a number line from −2 to 4 with a 0 to 1 zone at 18%, and a two-bar trace. The spec says one ring.
- *Question:* which?
- *Recommendation:* the number line, as drawn, since wrap and fold act on values outside 0 to 1, which a ring cannot show.

**G23. The number line's range.**
- The board's axis is fixed at −2 to 2, clamps with ">99", is drawn in `#3A4048` at 2 px, and has 11 px tick labels.
- *Question:* what is the rule for the range: the port's declared range, the values seen, or a fixed one?
- *Recommendation:* the input port's declared range, widened to include 0. Values outside it are clamped to the end with an arrow.

**G24. Telling A from B.**
- A is Modulation blue, a solid 3 px arrow. B is a tint (`#B4C0FF`), dashed. On Subtract, B is `#EC7A7A`, close to the warning red. The offset arrow is grey, while the spec makes Add's offset an orange handle.
- *Recommendation:*
  - A is solid in its signal colour and B is dashed in its signal colour's tint, so they differ by line, not hue.
  - No red, since red means a warning.
  - The offset is an orange handle wherever a player can drag it.

**G25. Divide and Clamp.**
- The board draws both as time traces. The spec gives Divide a number line with a line at zero, and Clamp brackets.
- *Question:* please draw both as number lines, or say traces are right.

**G26. Scale and Convert.** The board draws two rulers, input above and output below (pitch above, Hz below). The spec assumes one line.
- *Recommendation:* two rulers, as drawn, since the face shows a mapping from one unit to another.

## Built issues, for the record

**G27. The inspector's title.** SvfSpec shows the family icon (16 px) and "Filters and effects" in the inspector's title. The spec does not list the inspector among the icon's places, and the inspector's layout is #457.
- *Recommendation:* add it in M2.5, as one more place for the icon, since it costs one element.

**G28. The warning triangle's size.** The board draws it at 16 px beside 13 px text. The spec and the build use 12 px beside 11 px text.
- *Recommendation:* keep 12 px, which matches the status bar's text.

**G29. A module-level warning card.** SvfSpec shows a card with a 1.5 px red border, radius 8, and the words "In is not patched, so every output is silent". The spec has only a refused field's warning.
- *Question:* is this wanted in M2.5? If so, which states raise it?
- *Recommendation:* not in M2.5. It needs rules for which states count, and that is a feature of its own.

For the designer's information, both already settled:
- Fine adjustment is Shift for 10 times finer (ADR-0055), not 5.
- The inspector's "Reference card" and "Larger view" buttons are out of M2.5 scope.
