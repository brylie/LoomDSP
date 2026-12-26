use super::*;
use kudelma_core::{
    Channels, Module, ModuleRole, ParamOptions, ParamSpec, PortIo, PortSpec, ProcessContext, SignalType,
    TransportSettings, input, input_index, output, output_index, param, param_index,
};
use std::path::PathBuf;

/// A port for test descriptors.
const fn port(name: &'static str, signal: SignalType) -> PortSpec {
    PortSpec {
        name,
        label: name,
        signal,
        description: "A test port.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: ParamOptions::DEFAULT,
    }
}

/// Output indices of [`ECHO`].
mod out {
    pub const A: usize = 0;
    pub const BAR: usize = 1;
    pub const BEAT: usize = 2;
    pub const PLAY: usize = 3;
    pub const VALUE: usize = 4;
    pub const CONNECTED: usize = 5;
    pub const MIDI: usize = 6;
    pub const GAIN: usize = 7;
}

/// Copies its inputs to its outputs and reports what it sees.
static ECHO: ModuleDescriptor = ModuleDescriptor {
    id: "test.echo",
    version: 1,
    name: "Echo",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Copies inputs to outputs.",
    inputs: &[
        port("a", SignalType::Modulation),
        port("bar", SignalType::Phase).with_default(PortDefault::BarPhase),
        port("beat", SignalType::Phase).with_default(PortDefault::BeatPhase),
        port("play", SignalType::Gate).with_default(PortDefault::Playing),
        port("value", SignalType::Modulation).with_default(PortDefault::Value(0.25)),
    ],
    outputs: &[
        port("a", SignalType::Modulation),
        port("bar", SignalType::Phase),
        port("beat", SignalType::Phase),
        port("play", SignalType::Gate),
        port("value", SignalType::Modulation),
        port("connected", SignalType::Gate),
        port("midi", SignalType::Gate),
        port("gain", SignalType::Modulation),
    ],
    params: &[param("gain", 0.0, 2.0, 1.0, "")],
    role: ModuleRole::Dsp(|_| Box::new(Echo { gain: 0.0 })),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

struct Echo {
    gain: f32,
}

impl Module for Echo {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for port in 0..5 {
            let input = io.input(port).to_vec();
            io.output(port).copy_from_slice(&input);
        }
        let connected = if io.is_connected(0) { 1.0 } else { 0.0 };
        io.output(out::CONNECTED).fill(connected);
        let midi = io.output(out::MIDI);
        midi.fill(0.0);
        for (frame, _) in ctx.midi() {
            midi[frame] = 1.0;
        }
        io.output(out::GAIN).fill(self.gain);
    }

    fn set_param(&mut self, _: usize, value: f32) {
        self.gain = value;
    }
}

/// Outputs the length of each call: wrong on purpose.
static CALL_LENGTH: ModuleDescriptor = ModuleDescriptor {
    id: "test.call_length",
    version: 1,
    name: "Call length",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Depends on block size.",
    inputs: &[],
    outputs: &[port("out", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(CallLength)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

struct CallLength;

impl Module for CallLength {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let frames = io.frames() as f32;
        io.output(0).fill(frames);
    }
}

/// Outputs NaN at frame 10.
static NAN_AT_TEN: ModuleDescriptor = ModuleDescriptor {
    id: "test.nan",
    version: 1,
    name: "NaN",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Not finite.",
    inputs: &[],
    outputs: &[port("out", SignalType::Audio)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(NanAtTen { frame: 0 })),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

struct NanAtTen {
    frame: usize,
}

impl Module for NanAtTen {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for value in io.output(0) {
            *value = if self.frame == 10 { f32::NAN } else { 0.0 };
            self.frame += 1;
        }
    }
}

/// A reference file in a folder of its own in the temp folder. The folder
/// is removed when the test ends, also when it panics.
struct TempReference {
    /// The reference file's path, inside `_folder`.
    path: PathBuf,
    /// Owns the folder and removes it on drop.
    _folder: TempDir,
}

impl std::ops::Deref for TempReference {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.path
    }
}

/// A reference file named `name` that does not exist yet.
fn temp_reference(name: &str) -> TempReference {
    let folder = TempDir::new("test");
    TempReference {
        path: folder.join(format!("{name}.wav")),
        _folder: folder,
    }
}

fn ramp(offset: f32) -> Harness {
    Harness::new(&ECHO).sample_rate(1_000.0).frames(300).input(
        input!(ECHO, "a"),
        Signal::from_fn(move |frame| frame as f32 * 0.01 + offset),
    )
}

#[test]
fn renders_inputs_and_parameters_for_the_given_length() {
    let render = Harness::new(&ECHO)
        .sample_rate(1_000.0)
        .seconds(0.5)
        .input(input!(ECHO, "a"), Signal::from_fn(|frame| frame as f32))
        .param_clamped(param!(ECHO, "gain"), 5.0)
        .render();
    assert_eq!(render.frames(), 500);
    assert_eq!(render.sample_rate(), 1_000.0);
    assert!(
        render
            .output(output!(ECHO, "a"))
            .iter()
            .enumerate()
            .all(|(i, &v)| v == i as f32)
    );
    // Clamped to the range, as the controller clamps it.
    assert!(render.output(output!(ECHO, "gain")).iter().all(|&v| v == 2.0));
    assert!(render.outputs()[out::CONNECTED].iter().all(|&v| v == 1.0));
}

#[test]
fn parameters_start_at_their_defaults() {
    let render = Harness::new(&ECHO).frames(10).render();
    assert!(render.output(output!(ECHO, "gain")).iter().all(|&v| v == 1.0));
}

#[test]
fn unconnected_inputs_read_their_port_defaults() {
    let settings = TransportSettings {
        tempo: 133.0,
        ..TransportSettings::default()
    };
    let harness = Harness::new(&ECHO).transport(settings).frames(5_000);
    let transport = TransportInfo::new(DEFAULT_SAMPLE_RATE, settings, 0.0);
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        let outputs = render.outputs();
        let mut bar = outputs[out::BAR].iter().enumerate();
        assert!(bar.all(|(frame, &v)| v == transport.bar_phase_at(frame)));
        let mut beat = outputs[out::BEAT].iter().enumerate();
        assert!(beat.all(|(frame, &v)| v == transport.beat_phase_at(frame)));
        assert!(outputs[out::A].iter().all(|&v| v == 0.0));
        assert!(outputs[out::PLAY].iter().all(|&v| v == 1.0));
        assert!(outputs[out::VALUE].iter().all(|&v| v == 0.25));
        assert!(outputs[out::CONNECTED].iter().all(|&v| v == 0.0));
    }
    harness.check_block_sizes();
}

#[test]
fn a_stopped_transport_holds_still() {
    let render = Harness::new(&ECHO).frames(100).render();
    assert!(render.outputs()[out::BAR].iter().all(|&v| v == 0.0));
    assert!(render.outputs()[out::PLAY].iter().all(|&v| v == 0.0));
}

#[test]
fn midi_lands_on_its_frame_at_every_block_size() {
    let frames = [0, 76, 77, 300, 511, 512, 999];
    let harness = Harness::new(&ECHO)
        .frames(1_000)
        .midi(frames.map(|frame| MidiEvent::note_on(frame, 0, 60, 100)));
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        let midi = &render.outputs()[out::MIDI];
        for (frame, &value) in midi.iter().enumerate() {
            let expected = if frames.contains(&(frame as u32)) { 1.0 } else { 0.0 };
            assert_eq!(value, expected, "frame {frame}, block size {block}");
        }
    }
    harness.check_block_sizes();
}

#[test]
#[should_panic(expected = "past the end of the render")]
fn midi_past_the_end_fails() {
    Harness::new(&ECHO)
        .frames(10)
        .midi([MidiEvent::note_on(10, 0, 60, 100)])
        .render();
}

#[test]
#[should_panic(expected = "with block size 1, but 512 with block size 512")]
fn block_size_dependence_fails() {
    Harness::new(&CALL_LENGTH).frames(1_000).check_block_sizes();
}

