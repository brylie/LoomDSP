# Getting Started

This guide shows how to run the Kudelma desktop app, play a patch, and change it while it plays.

Kudelma is in early alpha. This guide covers the current source build. Check the [roadmap](../product/roadmap.md) for planned work.

![The FM feedback patch in the Kudelma app](../benchmarks/images/p1-canvas-fm-feedback.png)

## Install and run

### Download (easiest)

1. Open the [releases page](https://github.com/brylie/Kudelma/releases) and download the file for your computer: `macos-arm64` for Apple Silicon Macs, `linux-x86_64` for Linux, or `windows-x86_64` for Windows. The Windows download is **experimental**: nobody on the project has a Windows computer, so please [tell us](https://github.com/brylie/Kudelma/issues) how it works for you. There is no download yet for Intel Macs; build Kudelma from source there.
2. Install it:
   - **macOS:** open the `.dmg` file. A window shows Kudelma and your Applications folder. Drag Kudelma onto Applications.
   - **Linux:** unpack the `.tar.gz` file with `tar -xzf`, and put the folder where you want to keep it. In a terminal in that folder, run `./install.sh`. It adds Kudelma to your applications menu. It needs no sudo, and changes only your own folders.
   - **Windows:** right-click the `.zip` file and choose **Extract All**.
3. Open Kudelma. On macOS, open it from Applications. The first time, macOS asks whether to open an app downloaded from the internet; choose **Open**. The release notes say whether a release is signed. If it is not, your system warns the first time:
   - **macOS, unsigned:** open Kudelma from Applications. macOS refuses to open it the first time; close that message. Open **System Settings**, then **Privacy & Security**, and under **Security** choose **Open Anyway** beside Kudelma. Confirm with **Open Anyway** and your password when macOS asks. You do this once. On macOS 14 or older, right-clicking the app and choosing **Open** also works.
   - **Linux:** open Kudelma from your applications menu. To start it without installing, run `./kudelma-app` in the unpacked folder. If you move the folder, or unpack a newer version, run `./install.sh` again from the new place. `./install.sh --uninstall` takes Kudelma out of the menu.
   - **Windows:** double-click `kudelma-app.exe` in the unpacked folder. The app is not signed yet, so Windows may show **Windows protected your PC**: choose **More info**, then **Run anyway**. If Smart App Control is on, Windows can block the app completely. Please leave your protection on, and wait for a signed build.
4. Get a patch to start from. Every patch is in the [patch library](https://brylie.github.io/Kudelma/library/): download `fm-feedback.ron` and open it in the app. The Linux and Windows downloads also have them, in their `patch-library/patches` folder.

The Linux and Windows downloads also have a `README.txt` with these steps. To check a download, compare its SHA-256 with the `SHA256SUMS.txt` file on the release page. To check that it was built on GitHub from Kudelma's own source, use the [GitHub CLI](https://cli.github.com), signed in to any GitHub account: `gh attestation verify <file> -R brylie/Kudelma`. Your system does not read this proof, so it can still warn you the first time.

### Build from source

If there is no download for your system, or you want the newest changes, you need [Rust](https://rustup.rs) 1.100 or newer.

```sh
git clone https://github.com/brylie/Kudelma
cd Kudelma
cargo run --release -p kudelma-app -- patch-library/patches/fm-feedback.ron
```

The first build takes a few minutes. Later builds are fast.

On Linux, install the ALSA development package first (`libasound2-dev` on Debian and Ubuntu).

Other example patches are in [`patch-library/patches`](../../patch-library/patches). Run the app without a file to start with Transport and space for your own modules.

## Play a note

The FM feedback example above plays while a note is held. Some other patches play on their own while Transport runs: open [Wandering in Key](../../patch-library/patches/wandering-in-key.ron) for one voice that stays in key, or [Drifting Bed](../../patch-library/patches/drifting-bed.ron) for a slow piece of four voices over a self-changing pulse.

- **MIDI keyboard.** Connect it and play a note. The app listens to MIDI inputs by default. You can check the bottom bar and choose inputs in **Preferences**.
- **No keyboard.** Click **Hold note** in the toolbar. It lights while the note plays; click it again to stop. Hold note sends an A3 note to the patch's MIDI Note modules. A new patch has only Transport, so open a playable example first.

### If the patch is silent

1. Look at the bottom bar for the active audio device and sample rate. Open **Preferences** to choose the output you want to hear.
2. Follow a signal into **Audio Out**. In a note-driven patch, check that MIDI Note's **Gate** reaches the envelope and that the envelope reaches the amplifier's **Level** input. In a clocked patch, check the **Run** switch on Transport.
3. Right-click an output or a cable and choose **Add scope** or **Add meter**. The probe branches from the signal, so you can check where it stops. Select a module and open **Help** in the inspector to see what its ports expect.

## The screen

| Area | What it does |
|---|---|
| Canvas (centre) | Your patch: modules as tiles, connected by cables. |
| Sidebar (right) | Parameters, ports, and help for the selected module. The Matrix tab lists modulation assignments. It starts closed: open it with the sidebar icon at the toolbar's right end, or Cmd+I (Ctrl+I on Windows and Linux). |
| Toolbar (top) | File name, the **File** and **View** menus, Undo and Redo, **Add module** in the middle, MIDI learn, Hold note, Panic, and the sidebar icon. |
| Bottom bar | Frame rate, module and cable count, audio load, MIDI inputs, and messages. Hover a cut-off message to read all of it. |

## Patching

| To do this | Do this |
|---|---|
| Connect two modules | Drag from an output (right edge of a tile) to an input (left edge), or the other way. |
| Move or remove a cable | Drag it out of the input it feeds. Drop it on another input, or on empty canvas to remove it. |
| Move modules | Drag a tile. Tiles snap to the grid. |
| Select several modules | Shift-click tiles, or drag a box on empty canvas. Cmd/Ctrl+A selects all. |
| Delete modules | Select them and press Delete or Backspace. |
| Add a module | Press **A** with the pointer over the canvas, or double-click empty canvas. Type part of a name, ID, category, or family, pick with the arrow keys, and press Enter. Try **Amplifier** for a VCA, **SVF** or **Ladder** for a filter, and **Envelope** for an ADSR. The module appears where the pointer was. **Add module** in the toolbar does the same at the centre of the canvas. Escape closes the browser. |
| Pan | Right-drag, or scroll with two fingers on a trackpad. |
| Zoom | Mouse wheel, or Cmd/Ctrl and scroll on a trackpad. From the keyboard, Cmd/Ctrl+= (or +) zooms in and Cmd/Ctrl+- zooms out one step, and Cmd/Ctrl+0 goes to 100%. The keys work wherever the pointer is while the canvas holds the keys, and from a focused toolbar button. Over the canvas, the point under the pointer stays in place; otherwise the selected module does. |
| Show the whole patch | Press F or Home. It fits every module in view, never zooming in past the zoom a patch opens at. |

Patching takes effect while audio plays. The engine switches the graph between buffers and fades changes where it can. The bottom bar shows load and dropouts. See [live patching](../design/live-patching.md) for the rules.

## Reading a patch

Signals flow from left to right. Each port's colour shows its signal type, and its shape is a second cue, so no type rests on colour alone:

| Signal | Colour | Port shape | Typical range |
|---|---|---|---|
| Audio | Cyan | Circle | -1 to 1 |
| Modulation | Periwinkle | Diamond | -1 to 1, or 0 to 1 |
| Pitch | Orange | Pill | 0.1 per octave, 0 is middle C |
| Gate | Yellow | Square | High above 0.2, low again below 0.1 |
| Phase | Violet | Ring with a hand | 0 to 1, wrapping |

Any output can connect to any input. The colour, shape, and range help you choose a match. The signal rules are in [ADR-0007](../adr/0007-polymorphic-signal-model.md).

- **A filled jack** has a cable; **a hollow jack** has none. A green ring round a jack means a signal is on it now.
- **The header** shows the module's family icon and its name, and POLY when it plays more than one voice. Hover the header to read the family.
- **A white edge** marks the selected module. **A blue ring** shows where the keyboard is, so it appears only when you move with the keys or a screen reader.
- **Cables run behind the tiles, dimmed.** Point at a cable, a port, or a module to bring its cables to the front at full brightness. Selected modules keep their cables bright. Nothing else changes as you move the pointer, so you can follow one connection across a busy patch.
- **A dashed signal cable** marks a one-sample delay inserted to break feedback. You can choose the break yourself with **1-Sample Delay**. See [feedback loops](../learn/feedback-loops.md).
- **A clock mark** identifies a Transport default on an unpatched input. Hover the port to see its default. For example, Euclidean Rhythm in Phase mode follows the bar phase with no cable. An oscillator's Phase input uses the oscillator's own phase by default. See [normals](../learn/normals.md).
- **A voice bundle** carries several voices on one cable. Hover an output to see its voice count. **Voice Merge** can sum those voices for a scope or an audio path.
- **Zoomed far out,** a tile shows only its header and its jacks, so a large patch stays readable and fast. The module you have selected by keyboard keeps everything. Zoom back in, or press Cmd/Ctrl+0, to read the labels and turn the controls.

## Editing parameters

Click a tile to select it. The inspector shows its parameters. Frequencies and times use a logarithmic scale, so the middle of the slider is musically in the middle. Whole-number parameters, such as a MIDI channel, snap to whole values.

Click a numeric control and type an exact value. For example, click SVF Cutoff, type `1.6k`, then press Enter to set 1,600 Hz. Undo returns to the previous value.

### The front panel

The controls a player needs can go on one panel. Select a module and press **Expose on front panel** on a row of the inspector. Then press **Panel** in the toolbar: the panel opens beside the canvas, and its knobs turn the modules' own. Open [`polysynth.ron`](../../patch-library/patches/polysynth.ron) and press **Panel** to see one with six knobs. Inside a sub-patch, the same button shows the panel of that sub-patch. See [the Panel pane](../design/panels.md#the-panel-pane).

### A filter's face

SVF, Ladder, One-Pole, EQ, and Crossover draw their response curve on the tile, and Spectrum draws the spectrum it hears: how loud each frequency comes out. Drag the round handle to move the cutoff left and right and the resonance up and down, or select the face with Tab and use the arrow keys, which move it as the Cutoff and Resonance knobs do. A pink band shows how far a cable or a modulation moves the cutoff now. With the face focused, press **S** to hear its whole state in the status line, which a screen reader speaks. See [Reading a module face](../learn/reading-a-module-face.md).

Other modules draw other faces. A number line (Add, Subtract, Divide, Clamp, Scale, Convert, and the constants) shows its inputs as arrows that walk along an axis to the output's dot; Divide also counts the times it guarded against zero or clipped, and a double-click or **Reset counts** in the inspector clears them. A phase ring (Phase, Clock, Transport, Euclidean Rhythm, and the phase tools) shows where in its cycle a phase is, with a white hand. When a module plays several voices, its face shows voice 1 and says so. When many faces move at once, a face may say **Simplified** until there is room to draw it in full.

## Follow modulation and open a sub-patch

Open [`modulation.ron`](../../patch-library/patches/modulation.ron) and find the badge next to the LFO's output. Hover to see where the assignment goes, then click the badge to pin the dashed modulation line. Open **Matrix** to see the source, target, depth, and polarity. Escape clears the pin. To make an assignment of your own, drag an output directly onto a knob. See [modulation](../design/modulation.md#seeing-assignments).

For a playable voice with its wiring tucked inside, add **Synth voice** from the module browser. Patch MIDI Note's Pitch, Gate, and Velocity to the voice, then patch its output into Audio Out. Play a note or use **Hold note**. Double-click the voice's title to see its parts. Use the breadcrumb to go back up. The tile's context menu can swap compatible parts such as its filter. See [built-in sub-patches](../design/sub-patches.md#built-in-abstractions-agreed-2026-11-14).

## Preferences

Open **Preferences** with Cmd+, (Ctrl+, on Windows and Linux) to choose audio and MIDI devices and output safety. **Reduced motion** follows your computer's setting; choose **On** to keep scopes, spectra, and faces still. The sound never changes. See [Reduced motion](../learn/reduced-motion.md).

## Saving

**New**, **Open**, **Save**, and **Save as** in the **File** menu (Ctrl or Cmd with N, O, S, and Shift+S) work on `.ron` patch files, including module positions. The window title shows the file name, with a `*` in front when you have unsaved changes, and the toolbar shows a ` •` after the name. The app asks before it throws changes away.

Bundled examples open as untitled copies. **Save** asks where to write your copy. For your own patch, Save writes to the current file and **Save As** lets you choose a new path. Saving rewrites the [RON](../adr/0008-patch-format-ron.md) text and drops its comments. Keep the source example handy if you want to reread its wiring notes. See [file commands](../design/files.md#defaults-for-the-dialogs).

**File › Open recent** lists the last 10 patches. You can also drag a patch onto the window. On Wayland, use **Open** or **Open recent**. Patch files are plain text, so you can read, edit, and keep them in git.

## Keep going

- [Learn](../learn/README.md) explains the signals and techniques behind these patches.
- [Module help](../modules/README.md) lists ports, parameters, and examples.
- [Issues](https://github.com/brylie/Kudelma/issues) is where to report a problem or ask for a module.
