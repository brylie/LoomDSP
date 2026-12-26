# Personas and Use Cases

## Personas

### Mira, the sound designer

- Uses Bitwig and Reaktor. Comfortable with modular concepts. Does not write Rust.
- Wants to build unusual instruments fast and keep them as presets.
- Pain today: her Grid patches only work inside Bitwig. She cannot share them with people who use other DAWs.
- Needs: fast patching, good visual feedback (scopes, meters), modulation everywhere, reliable save and load.

### Tomas, the live performer

- Plays electronic sets with a laptop and MIDI controllers.
- Wants a small number of large, clear controls on stage. He does not want to see cables during a show.
- Pain today: complex setups are fragile. CPU spikes cause dropouts.
- Needs: performance mode with a locked panel, MIDI learn, fast preset switching without clicks, rock-solid audio.

### Aino, the instrument builder

*Deferred persona: Aino's main need, plugin export, is not scheduled. Her patching and panel needs are still served.*

- A developer who sells or gives away plugins. Knows some DSP.
- Wants to prototype by patching, then ship a plugin without rewriting it in C++.
- Pain today: RNBO costs money and needs Max. Writing JUCE code is slow for experimentation.
- Needs: export to CLAP, VST3, and standalone (WAM2 later); control over plugin metadata and parameters; a clean, branded panel; a stable patch format for version control.

### Leo, the module developer

- A Rust programmer interested in DSP.
- Wants to write a new filter or oscillator and have it appear in the module browser.
- Needs: a documented module SDK, a test harness, examples, and a clear contribution process.

### Sanna, the educator

