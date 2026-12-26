# Patch Library Specification

A growing set of patches, kept in this repository and published on the project site, that players browse on the web and in the app, open, and save as their own. Each patch has a picture of how it is wired and credit to the people the idea came from.

- **Kind:** living specification.
- **Status:** Agreed 2026-12-14 (Brylie). M3.5.
- **Decision behind it:** [ADR-0084](../adr/0084-the-patch-library-is-served-as-static-files-from-the-project-site.md) (where the library lives and how it is read), [ADR-0085](../adr/0085-a-patch-credits-where-its-idea-came-from-never-as-author.md) (credit for where an idea came from), [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md) (an icon for each module), [ADR-0110](../adr/0110-a-choice-may-pick-a-modules-icon.md) (an icon for each choice).
- **Use case and requirements:** UC7, UC9, FR-SHARE-02, FR-SHARE-04, FR-SHARE-07, FR-SHARE-08, FR-SHARE-09.
- **Background:** [Licences for shared patches](../learn/patch-licences.md).
- **Prior art:** package registries publish a small static index that clients download and search locally, and fetch each package's details only when asked. Academic citation separates who wrote a work from whose work it builds on. We use both ideas in our own words. The picture's layout follows the steps of layered graph drawing (Sugiyama and others, 1981). The site is built with [Astro](https://astro.build) (MIT).
- **Issues:** [#240](https://github.com/brylie/LoomDSP/issues/240) (learning library), [#247](https://github.com/brylie/LoomDSP/issues/247) (library filters).
- **Code:** the library patches are in `patch-library/patches`; `library_patches_carry_the_library_metadata` in `crates/kudelma-patch/src/tests.rs` checks their metadata. The credit field, its sentence, and the link check are in `crates/kudelma-patch/src/metadata.rs` (`Credit`), tested in `metadata/tests.rs`. Patch info's cards are `crates/kudelma-app/src/patch_info/credits.rs`. `kudelma library build` is `crates/kudelma-cli/src/library.rs`, tested in `library/tests.rs`. The picture is the crate `crates/kudelma-picture`, which `kudelma picture` (`crates/kudelma-cli/src/picture.rs`) and the library build use. The site is the Astro project in `site/` (`site/README.md`), built and deployed by `.github/workflows/pages.yml`. The rest is not built yet.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"I watched a tutorial about a self-playing patch and want to try the idea in Kudelma. In the app I open the patch library, search for *drone*, and see a picture of how a patch is wired and whose tutorial inspired it. I open it, play it, and save my own copy."

And for the project: "We build a patch after a tutorial, to test that Kudelma can do what that patch maker does. The patch joins the library the day it merges, with credit to the person whose idea it was, and without saying they made it."

## Terms

- **Patch library:** the `patch-library/` folder of this repository, and its published copy on the project site. The app calls it the patch library. *Why the longer name:* in the app, "library" already means the player's own folder of patches and sub-patches (`Kudelma/Library`, "Your library" in the [module browser](module-browser.md)), and `crates/kudelma-app/library/` holds the built-in sub-patches.
- **Library patch:** a patch file in `patch-library/patches/`.
- **Credit:** an entry in a patch's `credit_to` list. It names a real person or group the idea came from, and where it came from. It is not authorship.
- **Index:** one small file that lists every library patch with just enough to search and filter it.
- **Detail file:** one file per library patch, with everything else the browser shows about it.
- **Picture:** a small map of a patch: each module as a square with its icon and its name, and the cables between them, with no controls.

The player's own folder of patches is "your patches" in this spec, as in [patch metadata](patch-metadata.md#your-patches-browser).

## Behaviour

### In the repository

```text
patch-library/
  patches/
    fm-feedback.ron
    drifting-drone.ron
    ...
```

A library patch is a normal patch file. Its metadata follows these rules:

- `name`, `description`, `tags`, and `license` are filled in. The licence is `CC0-1.0`, as the examples have today (ADR-0023).
- `authors` is `["Kudelma contributors"]`.
- `credit_to` is filled in when the idea came from someone's published work, and left out otherwise.

The library's patches are in `patch-library/patches`. `examples/dev` holds test fixtures, not library patches.

### What is left out

A library patch uses no module and no choice that is [held back](panels.md#choices-held-back), and modulates no choice that could reach one. *Why:* a player who opens a patch and likes a sound looks for it in the lists, and must find it there.

`examples/held` keeps the patches that do. They are not in the index, on the site, or in the app. The tests load each one and compare it with its reference recording, as they do the library's: they show that a player's own patch with such an instrument still plays the same. When an instrument is offered again, its patches go back to the library.

### The credit field

A new field of `Metadata`, next to `authors`. It is a list, left out of the file when empty, as the other metadata fields are:

```ron
metadata: Metadata(
    name: "Drifting drone",
    description: "Three slow oscillators that tune each other, so the chord never settles.",
    authors: ["Kudelma contributors"],
    credit_to: [
        Credit(
            name: "Ada Example",
            work: "Patches that tune themselves",
            url: "https://video.example/watch/abc123",
        ),
    ],
    tags: ["drone", "generative"],
    license: "CC0-1.0",
),
```

| Field | Meaning |
|---|---|
| `name` | The person or group, as they publish under it. Required. |
| `work` | The title of the published work the idea came from, as its maker titled it. Optional. |
| `url` | A link to that work, on a channel its maker runs. Optional. |

The credit is in the patch itself, so it survives when the file travels. It is plain credit for an idea: nobody is asked or told first, since a Kudelma patch is a new work built with its own modules, not a copy of theirs.

Wherever a credit is shown, it reads the same way:

> Idea from *Patches that tune themselves* by Ada Example. Ada Example did not make this patch and does not endorse Kudelma.

With no `work`, the first sentence reads "Idea from Ada Example." and the second stays. With a `url`, the work's title (or the name, when there is no title) is the link. The app shows the link's address as text until it can open `http` and `https` pages. Patch info shows the credits under the authors, under the heading **Credit to**, one card per credit, and edits them there ([patch metadata](patch-metadata.md#credit-to)).

### The play flags

Two fields of `Metadata` say whether the site plays a patch. Both are yes or no, and left out of the file when no:

| Field | Meaning |
|---|---|
| `self_playing` | The patch makes sound with nobody playing it. |
| `featured` | The site plays this patch in the page. Only a self-playing patch is featured. |

Both are set by hand. Nothing in CI listens to a patch. *Why:* the library's patches are made and reviewed by people who hear them, and rendering each one would slow every build. Whoever features a patch listens to it on the site first, for glitches and for how hard the browser works. The maintainer approves it by merging the pull request.

Only the site reads `featured`, and only from the library's own files, so a player's copy that still carries it does nothing.

### Two levels: the index and the detail files

The library is read in two steps, so a search never downloads the whole library:

1. **The index** is one small file with a row per patch: enough to list, search, and filter every patch. A library of 100 patches fits in a few kilobytes.
2. **A detail file** per patch holds the rest: the description, the full credits with their links, the modules it uses, its size and hash, and the path to its picture. It is fetched only when one patch is looked at or opened.

The patch file and the picture are separate files, fetched only when needed.

`index.json`:

```json
{
  "format": 1,
  "built": "2026-12-14T10:00:00Z",
  "patches": [
    {
      "stem": "drifting-drone",
      "name": "Drifting drone",
      "tags": ["drone", "generative"],
      "authors": ["Kudelma contributors"],
      "credit_to": ["Ada Example"],
      "license": "CC0-1.0"
    }
  ]
}
```

`credit_to` holds the credited names only, for search. It is kept apart from `authors`, never merged into it (ADR-0085). The index has no categories of its own: tags are the patch's categories, as in [patch metadata](patch-metadata.md).

`details/drifting-drone.json`:

```json
{
  "format": 1,
  "stem": "drifting-drone",
  "name": "Drifting drone",
  "description": "Three slow oscillators that tune each other, so the chord never settles.",
  "authors": ["Kudelma contributors"],
  "credit_to": [{"name": "Ada Example", "work": "Patches that tune themselves", "url": "https://video.example/watch/abc123", "sentence": "Idea from Patches that tune themselves by Ada Example. Ada Example did not make this patch and does not endorse Kudelma."}],
  "tags": ["drone", "generative"],
  "license": "CC0-1.0",
  "license_terms": {"summary": "…", "url": "https://creativecommons.org/publicdomain/zero/1.0/", "lets_me_change": true, "allows_commercial_use": true},
  "self_playing": true,
  "featured": true,
  "modules": ["core.io.audio-out@1", "core.osc.oscillator@1"],
  "file": "../patches/drifting-drone.ron",
  "bytes": 2310,
  "sha256": "…",
  "picture": "../pictures/drifting-drone.svg",
  "picture_description": "6 modules. MIDI Note to Add to Oscillator (Sine) to Amplifier to Audio Out. Oscillator (Sine) feeds back to Add through Depth and Offset."
}
```

`picture_description` says in words what the picture shows ([The picture](#the-picture)). Each credit carries its `sentence` (rule 3), so the site shows the same words as the app. `license_terms` gives the licence's line in plain words, its page, and its answers to the two licence filters, by [rule 9 of patch metadata](patch-metadata.md#rules). `kudelma` writes them, so the site filters as the app does without reading licence expressions itself.

A detail file stands on its own: with it alone, a patch can be checked and opened, without the index. Paths are relative to the file that names them, so the library can move to another host unchanged.

### The published site

The site is built with Astro. GitHub Pages serves it under the repository's name, so the paths below start at the site's base, `/Kudelma/`. The Pages workflow first runs `kudelma library build patch-library/patches -o <dir> --built <time>`, which writes the data files below and checks the library (rules 1 and 11). Astro then reads the index and the detail files and writes the pages.

`kudelma library build` stops, naming the file, when:

- a file name is not lower-case letters and digits joined by single hyphens, or is `creators`, `details`, `index`, `patches`, or `pictures`, which the site uses for its own paths;
- a file is not a patch, does not load, or uses a module this build does not have;
- a patch uses audio files, at its top level or in a sub-patch, since a download is the patch file alone;
- a patch has no name, description, tag, or licence (a blank tag does not count);
- a credit has no name, or a link that is not an `http` or `https` address.

The same folder always gives the same files: patches are sorted by file name, JSON keys are sorted, and `--built` gives the build time (the commit's time in the workflow; now, when left out). The index is written compact, since every opening of the browser downloads it; detail files are written pretty. Building again into the same folder deletes the files of patches that the earlier index lists and the new one does not, and no others.

| Path | What it holds | Written by |
|---|---|---|
| `/library/index.json` | The index. | `kudelma` |
| `/library/details/<stem>.json` | Each patch's detail file. | `kudelma` |
| `/library/patches/<stem>.ron` | Each patch file, unchanged. | `kudelma` |
| `/library/pictures/<stem>.svg` | Each patch's picture. | `kudelma` |
| `/library/<stem>/` | A page for each patch: its name, picture, description, tags, licence, the modules it uses, its credits, and a download link. A featured patch has a [Play button](web-player.md#in-the-library). | Astro |
| `/library/` | A page listing every patch, with its picture, name, description, tags, licence and credits, and the same search and filters as the app's library browser. The filters are folded away, and their heading says how many are on. Featured patches come first, each with its Play button. | Astro |

Module names on a patch page link to [module help](help-pages.md#help-on-the-website). The rest of the site is in the same Astro project, so the site has one build. The front page plays featured patches with the [web player](web-player.md). Their names and descriptions come from the detail files. The site's pages show credits with the sentence above.

### The picture

`kudelma picture <patch> -o <file.svg>` draws the top level of a patch as a small map: each module is a square with its icon, under its name, and each cable is a line from square to square. It draws no knobs, jacks, or faces. A sub-patch is one square.

The picture has a layout of its own. It does not use the places and sizes the modules have on the canvas, and it never changes them. *Why:* a tile on the canvas is as large as its controls need. With the controls gone that room is empty, and the names are too small to read.

#### Squares, names, and lines

Every size and colour here is a style token, in a group of its own, `picture`. The sizes are the first values, and the designer may change them. The icon is twice its 16-unit grid, so its lines fall on whole pixels.

| Part | Token | First value |
|---|---|---|
| A square's side | `picture.square` | 52 px |
| Its corner radius | `picture.radius` | 8 px |
| The icon's side | `picture.icon` | 32 px |
| The icon's stroke | `picture.icon_stroke` | 2.4 px |
| The gap between two columns, and the least it may be | `picture.column_gap`, `picture.least_column_gap` | 40 px, 22 px |
| From the top of one square to the next below it | `picture.row` | 96 px |
| The space between two lanes | `picture.lane` | 24 px |
| The least space between a lane and a square, or the name above it | `picture.clear` | 10 px |
| The edge round the whole map | `picture.margin` | 20 px |
| A mono and a stereo line | `picture.line`, `picture.stereo_line` | 1.75 px, 2.75 px |

- **Squares** all have the same size. The icon is the [module's own](visual-system.md#module-icons), an Oscillator's is the one of the Shape that is set, and a sub-patch has the sub-patch icon. A slot shows the icon of the module in it. An empty slot is a dashed outline with no icon. A module this build does not know has a question mark.
- **Names** are above the square and centred on it, at 11 px. A name wraps at its spaces, and after a hyphen, to two lines, each as wide as the square and one column gap, less 4 px so that two names never touch. What does not fit is cut with "…". The number that tells two modules of one type apart is left out: "Amplifier 28" is drawn as "Amplifier". *Why:* the picture is for how the signal flows, and what kind of module each one is. The number is the module's ID in the patch, not a count, so it looks random to a reader (Brylie, 2026-12-17). The whole name, with its number, and with the shape of an Oscillator in brackets, "Oscillator 3 (Saw)", is the title of the square, and it is in the description in words, which needs it to say which of two modules it means. No name is left out. *Why 22 px for the least gap:* it is the smallest at which the name of every module fits whole on two lines. A name the player gives can still be too long. Widths come from the table measured from the interface font, so that the picture is the same on every machine and a name that fits by the table fits when drawn.
- **Lines** run from the middle of the source's right edge to the middle of the target's left edge, so the direction shows. Each is one calm curve, like a cable that lies on the floor: level where it leaves and where it arrives, with no corners, and straight only when the two are side by side. It has at most one point between its ends, and goes smoothly through it, as an S does (Brylie, 2026-12-16). *Why:* the picture is for how the sound flows, and the eye follows a smooth curve more easily than one with many turns. There is one line per pair of modules, coloured by signal type and thicker for stereo.
- **Modulation** is a dashed line from source to target, and modulation that is off is a dotted line, as on the [map](canvas-accessibility.md#8-the-map). *Why:* without it, a module that only modulates looks connected to nothing.
- **Lines keep off the squares,** and off the names where they can. Where one point between the ends cannot clear everything, the line stays smooth and passes behind something. It passes behind a name first, and behind a square only in a very large patch. Names have an edge in the background colour, so they still read. *Why:* a line that goes in at one side of a square and comes out at the other looks connected to it, but a line with many turns is harder to follow than one that passes behind a name.
- **The background** is the canvas's own dark colour, on a light page too. It reaches every edge, with no border and no round corners. *Why:* the signal colours are chosen for a dark canvas, and several are hard to see on white. With no border, a page can show the picture in a larger box of the same colour and no line shows where the picture ends.
- **On the site,** the picture is in the middle of its box. In the list, the box fills the top of the card from edge to edge, and the whole picture is scaled to fit in it. The list and front page use the same cards. Play sits at the lower left of the map and the live waveform appears beside it during playback. A patch without live playback shows “Desktop patch” in the same place. Both the name and the picture open the patch page.

#### Layout

1. **Columns run from left to right.** A module goes one column right of its furthest-right source. Cables and modulation both count.
2. **A loop is opened where the signal enters it,** as in [automatic placement](auto-placement.md#rules), rule 2. When a loop can be opened at a modulation or at a cable, it is opened at the modulation. The line that closes the loop is its return line. *Why:* the cables are the main path, so they read forwards wherever they can.
3. **A module with no inputs goes one column left of the first module it feeds.** *Why:* an LFO then sits beside what it moves, and not far away at the left edge.
4. **Audio Out is in the last column,** and so is a Sub-patch Output.
5. **A line that passes a column has a lane there:** a place of its own in the column's order, as a square has. *Why:* the lanes keep room free for the lines of rule 9.
6. **Each column is ordered to reduce crossings.** The order starts from the modules' IDs. A fixed number of passes, left to right and then right to left, puts each square and lane at the average height of what it joins. The order with the fewest crossings is kept, and the first of those on a tie.
7. **Heights follow the main path.** In the order of rule 6, each square and lane moves as near as it can to the middle of what it joins, so a chain is a straight line. Two squares are never closer than one row, and a lane clears the squares and names above and below it by `picture.clear`. Every column and every row is on a whole pixel, so edges are sharp.
8. **A return line turns back as tightly as it can.** It is one loop, close under the squares it joins, at the first height that is clear, with round ends. The shortest is nearest the squares, and two that overlap are at least 7 px apart. Where no such loop is clear, it follows rule 9, with its middle point under both squares. A module that feeds itself has a small loop under its own square, and the other return lines keep off it.
9. **A line bends as little as it can.**
   1. A plain curve, with the same handle at both ends, comes first. It is used when it stays 3 px away from every other square and name.
   2. Otherwise the curve may have longer or shorter handles at its ends.
   3. Otherwise it goes through one point in the middle, with a handle on each side of it, so it has no corner there. There is never a second point. A middle point is used only when it makes the line clearly better.
   4. Of all the lines tried, the best is the one that bends least, is shortest, stays nearest the heights of its ends, and hides and crosses least. A sharp bend counts far more than a gentle one that turns as much. A square it passes behind counts far more than a name.
10. **Modules with no lines go in a row at the bottom,** by ID, from the left. The row wraps at the picture's width. *Why:* they set something for the whole patch, such as its scale, so they belong to no place in the path.
11. **Ties go by module ID.** *Why:* with the fixed number of passes, the same patch then always gives the same picture.

#### Wide patches

The site's column of text is 928 px wide. A picture uses the normal column gap when it fits. When it does not, every column gap shrinks by the same amount, as little as is needed and never under the least gap. A patch too wide even then gives a wider picture, which scrolls sideways. Nothing is scaled down, folded into rows, or joined together.

*Why:* closer columns still read well, and a smaller scale does not, since the names are at their least size already. Folding the columns into rows, as text wraps, would cut the one direction the picture has. Joining a run of equal modules into one square would hide modules. Of the 63 library patches, 59 fit at the normal gap, and `drifting-bed` and `lorenz-pad` fit with a smaller one. The other two scroll: `listening-voices` at 1,076 px, and `polysynth-large`, a benchmark of 97 modules in 31 columns, at 2,334 px. No name is cut in any of them.

#### The file and its words

The same patch always gives the same bytes.

The SVG carries a title (the patch name) and a description in words, from the patch's structure: "6 modules. MIDI Note to Add to Oscillator (Sine) to Amplifier to Audio Out. Oscillator (Sine) feeds back to Add through Depth and Offset." A loop is said from the module where it starts, so "through" never names the module that feeds back or the one it goes back to: "Osc to Mixer. Mixer feeds back to itself through Filter and Delay."

On the site, the picture has a short text alternative, "How the modules of Drifting drone are connected", and the description is in words on the page under it, folded away, one sentence per line, when it is long. A line says that dashed lines are modulation, when there are any. *Why:* a screen reader does not read the description inside an SVG that a page shows as an image. A picture wider than the page scrolls sideways in its own box, which takes the keyboard focus and has a name, and is never squeezed.

The app draws the same picture itself from the patch file, with the same layout code, so it needs no SVG reader. Its pane is narrow and does not scroll, so there the whole picture is scaled down to fit. The names show only when the picture fits with no scaling, as they are never under 11 px. Otherwise all of them are left out, and the icons say what each module is. The description in words has every name.

### In the app

File > Browse patch library opens the library browser. It looks and works like [your patches browser](patch-metadata.md#your-patches-browser): the same search field, filters, keys, and screen reader roles, with the dialog named "Patch library". The app never writes to the library: it browses, opens, and saves to the player's own folders.

- **Loading:** opening the browser downloads the index, off the UI thread. The status line says "Reading the patch library" until it arrives. Rows show the name, tags, licence, and the credited names.
- **Search** matches the name, tags, and credited names, ignoring case. It does not match the description, which is not in the index. The author, tag, and licence filters work as in your patches browser.
- **The highlighted patch** has a detail area beside the list: its description, its credits as above, the modules it uses, and its picture. The app fetches the detail file and then the patch file for the picture when a row has stayed highlighted for a moment (about 300 ms), so moving through the list with the keys does not fetch every row. Until they arrive the area says "Loading". A screen reader reads the detail area as the highlighted row's description.
- **A patch this app cannot open** (its detail file names a module this build does not have) shows "Needs a newer Kudelma" and the missing modules in the detail area, and Open does nothing but say so. The row itself cannot show this, since the index does not list modules.
- **Opening a patch** (Enter or a double-click) downloads the patch file if it is not already here, checks its hash against the detail file, and opens it as Open does, asking first about unsaved changes. It opens as a new, unsaved patch with no file, named "<name> (library)" in the title, so Save asks where to keep it, starting in the library folder of your patches.
- **No network:** the browser shows the last index it cached, and says when it was read. A patch whose files are cached shows and opens from the cache. A patch not yet downloaded shows "Not downloaded" and does not open. With no cache at all, the browser says "The patch library could not be reached" and offers **Try again**.
- **The library address** is a preference, **Patch library address**, in [preferences](preferences.md). By default it is the project site's `/library/`. It may name another `https://` address, so a fork or a school can host its own copy, or a folder on this computer, which tests and library authors use. The browser reads `index.json` from there, and the paths in the files from there on. A changed address starts a new cache.
- **The cache** is kept in the app's cache folder. It holds the index, and the detail, patch, and picture files of each patch the player has looked at. A new index replaces the old one; a detail or patch file is downloaded again when the index's build time is newer than the cached copy's.

## Rules

1. **The library is tested with the code.** CI loads every library patch and fails when one does not load or uses a module the build lacks. *Why:* a module rename in the alpha must not break the library unseen.
2. **Authors are who made the Kudelma patch.** A person the idea came from is never listed in `authors` for a patch they did not make. *Why:* listing them would say they made it, which is false (ADR-0085).
3. **Every credit says the person did not make the patch and does not endorse Kudelma.** The same sentence everywhere the site and the app show it. *Why:* a credit must never read as authorship or endorsement.
4. **A credit links only to the work, and copies nothing of it but the title.** No photos, logos, artwork, video stills, or text from their work, and the description is in our own words. *Why:* credit points to their work; it does not copy it (ADR-0018).
5. **Role-played reviews stay internal.** A review written in the voice of a real person is a working note. It is never published or quoted as their opinion. *Why:* putting words in a real person's mouth misleads readers and can harm them.
6. **A person who asks not to be named is removed in one change**, from every credit. *Why:* credit is for their benefit; they decide whether they want it.
7. **The app reads the library only when asked.** No request goes out until the player opens the library browser. The requests carry no data about the player. *Why:* the app is used offline and on stage, and it collects nothing about the player.
8. **A downloaded patch is checked against the hash in its detail file** and parsed like any other untrusted file. *Why:* a file that changed in transit or in a cache must not open as if it were the library's.
9. **The library is read-only from the app.** Nothing in the app uploads or saves to the library. *Why:* the library is changed by pull requests, where CI tests it and people review it.
10. **The index and detail files are versioned.** `format` starts at 1. An app that reads a higher format says "This patch library needs a newer Kudelma". *Why:* the files can grow without breaking older apps in silence.
11. **The index stays small.** It holds only what search and the filters need. Anything shown for one patch at a time goes in its detail file. *Why:* the whole index is downloaded every time the browser opens, so it must stay cheap as the library grows.
12. **The app bundles no library patches.** The built-in sub-patches stay in the app, because the module browser lists them as building blocks. *Why:* the library grows every week; the bundle should not grow with it, and one place for each patch means no copies to keep in step.

## Acceptance criteria

- [x] A patch with a `credit_to` list keeps it exactly through load and save, and a patch without one saves no empty field (`credits_survive_load_and_save_exactly`, `a_patch_without_metadata_writes_no_new_fields`).
- [x] The play flags survive load and save, and a patch without them saves neither (`the_play_flags_survive_load_and_save`, `a_patch_without_metadata_writes_no_new_fields`). Every featured library patch is self-playing (`library_patches_carry_the_library_metadata`).
- [x] No library patch, and no built-in sub-patch, uses anything held back, and every patch in `examples/held` does (`the_library_uses_nothing_held_back`).
- [x] Patch info shows **Credit to** with each credit's name, work, and link, and edits it one credit per card (`crates/kudelma-app/src/patch_info/credits/tests.rs`).
- [x] A sub-patch keeps its credits through insert, load, and save, and patch info shows them in full (`inserting_a_file_as_a_copy_makes_a_tile_with_its_ports`, `the_credits_of_parts_are_shown_and_kept`).
- [x] CI fails when a library patch does not load (`crates/kudelma-modules/tests/patches.rs`, `crates/kudelma-patch/tests/malformed.rs`), or lacks the library metadata (`crates/kudelma-patch/src/tests.rs`).
- [x] `kudelma picture` writes an SVG with the patch name as its title and a description in words, for a patch with saved positions and one without (`picture_writes_a_titled_svg` in `kudelma-cli`, `a_picture_needs_no_positions_and_is_stable` in `kudelma-picture`).
- [x] The picture has the same modules as the canvas and joins the same pairs, for every library patch (`the_picture_has_the_modules_of_the_canvas` in `kudelma-app`).
- [x] For every library patch: no two squares overlap, no line runs behind a square (a patch of more than 60 modules may have up to six that do), no cable or modulation runs from right to left unless it closes a loop, every square is on whole pixels, and Audio Out is in the last column (`every_library_picture_is_clear`; `a_tangled_level_is_clear` checks that no squares overlap, and that at most 10 of 100 lines run behind one, on levels made at random).
- [x] No line has a corner or more than one point between its ends, and each leaves and arrives level (the same two tests). At least 90 of 100 forward lines in the library have no point between their ends, none goes more than one row above or below them, and none turns abruptly at its middle point (`lines_are_calm`). A cable that skips a module goes closely round it, and one that turns back stays close under the modules (`a_line_goes_round_by_as_little_as_it_can`) in an even loop (`a_long_return_line_is_an_even_loop`), apart from other loops (`two_return_lines_stay_apart`).
- [x] Every name is in the picture, at 11 px, without its number, and no two names overlap, for every library patch, and none of them is cut (`every_library_picture_is_clear`, `the_picture_leaves_out_the_numbers_and_the_words_keep_them`).
- [x] A picture is wider than 928 px only when it does not fit at the least column gap (`the_gap_shrinks_to_fit`, `every_library_picture_is_clear`).
- [x] A loop that can be opened at a modulation or at a cable is opened at the modulation (`a_loop_opens_at_its_modulation`).
- [x] `kudelma library build` writes the index, and a detail file, patch file, and picture per patch (`the_library_build_writes_each_picture`); the Astro build writes a page per patch and the list page (the Pages workflow).
- [ ] The index holds only the fields listed above, and every detail file opens its patch with no index.
- [ ] Every credit on the site and in the app shows the fixed sentence of rule 3.
- [ ] The library browser lists the index, searches and filters it as described, and opens a patch as a new unsaved patch.
- [ ] Holding a row highlighted fetches its detail file and patch file once; moving through rows quickly fetches none of the rows passed over.
- [ ] A patch whose hash does not match does not open, and the browser says why.
- [ ] A patch whose detail names a module this build lacks shows the missing modules and does not open.
- [ ] With no network, the browser shows the cached index and opens cached patches.
- [ ] No network request is made before the library browser is opened.
- [ ] The browser reads the library from the address in preferences, including a folder on this computer.

## Out of scope

- **Saving or uploading to the library from the app** (rule 10).
- **Community submissions** from outside the project, and review of them. The library holds patches made by Kudelma contributors for now.
- **Patches with embedded audio** (FR-SHARE-01). They join when self-contained files exist.
- **Lessons and guided steps** for the learning library (#240). This spec gives the shelf; #240 decides what a lesson adds to a patch.
- **Rendered audio previews** on the site.
- **Pictures of sub-patch insides.** The picture draws the top level only.
- **An Open in Kudelma link** (`kudelma://`) that starts the desktop app on a patch from the site. It needs a URL handler on each platform. The site's patch page offers a download instead.
- **Pages for each credited person.** A credit links to the work itself.