#[test]
#[should_panic(expected = "test.nan: output `out` is NaN at frame 10")]
fn non_finite_output_fails() {
    Harness::new(&NAN_AT_TEN).frames(100).check_block_sizes();
}

#[test]
fn a_written_reference_matches() {
    let file = temp_reference("matches");
    let harness = ramp(0.0);
    let render = harness.render();
    harness.compare_or_update(&render, &file, true);
    harness.compare_or_update(&render, &file, false);

    // One channel per output, at the render's sample rate.
    let spec = hound::WavReader::open(&*file).expect("written").spec();
    assert_eq!(usize::from(spec.channels), ECHO.outputs.len());
    assert_eq!(spec.sample_rate, 1_000);
    assert_eq!(spec.sample_format, hound::SampleFormat::Float);
}

/// A reference in any other format than 32-bit float fails.
#[test]
#[should_panic(expected = "not a 32-bit float WAV file (16-bit Int)")]
fn an_integer_reference_fails() {
    let file = temp_reference("integer");
    let render = ramp(0.0).render();
    let spec = hound::WavSpec {
        channels: render.outputs().len() as u16,
        sample_rate: 1_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&*file, spec).expect("created");
    for _ in 0..render.frames() * render.outputs().len() {
        writer.write_sample(0i16).expect("written");
    }
    writer.finalize().expect("finished");
    ramp(0.0).compare_or_update(&render, &file, false);
}

#[test]
fn differences_within_the_tolerance_pass() {
    let file = temp_reference("within");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let close = ramp(5e-6);
    close.compare_or_update(&close.render(), &file, false);
}

/// The report line of `harness` against the reference `file`, or `None` if the
/// comparison never reached it. Also returns whether the comparison passed.
fn reported(harness: &Harness, file: &Path) -> (Option<String>, bool) {
    let render = harness.render();
    let mut line = None;
    let passed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let channels = reference::Channels::of(&render);
        reference::compare_reporting(&channels, file, DEFAULT_TOLERANCE, |text| line = Some(text.to_string()));
    }));
    (line, passed.is_ok())
}

/// A report says a bit-identical reference is the same, and writes nothing.
#[test]
fn the_report_says_an_identical_reference_is_the_same() {
    let file = temp_reference("report-same");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let before = std::fs::read(&*file).unwrap();
    let (line, passed) = reported(&harness, &file);
    assert!(passed);
    assert_eq!(line.unwrap(), format!("kudelma-reference | same | {}", file.display()));
    assert_eq!(std::fs::read(&*file).unwrap(), before, "the report writes nothing");
}

/// A report names a difference the tolerance allows, with the number of samples
/// and the largest difference, so a stale file shows. -0 and 0 differ too.
#[test]
fn the_report_names_a_difference_inside_the_tolerance() {
    let file = temp_reference("report-within");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let (line, passed) = reported(&ramp(5e-6), &file);
    assert!(passed, "5e-6 is inside the tolerance");
    let line = line.unwrap();
    let fields: Vec<&str> = line.split(" | ").collect();
    assert_eq!(fields[1], "differs", "{line}");
    let (differ, total): (usize, usize) = (fields[3].parse().unwrap(), fields[4].parse().unwrap());
    assert!(differ > 0 && differ <= total, "{line}");
    let largest: f32 = fields[5].parse().unwrap();
    assert!(largest > 1e-6 && largest < 1e-5, "{line}");

    let zeros = |value: f32| {
        Harness::new(&ECHO)
            .sample_rate(1_000.0)
            .frames(8)
            .input(input!(ECHO, "a"), Signal::constant(value))
    };
    let file = temp_reference("report-zero");
    zeros(0.0).compare_or_update(&zeros(0.0).render(), &file, true);
    let (line, passed) = reported(&zeros(-0.0), &file);
    assert!(passed, "-0 equals 0 in the comparison");
    assert!(line.unwrap().contains(" | differs | "), "the report compares bits");
}

/// The report line comes before a difference beyond the tolerance panics.
#[test]
fn the_report_comes_before_a_failure() {
    let file = temp_reference("report-beyond");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let (line, passed) = reported(&ramp(1e-3), &file);
    assert!(!passed, "1e-3 is beyond the tolerance");
    assert!(line.unwrap().contains(" | differs | "));
}

#[test]
#[should_panic(expected = "test.echo: output `a` differs from")]
fn differences_beyond_the_tolerance_fail() {
    let file = temp_reference("beyond");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let changed = ramp(1e-3);
    changed.compare_or_update(&changed.render(), &file, false);
}

#[test]
fn the_tolerance_can_be_set() {
    let file = temp_reference("tolerance");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let changed = ramp(1e-3).tolerance(1e-2);
    changed.compare_or_update(&changed.render(), &file, false);
}

#[test]
fn updating_overwrites_a_different_reference() {
    let file = temp_reference("update");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let changed = ramp(1.0);
    let render = changed.render();
    changed.compare_or_update(&render, &file, true);
    changed.compare_or_update(&render, &file, false);
}

#[test]
#[should_panic(expected = "Create it with `KUDELMA_UPDATE_REFERENCES=1 cargo test`")]
fn a_missing_reference_fails() {
    let file = temp_reference("missing");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, false);
}

#[test]
#[should_panic(expected = "300 frames long; the render has 8 outputs at 1000 Hz, 200 frames long")]
fn a_reference_of_another_length_fails() {
    let file = temp_reference("length");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let shorter = ramp(0.0).frames(200);
    shorter.compare_or_update(&shorter.render(), &file, false);
}

#[test]
#[should_panic(expected = "at 1000 Hz, 300 frames long; the render has 8 outputs at 2000 Hz")]
fn a_reference_at_another_sample_rate_fails() {
    let file = temp_reference("rate");
    let harness = ramp(0.0);
    harness.compare_or_update(&harness.render(), &file, true);
    let faster = ramp(0.0).sample_rate(2_000.0);
    faster.compare_or_update(&faster.render(), &file, false);
}

/// An input key of another module type fails: a key names one module's port
/// (ADR-0080). A name the module does not have fails to compile.
#[test]
#[should_panic(expected = "test.echo: the input key belongs to `test.product`")]
fn inputs_of_another_module_fail() {
    let _ = Harness::new(&ECHO).input(input!(PRODUCT, "a"), Signal::constant(1.0));
}

/// A parameter key of another module type fails, as an input key does.
#[test]
#[should_panic(expected = "test.echo: the parameter key belongs to `test.count`")]
fn parameters_of_another_module_fail() {
    let _ = Harness::new(&ECHO).param(param!(COUNT, "gain"), 1.0);
}

