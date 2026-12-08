use super::*;

/// Three outputs with room for an offset of 1 and 2 frames, and a right buffer
/// for output 1, handed to `check`.
fn with_three_outputs(check: impl FnOnce(&mut PortIo<'_>)) -> [[f32; 3]; 4] {
    let mut buffers = [[0.0f32; 3]; 4];
    let [first, second, third, right] = &mut buffers;
    let outputs = [first.as_mut_ptr(), second.as_mut_ptr(), third.as_mut_ptr()];
    let right = [RightPtr {
        port: 1,
        output: true,
        ptr: right.as_mut_ptr(),
        stereo: true,
    }];
    // SAFETY: each buffer holds `offset + frames` = 3 floats and outlives `io`,
    // and all four are distinct.
    let mut io = unsafe { PortIo::new(&[], &outputs, &[], &right, &[], 0, 1, 2) };
    check(&mut io);
    buffers
}

/// `split_outputs` hands back each port's own buffers, at the call's offset, so
/// a module can hold them all across its frame loop.
#[test]
fn split_outputs_hands_back_each_ports_buffers() {
    let buffers = with_three_outputs(|io| {
        let ([third, first], [[left, right]]) = io.split_outputs([2, 0], [1]);
        assert_eq!([first.len(), third.len(), left.len(), right.len()], [2; 4]);
        first.fill(1.0);
        left.fill(2.0);
        third.fill(3.0);
        right.fill(4.0);
    });
    assert_eq!(
        buffers,
        [[0.0, 1.0, 1.0], [0.0, 2.0, 2.0], [0.0, 3.0, 3.0], [0.0, 4.0, 4.0]]
    );
}

/// `stereo_output` is the same pair that `split_outputs` gives.
#[test]
fn stereo_output_gives_left_then_right() {
    let buffers = with_three_outputs(|io| {
        let [left, right] = io.stereo_output(1);
        left.fill(2.0);
        right.fill(4.0);
    });
    assert_eq!(buffers[1], [0.0, 2.0, 2.0]);
    assert_eq!(buffers[3], [0.0, 4.0, 4.0]);
}

/// Naming a port twice would give two overlapping mutable slices.
#[test]
#[should_panic(expected = "port 0 twice")]
fn split_outputs_refuses_a_mono_port_twice() {
    with_three_outputs(|io| {
        io.split_outputs([0, 0], []);
    });
}

/// The same holds across the two lists.
#[test]
#[should_panic(expected = "port 1 twice")]
fn split_outputs_refuses_a_port_in_both_lists() {
    with_three_outputs(|io| {
        io.split_outputs([1], [1]);
    });
}

/// A port with no right buffer cannot be stereo.
#[test]
#[should_panic(expected = "declared Channels::Stereo")]
fn split_outputs_refuses_a_stereo_request_on_a_mono_port() {
    with_three_outputs(|io| {
        io.split_outputs([], [0]);
    });
}

/// In a debug build, a right buffer that is the left one fails instead of
/// aliasing silently. The check runs before any slice is made.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "are one buffer")]
fn stereo_output_refuses_an_aliased_right_buffer() {
    let mut buffer = [0.0f32; 2];
    let outputs = [buffer.as_mut_ptr()];
    let right = [RightPtr {
        port: 0,
        output: true,
        ptr: buffer.as_mut_ptr(),
        stereo: true,
    }];
    // SAFETY: the buffer holds `offset + frames` = 2 floats and outlives `io`.
    // The right pointer breaks the aliasing rule on purpose, and the check
    // under test panics before anything reads or writes through it.
    let mut io = unsafe { PortIo::new(&[], &outputs, &[], &right, &[], 0, 0, 2) };
    io.stereo_output(0);
}

/// `Param` gives the modulated sample where a parameter has a buffer and
/// the base everywhere else, also after `split` and with an offset.
#[test]
fn param_falls_back_to_the_base() {
    let modulated = [0.0, 0.1, 0.2, 0.3];
    let mut out = [0.0f32; 4];
    let outputs = [out.as_mut_ptr()];
    let params = [(1u16, modulated.as_ptr())];
    // SAFETY: each buffer holds `offset + frames` = 4 floats and outlives
    // `io`; the one output does not alias the parameter buffer.
    let mut io = unsafe { PortIo::new(&[], &outputs, &params, &[], &[], 0, 1, 3) };
    let (plain, swept) = (io.param(0), io.param(1));
    assert!(!plain.is_modulated());
    assert!(swept.is_modulated());
    assert_eq!(io.param_at_or(1, 0, 9.0), 0.1);
    assert_eq!(io.param_at_or(0, 0, 9.0), 9.0);
    let ([], [out]) = io.split::<0, 1>();
    for (i, out) in out.iter_mut().enumerate() {
        *out = plain.at_or(i, 5.0) + swept.at_or(i, 100.0);
    }
    assert_eq!(out, &[5.1, 5.2, 5.3]);
    assert_eq!(swept.map_or(2, 0u8, |v| (v * 10.0).round() as u8), 3);
    assert_eq!(plain.map_or(2, 7u8, |_| 0), 7);
}

/// Direct bundle lookups keep ports, voices, stereo sides, and mono fan-out distinct.
#[test]
fn bundle_ports_address_every_channel_without_searching() {
    /// Echoes two ports while checking their independent widths.
    struct Echo;
    impl Module for Echo {
        fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
            assert_eq!(io.input_width(0), crate::Width { voices: 2, sides: 1 });
            assert_eq!(io.input_width(1), crate::Width { voices: 2, sides: 2 });
            for port in 0..2 {
                let width = io.output_width(port);
                for voice in 0..width.voices {
                    if port == 0 {
                        assert_eq!(io.voice_input(port, voice, 0), io.voice_input(port, voice, 1));
                    }
                    for side in 0..width.sides {
                        let input = io.voice_input(port, voice, side);
                        io.voice_output(port, voice, side).copy_from_slice(input);
                    }
                }
            }
        }
    }
    let layout = testing::BundleLayout::new(vec![
        crate::Width { voices: 2, sides: 1 },
        crate::Width { voices: 2, sides: 2 },
    ]);
    let inputs: Vec<_> = (0..layout.channels()).map(|channel| vec![channel as f32; 3]).collect();
    let mut outputs = vec![vec![0.0; 3]; layout.channels()];
    testing::run_bundles(
        &mut Echo,
        &ProcessContext::new(48_000.0, 3, &[]),
        &layout,
        &inputs.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        &[true; 2],
        &layout,
        &mut outputs.iter_mut().map(Vec::as_mut_slice).collect::<Vec<_>>(),
    );
    assert_eq!(outputs, inputs);
}

