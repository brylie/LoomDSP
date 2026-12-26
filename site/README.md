# Official website

The site at <https://brylie.github.io/Kudelma/> is built with [Astro](https://astro.build) (MIT). It has a live front page, the [patch library](../docs/design/patch-library.md) and the [module reference](../docs/design/help-pages.md#help-on-the-website).

- `src/pages/index.astro` is the front page, and `public/style.css` is the style of every page. `src/layouts/Base.astro` holds the head, header, and footer.
- `src/lib/featured.json` lists the patches the front page shows and plays. Their names and descriptions come from the library's data.
- `src/components/Play.astro` plays a patch live. The patch download is available even if playback fails or JavaScript is off. Every gallery patch must have both play flags. Its Play button runs the engine until stopped.
- `src/pages/library/` holds the library's list page and patch page. They read the files `kudelma library build` writes into `public/library/` (`src/lib/library.js`), and add no words about a patch of their own: a credit's sentence, the licence's summary, and the module names all come from the data or the help pages.
- `src/pages/modules/` has the directory and help pages. `src/lib/modules.js` reads `docs/modules/` at build time, renders the Markdown with Astro's renderer, and finds examples by matching module IDs in patch details. Edit the descriptor or the notes in the help page to change what the site says.
- The desktop walkthrough screenshots live in `docs/images/`. The build copies them into `public/images/`, so the repository keeps one copy.
- GitHub Pages serves the site under `/Kudelma/`, so links go through `import.meta.env.BASE_URL` (`astro.config.mjs`).
- Keep the writing style of the rest of the project: short, plain sentences, no em dashes. Write for musicians and sound designers, not developers. Do not name other products' modules.

## Preview locally

You need Node.js 22.23.4 or newer. From the repository's root:

```sh
cargo run --release -p kudelma-cli -- library build patch-library/patches -o site/public/library
mkdir -p site/public/images && cp docs/images/*.png site/public/images/   # git ignores these folders
cargo build --profile web --target wasm32-unknown-unknown -p kudelma-web
cp target/wasm32-unknown-unknown/web/kudelma_web.wasm site/public/player/
cargo build --release -p kudelma-app
cd site
node scripts/panels.mjs ../target/release/kudelma-app
node scripts/examples.mjs ../target/release/kudelma
npm ci
npm run dev
```

Then open <http://localhost:4321/Kudelma/>. `npm run build` writes the site to `site/dist/` and checks local links, module pages and playable examples. `npm run preview` serves that build.

## The live player

`src/components/Player.astro` plays one patch with the real engine ([web player](../docs/design/web-player.md)). `featured.json` names the patch and the parameters its sliders turn. The worklet is `public/player/worklet.js`. At build time, `src/lib/preview.js` opens the same patch with the WebAssembly engine to read the sliders' positions and values. The visitor downloads the engine only on Start.