#[test]
#[should_panic(expected = "the harness tests modules with an instance")]
fn unit_delays_are_refused() {
    static DELAY: ModuleDescriptor = ModuleDescriptor {
        id: "test.delay",
        version: 1,
        name: "Delay",
        category: "Test",
        family: kudelma_core::Family::Interface,
        description: "",
        inputs: &[port("in", SignalType::Audio)],
        outputs: &[port("out", SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: kudelma_core::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    let _ = Harness::new(&DELAY);
}

/// Has a port and a parameter with no description: missing on purpose.
static UNDOCUMENTED: ModuleDescriptor = ModuleDescriptor {
    id: "test.undocumented",
    version: 1,
    name: "Undocumented",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Leaves out port and parameter text.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[port("out", SignalType::Audio)],
    params: &[ParamSpec {
        name: "gain",
        label: "",
        description: " ",
        min: 0.0,
        max: 1.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }],
    role: ModuleRole::Dsp(|_| Box::new(CallLength)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

#[test]
#[should_panic(
    expected = "test.undocumented: input `in` has no description; parameter `gain` has no label; \
                           parameter `gain` has no description. Give every port and parameter"
)]
fn undocumented_ports_and_parameters_fail() {
    let _ = Harness::new(&UNDOCUMENTED).frames(4).render();
}

#[test]
fn undocumented_ports_and_parameters_can_be_allowed() {
    let render = Harness::new(&UNDOCUMENTED).frames(4).allow_undocumented().render();
    assert_eq!(render.frames(), 4);
}

#[test]
fn signals() {
    let phase = Signal::phase(440.0).render(48_000, 48_000.0);
    assert!(phase.iter().all(|&p| (0.0..1.0).contains(&p)));
    assert_eq!(phase[0], 0.0);
    assert!((phase[1] - 440.0 / 48_000.0).abs() < 1e-7);

    let gate = Signal::gate(0.01, 0.02).render(30, 1_000.0);
    let high: Vec<usize> = (0..30).filter(|&i| gate[i] == 1.0).collect();
    assert_eq!(high, (10..20).collect::<Vec<_>>());

    assert_eq!(Signal::constant(0.5).render(3, 1.0), vec![0.5; 3]);
    assert_eq!(Signal::samples([1.0, 2.0, 3.0]).render(2, 1.0), vec![1.0, 2.0]);
}

#[test]
#[should_panic(expected = "Signal::samples has 2 samples, but the render is 3 frames long")]
fn too_few_samples_fail() {
    Signal::samples([1.0, 2.0]).render(3, 1.0);
}

/// Sums its input forever: keeps any NaN it is given. Wrong on purpose.
static SUM: ModuleDescriptor = ModuleDescriptor {
    id: "test.sum",
    version: 1,
    name: "Sum",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Keeps a running sum.",
    inputs: &[port("in", SignalType::Modulation)],
    outputs: &[port("out", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Sum(0.0))),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// The running sum of [`SUM`].
struct Sum(f32);

impl Module for Sum {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        for (out, &x) in out.iter_mut().zip(input) {
            self.0 += x;
            *out = self.0;
        }
    }
}

/// A module that keeps a NaN in its state fails, naming the input, the
/// value, and the output.
#[test]
#[should_panic(expected = "test.sum: after NaN on input `in` (frames 998 to 1005), output `out` is still NaN")]
fn a_module_that_keeps_a_non_finite_input_fails() {
    Harness::new(&SUM).frames(2_000).check_non_finite_recovery();
}

/// A module with no state passes: its output is finite again as soon as
/// the input is. Unconnected inputs are checked too.
#[test]
fn a_module_without_state_recovers() {
    Harness::new(&ECHO).frames(2_000).check_non_finite_recovery();
    ramp(0.0).frames(2_000).check_non_finite_recovery();
}

/// The render must be long enough to show recovery.
#[test]
#[should_panic(expected = "but the non-finite check needs more than 1486")]
fn a_short_render_cannot_show_recovery() {
    Harness::new(&ECHO).frames(1_000).check_non_finite_recovery();
}

/// The recovery window is 10 ms at any sample rate, so a render at 96 kHz
/// needs 960 recovery frames, not 480.
#[test]
#[should_panic(expected = "but the non-finite check needs more than 1966")]
fn the_recovery_window_scales_with_the_sample_rate() {
    Harness::new(&ECHO)
        .sample_rate(96_000.0)
        .frames(1_900)
        .check_non_finite_recovery();
}

/// Two channels named for a patch's output, for the `check_channels` tests.
fn stereo(offset: f32) -> Vec<Vec<f32>> {
    vec![vec![0.25; 100], (0..100).map(|i| i as f32 * 0.01 + offset).collect()]
}

/// `check_channels` passes against the file `write` made from the same
/// samples (#93).
#[test]
fn check_channels_matches_its_own_file() {
    let file = temp_reference("stereo");
    let samples = stereo(0.0);
    let channels = reference::Channels {
        id: "test.ron",
        names: vec!["left", "right"],
        samples: &samples,
        sample_rate: 1_000.0,
    };
    reference::write(&channels, &file);
    check_channels(
        "test.ron",
        &["left", "right"],
        &samples,
        1_000.0,
        &file,
        DEFAULT_TOLERANCE,
    );
}

/// A difference names the patch and the channel by the names given.
#[test]
#[should_panic(expected = "test.ron: output `right` differs from")]
fn a_channel_that_differs_is_named() {
    let file = temp_reference("stereo-differs");
    let (before, after) = (stereo(0.0), stereo(0.5));
    let channels = |samples| reference::Channels {
        id: "test.ron",
        names: vec!["left", "right"],
        samples,
        sample_rate: 1_000.0,
    };
    reference::write(&channels(&before), &file);
    reference::compare(&channels(&after), &file, DEFAULT_TOLERANCE);
}

/// Counts frames. `copies` says whether it hands the count over. Its gain
/// glides toward its target by a tenth each frame, and `snaps` says whether
/// `reset` ends the glide.
#[derive(Clone)]
struct Count {
    frames: f32,
    gain: f32,
    target: f32,
    copies: bool,
    snaps: bool,
    clears: bool,
}

impl Count {
    /// A count at 0 with gain 1.
    fn new(copies: bool, snaps: bool, clears: bool) -> Self {
        Self {
            frames: 0.0,
            gain: 1.0,
            target: 1.0,
            copies,
            snaps,
            clears,
        }
    }
}

impl Module for Count {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for value in io.output(0) {
            self.gain += (self.target - self.gain) * 0.1;
            *value = self.frames * self.gain;
            self.frames += 1.0;
        }
    }

    fn set_param(&mut self, _: usize, value: f32) {
        self.target = value;
    }

    fn reset(&mut self) {
        if self.clears {
            self.frames = 0.0;
        }
        if self.snaps {
            self.gain = self.target;
        }
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        self.copies && kudelma_core::copy_state(self, other)
    }
}

/// A [`Count`] descriptor with the given copying, snapping, and clearing.
macro_rules! count {
    ($name:ident, $id:literal, $copies:literal, $snaps:literal, $clears:literal) => {
        static $name: ModuleDescriptor = ModuleDescriptor {
            id: $id,
            version: 1,
            name: "Count",
            category: "Test",
            family: kudelma_core::Family::Interface,
            description: "Counts frames.",
            inputs: &[],
            outputs: &[port("out", SignalType::Modulation)],
            params: &[param("gain", 0.0, 4.0, 1.0, "")],
            role: ModuleRole::Dsp(|_| Box::new(Count::new($copies, $snaps, $clears))),
            panel: kudelma_core::Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
    };
}

count!(COUNT, "test.count", true, true, true);
count!(COUNT_NO_COPY, "test.count-no-copy", false, true, true);
count!(COUNT_NO_SNAP, "test.count-no-snap", true, false, true);
count!(COUNT_NO_CLEAR, "test.count-no-clear", true, true, false);

/// A module that hands over all its state passes the copy check and says
/// it copied.
#[test]
fn a_module_that_copies_its_state_passes() {
    assert!(
        Harness::new(&COUNT)
            .frames(200)
            .param(param!(COUNT, "gain"), 2.0)
            .check_copy_state(100)
    );
}

/// A module with state that does not copy it fails, naming the frame.
#[test]
#[should_panic(expected = "test.count-no-copy: output `out` at frame 100")]
fn a_module_that_keeps_its_state_fails_the_copy_check() {
    Harness::new(&COUNT_NO_COPY).frames(200).check_copy_state(100);
}

/// A module whose `reset` clears its count and snaps its glide passes.
#[test]
fn a_reset_that_clears_and_snaps_passes() {
    Harness::new(&COUNT)
        .frames(200)
        .param(param!(COUNT, "gain"), 2.0)
        .check_reset();
}

/// A module that still glides after `reset` fails the reset check.
#[test]
#[should_panic(expected = "test.count-no-snap: output `out` at frame 1")]
fn a_reset_that_leaves_a_glide_fails() {
    Harness::new(&COUNT_NO_SNAP)
        .frames(200)
        .param(param!(COUNT_NO_SNAP, "gain"), 2.0)
        .check_reset();
}

/// A module that keeps what `process` changed fails the reset check, on the
/// first frame, which is what a player would hear after a panic.
#[test]
#[should_panic(expected = "test.count-no-clear: output `out` at frame 0")]
fn a_reset_that_keeps_state_fails() {
    Harness::new(&COUNT_NO_CLEAR).frames(200).check_reset();
}

/// The copy check names the block size, so a failure at one size is easy to
/// reproduce. Block size 1 runs first.
#[test]
#[should_panic(expected = "(block size 1, `copy_state_from` returned false)")]
fn the_copy_check_runs_at_block_size_one() {
    Harness::new(&COUNT_NO_COPY).frames(200).check_copy_state(100);
}

/// A phase counted from its value at the last rising edge of `reset`. With
/// `wraps` off, it stores the input as it comes, as a phase module once did: a huge
/// stored value leaves no fraction in later ones (#552).
#[derive(Clone)]
struct PhaseOffset {
    wraps: bool,
    offset: f32,
    reset: kudelma_core::signal::EdgeDetector,
}

impl Module for PhaseOffset {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([phase, reset], [out]) = io.split::<2, 1>();
        for ((out, &phase), &reset) in out.iter_mut().zip(phase).zip(reset) {
            let phase = if self.wraps { phase - phase.floor() } else { phase };
            if self.reset.rising(reset) {
                self.offset = phase;
            }
            let x = phase - self.offset;
            *out = x - x.floor();
        }
    }
}

/// A [`PhaseOffset`] descriptor that wraps its input or not.
macro_rules! phase_offset {
    ($name:ident, $id:literal, $wraps:literal) => {
        static $name: ModuleDescriptor = ModuleDescriptor {
            id: $id,
            version: 1,
            name: "Phase Offset",
            category: "Test",
            family: kudelma_core::Family::Interface,
            description: "Counts a phase from the last reset.",
            inputs: &[port("phase", SignalType::Phase), port("reset", SignalType::Gate)],
            outputs: &[port("phase", SignalType::Phase)],
            params: &[],
            role: ModuleRole::Dsp(|_| {
                Box::new(PhaseOffset {
                    wraps: $wraps,
                    offset: 0.0,
                    reset: kudelma_core::signal::EdgeDetector::new(),
                })
            }),
            panel: kudelma_core::Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
    };
}

phase_offset!(PHASE_OFFSET, "test.phase-offset", true);
phase_offset!(STICKY_OFFSET, "test.sticky-offset", false);

/// A harness for a phase offset module on the extreme check's slow signal.
fn on_extreme_busy(descriptor: &'static ModuleDescriptor) -> Harness {
    let [phase, reset] = [PHASE_OFFSET_PHASE, PHASE_OFFSET_RESET].map(|index| input_at(descriptor, index));
    Harness::new(descriptor)
        .frames(EXTREME_RENDER)
        .input(phase, Signal::extreme_busy())
        .input(reset, Signal::extreme_busy())
}

/// The phase input of both phase offset modules, which share their ports.
const PHASE_OFFSET_PHASE: usize = input_index!(PHASE_OFFSET, "phase");
/// The reset input of both phase offset modules.
const PHASE_OFFSET_RESET: usize = input_index!(PHASE_OFFSET, "reset");

/// Input `index` of `descriptor`, for a helper shared by modules with the
/// same ports.
fn input_at(descriptor: &'static ModuleDescriptor, index: usize) -> InputKey {
    descriptor
        .input_keys()
        .nth(index)
        .expect("the modules share their inputs")
}

/// A module that keeps a captured phase small passes, though its offset differs
/// from a clean render's: the phase moves at the same speed.
#[test]
fn a_wrapped_capture_passes_the_extreme_check() {
    on_extreme_busy(&PHASE_OFFSET).check_extreme_recovery();
}

/// The first bug found in a phase reset (#531): subtracting a huge value of the other
/// sign overflows, and wrapping it gives NaN. A hold of one sign misses this,
/// because the stored value and the input cancel.
#[test]
#[should_panic(expected = "not finite")]
fn a_stored_huge_value_that_overflows_fails_the_extreme_check() {
    on_extreme_busy(&STICKY_OFFSET).check_extreme_stays_bounded_on(input!(STICKY_OFFSET, "phase"));
}

/// The second bug found in a phase reset (#531): after a huge capture, ordinary inputs
/// lose their fraction, so the output stops moving. Its values stay inside 0 to
/// 1, so only the comparison sees this, which needs the next edge to come after
/// it. The stored `f32::MAX` is held for the first pass, which has no overflow.
#[test]
#[should_panic(expected = "after 3.4028235e38 then 3.4028235e38 on input `phase`, output `phase`")]
fn a_stored_huge_value_that_loses_the_fraction_fails_the_extreme_check() {
    on_extreme_busy(&STICKY_OFFSET).check_extreme_recovery();
}

/// The check for one input looks at that input only, so a fault on another stays
/// out of it. The sticky module's faults are on `phase`.
#[test]
fn the_check_for_one_input_leaves_the_others_alone() {
    on_extreme_busy(&STICKY_OFFSET).check_extreme_recovery_on(input!(STICKY_OFFSET, "reset"));
}

/// An input of another module type fails: a key names one module's port
/// (ADR-0080).
#[test]
#[should_panic(expected = "test.phase-offset: the input key belongs to `test.sticky-offset`")]
fn the_check_for_one_input_needs_an_input_of_the_module() {
    on_extreme_busy(&PHASE_OFFSET).check_extreme_recovery_on(input!(STICKY_OFFSET, "phase"));
}

/// A render too short to show the next edge fails, so the check cannot be
/// shortened by accident.
#[test]
#[should_panic(expected = "the extreme check needs 48000")]
fn the_extreme_check_needs_its_whole_render() {
    Harness::new(&PHASE_OFFSET).frames(1_000).check_extreme_recovery();
}

/// A module with an output and no inputs.
static NO_INPUTS: ModuleDescriptor = ModuleDescriptor {
    id: "test.no-inputs",
    version: 1,
    name: "No Inputs",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Has no inputs.",
    inputs: &[],
    outputs: &[port("out", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Silent)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// Writes silence, which is what a new output buffer holds.
#[derive(Clone)]
struct Silent;

impl Module for Silent {
    fn process(&mut self, _: &ProcessContext<'_>, _: &mut PortIo<'_>) {}
}

/// Stores `in` on each rising edge of `trigger`, with or without a guard against
/// a non-finite value, as Sample and Hold does.
#[derive(Clone)]
struct Capture {
    guarded: bool,
    held: f32,
    trigger: kudelma_core::signal::EdgeDetector,
}

impl Module for Capture {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input, trigger], [out]) = io.split::<2, 1>();
        for ((out, &input), &trigger) in out.iter_mut().zip(input).zip(trigger) {
            if self.trigger.rising(trigger) && (!self.guarded || input.is_finite()) {
                self.held = input;
            }
            *out = self.held;
        }
    }
}

/// A [`Capture`] descriptor, guarded or not.
macro_rules! capture {
    ($name:ident, $id:literal, $guarded:literal) => {
        static $name: ModuleDescriptor = ModuleDescriptor {
            id: $id,
            version: 1,
            name: "Capture",
            category: "Test",
            family: kudelma_core::Family::Interface,
            description: "Stores its input on a trigger.",
            inputs: &[
                port("in", SignalType::Modulation),
                port("trigger", SignalType::Gate),
            ],
            outputs: &[port("out", SignalType::Modulation)],
            params: &[],
            role: ModuleRole::Dsp(|_| {
                Box::new(Capture {
                    guarded: $guarded,
                    held: 0.0,
                    trigger: kudelma_core::signal::EdgeDetector::new(),
                })
            }),
            panel: kudelma_core::Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
    };
}

capture!(GUARDED_CAPTURE, "test.guarded-capture", true);
capture!(UNGUARDED_CAPTURE, "test.unguarded-capture", false);

/// A harness for a capture module on the non-finite check's signal.
fn on_non_finite_busy(descriptor: &'static ModuleDescriptor) -> Harness {
    let [input, trigger] = [CAPTURE_IN, CAPTURE_TRIGGER].map(|index| input_at(descriptor, index));
    Harness::new(descriptor)
        .frames(4_000)
        .input(input, Signal::non_finite_busy())
        .input(trigger, Signal::non_finite_busy())
}

/// The audio input of both capture modules, which share their ports.
const CAPTURE_IN: usize = input_index!(GUARDED_CAPTURE, "in");
/// The trigger input of both capture modules.
const CAPTURE_TRIGGER: usize = input_index!(GUARDED_CAPTURE, "trigger");

/// A module that stores a bad input on another input's edge fails, which is the
/// gap #564 closes. The bad frames must cover the edge for this to show.
#[test]
#[should_panic(expected = "test.unguarded-capture: after NaN on input `in`")]
fn a_module_that_stores_a_bad_input_on_a_trigger_fails() {
    on_non_finite_busy(&UNGUARDED_CAPTURE).check_non_finite_recovery();
}

/// The check's timing holds at the rates up to its limit, and not above it: at 96
/// kHz the next edge overwrites the bad value before the recovery time ends, so
/// this module passes. The spec lists this as a known limit.
#[test]
fn the_non_finite_signal_covers_rates_below_its_limit() {
    let check = |rate: f32| {
        let harness = on_non_finite_busy(&UNGUARDED_CAPTURE).sample_rate(rate);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| harness.check_non_finite_recovery())).is_err()
    };
    assert!(check(44_100.0));
    assert!(check(88_200.0));
    assert!(
        !check(96_000.0),
        "the limit moved, so update the spec and the signal's comment"
    );
}

/// With the guard, the same module passes.
#[test]
fn a_module_that_guards_what_it_stores_passes() {
    on_non_finite_busy(&GUARDED_CAPTURE).check_non_finite_recovery();
}

/// Multiplies its two inputs, with no limit on the result.
#[derive(Clone)]
struct Product;

impl Module for Product {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        for ((out, &a), &b) in out.iter_mut().zip(a).zip(b) {
            *out = a * b;
        }
    }
}

