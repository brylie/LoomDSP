# ADR-0107: The canvas draws an image, for the fractal's set

- **Status:** Accepted
- **Date:** 2026-12-24
- **Refines:** [ADR-0053](0053-module-anatomy-and-face-archetypes.md) (module faces)
- **Specification:** [Living systems, Escape-Time Fractal](../design/living-systems.md#escape-time-fractal-mt-mod-12)

## Context

A module built on mathematics shows its system (Brylie, 2026-12-24). For Escape-Time Fractal that is the Mandelbrot set or a Julia set, with the point the player moves and the orbit that starts from it.

The canvas draws boxes, lines, arcs, and text. It has no way to draw a picture made of points. The set at 240 by 240 points is 57,600 values. Even runs of one colour, drawn as boxes, are thousands of shapes, and all moving faces share 4 ms of a frame at about 1 µs a shape.

## Options considered

1. **Shapes.** Nothing new. The set takes thousands of boxes at a useful size, more than a tile may cost, and it is coarse.
2. **A shader that works out the set for each pixel.** Sharp at every zoom. It costs the graphics card up to 256 steps for each pixel in every frame, the picture comes from other code than the sound, and a shader's 32-bit numbers run out near the module's highest zoom.
3. **An image, worked out on the processor and drawn in one rectangle.** The picture comes from the code the module plays. It is sent to the graphics card only when the view changes. The canvas gains one kind of thing to draw.

## Decision

Option 3 (Brylie, 2026-12-24, for the fractal alone).

- **One image to a face, inside its well.** It is drawn over the well and under every line, handle, and dot, and is cut to the well's corners as the well is.
- **It is worked out from `kudelma-dsp`,** by the code the module plays, so the picture and the sound cannot differ.
- **Never on the audio thread, and never in a frame.** The thread that prepares the displays works it out, a few rows at a time, so no meter waits for it. A coarse image comes first and the sharp one follows.
- **It is sent only when it changes.** A frame, a pan, or a zoom of the canvas with the same image sends nothing.
- **The colours are tokens.** The image holds one number for each point, and the style turns it into a colour, so no colour is written in the code that makes it.
- **It is not a way to show pictures.** No file, no photograph, and no other module uses it. A second use needs a decision of its own. *Why:* a canvas of pictures would lose the one look that lines and shapes give it, and a screen reader cannot read an image.

## Consequences

- The canvas gets one more pipeline and one texture for each fractal on screen. A lost graphics device drops them, and the next frame makes them again.
- An image is still while its view is still, so reduced motion needs no rule of its own for it.
- The spoken line says the set and where the point is, since the image itself says nothing to a screen reader.
- A view that lies wholly inside the set is the slowest to work out, since every point takes all its steps. Two known tests, for the main cardioid and for the disc beside it, answer most of those points at once.
- Memory: one byte for each point, 230,400 bytes for the sharp image of 480 by 480, which is sharp on a screen of double density.