- Teaches sound synthesis at a university or in workshops.
- Wants students to open a link in a browser and start patching. No installs.
- Needs: browser version, example patches, visible signal flow, the ability to open a sub-patch and see how it works.
- Note: Sanna is the main reason for the web target, a first-class target whose build is deferred ([UI design goal 3](../design/ui-layer.md#design-goals)). Until then, she can use the desktop app with example patches.

### Ilmari, the generative musician

- Makes ambient and electronic music, both recorded and live.
- Builds systems that play themselves: loops that shift against each other, slow modulation, random variation, sections that change on their own.
- Pain today: in a DAW, arrangement lives on a fixed timeline. Clip launchers have next actions, but they cannot respond to logic, such as "after this group has looped four times, move on".
- Needs: loopers, polymetric sequencers, modulators, randomness, counters and logic, scenes, and a canvas that shows what the system is doing.

### Eero, the musician who uses a screen reader

- Blind since childhood. Makes electronic music and sound design with a DAW and a screen reader (VoiceOver on a Mac, or NVDA on Windows), and plays a MIDI keyboard and a controller.
- Wants to build and change patches as quickly as a sighted user, and to understand a patch someone else made.
- Pain today: most modular software draws its graph as a picture with nothing behind it for a screen reader. Where an app does expose its controls, it exposes them one at a time, so learning what connects to what means visiting every knob of every module.
- Needs: an overview first (how big the patch is, where the sound comes from and where it goes), then a way to follow one signal from module to module, and only then the controls of the module they stop at. Short names first and details after a pause, so the screen reader is not slow to listen to.

## Key use cases

Each use case links to the requirements that enable it.

### UC1. Build an instrument from primitives (Mira, Sanna)

1. Create a new patch.
2. Add an oscillator, a filter, an envelope, and an output. Patch a phase into the oscillator only to share or bend one.
3. Connect them. Hear sound immediately while patching.
4. Add a feedback path from the filter output back to its input with a one-sample delay.
5. Save the patch.

Requirements: FR-GRAPH-*, FR-MOD-*, FR-CANVAS-*, FR-LIB-*, FR-FILE-01.

### UC2. Encapsulate and build a panel (Mira, Aino)

1. Select a group of modules and collapse them into a sub-patch called "Voice".
2. Expose four internal parameters as sub-patch inputs.
3. Open the panel editor. Place four knobs and a waveform display. Bind them to the exposed parameters.
4. Hide the cable view.

Requirements: FR-ENCAP-*, FR-PANEL-*.

### UC3. Perform live (Tomas). Highest priority use case

1. Open a saved set of instruments in performance mode.
2. The app recognises the connected MIDI controllers and loads their saved mappings.
3. Map any new knobs with MIDI learn.
4. Play notes. Sync tempo to external MIDI clock. Switch between presets and patches mid-set without clicks.
5. Tweak the patch structure during a break without any dropout.
6. If something goes wrong, hit "panic" to silence all notes instantly.

Requirements: FR-PERF-*, FR-MIDI-*, NFR-RT-*.

### UC4. Export to a desktop DAW (Aino). Deferred

1. Choose "Export > CLAP" or "Export > VST3".
2. Set the plugin name, vendor, and category. Pick target platforms.
3. Install the plugin. Load it in a DAW. Automate its parameters.

Requirements: FR-NATIVE-*.

### UC5. Export a standalone performance app (Aino). Deferred

1. Choose "Export > Standalone".
2. Get an app that opens straight into the instrument's front panel, with audio and MIDI settings.
3. Share it with a performer who does not use Kudelma.

Requirements: FR-NATIVE-08.

### UC5b. Export to the browser (Sanna)

1. Choose "Export > Web Audio Module".
2. Get a folder that can be hosted on a static web server.
3. Load it in a WAM2 host and play it.

Requirements: FR-WAM-*, NFR-WEB-*.

### UC6. Add a new module (Leo)

1. Create a module crate from a template.
2. Implement the processing trait and describe ports and parameters.
3. Run the provided test harness.
4. Register the module so it appears in the library.

Requirements: FR-SDK-*.

### UC7. Learn from a shared patch (Sanna)

1. Open a patch from a URL in the browser (deferred web target), or open a shared patch file in the desktop app.
2. Step into each sub-patch to see how it works.
3. Probe any cable with a scope.

Requirements: FR-FILE-*, FR-ENCAP-04, FR-VIS-*.

### UC8. Build a self-arranging system (Ilmari). Grid-centred arrangement

Goal: play group A round robin, each loop twice. After two rounds, play group B the same way. Then return to A. A clip launcher cannot do this.

1. Add a Looper Group for part A with four audio cycles, and record or load a short phrase into each.
2. Set it to play each loop twice, and to report "done" after two rounds.
3. Add a second Looper Group for part B, set up the same way.
4. Add a Song Sequencer (a counter and a step select) with two steps, A and B. Connect each group's "done" output to the song sequencer, and its outputs to the groups' "enable" inputs.
5. Add a polymetric step sequencer with lanes of 5, 7, and 16 steps, driving a synth voice and a filter.
6. Press play. Part A rotates through its loops, part B takes over after two rounds, and the song returns to A. The sequencer's lanes drift against each other throughout.
7. Open the Looper Group to see how it works: cycles, a clock divider, a counter, and a step select. Change its rule, for example to pick the next loop at random, and save it as your own abstraction.

Requirements: FR-LIB-14, FR-LIB-20 to FR-LIB-24. Decisions: ADR-0011, ADR-0012. Specification: [arrangement](../design/arrangement.md).

### UC9. Share a patch with credit and a licence (Mira)

1. Set "Your name" and a default licence once, in preferences. The licence chooser asks two plain questions: may others change it, and may they use it commercially.
2. Make a patch with a friend. Add the friend as a second author, and tags such as `drone` and `ambient`.
3. Post the patch file. Whoever opens it sees both authors, the tags, and the licence, with a link to what it allows.
4. A month later, filter the patch browser by the `drone` tag to find it again among many patches.
5. Someone else changes the patch and shares it on. Both original authors stay credited, and their name is added after them.

Requirements: FR-FILE-08 to FR-FILE-10, FR-SHARE-06, FR-SHARE-07, FR-NATIVE-09. Decision: ADR-0023. Specification: [patch metadata](../design/patch-metadata.md).

### UC10. Sequence chords and note clips (Ilmari, Tomas)

Goal: a chord progression and a set of note clips play an 8-voice instrument, and patched logic decides which clip plays next. In a clip launcher a clip is a closed box. Here a clip is a module: its notes can go through note effects, its chords can follow the patch scale, and any patched rule can pick what comes next.

1. Add a Chord Sequencer with eight steps. Write a progression by name: C major, A minor 7, F major 7, G 7. Write the last step as "the fifth chord of the scale" instead of by name.
2. Connect it to an 8-voice synth voice. When the chord changes, notes the two chords share keep sounding on the same voice, so their envelopes do not restart.
3. Add a Strum between them, so each chord rolls from the lowest note to the highest.
4. Add a polyphonic Note Cycle, 4 bars long. Record a melody with overlapping notes into it from a MIDI keyboard, quantised to the beat. Fix two notes by hand in its note editor.
5. Copy the phrase into a Phrase Sequencer, and make three variations of it there. A cable from its Start to its Next plays them round robin, while the chord sequencer runs on.
6. Change the patch scale with a trigger. The step written as a scale step follows the new scale. The steps written by name stay as written.
7. Send the same notes out as MIDI to a hardware synth.

Requirements: FR-SIG-08, FR-VOICE-01 to FR-VOICE-04, FR-LIB-13, FR-LIB-19, FR-LIB-20, FR-LIB-21, FR-LIB-29, FR-MIDI-04. Open questions: OQ-15 (recording); OQ-16 (how notes travel on cables) is settled by ADR-0038. Specifications: [polyphony](../design/polyphony.md), which follows this use case's chord sequencer and note cycle end to end, [Note Cycle](../design/note-cycle.md), [Phrase Sequencer](../design/phrase-sequencer.md), [note editor](../design/note-editor.md), [arrangement](../design/arrangement.md), and [scale and tuning](../design/scale-and-tuning.md).

### UC11. Trace the signal path of a patch by ear (Eero, Sanna)

A sighted user glances at the canvas and sees what connects to what before looking at any knob. This use case gives the same overview to someone who listens to the patch's structure instead of looking at it, and to anyone who wants a quick text outline of a large patch.

1. Open a shared patch with the screen reader on. Open the outline with one key. Hear its first line: the patch name, how many modules it has, how many feedback loops, and how many modules are not heard.
2. Move down the outline. Hear the modules in the order the signal flows, from the sources to the output, one short line each: "Saw. From Phase. To Multimode Filter."
3. Hear where a feedback loop starts and ends, and which modules modulate which parameters, although modulation has no cables (ADR-0014).
4. Stop at the filter. Jump to what feeds it, then back. Jump to what it feeds, picking from a short list because it feeds two modules, and on to the output, without passing through any control.
5. Press Enter on the filter, and land on its tile on the canvas, on its first control. Change the cutoff. Return to the outline where you left it.
6. A sighted user beside them sees the same map drawn small, with the part of the patch in the window marked, and drags that mark to pan the canvas to another part of a large patch.

Requirements: NFR-UX-06, NFR-UX-07, FR-CANVAS-13, FR-CANVAS-06. Specification: [canvas accessibility](../design/canvas-accessibility.md). Research: [overviews of node-link diagrams for screen reader users](../research/2026-11-screen-reader-graph-overviews.md).

### UC12. Shape a long piece over song time (Ilmari)

Goal: a track several minutes long, for an album, whose sound changes over its whole length along curves the musician draws. The patch still plays and arranges itself; the lanes shape it from bar 1 to the end.

1. Open the Automation dock along the bottom of the window. With no lanes yet, press Add lane. An Automation module appears next to the others, and its first lane waits for a name. Type "Pad filter".
2. Drag from the lane's header onto the pad filter's Cutoff knob. The lane now drives it, and its header says so.
3. Fit the song in view, and draw the filter opening slowly over the first 64 bars, then closing at the end.
4. Add more lanes: "Delay mix", "Drum thin", "Reverb size". Keep the one being drawn large and the others small. Collapse the drum lanes while working on the pads.
5. Click bar 120 on the ruler, so playback starts there, and listen to the bridge without playing from bar 1.
6. Months later there are 40 lanes across five Automation modules. They are all in the dock, numbered 1 to 40, with their names.
7. A screen reader user moves through the lanes by name, goes inside one, and moves its points by the beat with the arrow keys.

Requirements: FR-LIB-16, FR-LIB-19, FR-LIB-31, NFR-UX-02. Decision: ADR-0077. Specification: [automation lanes](../design/automation-lanes.md).

### UC13. Play an orchestra that is calculated, not recorded (Ilmari, Mira)

Goal: acoustic instruments that are part of the patch, and answer whatever moves them.

1. Ilmari adds a Bowed strings module and picks Viola. He plays it from his keyboard, and it sounds like a viola with no other cable.
2. He patches a slow LFO to the bow speed. The viola now bows itself, back and forth. A second LFO moves the bow towards the bridge, and the tone turns glassy.
3. He switches from *legato* to *pizzicato* and back while the patch plays.
4. He adds a flute whose breath follows a random source, a marimba on a Euclidean rhythm, and a section of eight cellos. The audio load stays low.
5. He lets the flute run out of breath. It plays in phrases now, and when it breathes in, the marimba answers.
6. Mira opens the patch. It is a few kilobytes, with no sample library to find or buy.

Requirements: FR-LIB-32, NFR-PERF-01, NFR-PERF-09. Specification: [physical instruments](../design/physical-instruments.md).