/// The module for [`Product`].
static PRODUCT: ModuleDescriptor = ModuleDescriptor {
    id: "test.product",
    version: 1,
    name: "Product",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Multiplies two inputs.",
    inputs: &[port("a", SignalType::Modulation), port("b", SignalType::Modulation)],
    outputs: &[port("out", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Product)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A harness for [`Product`] on the extreme check's slow signal.
fn product() -> Harness {
    Harness::new(&PRODUCT)
        .frames(EXTREME_RENDER)
        .input(input!(PRODUCT, "a"), Signal::extreme_busy())
        .input(input!(PRODUCT, "b"), Signal::extreme_busy())
}

/// One huge input at a time stays finite here, which is the gap #575 closes.
#[test]
fn a_product_passes_with_one_huge_input_at_a_time() {
    product().check_extreme_recovery();
}

/// Both inputs huge overflow, and the failure says every input took the value.
#[test]
#[should_panic(expected = "test.product: after 3.4028235e38 then 3.4028235e38 on every input at once, output `out`")]
fn a_product_that_overflows_fails_with_every_input_huge() {
    product().check_extreme_recovery_all();
}

/// Each level of the all-input check looks for the overflow.
#[test]
#[should_panic(expected = "not finite")]
fn the_finite_level_sees_an_overflow_with_every_input_huge() {
    product().check_extreme_finite_all();
}

/// Each of the other all-input levels sees it too.
#[test]
#[should_panic(expected = "not finite")]
fn the_bounded_level_sees_an_overflow_with_every_input_huge() {
    product().check_extreme_stays_bounded_all();
}

/// A module with no inputs has nothing to send a huge value to, so it passes.
#[test]
fn the_all_input_check_passes_a_module_with_no_inputs() {
    Harness::new(&NO_INPUTS)
        .frames(EXTREME_RENDER)
        .check_extreme_recovery_all();
}

/// A harness that stores a huge input on one edge, and never again. The
/// edge, at 25 ms (frame 1200), falls inside the hold of the extreme value.
fn capture_once() -> Harness {
    Harness::new(&UNGUARDED_CAPTURE)
        .frames(EXTREME_RENDER)
        .input(input!(UNGUARDED_CAPTURE, "trigger"), Signal::gate(0.025, 0.03))
}

/// A value held for good stays finite, so the finite level passes it. That level
/// is for a module with its parameters turned up, which may ring for a long time.
#[test]
fn the_finite_level_allows_a_value_that_stays_huge() {
    capture_once().check_extreme_finite();
}

/// The bounded level refuses the same value.
#[test]
#[should_panic(expected = "it stayed huge")]
fn the_bounded_level_refuses_a_value_that_stays_huge() {
    capture_once().check_extreme_stays_bounded_on(input!(UNGUARDED_CAPTURE, "in"));
}

/// Passes one of its two inputs. Its copy takes the wrong one, which is the bug
/// the shared copy check missed with one signal on every input (#564).
#[derive(Clone)]
struct WrongRouteOnCopy {
    second: bool,
}

impl Module for WrongRouteOnCopy {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let copied = kudelma_core::copy_state(self, other);
        self.second.toggle();
        copied
    }

    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([a, b], [out]) = io.split::<2, 1>();
        out.copy_from_slice(if self.second { b } else { a });
    }
}