/// Channel ownership accounts for primary ports, extra voices, and stereo sides.
#[test]
fn bundle_layout_maps_flattened_channels_back_to_ports() {
    let layout = testing::BundleLayout::new(vec![
        crate::Width { voices: 2, sides: 1 },
        crate::Width::MONO,
        crate::Width { voices: 3, sides: 2 },
        crate::Width::STEREO,
    ]);
    assert_eq!(
        (0..layout.channels())
            .map(|channel| layout.port_of(channel))
            .collect::<Vec<_>>(),
        [0, 1, 2, 3, 0, 2, 2, 2, 2, 2, 3]
    );
    for port in 0..layout.ports() {
        let width = layout.width(port);
        for voice in 0..width.voices {
            for side in 0..width.sides {
                assert_eq!(layout.port_of(layout.index(port, voice, side)), port);
            }
        }
    }
}

/// Writes the voice, the voice count, and the channel it runs as to its three
/// outputs.
struct VoiceReport;

impl Module for VoiceReport {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        io.output(0).fill(ctx.voice() as f32);
        io.output(1).fill(ctx.voice_count() as f32);
        io.output(2).fill(ctx.channel() as f32);
    }
}

/// Runs [`VoiceReport`] for 4 frames with `run` and returns its three outputs.
fn report(run: impl FnOnce(&mut dyn Module, &mut [&mut [f32]])) -> [[f32; 4]; 3] {
    let mut buffers = [[0.0f32; 4]; 3];
    let [voice, count, channel] = &mut buffers;
    run(&mut VoiceReport, &mut [voice, count, channel]);
    buffers
}

/// `run_with_context` hands the module the context's voice, voice count, and
/// channel.
#[test]
fn run_with_context_passes_the_voice_and_channel() {
    let midi = [];
    let ctx = ProcessContext::new(48_000.0, 4, &midi).with_voice(3, 8).with_channel(1);
    let outputs = report(|module, outputs| testing::run_with_context(module, &ctx, &[], &[], outputs));
    assert_eq!(outputs, [[3.0; 4], [8.0; 4], [1.0; 4]]);
}

