# Audio QA Harness Specification

Tools that let tests, scripts, and QA agents check what the app actually plays, so safety checks on the final output do not depend on a person listening.

- **Kind:** living specification.
- **Status:** Stepped test output, Recording the whole run, and `kudelma analyze`: Implemented. Agreed and built in [#320](https://github.com/brylie/LoomDSP/pull/320). Device capture: Implemented. Agreed and built in the pull request that adds `kudelma capture`. Virtual MIDI controllers: agreed and built for [#26](https://github.com/brylie/LoomDSP/issues/26); run on macOS, not yet on Linux. Measuring DC (the low-pass DC): Implemented. Agreed by Brylie on 2026-11-27 and built for [#789](https://github.com/brylie/LoomDSP/issues/789). Offline render: Implemented. Agreed and built in the pull request that adds the section. Finding silences: Implemented. Agreed by Brylie on 2026-12-12, for the long-run check of the practitioner review, and built in the pull request that adds the section.
- **Decision behind it:** None. It builds on [output safety](output-safety.md) (ADR-0019), the [control channel](control-channel.md), and the `devices::Host` trait from the [preferences spec](preferences.md).
- **Use case and requirements:** Developer tooling. It protects UC3 (perform live), FR-PERF-08, NFR-SND-02, and NFR-SND-03 by testing them in the app, not only in the engine.
- **Background:** [Output safety explainer](../learn/output-safety.md).
- **Issues:** Virtual MIDI controllers come from the manual check of [#26](https://github.com/brylie/LoomDSP/issues/26) (MIDI inputs on and off). Stepped test output [#318](https://github.com/brylie/LoomDSP/issues/318), Recording the whole run [#319](https://github.com/brylie/LoomDSP/issues/319), `kudelma analyze` [#317](https://github.com/brylie/LoomDSP/issues/317). Comes from [#200](https://github.com/brylie/LoomDSP/issues/200) (the listening checks for output safety). Related: [#130](https://github.com/brylie/LoomDSP/issues/130) (a meter or warning for the final output).
- **Code:** stepped output: `AudioOutput::stepped` and `Tape` in `crates/kudelma-host-desktop/src/stepped.rs`, offered by the fake host in `crates/kudelma-app/src/devices.rs`. App tests: `crates/kudelma-app/src/qa_tests.rs`. Recording: `Recorder` in `crates/kudelma-host-desktop/src/record.rs`, owned by `settings::Rig`. Measurements: the `kudelma-analysis` crate, `crates/kudelma-analysis/src/lib.rs`. `kudelma analyze`: `crates/kudelma-cli/src/analyze.rs`, tests in `crates/kudelma-cli/tests/analyze.rs`. Capture: `Capture` in `crates/kudelma-host-desktop/src/capture.rs`, its loopback tests in `crates/kudelma-host-desktop/src/device_tests.rs`, and `kudelma capture` in `crates/kudelma-cli/src/capture.rs`, tests in `crates/kudelma-cli/tests/capture.rs`. Offline render: `crates/kudelma-cli/src/render.rs`, tests in `crates/kudelma-cli/tests/render.rs`. Virtual MIDI: `VirtualController` in `crates/kudelma-host-desktop/src/virtual_midi.rs`, `kudelma midi-port` in `crates/kudelma-cli/src/midi_port.rs`, the fake host's `real_midi` option in `crates/kudelma-app/src/devices.rs`, and the ignored tests `closing_a_real_input_releases_its_held_notes` (`kudelma-host-desktop`) and `turning_a_real_input_off_releases_its_notes_and_is_saved` (`kudelma-app`, `settings.rs`).

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"Output safety is the most important promise the app makes on stage. I want every pull request to prove it still holds in the app, not only in the engine. A QA agent should be able to run a patch, open another one, and get numbers back: how loud, any clipping, any click, any DC."

Today the engine tests cover every output safety rule (see the [acceptance criteria](output-safety.md#acceptance-criteria)). What they cannot see is the app around the engine:

| Gap | Why it is not tested today |
|---|---|
| The `--output-safety` flag and the saved preference reach the engine. | Engine tests build the engine directly. |
| Opening a patch, New, quit, and a device change give no click. The old engine fades out, the stream stops, and a new engine fades in. | `App::process` throws its output away. The `--fake-audio` clock runs on a timer, so a test can only sleep and hope. `--record` stops at the first Open. |
| Peak, clipping, steps, and DC of what the app played. | Only by hand, with a recording and a script outside the project. |

## Behaviour

### Stepped test output

A fake audio output for Rust tests in `kudelma-app`, offered through the `devices::Host` fake. Nothing plays it by itself. The test calls `step(frames)`, and the output plays the current engine for that many frames, in blocks of the device's buffer size. It keeps every sample it plays, on a tape the test can read.

| What the app does | What the stepped output does |
|---|---|
| Starts a stream (a new engine) | The next `step` plays the new engine. |
| Stops a stream (Open, New, quit, device change) | Plays the old engine until it reports silence and then the usual extra silent buffers, or until the stop limit is reached: the stop limit of output safety rule 14 (100 ms, or 10 ms plus four blocks if that is longer) as frames at the stream's rate, rounded up to whole blocks. Then the stream ends. A stream cut at the limit ends with its last samples as they were. The tape is not filled with zeros, so the cut fails the click check of rule 4. |
| Changes the output safety mode | Nothing special. The next `step` plays the dip and the new mode. |

The tape is one list of stereo samples for the whole test, across every stream, in the order they were played. Each stream's start is marked on the tape by its frame index, so a test can look at the frames around a switch.

### Recording the whole run

Today `--record out.wav` saves one stream and stops when another patch is opened. With this change the recording belongs to the app, not to one stream. It keeps going across Open, New, a device change, and a mode change, and it ends when the app quits.

The file holds what the app sent to the output, stream after stream. It does not add the silence between streams, because the length of that gap depends on the machine.

A QA script on the control channel can then check a patch switch in the real app:

```text
{"cmd":"toolbar","button":"hold"}
{"cmd":"wait","ms":1000}
{"cmd":"open","path":"patch-library/patches/fm-feedback.ron"}
{"cmd":"toolbar","button":"hold"}
{"cmd":"wait","ms":1000}
{"cmd":"open","path":"patch-library/patches/sine.ron"}
{"cmd":"wait","ms":500}
{"cmd":"quit"}
```

```sh
kudelma-app patch-library/patches/sine.ron --fake-audio --record /tmp/switch.wav --control-script switch.jsonl
kudelma analyze /tmp/switch.wav
```

### `kudelma analyze`

A `kudelma` subcommand that reads a WAV file (16-bit, 24-bit, or 32-bit float) and prints measurements for each channel:

| Measurement | Meaning |
|---|---|
| Length | In frames and seconds, with the sample rate. |
| First sample | So a fade-in from 0 can be seen. |
| Peak | Largest absolute sample, linear and in dBFS, with its time. |
| Over the ceiling | Samples larger in size than the output safety ceiling (-1 dBFS). |
| At full scale | Samples of size 1.0 or more, which is what a hard clip leaves. |
| Not finite | NaN and infinite samples. The other measurements leave them out (see below). |
| Largest step | Largest difference between two neighbouring samples, with its time. A click shows up here. |
| DC | The mean of the whole part, and the low-pass DC: the largest size of the signal after a second-order 1 Hz low-pass, from 1 s into the part (see [Measuring DC](#measuring-dc)). |
| RMS | The level, linear and in dBFS. |
| Longest quiet stretch | Once for the whole file, not per channel: the longest stretch in which no channel reaches the quiet level, with its length and the time it starts (see [Finding silences](#finding-silences)). |

Options:

| Option | Effect |
|---|---|
| `--from SECONDS`, `--to SECONDS` | Measure only this part of the file, for example after a fade-in. |
| `--json` | Print JSON instead of text, for scripts and agents. |
| `--max-peak X`, `--max-step X`, `--max-dc X` | Checks. When one fails, the command says which, and exits with status 1. `--max-dc` compares the low-pass DC. |
| `--max-silence SECONDS` | A check: fails when the longest quiet stretch is longer than this. |
| `--silence-below DBFS` | The quiet level, in dBFS. Default -60. |

**Exit status.** 0 when every check given passes, 1 when one fails, and 2 when the run could not measure. When the file cannot be read, an option is not usable, or `--max-dc` is given for a part of 1 s or less, the command exits with status 2. Unusable options are a NaN or infinite time, limit, or quiet level, and `--from` after `--to`. *Why:* a script can then tell a failed check from a broken run. A NaN limit would also pass every check, because every comparison with NaN is false.

**NaN and infinite samples.** Peak, Over the ceiling, At full scale, DC, and RMS leave them out and measure the finite samples. Largest step compares only two finite neighbours, so a step next to a broken sample is not counted. The low-pass reads a broken sample as 0, so one NaN cannot stay in its state. Not finite counts them. Each check given (`--max-peak`, `--max-step`, `--max-dc`, `--max-silence`) fails for a channel with any such sample, whatever the other measurements say. With no checks, the file is only measured and the command exits with status 0. *Why:* the same rule as the module test harness ([rule 7](module-test-harness.md#rules)): a NaN in audio is always a bug, and broken audio must not pass a check because it was left out of the arithmetic.

**JSON.** `--json` prints every measurement as a number. JSON has no infinity, so a level of silence in dBFS (negative infinity) prints as `null`. No other measurement can be infinite, because broken samples are left out. The low-pass DC (`dc_low_pass`) is `null` when the part is 1 s or shorter, because the filter has not settled and there is nothing to measure. *Why not 0:* a script that read 0 would think the part has no DC. The longest quiet stretch is `quiet`, with `level_dbfs`, `seconds`, and `at`, beside `channels`.

### Finding silences

*Agreed (Brylie, 2026-12-12).*

A patch left to play for an hour can fall silent: every voice resting at once, or a fade that never comes back. The quiet level is `--silence-below` in dBFS, -60 by default, read as a linear size `10^(dBFS / 20)`. A frame is quiet when the size of every channel's sample is below that level. The longest quiet stretch is the longest run of quiet frames in the measured part. Its `seconds` is its length, and `at` is the time of its first frame, from the start of the file. With no quiet frame, `seconds` is 0 and `at` is where the part starts.

- **Every channel, not each one.** *Why:* the question is whether the listener hears nothing. A voice panned hard to one side leaves the other channel quiet while the music plays.
- **Sample by sample, not a level over a window.** *Why:* it needs no window length, and it can be checked by hand. Inside a tone louder than the level, a quiet stretch is shorter than half its cycle, so a check of T seconds can only miss a tone below 1 / (2 T) Hz: below 0.05 Hz for a check of 10 s.
- **A NaN or infinite sample is not quiet.** It breaks the stretch, and it fails `--max-silence` as it fails every check.

### Measuring DC

*Agreed (Brylie, 2026-11-27, [#789](https://github.com/brylie/LoomDSP/issues/789)).*

`--max-dc` checks the low-pass DC. The signal goes through two one-pole low-pass stages in series, each with a cut-off of 1 Hz:

```text
a  = 1 - exp(-2 pi fc / fs)       fc = 1 Hz, fs = the sample rate
y1 = y1 + a (x  - y1)
y2 = y2 + a (y1 - y2)
```

Both stages start at 0. The low-pass DC is the largest size of `y2`, kept with its sign, from 1 s into the measured part to its end. The first second is skipped while the filter settles: one stage's time constant is 1 / (2 pi fc), about 0.16 s, so 1 s is about six of them. A part of 1 s or less has no low-pass DC.

*Why a low-pass and not a mean over a window:* a window that holds a part of a tone's cycle has a mean of up to A / (pi f T) for a tone of peak A and frequency f, and a window that slides one sample at a time finds the worst phase. Middle C at peak 0.3, in a 100 ms window, reads about 0.002, so the old check failed on almost every played note with no DC in it. A second-order low-pass cuts a steady tone by about (fc / f)^2, and lets real DC through unchanged. It is also close to what the output safety DC blocker reacts to.

Measured at 48 kHz, peak 0.5, with no DC:

| Tone | Low-pass DC |
|---|---|
| 1 kHz | 0.000006 |
| 261.6 Hz | 0.00003 |
| 40 Hz | 0.00045 |
| 20 Hz | 0.0015 |

The 40 Hz and 20 Hz figures include what is left at 1 s of the filter's answer to the tone's start. The steady figures alone would be 0.0003 and 0.0013.

**Known limits.**

- A steady tone near 20 Hz at peak 0.5 reads over 0.001.
- A tone that starts or stops abruptly after `--from` reads more than a steady one. A 40 Hz tone at peak 0.5 that starts at the phase of a sine reads about 0.005, and about 0.004 with a 5 ms attack. At 261.6 Hz it reads about 0.0007, at 1 kHz about 0.0002. *Why:* a sine switched on at phase 0 has a net area of about A / (2 pi f) in its first half cycle. That is real low-frequency content, and the DC blocker reacts to it too, so the reading is not wrong. **Rule for a check:** play the note on before `--from`, and hold it to the end of the part. The filter sees nothing before `--from`, starts there, and DC is read from 1 s after it, so a note already playing at `--from` has settled by then. A note that starts or stops after `--from` can read high.
- A short DC fault reads smaller than its size. A 100 ms burst of 0.5 reads about 0.11. The old window found such a burst at full size, but it could not tell DC from a tone, which is the worse fault for a check.

The measurements are functions in `kudelma-analysis`, so the app tests of the stepped test output and `kudelma analyze` measure in the same way. *Why a crate of their own:* `kudelma analyze` ships with the `kudelma` tool, and the module test harness in `kudelma-test` should not ship with it.

### Device capture

*Why:* `--record` saves what the engine rendered, before the device. It cannot see what happens after: a stream stopped before the device played its last buffers, a device that goes silent after a rate change, a gap at a device change. In the manual check for #26, Open with 4096-frame buffers clicked because a fixed 100 ms stop limit cut the stream before the fade reached the device. The `--record` file was clean, and only ears caught it.

A loopback device closes that gap. It is a virtual device whose output is also an input: what an app plays into it can be recorded from it, sample for sample.

| System | Loopback device |
|---|---|
| macOS | BlackHole (free, MIT licence), or any aggregate device that loops back. |
| Linux | A PipeWire or PulseAudio null sink, captured from its monitor; or ALSA `snd-aloop`. |
| Windows | Not covered yet. WASAPI loopback capture of an output is a different API in `cpal`; add it when a check needs it. |

A new `kudelma` subcommand records an input device to a WAV file:

```sh
kudelma capture --device <part of name> -o out.wav --seconds N
```

| Option | Effect |
|---|---|
| `--device NAME` | Case-insensitive part of the input device name, as for `kudelma play`. Required. *Why:* the default input is usually a microphone, which is never what a QA run wants. |
| `-o FILE`, `--output FILE` | The WAV file to write: 32-bit float, stereo, at the device's rate. |
| `--seconds N` | How long to record. Required. |
| `--sample-rate HZ` | Ask the device for this rate. The device default otherwise. |

The file holds the device's first two channels. A mono device is written to both. When the first frames have arrived, `kudelma capture` prints one line to stderr, `Capturing "<device>" at <rate> Hz`, so a script can wait for it before it starts the app. The length (`--seconds`) counts from then. A running stream can take seconds to deliver its first frames (about 2 s with the ALSA plugin for PulseAudio), and audio played before them is not captured. If none arrive in 10 s, the run is broken (status 2). `kudelma devices` also lists audio inputs, so the name can be found.

A QA run starts the capture, plays the app into the loopback output, and checks the file with `kudelma analyze`:

```sh
kudelma capture --device blackhole -o /tmp/device.wav --seconds 6 2> /tmp/capture.log &
capture=$!
until grep -q Capturing /tmp/capture.log; do
  # A capture that failed to start never prints the line.
  kill -0 "$capture" 2>/dev/null || { cat /tmp/capture.log; wait "$capture"; exit $?; }
  sleep 0.1
done
kudelma-app examples/dev/check-dc.ron --output-safety off --device blackhole --sample-rate 48000 --buffer 4096 --control-script open-and-quit.jsonl
app=$?
wait "$capture"
captured=$?
# A failed app or a broken capture leaves a file that proves nothing.
if [ "$app" -ne 0 ] || [ "$captured" -ne 0 ]; then cat /tmp/capture.log; exit 2; fi
kudelma analyze /tmp/device.wav --max-step 0.01
```

**Exit status.** 0 when the file was written with every frame. 2 when the device cannot be opened or delivers no frames in 10 s, the file cannot be written, frames were dropped, or the input stream reported an error (such as the device going away). *Why:* a dropped frame is a jump in the file that the device never played, so a step check on it would fail for the wrong reason. A script can tell a broken run (2) from a failed check in `kudelma analyze` (1).

**Relation to audio input (#29).** Capture is a development tool, not audio input for patches. It opens a `cpal` input stream in `kudelma-host-desktop` and writes it to a file through the same ring and writer thread as `--record` (`Recorder`). Nothing reaches an engine, and there is no Audio In module. When #29 is built, it can reuse the device lookup and the input stream setup, but it has its own spec: latency, channel routing, and running input and output on two clocks are design questions for patches, not for this tool.

**Clock drift.** A loopback device has one clock for both sides, so capture and playback cannot drift apart. When the input and output are different devices (an interface's output wired to another device's input), their clocks drift a little. Capture never resamples (rule 10). The checks of `kudelma analyze` (peak, step, DC) do not compare the capture with anything sample by sample, so drift does not change them. For the same reason, a capture is never compared sample by sample with a `--record` file or a reference render: the device adds latency, and the start time depends on the machine.

**CI.** The Loopback capture job runs the stop that must fade out (`a_stop_with_large_buffers_fades_out_on_the_device`) on an Ubuntu runner. It starts PipeWire, loads a null sink (`pactl load-module module-null-sink`), makes it the default sink and its monitor the default source, and sets `KUDELMA_LOOPBACK=pipewire`, so `cpal` plays and captures through the PipeWire ALSA plugin. It passed ten runs out of ten. The test waits for the capture's first frames before it plays, because some inputs take seconds to start. Three limits, found on the runner in October 2026:

- **The cut check does not run in CI.** On PipeWire, its partner test (`a_fixed_100_ms_stop_limit_shows_as_a_cut`) fails: the ALSA plugin plays out what it was handed after a stream closes, so a stop never cuts there. The job can still catch a missing fade, but not a stop cut too early. That check still needs a loopback that cuts, such as BlackHole on macOS.
- **Dropouts inside the stream are printed, not failed.** Now and then the runner's PipeWire delivers one 512-frame quantum of silence in the middle of the stream, and then the level again, while neither stream reports an error (#361). The stop test checks only the steps from the last sample at the held level on, where the fade is, and prints any dropout before it, with the output's overruns and stream errors. *Why:* the test guards the stop fade (ADR-0019). A gap in the runner's sound server is not a stop that clicked, and failing on it made the job flaky. A dropout that Kudelma causes would show as an overrun or a stream error in that line.
- **PulseAudio is not used, because Kudelma clicks on it.** With PulseAudio and its ALSA plugin, the capture took about 2 s to start, and two real faults showed up. At the start, the first 9 ms of the 10 ms fade-in never reached the sink: the capture jumps from 0 to 0.45. At the stop, the queue in the sound server holds more than the 2 silent buffers the stop waits for (`SILENT_BUFFERS_BEFORE_STOP`), so the fade was cut at 0.32. An extra 500 ms wait before the stop let the fade play out. Fixing this (waiting for the device's real latency) is a follow-up issue. Once it is fixed, both tests can run on a PulseAudio null sink in CI, where the cut check can fail.
- **No other systems.** macOS runners have no loopback device, and Windows capture is not covered yet (see the table above).

### Virtual MIDI controllers

A way for tests and scripts to play the app through a real MIDI input, with no hardware. It uses a *virtual MIDI port*: a MIDI source that a program creates in the operating system's MIDI service. Other programs see it in their list of MIDI inputs, just like a controller plugged in by USB. The app opens it through the same `midir` code it uses for hardware, so `MidiConnection::close` and the release of held notes are tested for real.

Virtual ports exist on macOS (CoreMIDI) and on Linux (the ALSA sequencer, which needs the `snd-seq` kernel module). Windows has no virtual ports, so there virtual MIDI controllers are not available and the manual check still needs hardware.

It comes in three pieces, all built on one helper.

**The helper.** `VirtualController` in `kudelma-host-desktop`. `VirtualController::create(name)` creates a virtual MIDI source called `name`. It sends raw MIDI bytes, note on, and note off. `input_name()` finds the name the app's MIDI input list shows for it. That name is `name` on macOS, but on Linux ALSA adds the client name and a port number, such as `Kudelma virtual:Pad 128:0`. Dropping the helper sends a note off for every note it holds, then removes the port. On other systems `create` returns an error that says virtual ports need macOS or Linux.

**The command.** `kudelma midi-port NAME`: creates a virtual controller, prints the input name the app will show, and plays what it reads on standard input, one line at a time:

| Line | Effect |
|---|---|
| `on NOTE [VELOCITY]` | Note on. Velocity 1 to 127, 100 if not given. |
| `off NOTE` | Note off. |
| `wait MS` | Waits this many milliseconds before the next line. |
| empty, or starting with `#` | Nothing. |

`NOTE` is a MIDI note number, 0 to 127. `--channel N` picks the MIDI channel, 1 to 16, 1 if not given. At the end of input (Ctrl+D in a terminal), the command sends a note off for every note it still holds, removes the port, and exits with status 0. A line it cannot read, as a step or as UTF-8 text, is reported on standard error with its line number, and skipped. If reading standard input itself fails, the command releases held notes and exits with status 1, so a script never passes with lines left unplayed. If the port cannot be created (Windows, or Linux without the ALSA sequencer), the command says why and exits with status 2.

A person types the lines in a terminal to play the app by hand. A script pipes them in. Example, for the manual check of #26:

```sh
kudelma midi-port "Kudelma Pad"     # terminal 1: leave it running, type "on 60" later
kudelma midi-port "Kudelma Keys"    # terminal 2
kudelma-app patch-library/patches/subtractive.ron   # terminal 3, started after the ports
```

**The tests.** Ignored by default, like the device tests in `kudelma-host-desktop`, because they need the operating system's MIDI service, and CI machines usually have none. They run with `cargo test -- --ignored` on macOS, and on Linux with the ALSA sequencer.

- A `kudelma-host-desktop` test: a virtual controller plays a note into a `MidiConnection`, and `close` releases it in the engine.
- A `kudelma-app` test that repeats the fake-host test of turning a MIDI input off, through real ports. The fake host gets an option to list and open real MIDI inputs, but only those whose names contain a given text, so the test never opens the controllers on the developer's desk. Audio stays fake (the timer output). The test creates two virtual controllers with names unique to the run, Keys and Pad, and starts the app with `App::boot_with`. It holds a note on Pad, sends `settings::Message::Midi(Pad, false)`, and checks that the note is released, Keys still plays, audio did not stop, and the preferences file has Pad in `midi.off`.

**How the app sees a virtual port.** As any other MIDI input, by its full name. The app reads the list of inputs when it starts and when the Preferences window opens, and opens inputs only at start. So a port must exist before the app starts. A port created later shows in the Preferences list when the window is next opened, and a check box turned on there opens it. A port removed while the app runs is like a controller unplugged: nothing plays from it, and there is no hot-plugging yet (FR-MIDI-08).

### Offline render

`kudelma render PATCH -o FILE` plays a patch into a WAV file faster than real time (FR-GRAPH-06). `--note` gives the notes, which play one after another, and `--block` the buffer size, which does not change the result.

The engine's MIDI queue holds 1024 events. When more than that fall in one buffer, the command stops before it creates the file, so an older file stays as it was. It exits with status 1 and says what helps: a smaller `--block`, or fewer notes at once when one frame alone has too many events (rule 14).

## Rules

1. **Time in the stepped output is counted in frames, never in wall-clock time.** A stop that waits for silence waits a number of frames. *Why:* the same test then gives the same tape on a fast laptop and a busy CI machine, and it needs no sleeps.
2. **The stepped output runs the app's real code paths.** Tests reach it through `App::new` and `App::update`, with the same `Args`, preferences file, and messages the window sends. *Why:* the gap we want to close is the app's wiring. A test that builds its own engine would miss it.
3. **The same test gives a bit-identical tape.** *Why:* determinism is a hard rule for the engine. It lets a failing tape be compared with a passing one, and saved as a reference when that helps.
4. **Click checks are relative to the patch.** At a switch, the old stream ends at 0 and the new stream starts at 0. No step in the fade-out is larger than the largest step in the 100 ms before the switch, and no step in the fade-in is larger than the largest step in the 100 ms after it. Each limit has a margin of one fade step times the peak of that 100 ms, because the fade gain moves as well as the signal. *Why:* a fixed limit would fail on bright patches and pass clicks on quiet ones. The fade-in plays the new patch, so it is compared with the new patch: a sine followed by an FM patch must not fail because the FM patch is brighter.
5. **The recording is what was sent to the output, nothing more.** No silence is added between streams, and the file does not mark where a stream starts. *Why:* the gap depends on the machine and the device, and adding it would make files differ from run to run. Rule 4 is checked on the tape of the stepped test output, which marks each stream's start. A recording gives a coarser check: `kudelma analyze` reports the largest step in the whole file, or between `--from` and `--to`, so a click at any switch shows up there. It does not find switches or apply rule 4 to each one.
6. **A recording keeps one sample rate.** If a new stream runs at a different rate (a device change), the recording ends, and the status bar and stderr say why. When the app restarts audio by itself, because a device changed its own rate or a lost device came back at another rate, the line about the device follows that reason on the status bar instead of replacing it. *Why:* a WAV file has one sample rate. Resampling would change the very samples we want to check.
7. **Recording never waits on the audio thread.** The existing writer thread and its dropped-frame count stay. *Why:* real-time safety (hard rule 1).
8. **`kudelma analyze` only measures.** It does not judge whether a sound is good. Checks pass or fail only on the limits given. *Why:* the same rule as `sample` on the control channel: tools measure, and a person or the test decides what is right for a patch.
9. **Measurements are plain arithmetic on the samples, or first-order filters run on them.** Peak is not oversampled. DC is a plain mean, and the low-pass DC is two one-pole stages in series ([Measuring DC](#measuring-dc)). *Why:* the numbers must be easy to check by hand, and must match what the engine's output safety stage limits (it also works on samples, not true peaks). A one-pole stage is one line of arithmetic per sample, so it can still be checked by hand. A plain mean over a window cannot tell a tone from DC (#789).
10. **Capture writes what the device delivered, nothing more** (device capture). It does not resample, align, trim, or fill gaps. Dropped frames and input stream errors are counted and reported, and make the run fail with status 2. *Why:* the point is to see what the device really did. Any repair would hide the very fault we look for.
11. **Capture never waits on the audio thread** (device capture). Its input callback only pushes into a ring, as `--record` does. *Why:* real-time safety (hard rule 1), and a slow callback could itself drop input.
12. **A virtual controller goes through the same MIDI code as hardware** (virtual MIDI). The app does not know or check that a port is virtual. *Why:* the point is to test the real path. A special case in the app would test something else.
13. **Tests that use virtual ports open only their own ports** (virtual MIDI). Their port names hold the process ID, and the fake host opens only inputs whose names contain it. *Why:* a test must not grab, or play into, the developer's real controllers, and two test runs at once must not see each other's ports.
14. **`kudelma render` never loses a note silently** (offline render). It counts the events in each buffer before it starts, note offs included. *Why:* a full queue drops a note on and plays a note off late, so the file would depend on the buffer size (hard rule 2), and nothing would say that notes are missing. A live engine cannot stop, so there the queue drops the event and counts it.

## Acceptance criteria

### Stepped test output

Each is a `kudelma-app` test that uses the stepped output, through `App::new` and `App::update`.

- [x] **Mode reaches the engine.** Given full-scale noise at gain 4, when the mode comes from `--output-safety`, and again from the preferences file, then Low latency and Clean never go over the ceiling, and Off has samples at full scale.
- [x] **DC through the app.** Given a Constant of 1.0 into Audio Out, then after 0.5 s every sample is under 0.001 in size in Low latency and Clean, and Off holds 1.0.
- [x] **No click on Open.** Given `sine.ron` with a held note, when `fm-feedback.ron` is opened and a note held, and then `sine.ron` is opened again, then each switch follows rule 4.
- [x] **No click on New, quit, or a device change.** The same check for each.
- [x] **No click on a mode change** from the preferences window: the output dips to 0 and comes back, with no step larger than rule 4 allows.
- [x] **Determinism.** Running the Open test twice gives bit-identical tapes.

### Recording the whole run

- [x] Given `--fake-audio --record FILE`, when a script opens two more patches and quits, then the file holds all three streams in order, and the app exits with status 0.
- [x] A change of device that changes the sample rate ends the recording, with a message in the status bar and on stderr.
- [x] A device at another sample rate that fails to start does not end the recording: the old device plays again, and its stream goes into the same file.
- [x] A device that changes its own sample rate while a recording runs ends the recording, and the status bar keeps "The recording stopped" before the rate-change line (`an_external_rate_change_keeps_the_recording_message`, #601).
- [x] A lost device that comes back at another sample rate while a recording runs ends the recording, and the status bar keeps "The recording stopped" before "is back" (`a_device_back_at_another_rate_keeps_the_recording_message`, #601).
- [x] A lost System default whose replacement runs at another sample rate, at once or when a device appears later, ends the recording, and the status bar keeps "The recording stopped" before "Now playing on" (`a_lost_system_default_at_another_rate_keeps_the_recording_message`, `a_lost_system_default_back_at_another_rate_keeps_the_recording_message`, #601).
- [x] The `--record` help text says when the recording ends. Standard WAV holds up to about 3 hours of stereo float audio at 48 kHz. Use the device capture on either side of a rate change to check what the device played. Longer recording formats belong with in-app recording ([#503](https://github.com/brylie/LoomDSP/issues/503)).

### `kudelma analyze`

- [x] Each measurement is a unit test in `kudelma-analysis` on small hand-made signals: a known peak, one step, a DC offset, a NaN.
- [x] `kudelma analyze` reads 16-bit, 24-bit, and 32-bit float files.
- [x] `--json` prints every measurement, and a test parses it.
- [x] A failed `--max-peak`, `--max-step`, or `--max-dc` check exits with status 1 and names the check. A passing one exits with status 0.
- [x] A NaN sample fails every check given; with no checks, the file is only measured.
- [x] A NaN or infinite time or limit, and `--from` after `--to`, exit with status 2.
- [x] **Tones are not DC** ([#789](https://github.com/brylie/LoomDSP/issues/789)). Sines with no DC at 40 Hz, 261.6 Hz, and 1 kHz, peak 0.5, pass `--max-dc 0.001` (unit tests in `kudelma-analysis`).
- [x] **Real DC still fails.** A sine with a small offset reads the offset, and a Constant of 1.0 into Audio Out with output safety Off reads 1.0 through the app (`dc_through_the_app`).
- [x] **The documented check passes on a played note.** `sine.ron` and `subtractive.ron` with a held note pass the limits of the `kudelma-cli analyze` command in [the command list](../dev/commands.md), read from that file (`qa_tests.rs`).
- [x] `--max-dc` on a part of 1 s or less exits with status 2 and says the part is too short; the low-pass DC is `null` in `--json`.
- [x] **Finding silences.** The longest quiet stretch is a unit test in `kudelma-analysis`: its length and start, a part, a stretch broken by one loud sample, a level that a quiet tone passes, and one channel quiet while the other plays. `--max-silence` fails with status 1 and names the check, passes with 0, and `--silence-below` moves the level (`tests/analyze.rs`).

### Device capture

- [x] `kudelma capture` writes a 32-bit float stereo WAV at the device's rate, with the device's first two channels, or a mono channel on both.
- [x] The writer is tested with a fake input in CI: frames pushed are written in order, and dropped frames are counted.
- [x] A device that does not match exits with status 2 and names what it looked for. `kudelma devices` lists audio inputs.
- [x] **Hardware test, ignored by default.** Given a Constant of 0.5 into Audio Out with output safety Off, playing into a loopback device (`KUDELMA_LOOPBACK`, for example `BlackHole`) with 4096-frame buffers, when the engine fades out and the stream stops, then the capture of the loopback holds the DC and the fade, and no step is larger than a 10 ms fade from 0.5 allows. A second test stops the same stream at a fixed 100 ms limit, as before the #26 fix, and checks that the capture does show the cut. *Why:* a check that cannot fail proves nothing.
- [x] CI runs the first hardware test on a PipeWire null sink on Linux.
- [x] The manual check for #26 (`docs/dev/manual-checks/issue-26-devices.md`) uses capture where it now relies on ears for clicks at a stop or a device change.

### Virtual MIDI controllers

- [x] `VirtualController` creates a port that `midi_input_names` lists, by the name `input_name` gives, on macOS.
- [ ] The same on Linux with the ALSA sequencer, and the two ignored tests below pass there.
- [x] Ignored `kudelma-host-desktop` test: a note played on a virtual controller sounds through `connect_midi_named`, and `MidiConnection::close` releases it.
- [x] Ignored `kudelma-app` test: with two virtual controllers, turning one off through `settings::Message::Midi` releases its held note, the other still plays, audio does not stop, and `midi.off` is saved.
- [x] `kudelma midi-port` reads the lines in the table, skips a bad line with a message that has its line number, and releases held notes at the end of input. The parser has unit tests that run everywhere, Windows included.
- [ ] Where virtual ports are not available, `kudelma midi-port` exits with status 2 and says why.
- [x] Part 5 of the [manual check for #26](../dev/manual-checks/issue-26-devices.md) uses `kudelma midi-port` on macOS and Linux, and two controllers only on Windows.

### Offline render

- [x] Given more MIDI events in one buffer than the queue holds, `kudelma render` exits with status 1, names the numbers, and leaves an older file as it was.
- [x] Given exactly as many as it holds, the file is bit-identical to one rendered with small buffers.
- [x] The message advises a smaller `--block` only when that helps, and a note off on a full queue is refused, not played late (unit tests).

### Manual

- [x] Run the script from Recording the whole run and `kudelma analyze` on its file, and list the result in the pull request.

## Out of scope

- **What happens past the app's output.** Thuds from a device powering on or off, and a speaker cone held by DC, depend on the hardware. They stay on a short manual checklist before each release.
- **How Clean mode feels to play.** That needs a person.
- **A meter for the final output in the app.** The warnings from [#130](https://github.com/brylie/LoomDSP/issues/130) are checked from the stepped output through the watcher and stats bar, including their ten-second expiry.
- **True-peak (oversampled) measurement, loudness (LUFS), and spectrum analysis.** Add them when a check needs them.
- **Starting and stopping a recording from the control channel.** A run records from start to quit.
- **Audio input for patches** ([#29](https://github.com/brylie/LoomDSP/issues/29)). Capture only writes a file (device capture).
- **Windows loopback capture, the cut check in CI, and the PulseAudio faults found by capture.** Follow-up issues (device capture, CI).
- **Virtual MIDI on Windows.** Windows has no virtual ports. A loopback driver could stand in, but it is third-party software, so the Windows check keeps two controllers.
- **Running the virtual MIDI tests in CI.** The kernel on GitHub's hosted Linux runners has no ALSA sequencer module (`snd-seq`), not even in its extra modules package. What can run without a port does: the held-note tracking and the bytes a virtual controller sends are unit tests, and `kudelma midi-port` is tested on the built binary, where it exits with status 2.
- **MIDI hot-plugging.** The app opening a port that appears while it runs is FR-MIDI-08.
- **Other MIDI messages in `kudelma midi-port`.** Control change, pitch bend, and clock come when a check needs them.

## Open points

- None. *Settled:* the stepped output is `AudioOutput::stepped(sample_rate, block, &tape)`, next to `AudioOutput::clock`. The tape marks where each stream starts; the WAV file does not (rule 5). The windows of rule 4 are 100 ms, long enough to hold several cycles of a low note.