A library patch with `self_playing` and `featured` in its metadata gets a Play button in the library and on every module page it belongs to ([the play flags](../docs/design/patch-library.md#the-play-flags)). Listen to it there, on a phone too, before you feature it.

The front page uses the library's SVG patch maps. `src/lib/scope.ts` draws a waveform over each map from the live audio. The build needs no recorded clips or peak data. If you have an older local build, move any old `public/clips/` folder outside `public/` before building.

## Module panels

`scripts/panels.mjs` draws each module in [the desktop app](../docs/dev/module-view.md) with its default settings. It reads the tile size from `--dump-ui` and uses `--screenshot` to draw just that module. Slot roles have no panel. The PNG files go in `public/images/modules/`, which Git ignores. The Pages build uses Mesa on Linux to draw without a physical GPU.

After changing a panel or theme, build the app again and rerun the script from `site/`. With no argument it uses `../target/debug/kudelma-app`.

## Listening examples

Write a short cue for each module in `src/lib/listening.json`. Put the exact player label in brackets, as in “Raise [Time] to separate the echoes.” The page highlights the label and the site tests check it against the rendered sliders. If the example has no audible adjustment, give the listener a detail to follow instead.

Run `node scripts/examples.mjs` from `site/` after editing a guide, a listening patch or the picture renderer. It uses `../target/debug/kudelma` unless you pass the path to another build. The script takes the marked RON example in each guide and writes a playable file and its map to `public/examples/`. The guide keeps the original code and instructions.

A few examples need different wiring to demonstrate the module by ear. Their listening versions live in `examples/`. The first comment explains the difference to the reader. Two pairs of guides share a patch, listed in `scripts/examples.mjs`. For steady test tones, `scripts/phrases.mjs` adds a melody or an envelope to the example before the command-line tool checks it and draws the map.

`kudelma-web` supplies notes, button presses or a generated audio input to examples that need them. A downloaded patch still uses its usual inputs in the desktop app. The build runs each example in WebAssembly and checks for sound. The module picture at the top of the guide stays still.

## Screenshots of patches

`src/components/Desktop.astro` shows Polymeter in the desktop app. The pictures stay still while the Play button runs the patch live. To refresh them, build the desktop app and run these commands from the repository root with `kudelma-app` on your path. The filter view shows a drag from the third row to Cutoff.

```sh
kudelma-app patch-library/patches/polymeter.ron --screenshot-window docs/images/polymeter-overview.png --size 1792x1008 --scale 1.5 --frames 146000 --center 1500,120 --zoom 0.55
kudelma-app patch-library/patches/polymeter.ron --screenshot-window docs/images/polymeter-sequence.png --size 1280x720 --scale 1.5 --frames 146000 --center 685,0 --zoom 0.85 --select 2
kudelma-app patch-library/patches/polymeter.ron --screenshot-window docs/images/polymeter-filter.png --size 1280x720 --scale 1.5 --frames 146000 --center 1470,314 --zoom 0.83 --sidebar --select 8 --pointer 8:cutoff --wire 2:value3
kudelma-app patch-library/patches/polymeter.ron --screenshot-window docs/images/polymeter-mixer.png --size 1280x720 --scale 1.5 --frames 146000 --center 2450,277 --zoom 1.05 --select 15 --focus 15:level2
```

The README pictures and the social preview come from the app:

- `docs/images/readme-subtractive.png` (2720 by 1320) is the whole window, with the inspector showing the filter:
  `kudelma-app patch-library/patches/subtractive.ron --screenshot-window readme-subtractive.png --size 1700x825 --scale 1.6 --frames 200000 --sidebar --select 4`
- `docs/images/readme-fm-feedback.png` (2400 by 840) is the canvas of `fm-feedback.ron`, from the command above, cut around its tiles with a small margin at the picture's aspect, and scaled to size.
- `docs/images/social-preview.png` (1280 by 640) is `docs/images/social-preview.html` drawn at 1280 by 640 in any browser. It embeds `readme-subtractive.png`, so make it again after that one.

### Patch pictures

The `docs/images/patch-*.png` pictures show part of a library patch's canvas, after the engine has run for a while. `site/scripts/patch-picture.sh` draws one (it needs `bc`, and `sips` from macOS for the crop). The framing rule: the picture is 1200 by 750 (2880 by 1300 for Drifting Bed), its top-left corner sits about 50 to 60 world units above and left of the patch's first tile, and the zoom keeps the text readable. The picture shows the top-left corner of the patch, not the whole patch. Run these from the repository root with `kudelma-app` on your path. Keep the zoom above about 0.5: below it the canvas draws tiles without their controls. That is why some pictures use a smaller scale and a larger zoom.

```sh
site/scripts/patch-picture.sh patch-library/patches/polymeter.ron docs/images/patch-polymeter.png 800 500 1.5 0.569 653 -343
site/scripts/patch-picture.sh patch-library/patches/markov-strings.ron docs/images/patch-markov-strings.png 800 500 1.5 0.647 574 211
site/scripts/patch-picture.sh patch-library/patches/pendulum-bells.ron docs/images/patch-pendulum-bells.png 800 500 1.5 0.558 536 397
site/scripts/patch-picture.sh patch-library/patches/mandelbrot-kit.ron docs/images/patch-mandelbrot-kit.png 800 500 1.5 0.554 670 394
site/scripts/patch-picture.sh patch-library/patches/lorenz-pad.ron docs/images/patch-lorenz-pad.png 1000 625 1.2 0.59625 778 296
site/scripts/patch-picture.sh patch-library/patches/listening-voices.ron docs/images/patch-listening-voices.png 1000 625 1.2 0.5958 779 464
site/scripts/patch-picture.sh patch-library/patches/drifting-bed.ron docs/images/patch-drifting-bed.png 1920 867 1.5 0.714 1284 546
```

## Deploy

`.github/workflows/pages.yml` builds the site on every push to `main` that changes the site, the screenshots, the module help pages, or the patch library, and deploys it. A pull request that changes the site or the library builds it without deploying. One-time setup: in the GitHub repository, open Settings, Pages, and set Source to GitHub Actions.

## Desktop downloads

Pages reads [GitHub Releases](https://github.com/brylie/Kudelma/releases) after the release workflow finishes uploading files. Astro builds the [download section](../docs/design/releases.md#downloads-on-the-website) from that snapshot. There is no request from a visitor's browser. The section always names macOS, Linux and Windows. The build works offline without a snapshot and links to the releases page. A snapshot that holds an empty list (`[]`) shows the page as it is before the first release.

To preview the download buttons from `site/` after preparing the library and images, run:

```sh
export KUDELMA_RELEASES_FILE="$(mktemp)"
gh api --paginate --slurp 'repos/brylie/Kudelma/releases?per_page=100' | jq 'add | map(select(.draft == false))' > "$KUDELMA_RELEASES_FILE"
npm run build
node --test scripts/releases.test.mjs
npm run preview
```

Keep the snapshot outside the site. Unset `KUDELMA_RELEASES_FILE` and rebuild to check the fallback.