/// The module for [`WrongRouteOnCopy`].
static WRONG_ROUTE: ModuleDescriptor = ModuleDescriptor {
    id: "test.wrong-route",
    version: 1,
    name: "Wrong Route",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Passes the wrong input after a copy.",
    inputs: &[port("a", SignalType::Modulation), port("b", SignalType::Modulation)],
    outputs: &[port("out", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(WrongRouteOnCopy { second: false })),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// With one signal on every input, a wrong route gives the same output, so the
/// check passes the bug. This is why the shared checks give each input its own.
#[test]
fn one_signal_on_every_input_hides_a_wrong_route() {
    let harness = Harness::new(&WRONG_ROUTE)
        .frames(200)
        .input(input!(WRONG_ROUTE, "a"), Signal::phase(100.0))
        .input(input!(WRONG_ROUTE, "b"), Signal::phase(100.0));
    assert!(harness.check_copy_state(100));
}

/// With each input at its own frequency, the same bug fails.
#[test]
#[should_panic(expected = "test.wrong-route: output `out`")]
fn each_input_at_its_own_frequency_shows_a_wrong_route() {
    Harness::new(&WRONG_ROUTE)
        .frames(200)
        .input(input!(WRONG_ROUTE, "a"), Signal::phase(100.0))
        .input(input!(WRONG_ROUTE, "b"), Signal::phase(130.0))
        .check_copy_state(100);
}

/// Seconds for frame `frame` at the default sample rate. Frame 5003 is one no block
/// size lands on.
fn at(frame: usize) -> f64 {
    frame as f64 / f64::from(DEFAULT_SAMPLE_RATE)
}

/// A parameter change lands on its frame at every block size.
#[test]
fn a_parameter_change_lands_on_its_frame() {
    let render = Harness::new(&ECHO)
        .frames(6_000)
        .param_at(at(5_003), param!(ECHO, "gain"), 2.0)
        .check_block_sizes();
    let gain = render.output(output!(ECHO, "gain"));
    assert_ne!(gain[5_002], gain[5_003]);
    assert_eq!(gain[5_003], 2.0);
}

/// Changes on one frame apply in the order they were added.
#[test]
fn the_last_change_on_a_frame_wins() {
    let render = Harness::new(&ECHO)
        .frames(6_000)
        .param_at(at(5_003), param!(ECHO, "gain"), 2.0)
        .param_at(at(5_003), param!(ECHO, "gain"), 1.5)
        .check_block_sizes();
    assert_eq!(render.output(output!(ECHO, "gain"))[5_003], 1.5);
}

/// A change past the end of the render fails, so a test cannot lose one.
#[test]
#[should_panic(expected = "test.echo: a scheduled change at frame 6000 is past the end of the render (6000 frames)")]
fn a_change_past_the_end_fails() {
    Harness::new(&ECHO)
        .frames(6_000)
        .param_at(at(6_000), param!(ECHO, "gain"), 2.0)
        .render();
}

/// A key of another module type fails as `.param` does.
#[test]
#[should_panic(expected = "test.echo: the parameter key belongs to `test.count`")]
fn a_change_needs_a_parameter_of_the_module() {
    let _ = Harness::new(&ECHO).param_at(0.0, param!(COUNT, "gain"), 1.0);
}

/// A reset cannot replay a schedule, so the check says so.
#[test]
#[should_panic(expected = "`check_reset` does not support")]
fn the_reset_check_refuses_scheduled_changes() {
    Harness::new(&ECHO)
        .frames(200)
        .param_at(at(100), param!(ECHO, "gain"), 2.0)
        .check_reset();
}

/// A copy cannot replay a schedule, so the check says so.
#[test]
#[should_panic(expected = "`check_copy_state` does not support")]
fn the_copy_check_refuses_scheduled_changes() {
    Harness::new(&ECHO)
        .frames(200)
        .transport_at(at(50), TransportSettings::default())
        .check_copy_state(100);
}

/// A playing transport at `tempo`, in 4/4.
fn at_tempo(tempo: f64) -> TransportSettings {
    TransportSettings {
        tempo,
        ..TransportSettings::default()
    }
}

/// A tempo change keeps the position: the beat phase moves on from where it was,
/// at the new speed. The unconnected input follows the same timeline.
#[test]
fn a_tempo_change_keeps_the_position() {
    let render = Harness::new(&ECHO)
        .frames(6_000)
        .transport(at_tempo(120.0))
        .transport_at(at(5_003), at_tempo(60.0))
        .check_block_sizes();
    let beat = render.output(output!(ECHO, "beat"));
    let (before, after) = (beat[5_002] - beat[5_001], beat[5_004] - beat[5_003]);
    assert!((before / after - 2.0).abs() < 1e-2, "{before} then {after}");
    assert!((beat[5_003] - beat[5_002]).abs() < 1e-3);
}

/// Stopping holds the position, and the playing input follows.
#[test]
fn a_stop_holds_the_position() {
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    let render = Harness::new(&ECHO)
        .frames(6_000)
        .transport(TransportSettings::default())
        .transport_at(at(5_003), stopped)
        .check_block_sizes();
    let (beat, play) = (
        render.output(output!(ECHO, "beat")),
        render.output(output!(ECHO, "play")),
    );
    assert_eq!((play[5_002], play[5_003]), (1.0, 0.0));
    assert_eq!(beat[5_003], beat[5_999]);
}

// The recovery time ends before the next edge, or the edge could hide a bad
// value. 480 frames is RECOVERY_SECONDS at 48 kHz.
const _: () = assert!(BAD_START <= BAD_EDGE && BAD_EDGE < BAD_START + BAD_FRAMES);
const _: () = assert!(BAD_START + BAD_FRAMES + 480 < BAD_NEXT_EDGE);

/// The frames where a gate input reading `wave` rises, as a module reads it
/// (ADR-0068).
fn rises(wave: &[f32]) -> Vec<usize> {
    let mut detector = kudelma_core::signal::EdgeDetector::new();
    (0..wave.len()).filter(|&i| detector.rising(wave[i])).collect()
}

/// The wave must rise inside the bad frames, and rise again after the recovery.
#[test]
fn the_non_finite_timing_covers_the_edges() {
    let wave = Signal::non_finite_busy().render(BAD_NEXT_EDGE + 1, DEFAULT_SAMPLE_RATE);
    assert_eq!(rises(&wave), [42, BAD_EDGE, BAD_NEXT_EDGE]);
}

// The settling time ends before the next edge, or nothing is compared.
const _: () = assert!(EXTREME_START + EXTREME_FRAMES + EXTREME_SETTLE < EXTREME_NEXT_EDGE);

/// Holding the value across the edge is what makes a capture see it: the wave
/// must rise inside the hold, and the second rise must come after the settling.
#[test]
fn the_extreme_timing_covers_the_edges() {
    let wave = Signal::extreme_busy().render(EXTREME_RENDER, DEFAULT_SAMPLE_RATE);
    let edges = rises(&wave);
    assert_eq!(edges.len(), 2, "{edges:?}");
    assert!((EXTREME_START..EXTREME_FLIP).contains(&edges[0]), "{edges:?}");
    assert!(wave[EXTREME_START] <= kudelma_core::signal::GATE_HIGH);
    assert_eq!(edges[1], EXTREME_NEXT_EDGE);
}

/// The repeatable check passes for a module that copies the same way twice.
#[test]
fn a_repeatable_copy_passes() {
    Harness::new(&COUNT).frames(200).check_copy_state_repeatable(100);
}

/// The repeatable check fails when nothing was copied.
#[test]
#[should_panic(expected = "test.count-no-copy: `copy_state_from` returned false")]
fn a_repeatable_check_needs_a_copy() {
    Harness::new(&COUNT_NO_COPY)
        .frames(200)
        .check_copy_state_repeatable(100);
}

/// A bundle consumer's explicit Stereo output has both sides with mono inputs.
#[test]
fn bundle_consumers_keep_explicit_stereo_outputs() {
    /// Writes different values to the two sides of an explicit stereo output.
    struct Stereo;
    impl Stereo {
        const OUT: usize = output_index!(STEREO, "out");
    }
    impl Module for Stereo {
        fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
            let [left, right] = io.stereo_output(Self::OUT);
            left.fill(0.25);
            right.fill(0.75);
        }
    }
    static STEREO: ModuleDescriptor = ModuleDescriptor {
        inputs: &[port("in", SignalType::Audio).with_channels(Channels::Voices)],
        outputs: &[port("out", SignalType::Audio).with_channels(Channels::Stereo)],
        params: &[],
        role: ModuleRole::Dsp(|_| Box::new(Stereo)),
        ..ECHO
    };
    let rendered = Harness::new(&STEREO)
        .frames(1024)
        .input(input!(STEREO, "in"), Signal::constant(0.0))
        .check_block_sizes();
    assert_eq!(rendered.voice_output(output!(STEREO, "out"), 0, 0), &[0.25; 1024]);
    assert_eq!(rendered.voice_output(output!(STEREO, "out"), 0, 1), &[0.75; 1024]);
}

/// A fixture with a scalar output before a polyphonic phase output.
static BUNDLE_PHASE: ModuleDescriptor = ModuleDescriptor {
    id: "test.bundle-phase",
    inputs: &[port("in", SignalType::Phase).with_channels(Channels::Downmix)],
    outputs: &[
        port("value", SignalType::Modulation),
        port("phase", SignalType::Phase).with_channels(Channels::Voices),
    ],
    params: &[
        param("voices", 1.0, 16.0, 2.0, "").integer().shapes_graph(),
        param("poison", 0.0, 1.0, 0.0, "").integer(),
    ],
    role: ModuleRole::Dsp(|_| {
        Box::new(BundlePhase {
            offset: 0.0,
            poison: false,
            bad: false,
        })
    }),
    ..ECHO
};

/// Extra voices can acquire a harmless phase offset, or deliberately retain bad input.
struct BundlePhase {
    offset: f32,
    poison: bool,
    bad: bool,
}

impl BundlePhase {
    const SIGNAL_IN: usize = input_index!(BUNDLE_PHASE, "in");
    const VALUE_OUT: usize = output_index!(BUNDLE_PHASE, "value");
    const PHASE_OUT: usize = output_index!(BUNDLE_PHASE, "phase");
    const POISON: usize = param_index!(BUNDLE_PHASE, "poison");
}

impl Module for BundlePhase {
    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::POISON {
            self.poison = value > 0.5;
        }
    }
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let input = io.voice_input(Self::SIGNAL_IN, 0, 0);
        io.output(Self::VALUE_OUT).fill(0.0);
        io.voice_output(Self::PHASE_OUT, 0, 0).fill(0.0);
        for voice in 1..io.output_width(Self::PHASE_OUT).voices {
            for (out, &value) in io.voice_output(Self::PHASE_OUT, voice, 0).iter_mut().zip(input) {
                if value.is_finite() && value.abs() > 1.0 {
                    self.offset = 0.25;
                }
                self.bad |= self.poison && !value.is_finite();
                *out = if self.bad {
                    f32::NAN
                } else if value.is_finite() {
                    (value.rem_euclid(1.0) + self.offset).fract()
                } else {
                    0.0
                };
            }
        }
    }
}

