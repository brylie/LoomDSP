# Input and output

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-IO-01 | Audio output | Sends a signal to an interface channel or host output. | | M0 | FR-LIB-07 | Built (`core.io.audio-out`) |
| MT-IO-02 | Audio input | Brings audio from an interface channel or host input into the patch. | | M1 | FR-LIB-07 | Specified (`core.io.audio-in`, [audio input](../../design/audio-input.md)) |
| MT-IO-03 | Note input | Turns incoming notes into gate, pitch, and velocity signals, per voice. | | M0 | FR-LIB-07 | Built (`core.io.midi-note`: up to 16 voices, stealing modes, pressure, and timbre; [polyphony](../../design/polyphony.md#note-input-mt-io-03)) |
| MT-IO-04 | Controller input | Outputs a chosen MIDI controller, pitch bend, or aftertouch as a signal. | Smoothing | M1 | FR-LIB-07 | Built (`core.io.midi-controller`, [M1 modules](../../design/p1-modules.md#controller-input-mt-io-04)) |
| MT-IO-05 | Expression input | Outputs per-note pressure, timbre, and slide as signals. | | M2 | FR-VOICE-04 | Built as outputs of Note input, `pressure` and `timbre` (slide is the same MPE dimension), so that expression follows the same voices as the notes ([polyphony](../../design/polyphony.md#note-input-mt-io-03), rule 28). No separate module. |
| MT-IO-06 | Note output | Builds outgoing notes from gate, pitch, and velocity signals. | | M3 | FR-MIDI-04 | Planned |
| MT-IO-07 | Controller output | Sends a signal out as a MIDI controller value. | | M3 | FR-MIDI-04 | Planned |
| MT-IO-08 | Key state | Reports whether a given key is held, or how many keys are held. | | M3 | New | Built (`core.io.key-state`, [note effects and players](../../design/note-effects.md#key-state-mt-io-08)) |
| MT-IO-09 | OSC input and output | Receives or sends values over Open Sound Control. | | M4 | FR-MIDI-05 | Planned |
| MT-IO-10 | Hardware CV | Exchanges DC-coupled control voltages with modular hardware through an audio interface. | | M3 | New | Planned |
