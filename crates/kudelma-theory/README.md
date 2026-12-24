# kudelma-theory

Music theory from [Kudelma](https://github.com/brylie/LoomDSP): tunings, scales, snapping a pitch to a scale, chords, and melody styles. There are no ports, no graph, and no real-time host, and the crate has no dependencies. Not published yet, and the API can change until it is.

A `Tuning` divides a period, usually the octave, into up to 64 pitch classes, each an offset in cents. A `Scale` is a root and the set of classes that are in. `snap::nearest` finds the note of a scale nearest a pitch, the lower one on a tie, and `snap::below` and `snap::above` give a note's neighbours in the scale. `chord::resolve` turns a root, a shape, and a voicing (octave, inversion, and spread) into a chord's pitches, highest first, with no allocation. `melody::weight` weighs a move from one pitch to the next by a style of melody (key profile, step size, and range, from published corpus statistics), over any tuning. `scala::parse` reads a Scala `.scl` file into a tuning, and refuses a file it cannot hold with the line that broke the rule. Tunings and scales are plain `Copy` values of fixed size, so a host builds them on its control thread and reads them on its audio thread without allocating.

Pitch uses Kudelma's units: 0.1 per octave of 1,200 cents, and class 0 of octave 0 at pitch 0.0, which is middle C in a 12-note tuning.

```rust
use kudelma_theory::scale::Scale;
use kudelma_theory::tuning::{BuiltIn, Tuning};

// C major in 12 equal divisions of the octave.
let tuning = BuiltIn::Equal12.tuning();
let major = Scale::new(0, 0b1010_1011_0101);

// The fifth step above the root is G, 700 cents up.
let (class, octave) = major.step(4, tuning.count()).unwrap();
assert_eq!((class, octave), (7, 0));
assert!((tuning.pitch_of(class, octave) - 700.0 / 12_000.0).abs() < 1e-7);

// The same scale in 19 equal divisions has the classes the bits name.
let nineteen = Tuning::equal(19, 1_200.0).unwrap();
assert_eq!(nineteen.count(), 19);

// 390 cents snaps to E, the nearest note of C major.
use kudelma_theory::snap::{self, Note};
let e = snap::nearest(&tuning, major, 390.0).unwrap();
assert_eq!(e, Note { class: 4, octave: 0 });
```
