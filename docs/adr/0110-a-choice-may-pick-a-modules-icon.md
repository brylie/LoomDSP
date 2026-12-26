# ADR-0110: A choice may pick a module's icon

- **Status:** Accepted
- **Date:** 2026-12-25
- **Related requirements:** FR-SHARE-09 (a picture of each library patch), NFR-UX-03 (colour is never the only cue)
- **Related decisions:** [ADR-0103](0103-one-oscillator-with-a-shape-list.md) (one Oscillator with a Shape list)
- **Specification:** [Visual system, Module icons](../design/visual-system.md#module-icons), [Zoom to icons](../design/zoom-to-icons.md)
- **Refines:** [ADR-0088](0088-each-module-has-an-icon-in-a-file-of-its-own.md), point 1: one icon for each module becomes one for each module, or one for each choice where the choice changes what the module does in a patch. And point 2: tile headers keep the family icon, except on such a module. Everything else in it still holds. The same exception holds for [ADR-0052](0052-signal-colour-and-shape.md), where a header shows an icon for its family.
- **Decided by:** Brylie, 2026-12-25, for the Oscillator's shapes.

## Context

Sine, Triangle, Saw, and Pulse were four modules with four icons. ADR-0103 made them one Oscillator, which has one icon. So icons view and the pictures of library patches say less than before: a patch with a sine that modulates and a saw that is filtered shows two equal squares. A sine means something different in a patch from a saw.

## Options considered

1. **Keep one icon.** Nothing to build, but the picture hides the main fact about an oscillator.
2. **Draw the wave from the module's face.** It would show Width too. But a face is made for a tile, and at 32 px a pulse of any width must still read as a pulse.
3. **One icon for each choice of one parameter.** The four drawings exist already, and each is known by its shape.

How a module says which parameter picks its icon:

- **A. A field in the descriptor.** The engine would then know of icons, which ADR-0088 rules out.
- **B. The file's name.** `core.osc.oscillator.shape-saw.svg` says the module, the parameter, and the choice. The folder still needs no list.

## Decision

Options 3 and B.

1. **A module may have one icon for each choice of one parameter,** where the choice changes what the module does in a patch. The Oscillator is the first, with one for each Shape.
2. **The icon follows the choice that is set,** and not modulation of it. The picture shows how the patch is built, and an icon that flickers can not be read.
3. **The plain icon stays,** for a place that has no patch to read.
4. **Where a picture of a patch shows a choice, the words say it too,** in brackets after the name, as "Oscillator (Saw)": in the hover text, to a screen reader, and in the description of a library picture. The name under the icon stays the module's name. While modulation holds another choice, the hover text and a screen reader say both, as "Oscillator (Saw, now Sine)".
5. **The tile shows the choice's icon too.** Its header has it in place of the family icon, and so has the inspector's title. The list that sets the choice has each one's icon before its word. Every other header keeps its family icon, and every other list has words alone. The words stay, so a screen reader hears no more than before.
6. **A test fails for a choice with no icon,** and for a file that names no choice.

## Consequences

- **Such a header does not show its family by an icon.** The hover text and a screen reader still name it.
- **A new choice in such a list needs a drawing** before it merges.
- **A renamed parameter or choice renames its files.** The test says so when someone forgets.
- **A new choice does not work out icons view again.** Only the icon is swapped.
- **Not every list gets icons.** A filter's type or an envelope's curve needs a decision of its own.