/// A shifted extra phase channel recovers by speed, even though its value differs.
#[test]
fn bundle_phase_channels_pass_extreme_recovery_by_their_port_type() {
    Harness::new(&BUNDLE_PHASE)
        .frames(EXTREME_RENDER)
        .input(input!(BUNDLE_PHASE, "in"), Signal::extreme_busy())
        .check_extreme_recovery();
}

/// A bad extra channel reports its output instead of panicking on a descriptor index.
#[test]
#[should_panic(expected = "output `phase` is still NaN")]
fn bundle_non_finite_failures_name_the_parent_port() {
    Harness::new(&BUNDLE_PHASE)
        .frames(EXTREME_RENDER)
        .param(param!(BUNDLE_PHASE, "poison"), 1.0)
        .input(input!(BUNDLE_PHASE, "in"), Signal::non_finite_busy())
        .check_non_finite_recovery();
}

/// Reference mismatches on extra voices report the owning port's name.
#[test]
#[should_panic(expected = "output `phase` differs from")]
fn bundle_reference_mismatches_name_the_parent_port() {
    let file = temp_reference("bundle-mismatch");
    let harness = Harness::new(&BUNDLE_PHASE).frames(100);
    let mut rendered = harness.render();
    harness.compare_or_update(&rendered, &file, true);
    let channel = rendered.layout.index(BundlePhase::PHASE_OUT, 1, 0);
    rendered.outputs[channel][0] = 0.25;
    harness.compare_or_update(&rendered, &file, false);
}

