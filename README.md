# Kudelma

**A free, open-source modular synthesizer and sound lab. Patch it, play it live, share it.**

*Kudelma* is Finnish for something woven, like the cables between the modules in a patch. Say KOO-del-ma, with the stress on the first syllable.

[![CI](https://github.com/brylie/Kudelma/actions/workflows/ci.yml/badge.svg)](https://github.com/brylie/Kudelma/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/brylie/Kudelma/graph/badge.svg?token=3XZBL6OICG)](https://codecov.io/gh/brylie/Kudelma)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue.svg)](LICENSE)
[![Status: open beta](https://img.shields.io/badge/status-open%20beta-orange.svg)](docs/product/roadmap.md)
<!-- ALL-CONTRIBUTORS-BADGE:START - Do not remove or modify this section -->
[![All Contributors](https://img.shields.io/badge/all_contributors-4-orange.svg?style=flat-square)](#contributors-)
<!-- ALL-CONTRIBUTORS-BADGE:END -->

![A subtractive synth patched from primitives in the Kudelma desktop app: MIDI note, saw, filter, two envelopes, a Scale that sets the filter envelope's depth, a VCA, transport, and a scope showing the filtered wave, with the filter's parameters in the inspector](docs/images/readme-subtractive.png)

Build your own instruments and effects by connecting small modules with virtual cables: oscillators, filters, envelopes, logic, and more. Hear every change as you make it. Plug in a MIDI keyboard or controller and play what you built. Then send the patch file to a friend.

It is built for Linux from day one, alongside the Mac, because new sound software often leaves Linux musicians out. Windows support is experimental.

Kudelma is free, with no accounts, no subscriptions, and no paid tiers. The whole thing is open source, so you can see how every module makes its sound, and nobody can take your instruments away.

## Who it is for

- **Musicians and performers** who want a patchable instrument they can change on stage without the sound cutting out.
- **Sound designers** who want deep control, from a single oscillator up to whole systems, and sounds that come out the same every time.
- **Modular synth fans** who like the Eurorack way of patching anything to anything, without the rack, the rails, or the price.
- **Curious beginners** who want to learn how synthesis works by building it, one cable at a time.

## What makes it different

- **Edit while it plays, with no dropouts.** Add, remove, and rewire modules during a performance. In a 10-minute stress test, 11,026 live edits caused zero dropouts ([benchmark](docs/benchmarks/p0-engine.md)).
- **Patch anything to anything.** Every cable carries the same kind of signal, as in Eurorack. Audio can modulate a filter, an envelope can drive pitch, and a gate can be audio. Colours guide you, but never block a connection.
- **Real feedback.** Patch an oscillator back into itself for feedback FM, or feed a filter into its own input. The engine handles it sample by sample, so it sounds right.
- **Same sound, every time.** A patch gives identical audio on every run and at any buffer size. Renders are repeatable.
- **Safe for your ears and speakers.** A limiter and a short fade-in sit before the output, so a wild patch never blasts you ([how it works](docs/learn/output-safety.md)).
- **Play it with real controllers.** Every connected MIDI keyboard works at once, and MIDI learn maps any knob to a control on your hardware.
- **Smooth and responsive.** The canvas is drawn on the GPU and stays at 120 fps with 300 modules on screen, on an M1 laptop ([benchmark](docs/benchmarks/p1-canvas.md)).
- **Learn as you patch.** Every module and control explains itself on hover, and the [explainers](docs/learn/README.md) cover the ideas behind them: phase, feedback, stereo cables, and more.
- **Yours to keep.** Apache-2.0 licence. Patches are plain text files that never run code, so sharing them is safe, and the patches you make are yours under any licence you choose.

![Feedback FM: the sine's output feeds back into its own pitch. The dashed cable shows where the engine broke the loop with a one-sample delay](docs/images/readme-fm-feedback.png)

## Where it is going

The goal is bigger than a synth. Kudelma is for **living musical systems**: patches that play, evolve, and arrange themselves with sequencers, loopers, counters, and logic, all patched the same way. Read the [vision](docs/product/vision.md).

| Phase | What you get |
|---|---|
| **M0. Engine** (done) | A real-time engine that plays patch files with live MIDI. |
| **M1. Desktop patcher** (done) | Build and play a synth from primitives, with MIDI controllers. |
| **M2. Encapsulation and polyphony** (done) | Sub-patches, a library of your own parts, polyphony, and swappable parts in slots. |
| **M2.5. Design system** (done) | One visual style for the app and every module, and the first pictures of what modules do. |
| **M3. Living systems** (now) | Front panels first. Then loopers, sequencers, scenes, counters, and logic: patches that arrange themselves on stage. |
| M3.5. Studio and polish | A locked performance mode, presets, and set lists. The patch library, open inside the app. Pitch, spectral, and other studio modules. |
| M4. Sharing | Self-contained patch files, and a module SDK for community modules. |

Plugin and standalone export (CLAP, VST3) and a browser version come after M3. They will ship: the roadmap sets when, not whether. See the full [roadmap](docs/product/roadmap.md).

## What you can do today

Kudelma is in **open beta**. You can already:

- **Patch on a canvas.** Add modules from a searchable browser, or type to add one at the pointer. Drag cables, move tiles, copy, paste, and duplicate.
- **Choose from more than 150 modules.** Oscillators, filters, effects, envelopes, mixing, note and chord tools, logic, and maths. Each has a [help page](docs/modules/README.md).
- **Play calculated instruments.** Plucked strings, string sections, bars and bells, drums, a hi-hat, and shakers, with no recordings.
- **Let a patch play itself** with clocks, sequencers, Euclidean rhythms, Melody Chain melodies, chaotic systems, and fractals.
- **Play it.** Use a MIDI keyboard with up to 16 voices, or click **Hold note** if you have none. MIDI learn connects your controller's knobs.
- **Modulate any parameter.** Assign any output to a knob, and watch the range arc and the live value move.
- **Build your own parts.** Pack modules into a sub-patch, give it a front panel, and use it again.
- **Start from a patch** in the [patch library](https://brylie.github.io/Kudelma/library/), and listen to it in the browser first.
- **Work without fear.** Undo and redo for every edit, and autosave with crash recovery.
- **Render to WAV** from the command line.

More modules are planned in the [module catalogue](docs/product/module-catalogue.md).

**Beta means changes.** Module names and the patch format can still change. We try to keep your patches opening, and the release notes say what to do when one cannot.

## Try it

### Download

Get the file for your computer from the [releases page](https://github.com/brylie/Kudelma/releases).

| System | File |
|---|---|
| macOS, Apple Silicon (M1 and newer) | `Kudelma-...-macos-arm64.dmg` |
| Linux | `Kudelma-...-linux-x86_64.tar.gz` |
| Windows (experimental) | `Kudelma-...-windows-x86_64.zip` |

The Windows download is **experimental**: nobody on the project has a Windows computer, so please [tell us](https://github.com/brylie/Kudelma/issues) how it works for you. There is no download yet for Intel Macs, so [build it yourself](#build-it-yourself) there.

- **macOS:** open the `.dmg` file. A window shows Kudelma and your Applications folder: drag Kudelma onto Applications, then open it from there. The first time, macOS asks whether to open an app from the internet; choose **Open**.
- **macOS, unsigned build:** the release notes say whether a release is signed. If it is not, open Kudelma from Applications. macOS refuses to open it the first time; close that message. Open **System Settings**, then **Privacy & Security**, and under **Security** choose **Open Anyway** beside Kudelma. Confirm with **Open Anyway** and your password when macOS asks. You do this once. On macOS 14 or older, right-clicking the app and choosing **Open** also works.
- **Linux:** unpack the `.tar.gz` file, then run `./install.sh` in a terminal in that folder. It adds Kudelma to your applications menu, with no sudo. To start it without installing, run `./kudelma-app`. Its `README.txt` has the same steps.
- **Windows:** unpack the `.zip` file and double-click `kudelma-app.exe`. The app is not signed yet, so Windows may show **Windows protected your PC**: choose **More info**, then **Run anyway**. If Smart App Control is on, Windows can block the app completely. Please leave your protection on, and wait for a signed build.

Get a patch to start from: the Linux and Windows downloads have them in `patch-library/patches`, and every patch is in the [patch library](https://brylie.github.io/Kudelma/library/). Open `subtractive.ron` from the app. Connect a MIDI keyboard first, or click **Hold note** in the toolbar, then turn the filter's **Cutoff** knob while the note plays. To play chords, open `polysynth.ron`, an 8-voice synth built from primitives, and play a MIDI keyboard. **Hold note** plays one note there, quietly, because the gain leaves room for 8; raise the Amplifier's **Gain** to hear it louder. [Getting started](docs/guide/getting-started.md) walks you through your first patch.

### Build it yourself

If there is no download for your system, or you want the newest changes, build Kudelma on your own computer. It takes three steps and no coding.

1. **Install Rust**, the free tool that builds the app. Get it from [rustup.rs](https://rustup.rs) (version 1.100 or newer). On Linux, also install the ALSA development package (`libasound2-dev` on Debian and Ubuntu).
2. **Download Kudelma.** Either run `git clone https://github.com/brylie/Kudelma`, or press **Code**, then **Download ZIP**, at the top of this page and unzip it. This gives you a folder named `Kudelma` (or `Kudelma-main` from the ZIP).
3. **Build and open it.** In a terminal, go into that folder and run:

```sh
cd Kudelma
cargo run --release -p kudelma-app -- patch-library/patches/subtractive.ron
```

If you used the ZIP, type `cd Kudelma-main` instead.

The first build takes a few minutes. Later starts are instant.

**On a Mac and want an app icon you can double-click?** Run `scripts/bundle-macos.sh`. It prints the path to `Kudelma.app`, which you can drag into your Applications folder. It is not signed, so it works on the Mac that built it.

More things to try:

```sh
# Feedback FM: an oscillator that modulates itself
cargo run --release -p kudelma-app -- patch-library/patches/fm-feedback.ron

# An 8-voice polysynth: hold a chord on a MIDI keyboard
cargo run --release -p kudelma-app -- patch-library/patches/polysynth.ron

# No keyboard? On macOS and Linux, make a virtual one, then type `on 60`, `on 64`, and `on 67`
cargo run --release -p kudelma-cli -- midi-port "Kudelma Pad"

# Start from an empty canvas
cargo run --release -p kudelma-app

# List every module
cargo run --release -p kudelma-cli -- modules

# Play a patch from the terminal with your MIDI keyboard, or hold one note
cargo run --release -p kudelma-cli -- play patch-library/patches/fm-feedback.ron --note 57

# Render three notes, one after another, to a WAV file
cargo run --release -p kudelma-cli -- render patch-library/patches/subtractive.ron -o out.wav --note 48 --note 55 --note 60

# Show where the engine found feedback loops
cargo run --release -p kudelma-cli -- check patch-library/patches/fm-feedback.ron

# Rewire the patch 20 times a second while it plays, and count dropouts
cargo run --release -p kudelma-cli -- stress patch-library/patches/subtractive.ron --seconds 600
```

## Get involved

Kudelma does not accept pull requests from outside the project. The maintainer and the AI agents they direct write the code and docs ([why](CONTRIBUTING.md), [AI policy](AI_POLICY.md)). You can still help a lot:

- **Try it and tell us.** Patch something, then open an [issue](https://github.com/brylie/Kudelma/issues) with what felt good and what got in the way.
- **Report a bug**, or a doc or explainer that confused you. It will confuse the next person too.
- **Share a patch** or tell us which modules you want next, in an issue or in [Discussions](https://github.com/brylie/Kudelma/discussions).

## Documentation

- [Getting started](docs/guide/getting-started.md): run the app and patch your first sound
- [Learn](docs/learn/README.md): the theory behind the design, for musicians and developers
- [Architecture](docs/dev/architecture.md): how the code fits together
- [Vision](docs/product/vision.md), [requirements](docs/product/requirements.md), [roadmap](docs/product/roadmap.md), and [module catalogue](docs/product/module-catalogue.md)
- [Architecture decisions](docs/adr/README.md) and [specifications](docs/design/README.md)
- Benchmarks: [Phase 0 engine](docs/benchmarks/p0-engine.md), [Phase 1 canvas](docs/benchmarks/p1-canvas.md)
- [Everything else](docs/README.md)

<details>
<summary>Repository layout</summary>

| Path | What it is |
|---|---|
| `crates/kudelma-core` | Engine core: module API, graph, compiler, real-time engine. No I/O, builds for WASM. |
| `crates/kudelma-dsp` | DSP algorithms as plain structs with no ports or graph: filters, oscillator shapes, envelopes, delay lines, dynamics ([ADR-0035](docs/adr/0035-pure-dsp-algorithms-in-loom-dsp.md)). |
| `crates/kudelma-modules` | Built-in modules, integration tests, and benchmarks. |
| `crates/kudelma-patch` | RON patch format: load and save. |
| `crates/kudelma-rt` | Small real-time helpers (denormal flushing, smoothing). Reusable outside Kudelma. |
| `crates/kudelma-analysis` | Measurements on recorded audio and on single notes, for `kudelma analyze`, audio QA tests, and the instrument lab, and reading and writing WAV files. |
| `crates/kudelma-test` | The module test harness, for tests only. |
| `crates/kudelma-midi` | Short MIDI messages and MIDI clock timing, with no device I/O. |
| `crates/kudelma-codecs` | Audio file formats: FLAC, and reading WAV, in safe Rust with no dependencies ([ADR-0061](docs/adr/0061-our-own-audio-codecs.md)). |
| `crates/kudelma-host-desktop` | Audio (cpal) and MIDI (midir) host for desktop. |
| `crates/kudelma-cli` | The `kudelma` command-line tool. |
| `crates/kudelma-ui-core` | Plain geometry, colour, input event, text measuring, and UI ID types for the UI layer, with no toolkit behind them ([ADR-0041](docs/adr/0041-own-ui-layer.md)). |
| `crates/kudelma-ui` | Our own UI layer: the runtime, layout, panels and widgets, focus, the accessibility tree, text painting, and the `winit` window shell ([UI layer spec](docs/design/ui-layer.md), [how it works](docs/learn/how-the-ui-layer-works.md)). |
| `crates/kudelma-canvas` | The patch canvas: input and GPU drawing as plain code, hosted by `kudelma-ui` ([ADR-0010](docs/adr/0010-own-patch-canvas.md)). |
| `crates/kudelma-app` | The desktop app: canvas, inspector, live audio and MIDI. |
| `crates/kudelma-lab` | The instrument lab, a developer tool to play, see, and measure a sound algorithm alone ([spec](docs/design/instrument-lab.md)). |
| `patch-library/patches` | Example patches. |
| `docs` | Guides, explainers, requirements, roadmap, ADRs, specifications, and benchmarks. |

</details>

## Licence

Apache-2.0. See [LICENSE](LICENSE). Patches you create are yours, under any licence you choose.

The interface is set in [Inter](https://github.com/rsms/inter) by the Inter Project Authors, bundled under the SIL Open Font License 1.1 ([crates/kudelma-ui/fonts/inter](crates/kudelma-ui/fonts/inter/README.md)).

## Contributors ✨

Thanks goes to these wonderful people ([emoji key](https://allcontributors.org/docs/en/emoji-key)):

<!-- ALL-CONTRIBUTORS-LIST:START - Do not remove or modify this section -->
<!-- prettier-ignore-start -->
<!-- markdownlint-disable -->
<table>
  <tbody>
    <tr>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/brylie"><img src="https://avatars.githubusercontent.com/u/17307?v=4&size=100" width="100px" height="100px" alt="Brylie Oxley"/><br /><sub><b>Brylie Oxley</b></sub></a><br /><a href="https://github.com/brylie/Kudelma/commits?author=brylie" title="Code">💻</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/montionugera"><img src="https://avatars.githubusercontent.com/u/5601426?v=4&size=100" width="100px" height="100px" alt="Pasit Nusso"/><br /><sub><b>Pasit Nusso</b></sub></a><br /><a href="https://github.com/brylie/Kudelma/commits?author=montionugera" title="Code">💻</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://www.basuoikantik.in/"><img src="https://avatars.githubusercontent.com/u/140976895?v=4&size=100" width="100px" height="100px" alt="Oikantik Basu"/><br /><sub><b>Oikantik Basu</b></sub></a><br /><a href="https://github.com/brylie/Kudelma/commits?author=Golden007-prog" title="Code">💻</a></td>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/jay23606"><img src="https://avatars.githubusercontent.com/u/4602056?v=4&size=100" width="100px" height="100px" alt="Jay"/><br /><sub><b>Jay</b></sub></a><br /><a href="https://github.com/brylie/Kudelma/commits?author=jay23606" title="Code">💻</a></td>
    </tr>
  </tbody>
</table>

<!-- markdownlint-restore -->
<!-- prettier-ignore-end -->

<!-- ALL-CONTRIBUTORS-LIST:END -->

This project follows the [all-contributors](https://github.com/all-contributors/all-contributors) specification.
