mod lists;
use crate::{env, filter, lfo, mix};
use kudelma_core::{DisplayKey, InputKey, ModuleDescriptor, OutputKey, ParamKey, param};
use lists::{
    INSPECTOR_ONLY, KEYS_NOT_FROM_LABELS, MULTIPLES, NON_KNOB, NUMBERS_OF_DB, SWITCHES, TIMES_FROM_0, TRIMS_IN_DB,
};

mod mappings;
mod panels;
mod search_words;
mod shared_names;
mod signed;
mod streams;

/// Every built-in module follows the text rules (port-and-parameter-text.md,
/// Module names and summaries; #458): Title Case names, summaries of at
/// most two sentences, and no requirement IDs, method names, or sales
/// words in any descriptor text.
#[test]
fn module_text_follows_the_rules() {
    const JOINING: [&str; 7] = ["and", "or", "of", "the", "a", "to", "in"];
    const DENIED: [&str; 9] = [
        "polyblep",
        "polyblamp",
        "trapezoidal",
        "nyquist",
        "warm",
        "rich",
        "classic",
        "pristine",
        "ideal",
    ];
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        for (i, word) in d.name.split([' ', '-']).enumerate() {
            let first = word.chars().next().unwrap_or(' ');
            // "Sub-patch" is one word, so its second part stays small.
            let joining = i > 0 && (JOINING.contains(&word) || d.name.starts_with("Sub-patch ") && word == "patch");
            if !(joining || first.is_uppercase() || first.is_ascii_digit()) {
                problems.push(format!("{}: `{}` is not Title Case", d.id, d.name));
            }
        }
        let sentences = d
            .description
            .split_terminator(['.', '!', '?'])
            .filter(|s| s.trim_start().starts_with(|c: char| c.is_uppercase()))
            .count();
        if sentences > 2 {
            problems.push(format!("{}: the summary has {sentences} sentences", d.id));
        }
        let mut texts = vec![d.name, d.description];
        texts.extend(d.inputs.iter().chain(d.outputs).flat_map(|p| [p.label, p.description]));
        texts.extend(d.params.iter().flat_map(|p| [p.label, p.description]));
        texts.extend(d.displays.iter().flat_map(|v| [v.label, v.description]));
        for text in texts {
            if text.contains("FR-") {
                problems.push(format!("{}: `{text}` names a requirement", d.id));
            }
            for word in words(text) {
                if DENIED.contains(&word.as_str()) {
                    problems.push(format!("{}: `{text}` uses `{word}`", d.id));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A choice parameter's range and default read as its choice names.
#[test]
fn choice_ranges_read_as_names() {
    let env = &env::ENVELOPE;
    let mode = env.params.iter().find(|p| p.name == "mode").unwrap();
    assert_eq!(mode.range_text(), "ADSR, AD, or AR");
    assert_eq!(mode.default_text(), "ADSR");
    let lfo = &lfo::LFO;
    let shape = lfo.params.iter().find(|p| p.name == "shape").unwrap();
    assert!(shape.range_text().contains(", or "), "{}", shape.range_text());
}

/// Every built-in module ID is `core.<slug>.<name>` (ADR-0075): the slug is a
/// category in `CATEGORIES`, the descriptor's category is that slug's name,
/// its family is that slug's family, and the name is lowercase words joined
/// by hyphens. Every module in `ALL` has an ID that starts with `core.`; the
/// `core.` modules among the test modules (such as the Buffer Reader while it
/// is a test module) follow the same rule. `core.internal.*` is outside it.
#[test]
fn module_ids_follow_their_category() {
    for d in super::ALL {
        assert!(
            d.id.starts_with("core."),
            "{}: a built-in module ID starts with `core.`",
            d.id
        );
    }
    let kudelma_tests = super::test_modules::ALL.iter().filter(|d| d.id.starts_with("core."));
    for d in super::ALL.iter().chain(kudelma_tests) {
        let rest = &d.id["core.".len()..];
        let (slug, name) = rest
            .split_once('.')
            .unwrap_or_else(|| panic!("{}: no name after the slug", d.id));
        if slug == "internal" {
            continue;
        }
        let category =
            kudelma_core::category_by_slug(slug).unwrap_or_else(|| panic!("{}: '{slug}' is not a category slug", d.id));
        assert_eq!(d.category, category.name, "{}: category", d.id);
        assert_eq!(d.family, category.family, "{}: family", d.id);
        let words_ok = name
            .split('-')
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
        assert!(words_ok, "{}: a module name is lowercase words joined by hyphens", d.id);
    }
}

/// Every parameter key whose saved value means the same everywhere: a share
/// (0 to 1, or -1 to 1, shown as a percent) or a level trim (a gain from 0,
/// read in decibels). A key some module uses another way is left out, so a
/// match in the sources can only be that kind of value (ADR-0076, rules 1
/// and 2).
fn keys_of_one_kind(kind: fn(&kudelma_core::ParamSpec) -> bool) -> Vec<(&'static str, f32, f32)> {
    let mut keys: std::collections::BTreeMap<&str, Option<(f32, f32)>> = Default::default();
    for descriptor in super::ALL {
        for param in descriptor.params {
            let entry = keys.entry(param.name).or_insert(Some((param.min, param.max)));
            *entry = match (*entry, kind(param)) {
                (Some((min, max)), true) => Some((min.min(param.min), max.max(param.max))),
                _ => None,
            };
        }
    }
    keys.into_iter()
        .filter_map(|(key, range)| range.map(|(min, max)| (key, min, max)))
        .collect()
}

/// The number written right after `at` in `line`, if one is. A number
/// with no point is a place on a panel or a count, not a value, so only one
/// with a point counts.
fn number_after(line: &str, at: usize) -> Option<f32> {
    // A module sheet case writes `Number(50.0)`.
    let rest = line[at..].strip_prefix("Number(").unwrap_or(&line[at..]);
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '_')))
        .unwrap_or(rest.len());
    let number = &rest[..end];
    number
        .contains('.')
        .then(|| number.replace('_', "").parse().ok())
        .flatten()
}

/// The key before each `", ` or `": ` in `line`, and each upper-case
/// constant before `, ` after `::`, with the place after the separator.
/// Gives false finds as well; the caller looks each one up in a list of
/// keys.
fn keys_in(line: &str) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for separator in ["\", ", "\": "] {
        for (at, _) in line.match_indices(separator) {
            // `param("gain", -10.0, ...)` builds a test's own descriptor,
            // where the key means something else; `.param(` sets a value.
            if let Some(open) = line[..at].rfind('"')
                && !(line[..open].ends_with("param(") && !line[..open].ends_with(".param("))
            {
                found.push((line[open + 1..at].to_string(), at + separator.len()));
            }
        }
    }
    for (at, _) in line.match_indices(", ") {
        let before = &line[..at];
        let start = before
            .trim_end_matches(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            .len();
        if start < at && before[..start].ends_with("::") {
            found.push((before[start..].to_lowercase(), at + 2));
        }
    }
    found
}

/// Every key of a module (ports, parameters, displays) with its label.
fn keys_and_labels(d: &kudelma_core::ModuleDescriptor) -> Vec<(&'static str, &'static str)> {
    let mut keys: Vec<_> = d.inputs.iter().chain(d.outputs).map(|p| (p.name, p.label)).collect();
    keys.extend(d.params.iter().map(|p| (p.name, p.label)));
    keys.extend(d.displays.iter().map(|p| (p.name, p.label)));
    keys
}

/// Factors whose convention is read in percent past 100, such as a stereo
/// width shown 0 to 200% (ADR-0076, rule 1).
const PERCENT_PAST_ONE: &[ParamKey] = &[
    // Past 100% the cutoff moves further than the note (filters.md, Key track).
    param!(filter::SVF, "key_track_amount"),
    param!(filter::ONEPOLE, "key_track_amount"),
    param!(filter::LADDER, "key_track_amount"),
    param!(filter::slope::SLOPE, "key_track_amount"),
    param!(mix::WIDTH, "width"),
    // A bow may press harder than the string bears, and then growls (bowed-string.md, Controls).
    param!(crate::acoustic::BOWED_STRING, "weight"),
    param!(crate::acoustic::STRING_SECTION, "weight"),
];

/// A key of the kinds the key-word allowlist names: inputs, outputs, parameters,
/// and displays.
#[derive(Clone, Copy, Debug)]
enum AnyKey {
    Input(InputKey),
    Output(OutputKey),
    Param(ParamKey),
    Display(DisplayKey),
}

impl AnyKey {
    /// True when the key is of module type `d` and named `name`.
    fn is(self, d: &ModuleDescriptor, name: &str) -> bool {
        match self {
            AnyKey::Input(key) => key.is_of(d) && key.name() == name,
            AnyKey::Output(key) => key.is_of(d) && key.name() == name,
            AnyKey::Param(key) => key.is_of(d) && key.name() == name,
            AnyKey::Display(key) => key.is_of(d) && key.name() == name,
        }
    }
}

/// True when `list` holds the parameter `name` of module type `d`.
fn listed(list: &[ParamKey], d: &ModuleDescriptor, name: &str) -> bool {
    list.iter().any(|key| key.is_of(d) && key.name() == name)
}

/// The short words a key may use for a longer one: the acronyms of
/// ADR-0075, `mod`, `freq`, and the symbol `q` (ADR-0076, Keys).
const SHORT_WORDS: &[&str] = &["lfo", "svf", "midi", "adsr", "mod", "freq", "q"];

/// Whole words of four letters or fewer that keys use. A key word that
/// short is either one of these or on [`SHORT_WORDS`], so a new clipped
/// word, such as `res` for resonance, is a visible decision. `a`, `b`,
/// `x`, and `y` are the names of an input pair or an axis; `a` to `g` are
/// also the note names.
const WHOLE_SHORT_WORDS: &[&str] = &[
    // keep-sorted start
    "a",
    "add",
    "any",
    "arm",
    "as",
    "auto",
    "b",
    "back",
    "band",
    "bar",
    "bars",
    "bass",
    "beat",
    "bend",
    "bias",
    "bit",
    "bits",
    "body",
    "bow",
    "bump",
    "c",
    "cell",
    "code",
    "copy",
    "cut",
    "d",
    "damp",
    "done",
    "drop",
    "e",
    "edge",
    "end",
    "f",
    "fade",
    "fall",
    "fire",
    "form",
    "full",
    "g",
    "gain",
    "gate",
    "hair",
    "hand",
    "held",
    "high",
    "hiss",
    "hits",
    "hold",
    "in",
    "jump",
    "keep",
    "key",
    "knee",
    "law",
    "lean",
    "left",
    "let",
    "lift",
    "loop",
    "low",
    "make",
    "mid",
    "mix",
    "mode",
    "mute",
    "name",
    "note",
    "now",
    "off",
    "on",
    "open",
    "out",
    "pair",
    "pan",
    "part",
    "pass",
    "peak",
    "pop",
    "pre",
    "pull",
    "push",
    "rate",
    "read",
    "real",
    "rest",
    "ring",
    "rise",
    "root",
    "row",
    "rule",
    "run",
    "seed",
    "set",
    "show",
    "side",
    "size",
    "skew",
    "solo",
    "span",
    "step",
    "stop",
    "sub",
    "sync",
    "taps",
    "tilt",
    "time",
    "to",
    "tone",
    "top",
    "tune",
    "turn",
    "type",
    "unit",
    "up",
    "used",
    "view",
    "walk",
    "wow",
    "wrap",
    "x",
    "y",
    "z",
    "zoom",
    // keep-sorted end
];

/// Every key is lower-case words joined by underscores, a number right
/// after its word, and uses its label's words: so a key spells its words
/// out, as the label does, and the allowed short words (`lfo`, `svf`,
/// `midi`, `adsr`, `mod`, `freq`, `q`) appear only where the label writes
/// them. The ports `in` and `out` are the shared names for a signal's way
/// in and out, whatever the label (ADR-0075, ADR-0076;
/// port-and-parameter-text.md, Keys).
#[test]
fn keys_follow_the_name_rule() {
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        let mut keys = keys_and_labels(d);
        keys.extend(d.data.iter().map(|slot| (slot.name, "")));
        for (key, label) in keys {
            let form = key.split('_').all(|word| {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                !letters.is_empty() && letters.bytes().all(|b| b.is_ascii_lowercase())
            });
            if !form {
                problems.push(format!("{}.{key}: not lower-case words joined by underscores", d.id));
                continue;
            }
            for word in key.split('_') {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                if letters.len() <= 4 && !SHORT_WORDS.contains(&letters) && !WHOLE_SHORT_WORDS.contains(&letters) {
                    problems.push(format!(
                        "{}.{key}: `{letters}` is a short word on neither list: spell it out, or add it to \
                         SHORT_WORDS (ADR-0076) or, if it is a whole word, to WHOLE_SHORT_WORDS",
                        d.id
                    ));
                }
            }
            if label.is_empty()
                || matches!(key, "in" | "out")
                || KEYS_NOT_FROM_LABELS.iter().any(|entry| entry.is(d, key))
            {
                continue;
            }
            let label_words: Vec<String> = label
                .split([' ', '-', '+'])
                .map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
                .collect();
            for word in key.split('_') {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                if !label_words
                    .iter()
                    .any(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()) == letters)
                {
                    problems.push(format!(
                        "{}.{key}: `{letters}` is not a word of the label \"{label}\"",
                        d.id
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Labels and choice names are in sentence case: the first letter is a
/// capital, and a later word has a capital only if it is an allowed
/// acronym, symbol, or unit (ADR-0075; port-and-parameter-text.md, rule 4).
#[test]
fn labels_are_in_sentence_case() {
    const CAPITALS: &[&str] = &[
        // keep-sorted start
        "AD",
        "ADSR",
        "AR",
        "BPM",
        "Hz",
        "LFO",
        "MIDI",
        // San Marco, a named Julia set (a place name).
        "Marco",
        "Multimode Filter",
        "Q",
        "RMS",
        "X",
        "Y",
        "dB",
        "dB/oct",
        "kHz",
        // keep-sorted end
    ];
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        let mut labels: Vec<&str> = keys_and_labels(d).into_iter().map(|(_, label)| label).collect();
        labels.extend(d.params.iter().flat_map(|p| p.options.choices.iter().copied()));
        for label in labels {
            let first = label.chars().next().unwrap_or(' ');
            let first_word = label.split(' ').next().unwrap_or("");
            if first.is_lowercase() && !CAPITALS.contains(&first_word) {
                problems.push(format!("{}: \"{label}\" starts in lower case", d.id));
            }
            for word in label.split(' ').skip(1) {
                if word.chars().any(char::is_uppercase) && !CAPITALS.contains(&word) {
                    problems.push(format!("{}: \"{label}\" has the capital word `{word}`", d.id));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Whether `label` names a level control: Gain, Level, or Output, alone,
/// with a number, or at the end of a longer label ("Low gain").
fn names_a_level(label: &str) -> bool {
    ["Gain", "Level", "Output"].iter().any(|word| {
        let lower = word.to_lowercase();
        label == *word
            || label
                .strip_prefix(word)
                .is_some_and(|rest| rest.trim().parse::<u32>().is_ok())
            || label.ends_with(&format!(" {lower}"))
    })
}

/// The longest summary a browsable module may have, in characters. The
/// module browser's about area holds four lines of it, about 248
/// characters in the app's font; the rest is margin for a wider font, such
/// as the one Linux uses (module-browser.md).
const MAX_DESCRIPTION: usize = 212;

/// Every browsable module's summary fits the module browser's about area,
/// so a long one fails here, in its own module's change, and never hides
/// under the clip (module-browser.md).
#[test]
fn every_summary_fits_the_browsers_about_area() {
    let over: Vec<String> = crate::registry()
        .browsable()
        .filter(|d| d.description.chars().count() > MAX_DESCRIPTION)
        .map(|d| format!("{}: {} characters", d.id, d.description.chars().count()))
        .collect();
    assert!(
        over.is_empty(),
        "the module browser's about area holds four lines, so a summary has at most \
         {MAX_DESCRIPTION} characters: {over:#?}"
    );
}
