# Output Safety Specification

A safety stage on the engine's final output, so a patch mistake cannot harm the player's speakers or ears.

- **Kind:** living specification.
- **Status:** Implemented. Rules 1 to 13 were agreed in #131 and built in the same change. Rule 14 (fade-out before an engine stops) was agreed in #274 and built in #26. Its stop limit was changed to grow with the buffer size after the #26 manual check. Rule 15 (fade in again when a stream restarts) was agreed in [#341](https://github.com/brylie/LoomDSP/issues/341) and is built. A real late-notice restart has not yet been observed in a loopback capture. The app preference is in the [preferences spec](preferences.md).
- **Decision behind it:** [ADR-0019](../adr/0019-output-safety-stage.md), which extends the output rule of [ADR-0007](../adr/0007-polymorphic-signal-model.md).
- **Use case and requirements:** UC3 (perform live), UC8 (a generative system left running), FR-PERF-08, FR-PERF-05, NFR-SND-02, NFR-SND-03, NFR-RT-01.
- **Background:** [Output safety explainer](../learn/output-safety.md): why DC harms speakers, why a hard clip is not enough, and what lookahead buys. For rule 14, see [Stopping a stream without a click](../learn/stopping-a-stream.md).
- **Prior art:** most DAWs leave the master bus unprotected and expect the user to add a limiter. Hardware mixers and PA processors often have a fixed output limiter. We describe our own stage here.
- **Issues:** [#131](https://github.com/brylie/LoomDSP/issues/131); rule 14 comes from [#26](https://github.com/brylie/LoomDSP/issues/26) (device selection), rule 15 from [#341](https://github.com/brylie/LoomDSP/issues/341). Related: [#200](https://github.com/brylie/LoomDSP/issues/200) (listening checks), [#25](https://github.com/brylie/LoomDSP/issues/25) (Panic), [#130](https://github.com/brylie/LoomDSP/issues/130) (silenced samples in the stats bar), [#121](https://github.com/brylie/LoomDSP/issues/121), [#123](https://github.com/brylie/LoomDSP/pull/123).
- **Code:** `crates/kudelma-core/src/safety.rs`, `crates/kudelma-dsp/src/limiter.rs`, `crates/kudelma-dsp/src/filter/dc_blocker.rs`, run at the end of `Engine::run_block`. Mode changes: `Controller::set_output_safety`. Fade-out before a stop: `Controller::fade_out`, `Engine::is_silent`, and `RunningAudio::stop` in `crates/kudelma-host-desktop`. Restart fade: `Engine::restart_fade_sender` and `resume_after_switch`. Flags: `crates/kudelma-cli/src/main.rs`, `crates/kudelma-app/src/lib.rs`. Tests: `crates/kudelma-modules/tests/output_safety.rs`.

## Goal

"I patched a Constant into Audio Out by mistake, on stage, through the PA. Nothing bad should happen. And when I load my next patch, it should not start with a bang."

The player does not think about the stage. It is on by default, adds no latency, and only acts on accidents. A player who knows their chain can make it cleaner, or turn it off.

## Behaviour

The engine sums its Audio Out modules, each at its own Level (rule 12). Then the left and right channels pass through these steps, in this order:

| Step | What it does | Modes |
|---|---|---|
| 1. Sanitize | NaN and infinity become 0. Other values are clamped to -16 to 16. | All |
| 2. DC blocker | A first-order high-pass filter at 5 Hz. | Low latency, Clean |
| 3. Safety limiter | Holds every sample at or under the ceiling, -1 dBFS (about 0.891). One gain for both channels. | Low latency, Clean |
| 4. Fade | Ramps the output gain up when audio starts. | All |
| 5. Clip | Clips to -1 to 1 (ADR-0007). | All |

### Modes

| Mode | Limiter | Added latency | Sound when it acts | For |
|---|---|---|---|---|
| **Low latency** (default) | No lookahead. Gain falls at once, in the sample that goes over, and recovers over 100 ms. | None | Can distort briefly on the first peaks. | Live playing, where the limiter should only ever catch accidents. |
| **Clean** | 2 ms lookahead. Gain falls smoothly over the 2 ms before a peak, and recovers over 100 ms. | 2 ms (rounded to whole samples at the device rate) | Transparent. | Studio work, recording, or players who limit on purpose. |
| **Off** | None. No DC blocker either. | None | The raw patch output, clipped to -1 to 1. | Players who know their chain, and DC-coupled interfaces that send control voltages to hardware. |

### Where the setting lives

| Host | Default | How to change it |
|---|---|---|
| Desktop app | Low latency | App preference (per machine). Until the app has a preferences store, a command-line flag `--output-safety low-latency\|clean\|off`. |
| `kudelma play` | Low latency | `--output-safety` flag. |
| `kudelma render` | Off | `--output-safety` flag. |
| Exported plugin (later) | Off | Not exposed for now. |
| `EngineConfig` (Rust API) | Low latency | The `output_safety` field of `EngineConfig`, and `Controller::set_output_safety` at run time. |

## Rules

1. **The stage is on by default wherever audio reaches speakers.** *Why:* an accident is the case nobody planned for, so the protection must not depend on the player having set it up.
2. **The mode belongs to the machine, not the patch.** The patch format does not store it. *Why:* it protects the player's own speakers and ears. A patch from someone else must not be able to turn it off.
3. **The default adds no latency.** *Why:* Kudelma is built for live playing, and players feel added latency. The limiter is a safety net, not a mastering tool, so brief distortion on an accident is the right trade.
4. **The ceiling is -1 dBFS, sample peak.** *Why:* it leaves room for the peaks between samples that a converter can make from a signal clipped at 0 dBFS. Measuring true peaks needs oversampling, which costs too much for a safety net.
5. **The DC blocker is first order at 5 Hz.** *Why:* it removes a constant offset within a few hundred milliseconds (time constant about 32 ms) and is inaudible: at 20 Hz it cuts about 0.3 dB. A higher order would remove DC faster but cut real sub-bass.
6. **The limiter and DC blocker see the signal before the clip.** *Why:* the limiter then lowers the gain of a loud signal instead of meeting flat-topped waves. The final clip stays as the last line of defence, and in Low latency and Clean modes it never acts.
7. **The input is clamped to -16 to 16 before the filter.** *Why:* a finite but huge value (for example 1e38) could overflow the filter state to infinity, and the stage would then output silence for good. 16 is about +24 dBFS, far above any useful signal. A finite sample above this limit counts as clipped in the stats bar, once, in every mode. *Why:* this clamp is clipping, and the limiter hides it from the final clip, so a runaway feedback loop that holds at the largest finite value ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)) would go quiet with no warning.
8. **Fade-in: 10 ms, linear, from 0 to 1.** It runs when the engine starts, in every mode. Loading or creating a patch in the app builds a new engine, so it fades in too. In Clean mode the fade starts when the first sample comes out of the lookahead delay. *Why:* any first sample that is not 0 is a click. Patch load is not timed to the beat, so a longer fade than the 5 ms of cable fades (FR-GRAPH-05) costs nothing. A fade over the delay's silence would meet the first real sample part way up, which is a step.
9. **Changing the mode dips the output.** The fade ramps to 0 over 10 ms, the mode changes and the limiter and filter states reset, then the fade ramps back up over 10 ms. *Why:* switching between Low latency and Clean changes the latency, which is a jump in the signal. A dip of 20 ms is better than a click.
10. **One gain for both channels.** The limiter turns left and right down together. *Why:* limiting each side on its own would move a loud sound toward the quieter side.
11. **The stage is real-time safe, block-size invariant, and deterministic.** The lookahead delay line is allocated when the engine is built, at the device rate, even in Low latency mode. All state advances one sample at a time. *Why:* hard rules 1 to 3. Allocating up front means switching to Clean never allocates on the audio thread.
12. **The order with Panic and the output level.** Audio Out's Level comes before the stage, so the limiter protects whatever level is set. Panic (#25) may use the stage's fade to ramp out and back in. Panic's own spec decides what it resets. *Why:* a level after the limiter could push the output over the ceiling again.
    - **Level** (`level`) is in Audio Out's inspector: silence to +6 dB, 0 dB by default. At 0 dB the sound is bit for bit the same as with no level. A change glides over 5 ms. An assignment and a MIDI control move it as they move any parameter.
    - Each Audio Out has its own Level, and it is saved in the patch. *Why:* it sets how loud this patch is. The volume of the machine stays with the machine.
    - Its [meter](module-faces.md#the-meter-in-a-port-row) shows the level after it, and before the stage.
13. **Offline render and plugins default to Off.** *Why:* a render is how we check what a patch really does (reference renders, NFR-SND-03 comparisons), and a plugin host has its own master section. Both can opt in.
14. **Fade-out before an engine stops.** The host can ask the engine to fade out. The fade then ramps from where it is now to 0, in a straight line, at the same rate as the fade-in (0 to 1 takes 10 ms), and the output stays at 0 until the engine is dropped. It works in every mode, Off included. The engine reports when its output has reached 0. The host then keeps the stream running until it has handed the device at least two more buffers of silence, and only then stops it. It stops at a limit in any case, if no report comes or the device stops asking for buffers. The limit is 100 ms, or 10 ms plus four of the device's buffers if that is longer. The app fades out before Open, New, a device change ([preferences.md](preferences.md#audio-and-midi-devices)), and quit. *Why:* stopping a stream mid-signal steps the output to 0, which is the same click as a first sample that is not 0 (rule 8). In Off mode a held DC offset, such as a Constant into Audio Out, makes a thump when it stops. The DC blocker cannot help there, because the step happens after it. The engine renders a buffer before the device plays it, so a stream stopped at the report could throw away the fade that was rendered but not yet played, and click anyway. Two more buffers push the whole fade through to the device. The limit keeps a stuck audio thread from holding up the app. It grows with the buffer because a stop needs about four buffers: the fade-out request waits up to one buffer before the engine reads it, the fade is rendered in the next, and two silent buffers follow. The 10 ms covers a fade that spans several small buffers. A fixed 100 ms was shorter than that at large buffers (4096 frames is 93 ms at 44.1 kHz), so the stream was cut before the fade reached the device, and Open clicked. This was found in the #26 manual check. At the largest size the Preferences window offers, 4096 frames at 44.1 kHz, the limit is about 0.38 s. A device that has already gone (FR-APP-04) cannot be faded, because its stream no longer runs. Rule 14 fades the whole output when an engine stops. A cable plugged or unplugged while the engine runs makes the same kind of step on one signal, and gets its own short fade inside the engine ([#21](https://github.com/brylie/LoomDSP/issues/21), FR-GRAPH-05).

15. **A stream that restarts fades in again.** When the host starts a stream again after it paused, it first asks the engine to fade in. The engine sets the fade gain to 0 at the start of its next block and ramps it up as in rule 8. The request goes through a dedicated bounded command queue before the stream is started again, so the first block after the restart reads it. Today the only restart is on macOS, after the late notice of a sample rate switch pauses a new stream (`resume_after_switch` in `crates/kudelma-host-desktop`). *Why:* the engine renders the fade-in into the first buffers it hands the device. If the stream pauses and the device drops those buffers, the engine would be past the fade when the stream starts again, so the output would jump from 0 to full level in one sample. A simulated dropped buffer reproduced that failure in the host, and the restart fade prevents it. This is consistent with [#341](https://github.com/brylie/LoomDSP/issues/341), but the original device event has not been reproduced, so its cause is not confirmed. The gain may drop to 0 at once, because the device plays silence while the stream is paused, so the drop is not heard. *Why not wait:* holding the engine silent until the rate notice can no longer come would delay every start after a rate switch by half a second, and would not cover a pause for any other reason.

**What Kudelma promises at stream start.** The first sample Kudelma hands the device after a start or a restart is 0, and the fade-in is in the samples it hands the device. It cannot promise that the device or the sound server plays every buffer it is given: a dropout inside the system's audio stack ([#361](https://github.com/brylie/LoomDSP/issues/361)) can still cut into a fade, and nothing in Kudelma sees it.

## Acceptance criteria

A test elsewhere that compares exact output values uses Off and plays past the 10 ms fade-in, because the fade-in runs in every mode.

Each is an engine test in `crates/kudelma-modules/tests/output_safety.rs` unless it says otherwise. The DC, noise, and fade tests run at host block sizes 1, 77, and 512, and check that every size gives the same output.

- [x] **DC removal.** Given Low latency or Clean, when a Constant of 1.0 plays into Audio Out, then after 0.5 s every output sample is under 0.001 in size.
- [x] **Noise held under the ceiling.** Given Low latency or Clean, when full-scale noise at gain 4 plays, then no output sample is over the ceiling in size.
- [x] **Latency of each mode.** Given a single impulse at 0.5 (under the ceiling) after the fade-in, then it comes out 0 samples late in Low latency and Off, and `round(0.002 * sample_rate)` samples late in Clean, at 44.1 and 48 kHz.
- [x] **Fade-in at patch load.** Given a new engine in any mode, the first output sample is 0. With the stage off, the output is the signal times a gain that rises in a straight line and reaches 1 at 10 ms.
- [x] **Off is the raw output.** Given Off, the output is bit-identical to today's `clip_output` of the summed outputs, after the fade-in.
- [x] **Huge values do not stick.** (Unit test in `safety.rs`.) Given 1e38, then infinity, then NaN, then a 440 Hz sine at 0.5, the sine comes back at its level within 0.5 s.
- [x] **Mode change.** Switching mode while a signal plays dips the output to 0 within 10 ms, along a straight line down, and it plays again in the new mode. (Engine test, and a unit test that checks no step is larger than one fade step.)
- [x] **No allocation.** `tests/no_alloc.rs` covers processing in every mode, and a mode change.
- [x] **Determinism.** Two runs of the same patch in each mode are bit-identical.
- [x] **Fade-out before stop (rule 14).** Given a Constant of 0.5 into Audio Out in each mode, including Off, when the host asks for a fade-out, then the fade gain falls to 0 in a straight line within 10 ms, the output stays at 0 after that, and the engine reports it is silent. In Low latency and Clean, the output equals the same engine's output without the fade-out times that gain, because the DC blocker shapes the signal too. In Off, the output itself falls in a straight line, with no step larger than one fade step. The same at block sizes 1, 77, and 512. A fade-out that starts during the fade-in, or during a mode-change dip, starts from the gain it has reached. `tests/no_alloc.rs` covers the fade-out.
- [x] **The stop limit grows with the buffer (rule 14).** (Host tests in `crates/kudelma-host-desktop`.) The limit is 100 ms for buffers up to 22.5 ms, and 10 ms plus four buffers above that: about 382 ms for 4096 frames at 44.1 kHz. Given a stepped output with 4096-frame blocks at 44.1 kHz and a Constant of 0.5 in Off, when the host asks for a fade-out and stops, then the stream stops on the silence, not at the limit, and the last two blocks are all 0.
- [x] **Fade in again on restart (rule 15).** (Engine test.) Given a Constant of 0.5 into Audio Out with output safety Off, played past the fade-in, when the host asks for a fade-in, then the next block starts at 0 and the output rises in a straight line to 0.5 over 10 ms, at block sizes 1, 77, and 512. `tests/no_alloc.rs` covers the request.
- [ ] **Stream start reaches the device (rule 15).** (Loopback test, ignored by default, run with `KUDELMA_LOOPBACK`.) With the device set to 48 kHz, a stream at 48 kHz (no rate switch) and a stream at 96 kHz (a rate switch, whose late notice pauses and restarts the stream) each use a 4096-frame buffer. In both captures the start rises from 0 with no step larger than one fade step, as the stop already does. The 96 kHz run reports that the stream was restarted, so the test fails if the restart it means to cover did not happen. Confirmation of the intermittent late-notice case is deferred for alpha; see the investigation below.
- [x] **Manual check.** In the app, with each `--output-safety` mode, Noise at gain 4 into Audio Out plays at a steady level under the ceiling (Low latency, Clean) or clips (Off), and loading a patch does not click. The app has no meter on the final output yet, so this is a listening check. Done in [#200](https://github.com/brylie/LoomDSP/issues/200) on macOS 27.0.1, MacBook Pro Speakers, 44.1 kHz, 256-frame buffer. Recordings made with `--fake-audio --record` agreed: the peak held at 0.891 in Low latency and Clean, and Off clipped. The [audio QA harness](audio-qa.md) turns most of this check into tests.

### Restart investigation

On 2026-11-01, a host test simulated a device dropping the first 4096-frame buffer. Before the restart command, the next rendered sample was 0.5; with it, the sample is 0 and the 10 ms fade is rendered again. The restart command is also tested for every safety mode, block sizes 1, 77, and 512, an in-progress panic, a stop, and no audio-thread allocation.

On macOS with BlackHole 2ch, a deliberately paused and resumed output stream passed the captured restart-fade check at both 48 and 96 kHz with 4096-frame buffers. The recorded level was 0.0760; the largest start steps after resuming were 0.0001584 and 0.0000792 respectively. This exercises the real stream and device with an intentional pause, not the intermittent late notice.

The 48 and 96 kHz initial start and stop capture checks also passed at 4096 frames, but instrumentation showed no rate switch: opening the capture stream had already selected the output's rate. A separate output-only check did switch from 48 to 96 kHz and received callbacks, but saw no late notice and no restart. Starting capture at 48 kHz before requesting 96 kHz output also triggered the output rate switch; the capture stream reported an error, and the output saw no restart. The ignored `a_rate_switch_restart_reaches_the_loopback` test fails when it cannot observe a restart or when capture fails, so this case stays unverified. These tests do not establish the cause of the original intermittent event or prove what the device plays after a real late-notice restart.

Five further rate-switch capture attempts on the same setup each observed the output switch but no restart. Each also reported one capture stream error. They did not produce evidence for the missing acceptance check.

### Level

These are engine tests in `crates/kudelma-modules/tests/played_level.rs`.

- [x] At 0 dB the output is bit for bit the output with no Level: `a_level_of_0_db_changes_no_bit`.
- [x] Level scales every voice on both sides, and the meter reads the level after it, at block sizes 1, 77, and 512: `level_scales_what_plays_and_the_meter_follows`.
- [x] A change glides, the same at every block size: `level_glides_the_same_at_every_block_size`.
- [x] The stage holds a Level of +6 dB under the ceiling: `output_safety_holds_a_level_turned_up`.
- [x] An assignment moves it: `an_assignment_moves_level`, and a moving one in the same frame: `a_moving_assignment_reaches_level_in_the_same_frame`.
- [x] A saved Level plays from the first frame, with no glide: `a_saved_level_plays_from_the_first_frame`.
- [x] An edit elsewhere leaves it where it is: `an_edit_leaves_level_where_it_is`.
- [x] Each Audio Out has its own: `each_audio_out_has_its_own_level`.

## Out of scope

- A preferences store and a preferences window for the app. This spec only says the mode is a per-machine preference. The store and window are specified in [App preferences](preferences.md).
- One volume over every Audio Out, and a volume kept by the machine instead of the patch.
- A Level knob on Audio Out's tile.
- Showing limiter activity in the stats bar. That belongs to [#590](https://github.com/brylie/LoomDSP/issues/590), which can count limited samples the same way [#130](https://github.com/brylie/LoomDSP/issues/130) counts silenced ones.
- Per-channel modes, for DC-coupled multi-channel interfaces. This waits for outputs beyond stereo.
- True-peak (oversampled) limiting, and a configurable ceiling.
- Exposing the mode in exported plugins, and reporting Clean mode's latency to a host (FR-NATIVE-03).

## Open points

- None. *Settled:* when the device drops out and comes back (FR-APP-04), the stage fades in again, because the app builds a new engine for it and every new engine fades in (rule 8).
