# Looking at one module

How to see one module alone, so you can check that it looks finished before you ask for a review.

- **Kind:** developer guide.
- **Rules:** [One module at a time](../design/visual-system.md#one-module-at-a-time) in the visual system.

## Open it in the app

```sh
cargo run --release -p kudelma-app -- --module core.filter.multimode
cargo run --release -p kudelma-app -- --module core.filter.multimode --drive
```

The window holds the module as number 1, as large as it fits. With `--drive`, test signals run into each input, so the face, lights, and meters move. The sources are far from the module: press Home to see them. A driven view plays no sound.

Add `--fake-audio` to run the engine with no sound. Add `--test-modules` for a test module: a `test.` ID, or the Buffer Reader while it is one.

The same flags work with the still pictures:

```sh
cargo run --release -p kudelma-app -- --module core.filter.multimode --screenshot /tmp/svf.png --focus 1:cutoff --zoom 2
cargo run --release -p kudelma-app -- --module core.filter.multimode --drive --dump-ui --frames 48000
```

## Draw all its states

```sh
cargo run --release -p kudelma-app -- --module core.filter.multimode --module-sheet /tmp/svf.png
cargo run --release -p kudelma-app -- --module all --module-sheet /tmp/sheets
mise run module-sheets   # all of them, in target/module-sheets, with the commit in each header
```

One picture shows the module close up, at each level of detail, with the pointer or the keys on a part, the pointer in its picture, each face handle focused, pointed at, and dragged, at its extremes, in its own named cases, modulated, driven, and as three kinds of colour vision see it. A module's named cases are sets of values chosen together, such as a delay time held at its limit; add them in `crates/kudelma-app/src/module_sheet/cases.rs` ([visual system, One module at a time](../design/visual-system.md#one-module-at-a-time), rule 15). Add `--scale 1` for a smaller picture. A GPU is needed. Nothing compares these pictures: they are for your eyes.

## What to look for

- **Text:** no word is cut, touches another word, or leaves its box. Look at the minimum and maximum cells, and at the cells whose label names the widest text. A module with knobs alone has that text only in its focused cell.
- **Room:** no control, light, or face touches another part. Look at the close cell.
- **Values:** a handle, dot, or hand stays inside its face at both ends of its range.
- **Modes:** each choice shows the controls it needs, with no empty hole.
- **Modulation:** each range arc shows whole, and its dot sits on it.
- **Signals:** the driven cell shows what the module does. The same words and marks must still say so with reduced motion, with increased contrast (each tile drawn with its outline), and in each colour vision.
- **Focus:** you can tell at a glance which part has the keys.
- **Dragging:** in each dragged cell, the handle and its twin moved together, and no unrelated parameter changed. The face's picture may follow the edited parameter: when the Delay's Time moves, its stems and the Feedback handle move with it.

## What a picture cannot show

Check these by hand in the live view:

- **Keyboard:** Tab reaches the tile, Enter goes inside, and Tab walks its controls in reading order. Arrows change each one, and Escape leaves.
- **Screen reader:** each control and port has a clear name and value. **S** speaks the face. The sheet's header has the same line for the default values, or "Spoken: none" when the module has no face.
- **Motion:** faces and lights move smoothly, and calm down when you turn on Reduced motion in Preferences.

## Asking for a review of its look

A pull request that adds a module or changes how one looks gets a review of its look. The reviewer judges the module from its pictures, not only from its descriptor (the [ux-review skill](../../.agents/skills/ux-review/SKILL.md), "Review one module's look"). The reviewer's checkout may not be at your commit, so you draw the pictures:

```sh
.agents/skills/ux-review/scripts/module-pictures.sh OUT_DIR core.fx.reverb core.fx.delay
```

This draws the module's sheet, a driven window, and the sheet of a sibling to compare with. Pick the built module nearest in kind and layout as the sibling. Draw the pictures at the exact commit you ask to have reviewed, and look at them yourself first, as above. Then give the reviewer the folder. If a later commit changes the look, draw them again.