/// A bundle-aware observer of the engine-owned configuration timeline.
#[derive(Clone)]
struct MpeOrder;
impl Module for MpeOrder {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([_], [out]) = io.split::<1, 1>();
        for (frame, value) in out.iter_mut().enumerate() {
            *value = f32::from(ctx.midi_config(1, frame).lower);
        }
    }
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}

/// Declares bundle IO so the harness supplies the same timeline as the engine.
static MPE_ORDER: ModuleDescriptor = ModuleDescriptor {
    id: "test.mpe-order",
    version: 1,
    name: "MPE Order",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Reports the announced lower zone count.",
    inputs: &[port("in", SignalType::Modulation).with_channels(Channels::Voices)],
    outputs: &[port("zone", SignalType::Modulation)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(MpeOrder)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// Multiple MIDI builder calls sort frames stably, including copy-state prefix playback.
#[test]
fn midi_builder_orders_frames_and_preserves_equal_frame_order() {
    let event = |frame, controller, value| {
        MidiEvent::control_change(frame, 0, controller, value).from_input(kudelma_core::MidiInputId(1))
    };
    let harness = Harness::new(&MPE_ORDER)
        .frames(512)
        .midi([event(0, 101, 0), event(0, 100, 6), event(100, 6, 2)])
        .midi([event(50, 6, 4), event(100, 6, 3)]);
    let render = harness.check_block_sizes();
    assert_eq!(render.output(output!(MPE_ORDER, "zone"))[49], 0.0);
    assert_eq!(render.output(output!(MPE_ORDER, "zone"))[50], 4.0);
    assert_eq!(render.output(output!(MPE_ORDER, "zone"))[99], 4.0);
    assert_eq!(render.output(output!(MPE_ORDER, "zone"))[100], 3.0);
    assert_eq!(render.output(output!(MPE_ORDER, "zone"))[125], 3.0);
    assert!(harness.check_copy_state(80));
}

/// Writes the voice, the voice count, and the channel it runs as to its
/// outputs, so a test can see what the harness passes in.
struct VoiceReport;

impl VoiceReport {
    const VOICE_OUT: usize = output_index!(VOICE_REPORT, "voice");
    const COUNT_OUT: usize = output_index!(VOICE_REPORT, "count");
    const CHANNEL_OUT: usize = output_index!(VOICE_REPORT, "channel");
}

impl Module for VoiceReport {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        io.output(Self::VOICE_OUT).fill(ctx.voice() as f32);
        io.output(Self::COUNT_OUT).fill(ctx.voice_count() as f32);
        io.output(Self::CHANNEL_OUT).fill(ctx.channel() as f32);
    }
}

/// A module with no `Voices` port, which the harness runs through
/// `testing::run_with_context`.
static VOICE_REPORT: ModuleDescriptor = ModuleDescriptor {
    id: "test.voice-report",
    description: "Reports its voice, voice count, and channel.",
    inputs: &[],
    outputs: &[
        port("voice", SignalType::Modulation),
        port("count", SignalType::Modulation),
        port("channel", SignalType::Modulation),
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(VoiceReport)),
    ..ECHO
};

/// The same report from a module with a `Voices` input, which the harness
/// runs through `testing::run_bundles_with_normals`.
static BUNDLE_VOICE_REPORT: ModuleDescriptor = ModuleDescriptor {
    id: "test.bundle-voice-report",
    inputs: &[port("in", SignalType::Modulation).with_channels(Channels::Voices)],
    ..VOICE_REPORT
};

/// Renders `harness` at block sizes 1, 77, and 512, and checks that every
/// frame of each render reports `voice` of `count` on `channel`.
#[track_caller]
fn assert_reports(harness: &Harness, keys: [OutputKey; 3], voice: usize, count: usize, channel: usize) {
    let [voice_out, count_out, channel_out] = keys;
    harness.check_block_sizes();
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        let frames = render.frames();
        assert_eq!(
            render.output(voice_out),
            vec![voice as f32; frames],
            "block size {block}"
        );
        assert_eq!(
            render.output(count_out),
            vec![count as f32; frames],
            "block size {block}"
        );
        assert_eq!(
            render.output(channel_out),
            vec![channel as f32; frames],
            "block size {block}"
        );
    }
}

/// The voice, count, and channel outputs of the voice report module.
const REPORTS: [OutputKey; 3] = [
    output!(VOICE_REPORT, "voice"),
    output!(VOICE_REPORT, "count"),
    output!(VOICE_REPORT, "channel"),
];
/// The same outputs of the bundle voice report module.
const BUNDLE_REPORTS: [OutputKey; 3] = [
    output!(BUNDLE_VOICE_REPORT, "voice"),
    output!(BUNDLE_VOICE_REPORT, "count"),
    output!(BUNDLE_VOICE_REPORT, "channel"),
];

/// A harness runs a module as voice 1 of 1 on channel 0 unless a test says
/// otherwise, so existing renders and references are unchanged.
#[test]
fn the_default_is_voice_one_of_one_on_channel_zero() {
    assert_reports(&Harness::new(&VOICE_REPORT).frames(1000), REPORTS, 1, 1, 0);
    assert_reports(
        &Harness::new(&BUNDLE_VOICE_REPORT).frames(1000),
        BUNDLE_REPORTS,
        1,
        1,
        0,
    );
}

/// `voice` and `channel` reach a module with no `Voices` port at every block
/// size.
#[test]
fn voice_and_channel_reach_a_module_at_every_block_size() {
    let harness = Harness::new(&VOICE_REPORT).frames(1000).voice(3, 8).channel(1);
    assert_reports(&harness, REPORTS, 3, 8, 1);
}

/// `voice` and `channel` also reach a module with a `Voices` port.
#[test]
fn voice_and_channel_reach_a_bundle_module() {
    let harness = Harness::new(&BUNDLE_VOICE_REPORT)
        .frames(1000)
        .input(input!(BUNDLE_VOICE_REPORT, "in"), Signal::constant(0.0))
        .voice(16, 16)
        .channel(1);
    assert_reports(&harness, BUNDLE_REPORTS, 16, 16, 1);
}