/// `run_with_transport_and_channel` still runs voice 1 of 1 on the channel it
/// is given.
#[test]
fn run_with_transport_and_channel_runs_voice_one_of_one() {
    let outputs = report(|module, outputs| {
        testing::run_with_transport_and_channel(module, 48_000.0, TransportInfo::default(), &[], &[], outputs, &[], 1);
    });
    assert_eq!(outputs, [[1.0; 4], [1.0; 4], [1.0; 4]]);
}

/// `run_with_context` refuses a buffer whose length is not the context's
/// frame count.
#[test]
#[should_panic(expected = "assertion failed")]
fn run_with_context_refuses_a_buffer_of_another_length() {
    let midi = [];
    let ctx = ProcessContext::new(48_000.0, 5, &midi);
    report(|module, outputs| testing::run_with_context(module, &ctx, &[], &[], outputs));
}

/// Writes parameter 0 as `Param::at_or` reads it, with 7 as the base, and
/// whether it is assigned.
struct ParamReport;

impl Module for ParamReport {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let param = io.param(0);
        let assigned = if param.is_modulated() { 1.0 } else { 0.0 };
        for i in 0..io.frames() {
            let value = param.at_or(i, 7.0);
            io.output(0)[i] = value;
            io.output(1)[i] = assigned;
        }
    }
}

/// `run_assigned` hands the module each assigned slice frame by frame, and
/// a parameter with no entry reads its base.
#[test]
fn run_assigned_reaches_param_at_or() {
    let values = [0.5, -2.0, f32::NAN, 9.0];
    let (mut read, mut assigned) = ([0.0f32; 4], [0.0f32; 4]);
    testing::run_assigned(
        &mut ParamReport,
        48_000.0,
        &[],
        &[],
        &mut [&mut read, &mut assigned],
        &[(0, &values)],
    );
    assert_eq!(read[..2], values[..2]);
    assert!(read[2].is_nan());
    assert_eq!((read[3], assigned), (9.0, [1.0; 4]));
    testing::run_assigned(
        &mut ParamReport,
        48_000.0,
        &[],
        &[],
        &mut [&mut read, &mut assigned],
        &[],
    );
    assert_eq!((read, assigned), ([7.0; 4], [0.0; 4]));
}

/// `run_assigned` refuses an output shorter than the first, before the
/// module can write past its end.
#[test]
#[should_panic(expected = "assertion failed")]
fn run_assigned_refuses_a_short_output() {
    let (mut read, mut assigned) = ([0.0f32; 4], [0.0f32; 3]);
    testing::run_assigned(
        &mut ParamReport,
        48_000.0,
        &[],
        &[],
        &mut [&mut read, &mut assigned],
        &[],
    );
}

/// Writes its first parameter to the left side of its stereo output and the
/// negative to the right, to show `run_assigned` gives a stereo module its
/// right buffers.
struct StereoParam;

impl Module for StereoParam {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let param = io.param(0);
        let values: [f32; 4] = std::array::from_fn(|i| param.at_or(i, 0.0));
        let [left, right] = io.stereo_output(0);
        for (i, value) in values.iter().enumerate().take(left.len()) {
            left[i] = *value;
            right[i] = -*value;
        }
    }
}

/// `run_assigned` gives each output a right buffer, as `run` does, so a
/// stereo module runs, and the caller sees the left side.
#[test]
fn run_assigned_runs_a_stereo_module() {
    let mut left = [0.0f32; 4];
    testing::run_assigned(
        &mut StereoParam,
        48_000.0,
        &[],
        &[],
        &mut [&mut left],
        &[(0, &[1.0, 2.0, 3.0, 4.0])],
    );
    assert_eq!(left, [1.0, 2.0, 3.0, 4.0]);
}

/// Counts the frames it is called with, and has no outputs.
struct FrameCount(usize);

impl Module for FrameCount {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.0 = io.frames();
    }
}

/// With no outputs, `run_assigned` takes its frame count from the first
/// input, and with no inputs either, from the first assignment.
#[test]
fn run_assigned_counts_frames_without_outputs() {
    let mut module = FrameCount(0);
    testing::run_assigned(&mut module, 48_000.0, &[&[0.0; 4]], &[true], &mut [], &[]);
    assert_eq!(module.0, 4);
    testing::run_assigned(&mut module, 48_000.0, &[], &[], &mut [], &[(0, &[0.0; 3])]);
    assert_eq!(module.0, 3);
}
