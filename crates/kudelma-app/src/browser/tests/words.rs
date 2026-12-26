//! The words a player types, and what each must find (module-browser.md,
//! Search words).

use super::*;
use kudelma_modules::{
    clock, distort, dynamics, env, eq, filter, gate, level, lfo, logic, midi, mix, note, phys, pitch, rand, route, seq,
    transport, voice,
};

/// Common words of synthesis, each with the module IDs and built-in names
/// that must all show before the list scrolls. Add a word here when a
/// player's word finds nothing.
static COMMON_WORDS: &[(&str, &[&str])] = &[
    ("hard sync", &[osc::OSCILLATOR.id]),
    ("fm", &[osc::OSCILLATOR.id, "FM operator"]),
    ("frequency modulation", &[osc::OSCILLATOR.id, "FM operator"]),
    ("pwm", &[osc::OSCILLATOR.id]),
    ("pulse width", &[osc::OSCILLATOR.id]),
    ("square", &[osc::OSCILLATOR.id]),
    ("unison", &[voice::SPREAD.id, voice::ASSIGN.id]),
    ("detune", &[voice::SPREAD.id]),
    ("sub oscillator", &[osc::OSCILLATOR.id]),
    ("vco", &[osc::OSCILLATOR.id]),
    ("sine", &[osc::OSCILLATOR.id]),
    ("triangle", &[osc::OSCILLATOR.id]),
    ("saw", &[osc::OSCILLATOR.id]),
    ("pulse", &[osc::OSCILLATOR.id]),
    ("glide", &[level::SLEW.id]),
    ("portamento", &[level::SLEW.id]),
    ("slide", &[level::SLEW.id]),
    ("lag", &[level::SLEW.id]),
    ("vcf", &[filter::LADDER.id]),
    ("lowpass", &[filter::LADDER.id]),
    ("low pass", &[filter::SVF.id]),
    ("highpass", &[filter::SVF.id]),
    ("bandpass", &[filter::SVF.id]),
    ("notch", &[filter::SVF.id]),
    ("svf", &[filter::SVF.id]),
    ("self-oscillation", &[filter::LADDER.id]),
    ("equaliser", &[eq::EQ.id]),
    ("equalizer", &[eq::EQ.id]),
    ("resonator", &[osc::MODAL.id]),
    ("vowel", &[filter::formant::FORMANT.id]),
    ("vca", &[level::AMP.id]),
    ("volume", &[level::AMP.id]),
    ("gain", &[level::AMP.id]),
    ("adsr", &[env::ENVELOPE.id]),
    ("attack", &[env::ENVELOPE.id]),
    ("sustain pedal", &[note::HOLD.id]),
    ("mod wheel", &[midi::CONTROLLER_IN.id]),
    ("cc", &[midi::CONTROLLER_IN.id]),
    ("aftertouch", &[midi::NOTE_IN.id]),
    ("pitch bend", &[midi::NOTE_IN.id]),
    ("velocity", &[midi::NOTE_IN.id]),
    ("mpe", &[midi::NOTE_IN.id]),
    ("polyphony", &[midi::NOTE_IN.id]),
    ("lfo", &[lfo::LFO.id]),
    ("clocked lfo", &[lfo::LFO.id]),
    ("synced lfo", &[lfo::LFO.id]),
    ("tempo sync", &[lfo::LFO.id]),
    ("tremolo", &["Tremolo"]),
    ("vibrato", &["Vibrato"]),
    ("swing", &[clock::CLOCK.id]),
    ("shuffle", &[clock::CLOCK.id]),
    ("tempo", &[transport::TRANSPORT.id]),
    ("bpm", &[transport::TRANSPORT.id]),
    ("metronome", &[clock::CLOCK.id]),
    ("clock divider", &[logic::DIVIDE.id]),
    ("clock multiplier", &[phase::SCALE.id]),
    ("probability", &[rand::CHANCE.id]),
    ("ratchet", &[gate::REPEATER.id]),
    ("gate length", &[gate::SHAPER.id]),
    ("polymeter", &[seq::LANES.id]),
    ("step sequencer", &[seq::LANES.id]),
    ("drum machine", &[seq::LANES.id]),
    ("transpose", &[pitch::MATH.id]),
    ("quantize", &[pitch::QUANTISE.id]),
    ("quantizer", &[pitch::QUANTISE.id]),
    ("quantiser", &[pitch::QUANTISE.id]),
    ("major", &[pitch::SCALE.id]),
    ("key", &[pitch::SCALE.id]),
    ("microtonal", &[pitch::SCALE.id]),
    ("sample and hold", &[rand::SAMPLE_HOLD.id]),
    ("s&h", &[rand::SAMPLE_HOLD.id]),
    ("random", &[rand::RANDOM.id]),
    ("panning", &[mix::PAN.id]),
    ("mixer", &[mix::MIXER.id]),
    ("effect send", &[route::MATRIX.id]),
    ("vu", &[display::METER.id]),
    ("oscilloscope", &[display::SCOPE.id]),
    ("echo", &[fx::delay::DELAY.id]),
    ("ping-pong", &[fx::delay::DELAY.id]),
    ("ping pong", &[fx::delay::DELAY.id]),
    ("chorus", &[fx::modulated_delay::MODULATED_DELAY.id]),
    ("flanger", &[fx::modulated_delay::MODULATED_DELAY.id]),
    ("compressor", &[dynamics::DYNAMICS.id]),
    ("limiter", &[dynamics::DYNAMICS.id]),
    ("noise gate", &[dynamics::DYNAMICS.id]),
    ("ducking", &[dynamics::DYNAMICS.id]),
    ("sidechain", &[dynamics::DYNAMICS.id]),
    ("distortion", &[distort::drive::DRIVE.id]),
    ("overdrive", &[distort::drive::DRIVE.id]),
    ("fuzz", &[distort::drive::DRIVE.id]),
    ("bitcrusher", &[distort::reducer::REDUCER.id]),
    ("wavefolder", &[distort::shaper::SHAPER.id]),
    ("attenuverter", &[level::SCALE.id]),
    ("attenuator", &[level::SCALE.id]),
    ("invert", &[level::SCALE.id]),
    ("comparator", &[logic::COMPARE.id]),
    ("threshold", &[logic::COMPARE.id]),
    ("latch", &[logic::MEMORY.id]),
    ("flip-flop", &[logic::MEMORY.id]),
    ("crossfader", &[mix::CROSSFADE.id]),
    ("dry wet", &[mix::CROSSFADE.id]),
    ("arp", &[note::ARPEGGIATOR.id]),
    ("demux", &[route::DISTRIBUTOR.id]),
    ("sequential switch", &[route::SELECTOR.id]),
    ("humanize", &[note::VARIATION.id]),
    ("auto wah", &["Envelope filter"]),
    ("freeze", &[fx::buffer_repeat::BUFFER_REPEAT.id]),
    ("envelope amount", &[level::SCALE.id]),
];