/// The copy checks run both instances as the chosen voice and channel, so the
/// strict copy check can run a right side.
#[test]
fn the_copy_check_runs_the_chosen_voice_and_channel() {
    let harness = Harness::new(&VOICE_REPORT).frames(1000).voice(2, 4).channel(1);
    for block in BLOCK_SIZES {
        let (_, running, copy) = harness.copied_at(300, block);
        for outputs in [running, copy] {
            assert_eq!(outputs[VoiceReport::VOICE_OUT], vec![2.0; 700], "block size {block}");
            assert_eq!(outputs[VoiceReport::COUNT_OUT], vec![4.0; 700], "block size {block}");
            assert_eq!(outputs[VoiceReport::CHANNEL_OUT], vec![1.0; 700], "block size {block}");
        }
    }
    harness.check_copy_state(300);
}

/// Voice 0 does not exist: voices count from 1.
#[test]
#[should_panic(expected = "voice 0 is not between 1 and 8")]
fn voice_zero_fails() {
    let _ = Harness::new(&VOICE_REPORT).voice(0, 8);
}

/// A voice past the count fails.
#[test]
#[should_panic(expected = "voice 9 is not between 1 and 8")]
fn a_voice_past_the_count_fails() {
    let _ = Harness::new(&VOICE_REPORT).voice(9, 8);
}

/// A voice count outside 1 to 16 fails.
#[test]
#[should_panic(expected = "a voice count of 17 is not between 1 and 16")]
fn a_voice_count_past_sixteen_fails() {
    let _ = Harness::new(&VOICE_REPORT).voice(1, 17);
}

/// A voice count of 0 fails.
#[test]
#[should_panic(expected = "a voice count of 0 is not between 1 and 16")]
fn a_voice_count_of_zero_fails() {
    let _ = Harness::new(&VOICE_REPORT).voice(1, 0);
}

/// A channel other than left (0) or right (1) fails.
#[test]
#[should_panic(expected = "channel 2 is not 0 (left) or 1 (right)")]
fn a_channel_past_the_right_fails() {
    let _ = Harness::new(&VOICE_REPORT).channel(2);
}

/// One input that follows the transport's reset, copied to one output.
static RESET_COPY: ModuleDescriptor = ModuleDescriptor {
    id: "test.reset_copy",
    version: 1,
    name: "Reset copy",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Copies the transport reset.",
    inputs: &[port("reset", SignalType::Gate).with_default(PortDefault::TransportReset)],
    outputs: &[port("reset", SignalType::Gate)],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(ResetCopy)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// Copies its one input to its one output.
struct ResetCopy;

impl Module for ResetCopy {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [output]) = io.split::<1, 1>();
        output.copy_from_slice(input);
    }
}

/// The transport reset default is one trigger on the first frame of a span
/// that starts with a reset, and 0 on every other frame. A time signature
/// change is a jump but not a reset, so it reads 0. Checked on the spans
/// themselves and through a render at block sizes 1 and 512.
#[test]
fn the_transport_reset_default_fires_once_on_a_reset() {
    let settings = TransportSettings {
        running: true,
        ..TransportSettings::default()
    };
    let info = TransportInfo::new(DEFAULT_SAMPLE_RATE, settings, 0.0);
    let spans = [
        TransportSpan {
            start: 0,
            settings,
            info,
        },
        TransportSpan {
            start: 700,
            settings,
            info: info.with_reset(true),
        },
    ];
    let signal = default_signal(PortDefault::TransportReset, &spans, 1_500);
    let fired: Vec<usize> = (0..signal.len()).filter(|&i| signal[i] != 0.0).collect();
    assert_eq!(fired, [700]);
    assert_eq!(signal[700], 1.0);

    let three_four = TransportSettings {
        time_signature: kudelma_core::TimeSignature::new(3, 4),
        ..settings
    };
    let reset = 1_000.0 / f64::from(DEFAULT_SAMPLE_RATE);
    let new_signature = 1_300.0 / f64::from(DEFAULT_SAMPLE_RATE);
    let harness = Harness::new(&RESET_COPY)
        .transport(settings)
        .frames(1_500)
        .transport_reset_at(reset)
        .transport_at(new_signature, three_four);
    for block in [1, 512] {
        let render = harness.render_with_block(block);
        let out = &render.outputs()[0];
        let fired: Vec<usize> = (0..out.len()).filter(|&i| out[i] != 0.0).collect();
        assert_eq!(fired, [1_000], "block size {block}");
        assert_eq!(out[1_000], 1.0, "block size {block}");
    }
}

/// A scheduled transport reset returns the bar phase to 0 on its frame, at
/// every block size, and the transport plays on from there.
#[test]
fn a_transport_reset_returns_to_bar_one() {
    let settings = TransportSettings {
        tempo: 133.0,
        ..TransportSettings::default()
    };
    let at = 2_000.0 / f64::from(DEFAULT_SAMPLE_RATE);
    let harness = Harness::new(&ECHO)
        .transport(settings)
        .frames(3_000)
        .transport_reset_at(at);
    let transport = TransportInfo::new(DEFAULT_SAMPLE_RATE, settings, 0.0);
    for block in BLOCK_SIZES {
        let render = harness.render_with_block(block);
        let bar = &render.outputs()[out::BAR];
        assert!(bar[1_999] > 0.0, "block size {block}");
        for (i, &value) in bar[2_000..3_000].iter().enumerate() {
            assert_eq!(
                value,
                transport.bar_phase_at(i),
                "block size {block}, frame {}",
                2_000 + i
            );
        }
    }
    harness.check_block_sizes();
}

/// A value outside a parameter's range panics in `param` and `param_at`,
/// so a test that writes a number in an old unit fails at once instead of
/// being clamped to a value it did not mean (ADR-0076).
#[test]
#[should_panic(expected = "gain = 5 is outside its range 0 to 2")]
fn a_parameter_out_of_range_panics() {
    let _ = Harness::new(&ECHO).frames(10).param(param!(ECHO, "gain"), 5.0);
}

/// `param_at` checks the range as `param` does.
#[test]
#[should_panic(expected = "gain = -1 is outside its range 0 to 2")]
fn a_change_out_of_range_panics() {
    let _ = Harness::new(&ECHO)
        .frames(10)
        .param_at(0.001, param!(ECHO, "gain"), -1.0);
}

/// `param_at_clamped` clamps a change, as the controller does.
#[test]
fn a_clamped_change_lands_at_the_end_of_the_range() {
    let render = Harness::new(&ECHO)
        .sample_rate(1_000.0)
        .frames(10)
        .param_at_clamped(0.005, param!(ECHO, "gain"), 5.0)
        .render();
    assert_eq!(render.output(output!(ECHO, "gain"))[9], 2.0);
}

/// [`ECHO`] with a whole-number `gain`, to show that `param` stores a value
/// as the controller stores it.
static ECHO_STEPS: ModuleDescriptor = ModuleDescriptor {
    id: "test.echo_steps",
    params: &[param("gain", 0.0, 4.0, 1.0, "").integer()],
    ..ECHO
};

/// An in-range value on a whole-number parameter rounds, as
/// `ParamSpec::clamp` rounds it in the controller: 2.5 plays as 3.
#[test]
fn an_in_range_value_is_stored_as_the_controller_stores_it() {
    let render = Harness::new(&ECHO_STEPS)
        .sample_rate(1_000.0)
        .frames(10)
        .param(param!(ECHO_STEPS, "gain"), 2.5)
        .param_at(0.005, param!(ECHO_STEPS, "gain"), 1.4)
        .render();
    assert_eq!(render.output(output!(ECHO_STEPS, "gain"))[0], 3.0);
    assert_eq!(render.output(output!(ECHO_STEPS, "gain"))[9], 1.0);
}
