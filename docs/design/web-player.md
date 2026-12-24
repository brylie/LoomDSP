# Web Player Specification

The website plays a patch with the real engine, so a visitor can try Kudelma before installing it.

- **Kind:** living specification.
- **Status:** Implemented. Asked for by Brylie on 2026-12-16.
- **Use case and requirements:** NFR-PORT-01, NFR-WEB-02, NFR-WEB-03, NFR-WEB-04. A first step towards FR-APP-02, which is the whole app in a browser.
- **Decisions:** [ADR-0089](../adr/0089-the-website-plays-a-patch-with-the-real-engine.md), [ADR-0003](../adr/0003-single-worklet-web-runtime.md).
- **Code:** `crates/kudelma-web`, `site/src/lib/live.ts`, `site/src/components/Player.astro`, `site/src/components/Play.astro`, `site/public/player/worklet.js`.

## Goal

"I found this page. Let me hear what it does, and touch it, now."

## Behaviour

The front page leads with a panel with a Start button, a picture of the sound, and a few sliders. The player and gallery show the same [patch map](patch-library.md#the-picture) as the library, with the waveform over its lower edge. The map stands alone until Play. The waveform follows the live signal only while the patch runs. No audio is recorded at build time. The controls and waveform use pine green (`#38AB6F`) on dark surfaces and deep green (`#135437`) on light ones. The patch and its sliders are listed in `site/src/lib/featured.json`.

1. **Nothing loads until Start.** The page shows the size of the download beside the button. *Why:* a visitor on a phone pays for it.
2. **The patch is the library's own file,** unchanged.
3. **A slider turns one parameter of one module** at the patch's top level. It starts where the patch has it, moves with the parameter's own mapping, and shows the value in the app's words, rounded to three digits.
4. **Stop keeps the place.** Start goes on from there.
5. **One sound at a time.** Starting any patch stops the previous patch, even while it loads.
6. **The output safety stage is on,** as in the desktop app, and the player is a little quieter than full level.
7. **A failure is said in words** and points to the patch download. The patch also remains available without JavaScript. The rest of the page still works.
8. **The page says it is not the editor:** making patches needs the desktop app.

### The desktop walkthrough

Below the player, the front page shows Polymeter in the desktop app. The visitor can switch between the whole patch, its sequencer, a modulation connection to the filter, and the mixer. Each screenshot uses the same [full-size modal](help-pages.md#help-on-the-website) as the module panels so playback continues. Its caption explains what to look for and links to the patch or the module guide. The pictures and links work without JavaScript.

Play runs the same Polymeter patch as the library. It follows the library rules below. The screenshots stay still while the audio runs. Changing the view leaves playback alone. Editing the patch needs the desktop app.

### In the library

Each gallery entry is a featured self-playing patch. Its **Play** button follows the library rules below. The patch runs until stopped. The same seed gives the same start on each play.

A [featured](patch-library.md#the-play-flags) patch has a **Play** button on its card in the library's list, on its own page and in the [help for modules it uses](help-pages.md#help-on-the-website). It plays the patch itself, live, with no sliders. Rules 1, 2, 5, 6, and 7 hold, with these differences:

- The button reads **Play**, then **Loading**, then **Stop**. Pressing it while it loads cancels the load.
- **Stop ends the patch.** Play starts it again from its beginning. *Why:* a list can hold many patches, and one that waits keeps its memory and its audio output.
- **A patch that a filter hides stops,** since its Stop button is gone.

### In module guides

**Status** Agreed.

The example below the reference runs the patch from the marked RON block or a listening version of it. Start plays it continuously without a physical keyboard, microphone or device permission. Stop, resume, output safety, downloads and switching between sounds work as on the front page. No page starts sound on its own. The map shows the patch that plays. A waveform follows the live signal. Up to four sliders turn the example module’s visible numeric controls where available. They start at the settings of the example. The panel beside the introduction is a still image.

Some examples need a player. The example host supplies repeating notes, controller changes, key or button presses or a generated audio input as needed. Only examples receive these signals. For examples that show a silent connection or a display, the site supplies an audible path. The listening versions use changes in pitch, timing and dynamics to bring out the module. Long test tones give way to phrases. For All-Pass a changing harp line leaves space to hear each echo. The page describes adaptations, offers the listening patch for download and keeps the original source. The build checks that every example opens and makes sound.

### Accessibility

- The button and the sliders are the browser's own, so they have its keys: Enter and Space, and the arrow keys. Each slider has a visible name, and a screen reader hears its value with the unit ([WAI-ARIA, Slider pattern](https://www.w3.org/WAI/ARIA/apg/patterns/slider/), `aria-valuetext`).
- What the player is doing is a status message.
- The picture of the sound is hidden from screen readers, since it only repeats what is heard. With reduced motion it stays a flat line.

## How it runs

The page hands the worklet the bytes of the engine, the patch, and the names of the parameters. The worklet makes one WebAssembly instance and keeps both halves of the engine in it, so a control changes between two blocks and nothing is shared between threads. The page needs no cross-origin isolation, which GitHub Pages cannot give (NFR-WEB-02).

Opening the patch takes longer than one block, so it happens before the first sound. Turning a slider may allocate on the audio thread. *Why this is allowed:* the two halves share one thread here, and the work is small. It does not break hard rule 1, which is about `Engine::process` and `Module::process`.

**The browser is asked to keep 0.2 seconds of sound ready.** *Why:* a phone's processor has short stalls, and a stall longer than the buffer is heard as a click. The browser's own setting for playback was 23 ms in Chromium, and this gives 186 ms. These patches play themselves, so the only price is that a slider is heard that much later. Stop waits for the buffered sound before it closes the output, so the fade is heard to its end. A browser may give less than it is asked for, and no buffer helps a phone that is too slow for the patch.

## Out of scope

- The canvas, or any editing of the patch's structure ([#911](https://github.com/brylie/LoomDSP/issues/911)).
- Physical MIDI devices, microphone capture and patches with audio files.
- Opening a patch from a link (FR-APP-05).

## Acceptance criteria

- [x] The website's patch makes sound in both channels with nobody playing (`the_websites_patch_plays_itself`).
- [x] Every slider in `featured.json` names a parameter its patch has (`the_websites_sliders_are_in_its_patch`).
- [x] Every featured patch of the library opens in the player and sounds within ten seconds (`every_featured_patch_plays_itself`).
- [x] A slider changes the sound and its value in words (`a_control_turns_while_the_patch_plays`).
- [x] A patch that cannot be read gives its reason, and the page stays usable (`what_is_not_there_is_refused`, `nothing_open_is_silent_and_a_bad_patch_says_why`).
- [x] In a Chromium browser: Start, the sliders, Stop, and a second patch taking over all work, by keyboard too. Checked by hand.
- [x] In a Chromium browser: each featured patch plays from the library's list, one at a time, a patch plays from its own page, and a load can be cancelled. Checked by hand.
- [x] The four desktop views open at full size and link to their patch or module. Switching views keeps Polymeter playing. Starting another patch stops it.
- [x] On the front page each Play runs the patch itself with no recording download. The waveform appears on Play and disappears on Stop. The patch download stays available if the engine fails. Checked in Chromium.
- [ ] The same in Firefox, in Safari, and on a phone, with no dropouts. To check by hand.
