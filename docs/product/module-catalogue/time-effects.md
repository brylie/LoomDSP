# Time effects

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-DELAY-01 | One-sample delay | Delays by exactly one sample, to close feedback loops. | | M0 | FR-LIB-06 | Built (`core.route.one-sample-delay`) |
| MT-DELAY-02 | Delay line | An interpolated delay with a modulated time, for building effects and models. | Quality | M1 to M3 | FR-LIB-06 | Built (`core.fx.delay-line`, with its time in seconds or as a note at the tempo, and Quality: Standard reads Catmull-Rom, High the 6-point Lagrange; [delay](../../design/delay.md)) |
| MT-DELAY-03 | All-pass | A delay line with feedback and feed-forward that passes every frequency at equal level, for building reverbs and diffusers. | Quality | M1 to M3 | FR-LIB-06 | Built (`core.filter.all-pass`, with Quality, as the Delay line; [delay](../../design/delay.md)) |
| MT-DELAY-04 | Delay | A finished delay with several taps, feedback, filtering, ping-pong, and time in seconds or notes. Modes are Clean, Tape, Analog, Diffuse, Reverse, and Shimmer. Where the mode does not decide it, there is a choice of how the delay reacts when its time changes: a pitch glide or a crossfade. | Timebase, Character, Mix and output | M3 | FR-LIB-15 | Built in part (`core.fx.delay`: all six modes, with up to four taps, [delay](../../design/delay-effect.md), with its Taps face; the face's Tape form to come) |
| MT-DELAY-05 | Modulated delay | Short delays moved by an LFO. Planned modes are Chorus, Ensemble, Flanger, Through-zero flanger, Vibrato, and Doubler. | Spread, Mix and output | M3 | FR-LIB-09 | Built (`core.fx.modulated-delay`; [spec](../../design/modulated-delay.md)) |
| MT-FX-01 | Reverb | A reverb from a network of delays and diffusers. Modes are Room, Hall, Plate, Spring, Shimmer, and Cloud. | Character, Mix and output | M3 | FR-LIB-09 | Built (`core.fx.reverb`: all six modes, [reverb](../../design/reverb.md); the Taps face to come) |
| MT-FX-02 | Phaser | Swept all-pass stages that move notches through the sound. | Mix and output | M3 | FR-LIB-15 | Built (`core.fx.phaser`, [phaser](../../design/phaser.md); the Response curve face to come) |
| MT-FX-03 | Tremolo and auto-pan (abstraction) | An LFO moving level or stereo position. Planned modes are Tremolo, Harmonic tremolo, and Auto-pan. | | M3 | FR-LIB-15 | Built as three built-ins, Tremolo, Harmonic tremolo, and Auto-pan (`crates/kudelma-app/library/`; [effect built-ins](../../design/effect-built-ins.md#tremolo-harmonic-tremolo-and-auto-pan-mt-fx-03)) |
| MT-FX-04 | Buffer repeat | Captures a short slice of the input and repeats it, with reverse and a tape-stop slowdown. A live performance tool. | Timebase, Mix and output | M3 | New | Built (`core.fx.buffer-repeat`; [spec](../../design/buffer-repeat.md)) |
| MT-FX-05 | Frequency shifter | Moves every partial up or down by a fixed number of hertz. | Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-FX-06 | Pitch shifter | Changes pitch without changing length. | Quality, Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-FX-07 | Varispeed | Changes playback speed and pitch together, with tape-style wobble. Proposed: its wobble is the shared tape wobble of the Tape module (MT-FX-18), so the two move alike. | Mix and output | M3.5 | New | Planned |
| MT-FX-08 | Freeze | Holds the current sound as an endless texture. | Mix and output | M3.5 | New | Planned |
| MT-FX-09 | Convolution | Applies a recorded impulse response, for real spaces and unusual filters. | Mix and output | M3.5 | New | Planned |
| MT-FX-10 | Spatialiser | Moves a sound around a stereo or multichannel field. | | M3.5 | New | Planned |
| MT-FX-11 | Rotary speaker (abstraction) | The pitch wobble, level change, and filtering of a spinning speaker. | | M3.5 | New | Planned |
| MT-FX-12 | Amp and cabinet (abstraction) | Amplifier-style drive followed by speaker colouring. | | M3.5 | New | Planned |
| MT-FX-13 | Exciter (abstraction) | Adds brightness by shaping the high part of a signal and mixing it back in. | Mix and output | M3 | New | Idea |
| MT-FX-14 | Drive | A finished effect for overdrive, distortion, fuzz, tube, tape, and warm saturation, in one Mode list, with filters before and after and automatic level match. | Character, Quality, Mix and output | M3 | FR-LIB-09 | Built (`core.distort.drive`, [shapers](../../design/shapers.md#drive-mt-fx-14); oversampling, the Quality trait, waits for #538) |
| MT-FX-15 | Envelope filter (abstraction) | A filter that opens with how loud you play (auto-wah), or by a pedal (wah). | | M3 | New | Built as the built-in Envelope filter (`crates/kudelma-app/library/Envelope filter.ron`; [effect built-ins](../../design/effect-built-ins.md#envelope-filter-mt-fx-15)) |
| MT-FX-16 | Harmoniser (abstraction) | Adds pitch-shifted voices that follow the patch scale. | Scale awareness | M3.5 | New | Planned |
| MT-FX-17 | Pitch correction | Moves a sung or played pitch to the nearest note of the scale, softly or hard. Needs the pitch tracker (MT-PITCH-04). | Scale awareness | M3.5 | New | Planned |
| MT-FX-18 | Tape | Gives a sound the colour of analogue tape: soft saturation, treble loss and a low bump set by the tape speed, wow and flutter, hiss, and dropouts. It shares its saturation, loss, and wobble with the Delay's Tape mode (MT-DELAY-04), so the two sound alike. Drive's Tape mode (MT-FX-14) is only a saturation voicing; this is the whole machine, with time and noise. Speed here is a voicing and never changes the pitch, as Varispeed (MT-FX-07) does. | Mix and output | M3 | FR-LIB-15 | Built (`core.fx.tape`, [tape](../../design/tape.md); the Transfer curve face to come) |