/// Words for things Kudelma has no module for. One that finds a row
/// promises something that is not there; when its module is built, move it
/// to [`COMMON_WORDS`].
const NOT_BUILT: &[&str] = &[
    "tap tempo",
    "sampler",
    "granular",
    "vocoder",
    "convolution",
    "pitch shifter",
];

/// The rows a query lists, in order: a module's ID, or a built-in's name.
fn rows_for(query: &str) -> Vec<&'static str> {
    let registry = kudelma_modules::registry();
    let roles: Vec<_> = registry.roles().collect();
    results(&modules(), &roles, &crate::builtin::ALL, &[], query)
        .into_iter()
        .map(|entry| match entry {
            Entry::Builtin(i) => crate::builtin::ALL[i].name,
            Entry::Module(d) => d.id,
            Entry::Role(r) => r.id,
            Entry::Library(_) => unreachable!("the library is empty"),
        })
        .collect()
}

/// Every common word shows what a player means by it before the list
/// scrolls.
#[test]
fn common_words_find_their_modules() {
    let mut missed = Vec::new();
    for &(word, wanted) in COMMON_WORDS {
        let found = rows_for(word);
        let shown = &found[..found.len().min(ROWS)];
        for want in wanted {
            if !shown.contains(want) {
                missed.push(format!("{word:?} should show {want}, and shows {shown:?}"));
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// A word for something not built finds nothing.
#[test]
fn words_for_what_is_not_built_find_nothing() {
    for word in NOT_BUILT {
        assert_eq!(rows_for(word), Vec::<&str>::new(), "{word}");
    }
}

/// A whole search word ranks above a mention in a description: the
/// Pendulum's says "swing", and swing is the Clock's.
#[test]
fn a_search_word_ranks_above_a_mention() {
    let found = rows_for("swing");
    let at = |id: &str| found.iter().position(|&row| row == id);
    assert_eq!(found[0], clock::CLOCK.id, "{found:?}");
    assert!(at(phys::PENDULUM.id).is_some_and(|at| at > 0), "{found:?}");
}

/// A built-in found only through its description comes after the other
/// rows, so Enter still adds the module a player names; one found by its name
/// stays first.
#[test]
fn a_built_in_that_only_mentions_a_word_comes_last() {
    let found = rows_for("noise");
    assert_eq!(found[0], osc::NOISE.id, "{found:?}");
    let last_module = found.iter().rposition(|row| row.starts_with("core.")).unwrap();
    let mention = found.iter().position(|&row| row == "Drum voice").unwrap();
    assert!(mention > last_module, "{found:?}");
    assert_eq!(rows_for("tremolo")[0], "Tremolo");

    let all = modules();
    let builtins = &crate::builtin::ALL;
    let ids: Vec<String> = rows(&results(&all, &[], builtins, &[], "voice"), builtins, &[], "voice")
        .iter()
        .map(|row| row.id.to_string())
        .collect();
    let groups: Vec<&str> = ids.iter().map(|id| id.rsplit_once('/').unwrap().0).collect();
    let mut runs = groups.clone();
    runs.dedup();
    let once: std::collections::BTreeSet<_> = runs.iter().collect();
    assert_eq!(once.len(), runs.len(), "each group is one run: {runs:?}");
    assert_eq!(runs[0], "browser/list/builtin", "{runs:?}");
    assert_eq!(*runs.last().unwrap(), "browser/list/builtin-mentions", "{runs:?}");
}

/// A built-in found by its description keeps its UI ID when the library
/// loads and puts rows before it, so the highlight stays on it.
#[test]
fn a_mentioned_built_in_keeps_its_id_when_the_library_loads() {
    let builtins = &crate::builtin::ALL;
    let id = |others: &[Entry]| {
        let mut entries = others.to_vec();
        entries.push(Entry::Builtin(
            builtins.iter().position(|b| b.name == "Drum voice").unwrap(),
        ));
        rows(&entries, builtins, &[], "noise").last().unwrap().id.clone()
    };
    assert_eq!(id(&[]), id(&[Entry::Module(&osc::NOISE)]));
}

/// A library patch whose whole name is the query comes before the modules
/// that only a hidden word finds, so Enter inserts it; one whose name only
/// holds the query stays after them, and a module of that name stays first.
#[test]
fn a_library_patch_with_the_exact_name_comes_before_mentions() {
    let item = |name: &str| item_with_roles(name, &[]);
    let library = [item("Compressor bus"), item("Drone"), item("Noise")];
    let all = modules();
    let found = |query: &str| results(&all, &[], &crate::builtin::ALL, &library, query);

    let drone = found("dRONE");
    assert!(matches!(drone[0], Entry::Library(1)), "{drone:?}");
    assert!(drone.len() > 1, "a hidden word finds a module for drone too");
    let noise = found("noise");
    assert!(
        matches!(noise[0], Entry::Module(d) if d.id == osc::NOISE.id),
        "{noise:?}"
    );
    let compressor = found("compressor");
    assert!(matches!(compressor[0], Entry::Module(_)), "{compressor:?}");
    assert!(compressor.iter().any(|entry| matches!(entry, Entry::Library(0))));
}
