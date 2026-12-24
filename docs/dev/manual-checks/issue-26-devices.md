# Manual check: audio and MIDI devices (#26)

A script for the two manual checks in [preferences.md](../../design/preferences.md): output safety in the Preferences window, and audio and MIDI device selection. Run it once on each of macOS, Windows, and Linux. It takes about 30 minutes per system.

The automated tests already cover the logic with a fake host. This script checks what only real hardware shows: clicks, thumps, device names, and the real preferences file.

`--record` saves what the engine rendered, before the device, so it cannot show a stream cut before the device played its fade. Where a click or thump at a stop is the question, the script also plays into a loopback device and records what reached it with `kudelma capture` ([audio QA, Device capture](../../design/audio-qa.md#device-capture)). Your ears still check the real interface and the built-in output.

## What you need

- The repository at the commit you are checking, with Rust installed.
- Headphones or monitors. **Keep the volume low.** Part 1 plays noise far over full scale.
- A USB audio interface that offers 96 kHz.
- Two MIDI inputs. Call them **Keys** (the one you keep on) and **Pad** (the one you turn off). On macOS and Linux, the MIDI inputs part makes them as virtual controllers with `kudelma midi-port`, so no hardware is needed. On Linux this needs the ALSA sequencer: `/dev/snd/seq` must exist (`sudo modprobe snd-seq` if not). On Windows, use two MIDI controllers.
- The built-in output of the computer (speakers or headphone jack).
- A loopback device: BlackHole 2ch on macOS, or a PipeWire or PulseAudio null sink on Linux (`pactl load-module module-null-sink sink_name=kudelma-loop`, captured from its monitor). On Windows, skip the steps marked **(loopback)**.

[Test devices](../test-devices.md) lists what to install on each system and the environment variables the tests and scripts read. A hardware test whose device is missing prints `skipped:`: write down each skip in Notes, because a skipped test checked nothing.

## Results to report

Copy this into a comment on [#26](https://github.com/brylie/Kudelma/issues/26) for each system, and fill it in as you go.

Each step has a short name, such as `device-tests`, which the results and Notes use. Steps have names, not numbers, so a new step does not renumber the others, and two changes that each add a step do not clash. Mark a step `[x]` when it passes, and write a failure in Notes.

```text
OS and version:
Commit:
Built-in output name:
Audio interface (name as listed):
Smallest buffer offered at 96 kHz:
MIDI inputs (virtual or hardware, names as listed):
Loopback device (name as listed, or none):

Set up:
[ ] device-tests

Output safety:
[ ] safety-window
[ ] safety-switch
[ ] safety-leave-clean
[ ] safety-remembered

Device change:
[ ] drone-record
[ ] interface-same-rate
[ ] rate-96k
[ ] smallest-buffer
[ ] device-script
[ ] device-change-on-loopback

Fade-out:
[ ] dc-safety-off
[ ] open-another
[ ] stops-on-loopback

Restart:
[ ] choice-remembered
[ ] interface-unplugged

MIDI inputs:
[ ] virtual-midi-tests
[ ] both-inputs
[ ] pad-off-while-held
[ ] pad-stays-off

Notes (anything odd, with the step's name):
```

## Part 0: set up

**`build`: Build once.** All commands run from the repository root.

```sh
cargo build --release -p kudelma-app -p kudelma-cli
```

**`list-devices`: List the devices.** Plug in the interface first, and on Windows both controllers.

```sh
cargo run --release -p kudelma-cli -- devices
```

Write down the exact names of the built-in output, the interface, and the loopback device, and on Windows both controllers. The loopback is listed under both Audio outputs and Audio inputs.

**`set-aside-preferences`: Set the preferences file aside.** This check needs a fresh start, and it writes to the real per-user file, because remembering it between runs is part of the check.

| System | File |
|---|---|
| macOS | `~/Library/Application Support/Kudelma/preferences.ron` |
| Windows | `%LOCALAPPDATA%\Kudelma\preferences.ron` |
| Linux | `$XDG_CONFIG_HOME/kudelma/preferences.ron`, or `~/.config/kudelma/preferences.ron` |

If the file exists, rename it to `preferences.ron.before-check`. Put it back at the end.

**`device-tests`: Run the device tests.** One plays silent streams at 44.1, 48, 96, and 44.1 kHz on the interface and checks that each one runs. On macOS a stream at a new rate used to stop at once, so the app went silent after a sample rate change.

The other two **(loopback)** play a DC offset into the loopback device with 4096-frame buffers, stop it, and capture what reached the device. One checks that the stop faded out. The other stops at a fixed 100 ms limit, as before the fix in #26, and checks that the capture shows the cut, so the first check is known to be able to fail. They are skipped when `KUDELMA_LOOPBACK` is not set.

Set the loopback's output volume to full first (on macOS: Audio MIDI Setup, BlackHole 2ch, Output, volume 1.0), so later steps can use fixed limits. The tests measure relative to the level, so they do not need it.

```sh
KUDELMA_DEVICE="<part of the interface name>" KUDELMA_LOOPBACK="<part of the loopback name>" cargo test -p kudelma-host-desktop -- --ignored --test-threads=1
```

On a PipeWire null sink, the cut check cannot pass: PipeWire plays out what it was handed after a stream closes, so a stop never cuts there ([audio QA, Device capture](../../design/audio-qa.md#device-capture)). Skip it there, and write "cut check skipped (PipeWire)" in Notes:

```sh
KUDELMA_DEVICE="<part of the interface name>" KUDELMA_LOOPBACK=pipewire cargo test -p kudelma-host-desktop -- --ignored --test-threads=1 --skip a_fixed_100_ms_stop_limit_shows_as_a_cut
```

On Windows, in PowerShell (there is no loopback on Windows yet, so the loopback tests skip):

```powershell
$env:KUDELMA_DEVICE = "<part of the interface name>"; cargo test -p kudelma-host-desktop -- --ignored --test-threads=1
```

On macOS, the first capture asks for microphone access for the terminal. Allow it: without it, input devices deliver silence, and the loopback tests fail with "the loopback delivered sound".

**`default-output`: Set the system default output to the built-in output** in the operating system's sound settings, not the interface.

## Part 1: output safety in the window

**`safety-window`: Open the window.**

```sh
cargo run --release -p kudelma-app -- examples/dev/check-loud-noise.ron
```

Press **Cmd+,** (macOS) or **Ctrl+,** (Windows, Linux).

- Look: the Preferences window opens, with Output safety at the top and Low latency chosen.
- Listen: loud noise, but not harsh or distorted. Low latency holds it under -1 dBFS.

**`safety-switch`: Switch modes.** Choose Clean, then Off, then Low latency, then Clean. Wait two seconds between each.

- Listen: at each switch the sound dips and comes back. There is no click.
- Listen: in Off the noise is louder and harsher, because it is clipped at full scale. In Low latency and Clean it is quieter and clean.

**`safety-leave-clean`: Leave it on Clean** and quit the app (close the window).

**`safety-remembered`: Start again** with the same command, and press Cmd+, or Ctrl+,.

- Look: Clean is still chosen.
- Look: the preferences file from `set-aside-preferences` now exists and contains `output_safety: "clean"`.

Choose Low latency again before you go on, so the rest of the script runs in the default mode.

## Part 2: change the device while a patch plays

**`drone-record`: Start the drone and record what the engine plays.**

```sh
cargo run --release -p kudelma-app -- examples/dev/check-drone.ron --record target/check-device.wav
```

- Listen: a quiet steady tone (middle C) on the built-in output.
- Look: in Preferences, the line under Audio output says `Playing on "<built-in output>" at <rate> Hz, <n> frames (<ms> ms).`
- Look: Device shows `System default (<built-in output>)`.

**`interface-same-rate`: Pick the interface at the same rate.** In Device, choose the interface by name. Leave Sample rate and Buffer size on Device default.

- Listen: the tone moves from the built-in output to the interface after a short gap. There is no click at the end of the old sound or at the start of the new one.
- Look: the "Playing on" line names the interface.

If the interface's default rate is the same as the built-in output's, the recording keeps going. Quit the app now, then check the recording:

```sh
cargo run --release -p kudelma-cli -- analyze target/check-device.wav --max-step 0.01
```

- It passes (exit status 0) if the engine faded out and faded in. A failure names the time of the largest step. The recording holds what the engine plays, so it does not show the gap itself or a click added by the device. Your ears check those.

If the rates differ, the recording ended at the change, and only your ears check this step. `device-change-on-loopback` checks a device change on the device side.

Either way, start the app again with the drone (`drone-record`, without `--record`) and choose the interface before going on, if it is not running.

**`rate-96k`: Pick 96 kHz.** In Sample rate, choose 96000 Hz.

- Look: Sample rate lists Device default and only common rates (from 44100, 48000, 88200, 96000, 176400, 192000 Hz).
- Listen: a short gap, then the tone again at the same pitch, with no click.
- Look: the "Playing on" line says 96000 Hz.

**`smallest-buffer`: Pick the smallest buffer.** In Buffer size, choose the smallest size offered.

- Look: each size shows its time, for example `64 frames · 0.7 ms`.
- Listen: a short gap, then the tone, with no click and no crackle after it settles. Write the size down.
- Look: if the device refused the size, the status bar says why and the tone still plays.

**`device-script`: Or run Part 2 as a script.** The [control channel](../../design/control-channel.md#devices-and-stream-health) can make the choices in `interface-same-rate`, `rate-96k`, and `smallest-buffer` itself, and tell whether the device really calls back. It does not listen: your ears still check for clicks and crackle. The script takes the device, rate, and buffer size from three environment variables ([script variables](../../design/control-channel.md#script-variables)), so the same file runs with any interface:

| Variable | Set it to |
|---|---|
| `KUDELMA_DEVICE` | Part of your interface's name, as `kudelma devices` lists it |
| `KUDELMA_RATE` | `96000`, or the highest rate the interface offers |
| `KUDELMA_BUFFER` | The smallest buffer size the Buffer size list offers for the interface at that rate |

If one is not set, the script stops at the first line that needs it, names the variable, and the app exits with status 2. A rate or size the device does not offer gets an error that lists what it offers.

```sh
KUDELMA_DEVICE="<part of the interface name>" KUDELMA_RATE=96000 KUDELMA_BUFFER=<smallest size> \
  cargo run --release -p kudelma-app -- examples/dev/check-drone.ron --preferences target/check-prefs.ron --control-script examples/dev/check-devices-part-2.jsonl | jq -c 'if .snapshot then {id, audio} else . end'
```

On Windows, in PowerShell, set each variable first, for example `$env:KUDELMA_DEVICE = "<part of the name>"`.

`--preferences` keeps the real preferences file out of it. Each `audio` reply gives the "Playing on" line. Each `snapshot` gives `audio.callbacks` and `audio.advanced`. The step passes when every snapshot after a change has `advanced: true`, the right `rate` and `buffer`, and `stream_errors` that stays the same after the first second. If `advanced` is false, the device stopped calling back while the app said it played: the bug fixed in `settle_rate`.

**`device-change-on-loopback`: (loopback) A device change, as the device played it.** Quit the app. Set the loopback to 48 kHz first (on macOS in Audio MIDI Setup). Both commands below use 48 kHz: `rate-96k` saved 96 kHz, and if the app switched the loopback's rate under the capture, the capture would end with an error. In one terminal, start a capture, then start the drone on the loopback:

```sh
cargo run --release -p kudelma-cli -- capture --device "<loopback>" --sample-rate 48000 -o target/check-device-side.wav --seconds 30
```

Wait for `Capturing "<loopback>" at <rate> Hz`, then in a second terminal:

```sh
cargo run --release -p kudelma-app -- examples/dev/check-drone.ron --device "<loopback>" --sample-rate 48000 --buffer 4096
```

In Preferences, choose the interface, wait two seconds, choose the loopback again, wait two seconds, and quit, all within the 30 seconds. Wait for the capture in the first terminal to end. It must end with `Wrote <n> frames` and no `error:` line: a capture that dropped frames or saw a stream error proves nothing. Then:

```sh
cargo run --release -p kudelma-cli -- analyze target/check-device-side.wav --max-step 0.01
```

- It passes (exit status 0) if the old stream faded out on the loopback before it stopped, and the new one faded in. A device-side cut shows as a step near the drone's level.
- Look: the peak is about the drone's level, not 0. A peak of 0 means the capture heard nothing: check microphone access (`device-tests`) and the volume.

Start the app again with the drone on the interface (`drone-record`, without `--record`, choosing the interface in Preferences) and leave it running for Part 3. Your choice of the interface, 96 kHz, and the buffer from `rate-96k` and `smallest-buffer` must be saved for Part 4: if the window shows the loopback, choose them again.

## Part 3: fade-out when opening a patch

This checks that the old engine fades out before it stops (output safety rule 14). A DC offset with no safety stage is the worst case: a hard stop is a thump.

**`dc-safety-off`: Open a DC patch with output safety Off.** Quit the app, then:

```sh
cargo run --release -p kudelma-app -- examples/dev/check-dc.ron --output-safety off --record target/check-dc.wav
```

- Listen: almost nothing, maybe a soft thump at start on some devices. This is right: a constant is not a sound, only an offset that pushes the speaker cone out and holds it there. It plays on the interface at 96 kHz, as saved in Part 2.
- Look: in Preferences, Output safety shows `Set by --output-safety for this run.`
- **Do not touch the Constant's knob.** The recording must hold only the stops. A knob move shows up as a large step and fails the check below, even though it is smoothed and not a click.

**`open-another`: Open another patch.** Use Open in the app to open `examples/dev/check-drone.ron`, from the same checkout you run the app from. Then make a new patch with New. Then quit.

The check patches are new on this branch, so another checkout of the repository may not have them. In a worktree under `.claude/worktrees/`, the dialog hides the `.claude` folder because its name starts with a dot. On macOS, press Cmd+Shift+G in the dialog and type the full path, or Cmd+Shift+. to show hidden folders. On Linux, Ctrl+L types a path, and Ctrl+H shows hidden folders.

- Listen: no thump at Open, at New, or at quit. You hear the drone between Open and New.
- Check the recording:

```sh
cargo run --release -p kudelma-cli -- analyze target/check-dc.wav --max-step 0.01
```

It passes if every stop faded out. A hard stop from 0.5 would be a step of 0.5. A fade over 10 ms takes steps of about 0.001, and the drone's own largest step is under 0.008.

- Look: the peak is 0.5, and nothing is over the ceiling. A peak of 1.0 means the knob was moved: record again.
- Look: the run is as long as you expect, and the drone is in it. If you remember an Open but the file has no drone, write that in Notes. The recording should continue across Open and New.

**`stops-on-loopback`: (loopback) The same stops, as the device played them.** The recording in `open-another` is what the engine rendered. With large buffers the stream used to stop before the device played the fade (#26), and the recording was clean anyway. This step captures what reached the device, with the large buffer that showed the bug. It needs no window clicks: a control script opens the patches and quits. Save this as `target/check-stops.jsonl`, with the full path to your checkout in place of `<checkout>`:

```text
{"cmd":"wait","ms":1000}
{"cmd":"open","path":"<checkout>/examples/dev/check-drone.ron"}
{"cmd":"wait","ms":1000}
{"cmd":"open","path":"<checkout>/examples/dev/check-dc.ron"}
{"cmd":"wait","ms":1000}
{"cmd":"quit"}
```

Quit the app. Start the capture in one terminal:

```sh
cargo run --release -p kudelma-cli -- capture --device "<loopback>" --sample-rate 48000 -o target/check-dc-device.wav --seconds 10
```

The capture runs at the loopback's current rate. The app's `--sample-rate 48000` switches the loopback to 48 kHz when it starts, so set the loopback to 48 kHz first (on macOS in Audio MIDI Setup), or the capture ends with an error. At 48 kHz a 4096-frame buffer is 85 ms long, as when Open clicked in #26. At 96 kHz the same buffer is short enough to hide the bug.

Wait for `Capturing`, then in a second terminal. `kudelma capture` prints it once the loopback's first frames have arrived, so the first stop is in the file:

```sh
cargo run --release -p kudelma-app -- examples/dev/check-dc.ron --output-safety off --device "<loopback>" --sample-rate 48000 --buffer 4096 --control-script target/check-stops.jsonl
```

When the capture has ended, with `Wrote <n> frames` and no `error:` line:

```sh
cargo run --release -p kudelma-cli -- analyze target/check-dc-device.wav --max-step 0.01
```

- It passes if every stop faded out on the device: at the Open of the drone, at the Open of the DC patch, and at quit. A cut from the DC offset is a step of 0.5.
- Look: the peak is 0.5. A lower peak means the loopback's volume is not full (`device-tests`): the check is then too easy, so set the volume and capture again.
- `--device`, `--sample-rate`, and `--buffer` are for this run only, so the saved interface choice stays for Part 4.

## Part 4: the choice is remembered, and a missing interface falls back

**`choice-remembered`: Start again with the interface plugged in.**

```sh
cargo run --release -p kudelma-app -- examples/dev/check-drone.ron
```

- Listen: the tone plays on the interface.
- Look: Preferences shows the interface, 96000 Hz, and the buffer from `smallest-buffer`. The status bar has no device message.

Quit.

**`interface-unplugged`: Unplug the interface** and start again with the same command.

- Listen: the tone plays on the built-in output.
- Look: the status bar says `Audio: "<interface>" is not connected. Playing on "<built-in output>". Choose a device in Preferences.` If the built-in output does not offer 96 kHz or the buffer size, a second message says which default it uses instead.
- Look: the preferences file still names the interface, 96000 Hz, and the buffer. Do not choose anything in the window before you look.

Quit, and plug the interface back in.

## Part 5: MIDI inputs

**`make-keys-and-pad`: Make Keys and Pad.** On macOS and Linux, open two more terminals and start a virtual controller in each. Leave both running until the end of this part: the app finds MIDI inputs only when it starts, and on Linux a new port can get a new number.

```sh
cargo run --release -p kudelma-cli -- midi-port "Kudelma Keys"
```

```sh
cargo run --release -p kudelma-cli -- midi-port "Kudelma Pad"
```

Each prints `MIDI input: <name>`. That is the name the app shows: `Kudelma Keys` on macOS, and something like `Kudelma virtual:Kudelma Keys 128:0` on Linux. To play, type a line and press Enter: `on 60` holds middle C, `off 60` lets it go. A key stays held until you type its `off` line. Any controllers you have plugged in show in the app too. Leave them alone.

On Windows, use the two hardware controllers. Where a step says "type `on 60` in Pad", hold middle C on Pad instead.

**`virtual-midi-tests`: Run the virtual MIDI tests.** The same checks also run as tests, through two virtual ports the test makes itself. On macOS and Linux, run them once. Skip this on Windows.

```sh
cargo test -p kudelma-host-desktop -p kudelma-app -- --ignored real_input
```

**`both-inputs`: Both inputs play.**

```sh
cargo run --release -p kudelma-app -- patch-library/patches/subtractive.ron
```

- Type `on 60` in Keys, then `off 60`. Then the same in Pad. Both play the patch.
- Look: Preferences lists Keys and Pad with their check boxes checked, and the line `New MIDI inputs are on until you turn them off.`

**`pad-off-while-held`: Turn Pad off while a note is held.** Type `on 60` in Pad, and do not type `off 60`. While the note sounds, uncheck Pad in Preferences.

- Listen: the held note stops, even though Pad still holds it. Audio does not stop.
- Type `off 60`, then `on 62` and `off 62` in Pad: nothing. The same in Keys: it plays.
- Look: the preferences file has `off: ["<Pad name>"]`, with the name exactly as the app shows it.

Quit the app. Leave Keys and Pad running.

**`pad-stays-off`: Start again.** Use the same command.

- Look: Pad is still unchecked in Preferences.
- Type `on 60` and `off 60` in Pad: nothing. In Keys: it plays.

Quit the app. Press Ctrl+D in the Keys and Pad terminals to end them.

## Clean up

- Turn Pad back on in Preferences, or leave it off if you like.
- Put back the preferences file you set aside in `set-aside-preferences`, if there was one.
- Delete `target/check-device.wav`, `target/check-dc.wav`, `target/check-prefs.ron`, `target/check-device-side.wav`, `target/check-dc-device.wav`, and `target/check-stops.jsonl`.
- Set the system default output back to what you use.

## When a step fails

Write the step's name, what you heard or saw, and what you expected in Notes. Copy the status bar text exactly. For a click, record it again with `--record`, and capture it on the loopback if you can, and attach both `kudelma analyze` outputs. A click in the capture but not in the recording happened after the engine: in the stop, the stream, or the device. A failure the fake host cannot show, such as a device that opens and then refuses to start, is a new issue linked to #26.

## Control scripts for Parts 1, 3, 4, and 5

Run from the repository root. Give each run a dedicated preferences file with
`--preferences`. The script sends the same messages as the window, and the
JSON replies show their results. Listening and unplugging still need a person.

- **`safety-switch` and `safety-leave-clean`:** Start `examples/dev/check-loud-noise.ron`
  with `--control-script examples/dev/check-devices-part-1.jsonl --preferences target/check-safety.ron`.
  Restart on the same file to check `safety-remembered`. Confirm
  `output_safety: "clean"` in the preferences file.
- **`open-another`:** Start `examples/dev/check-dc.ron` with
  `--output-safety off --record target/check-dc.wav --preferences target/check-prefs.ron --control-script examples/dev/check-devices-part-3.jsonl`
  after the Part 2 script, so the recording uses the saved interface and rate.
  Check that the `open-drone` reply has `"ok": true` and that the recording
  contains the drone tone after the DC segment and before silence. Run
  `kudelma analyze target/check-dc.wav --max-step 0.01` after the app exits.
  All three checks must pass.
- **`choice-remembered`:** Start `examples/dev/check-drone.ron` with
  `--preferences target/check-prefs.ron --control-script examples/dev/check-devices-part-4.jsonl`
  after the Part 2 script. Check the top-level `audio` field for the device, rate, buffer,
  and callback progress.
- **`pad-stays-off`:** Start both MIDI controllers and set `KUDELMA_MIDI_PAD`
  to the full name of Pad. Start `patch-library/patches/subtractive.ron` with
  `--preferences target/check-midi.ron --control-script examples/dev/check-devices-part-5.jsonl`.
  Check each reply's `inputs` for the ports' open state. Restart the same patch
  without the script and with the same preferences. Confirm that Pad is off
  and silent and that Keys still plays. Use the interactive `both-inputs`
  and `pad-off-while-held` checks above with this patch to hear each controller
  play and to check that turning off Pad releases a held note.

For `rate-96k` and `smallest-buffer`, record one run at each sample rate.
A mid-run rate change ends `--record` as the audio QA spec says. To check
the device-side fade, capture each rate separately with `kudelma capture` at
the matching rate and apply the loopback check above.
