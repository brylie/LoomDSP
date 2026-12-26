//! What each control of each instrument does to one note.
//!
//! Two tests, because they ask different things. **Stepped**: one note at
//! each of five settings of a control, in equal steps of its travel and
//! each from a render of its own, so
//! every instrument can be asked, also one that reads a control only when it
//! is struck. **Moved**: a bowed voice holds one note while the modulation
//! wheel takes the control over its whole range, against the same note with
//! the control left alone.
//!
//! Every control is written to a table. Only a control that jumps gets a
//! case with its sound, and the moved controls of one violin, so the page
//! stays small.

use super::super::super::Result;
use super::{BOW, Event, Play, SECTION, Step, Tour, families};
use kudelma_analysis::review::notebook::{Case, Track, csv_rows};
use kudelma_analysis::review::signals::{frame, level};
use kudelma_analysis::review::texture::centroid;
use kudelma_core::ParamSpec;
use serde_json::{Value, json};

/// The settings of the stepped test: this many, evenly over the range.
const STEPS: u8 = 5;

/// A difference this far below the sound itself, in decibels, counts as no
/// difference.
const SAME: f64 = -60.0;

/// A change of level smaller than this, in decibels, is not asked for a
/// jump.
const SOME_LEVEL: f64 = 3.0;

/// A change of brightness smaller than this, in octaves, is not asked for
/// a jump.
const SOME_BRIGHTNESS: f64 = 0.25;

/// The bowed instrument whose moved controls are always kept on the page.
const SHOWN: &str = "Violin";

/// One step holds this share of all the change: the control jumps there.
const JUMP: f64 = 0.75;

/// The controls of instrument `name` of a module that take any value of a
/// range: not a choice, not a whole number, and not a live gesture. A
/// control that the module hides for that instrument is left out, since
/// the module says itself that it does nothing there.
pub(super) fn continuous(family: &str, name: &str) -> Result<Vec<&'static ParamSpec>> {
    use kudelma_modules::acoustic;
    let descriptor = [
        &acoustic::BARS,
        &acoustic::BELLS,
        &acoustic::PLUCKED_STRING,
        &acoustic::DRUM,
        &acoustic::CYMBAL,
        &acoustic::SHAKER,
        &acoustic::BOWED_STRING,
        &acoustic::STRING_SECTION,
    ]
    .into_iter()
    .find(|descriptor| descriptor.id.strip_prefix("core.acoustic.") == Some(family))
    .ok_or_else(|| format!("no acoustic module {family}"))?;
    let chosen = descriptor
        .params
        .iter()
        .find(|spec| spec.name == "instrument")
        .and_then(|spec| spec.options.choices.iter().position(|choice| *choice == name))
        .ok_or_else(|| format!("no instrument {name} in {family}"))?;
    let shown = |spec: &ParamSpec| {
        spec.options.shown_when.is_none_or(|when| {
            when.param != "instrument" || u32::try_from(chosen).is_ok_and(|index| when.choices.contains(&index))
        })
    };
    Ok(descriptor
        .params
        .iter()
        .filter(|spec| !spec.options.integer && !spec.is_transient() && spec.max > spec.min && shown(spec))
        .collect())
}

/// The settings of the stepped test for one control, lowest first: equal
/// steps of the control's travel, as a player's hand would take them.
pub(super) fn settings_of(spec: &ParamSpec) -> Vec<f64> {
    (0..STEPS)
        .map(|i| f64::from(spec.denormalize(f32::from(i) / f32::from(STEPS - 1))))
        .collect()
}

/// How `values` change from the first to the last, and the largest share
/// that one step has of all the change along the way.
pub(super) fn change(values: &[f64]) -> (f64, f64) {
    let moves: Vec<f64> = values.windows(2).map(|pair| (pair[1] - pair[0]).abs()).collect();
    let path: f64 = moves.iter().sum();
    let total = values.last().zip(values.first()).map_or(0.0, |(b, a)| b - a);
    let share = if path > 0.0 {
        moves.iter().fold(0.0, |a: f64, &b| a.max(b)) / path
    } else {
        0.0
    };
    (total, share)
}

/// How far the setting furthest from the first is from it, in decibels
/// against the first sound. Every setting is asked, not only the highest: a
/// control that crosses zero, such as the speed of a bow, can sound the same
/// at both of its ends.
pub(super) fn furthest<'a>(mut sounds: impl Iterator<Item = &'a [f64]>) -> f64 {
    let Some(first) = sounds.next() else {
        return f64::NEG_INFINITY;
    };
    sounds.map(|x| apart(first, x)).fold(f64::NEG_INFINITY, f64::max)
}

/// How far `b` is from `a`, against `a` itself, in decibels.
pub(super) fn apart(a: &[f64], b: &[f64]) -> f64 {
    let difference: Vec<f64> = a.iter().zip(b).map(|(a, b)| b - a).collect();
    level(&difference) - level(a)
}

/// What the moved test says of one control of a held note that differs
/// from the note at rest by `moved_apart` decibels. `acts` says that a new
/// note at another setting does differ.
pub(super) fn held_flag(moved_apart: f64, acts: bool) -> &'static str {
    if moved_apart >= SAME {
        ""
    } else if acts {
        "only at the start of a note"
    } else {
        "no change"
    }
}

/// What the stepped test says of one control: `no change`, `jump`, or
/// nothing.
pub(super) fn verdict(apart: f64, level: (f64, f64), brightness: Option<(f64, f64)>) -> &'static str {
    if apart < SAME {
        return "no change";
    }
    let jumps = |(total, share): (f64, f64), some: f64| total.abs() >= some && share >= JUMP;
    if jumps(level, SOME_LEVEL) || brightness.is_some_and(|b| jumps(b, SOME_BRIGHTNESS)) {
        "jump"
    } else {
        ""
    }
}

impl Tour<'_> {
    /// One note of `name` with `control` at `value`, with the safety stage
    /// off so that the engine's own numbers are compared.
    fn set(&mut self, family: &str, name: &str, key: u16, control: &str, value: f64) -> Result<(Vec<f64>, Value)> {
        let held = if family == BOW || family == SECTION { 600 } else { 190 };
        let play = Play {
            params: json!({ control: value }),
            off: true,
            ..Play::default()
        };
        self.play(family, name, &[vec![100, key, 100, held]], 1500, &play)
    }

    /// The stepped test of every control of every instrument, and for the
    /// bowed voices the moved test. Writes `controls.csv`, a row for each
    /// setting, and `control-changes.csv`, a row for each control.
    pub(super) fn settings(&mut self) -> Result<()> {
        let names = [
            "family",
            "instrument",
            "control",
            "value",
            "level_dbfs",
            "brightness_hz",
            "flatness_db",
            "attack_brightness_hz",
        ];
        let mut steps_table: Vec<Vec<Value>> = vec![names.map(|n| json!(n)).to_vec()];
        let names = [
            "family",
            "instrument",
            "control",
            "most_apart_db",
            "level_change_db",
            "level_largest_step_share",
            "brightness_change_octaves",
            "brightness_largest_step_share",
            "flag",
            "moved_apart_db",
            "moved_level_change_db",
            "moved_brightness_change_octaves",
            "moved_largest_step_db",
            "moved_flag",
        ];
        let mut changes: Vec<Vec<Value>> = vec![names.map(|n| json!(n)).to_vec()];
        for (family, voices) in families() {
            for (name, key) in voices {
                for spec in continuous(family, name)? {
                    let values = settings_of(spec);
                    let mut sounds = Vec::new();
                    let mut steps: Vec<Step> = Vec::new();
                    for &value in &values {
                        let (x, meta) = self.set(family, name, key, spec.name, value)?;
                        let step = self.step(&x);
                        steps_table.push(vec![
                            json!(family),
                            json!(name),
                            json!(spec.name),
                            json!(value),
                            json!(step.level),
                            json!(step.brightness),
                            json!(step.flatness),
                            json!(step.attack),
                        ]);
                        steps.push(step);
                        sounds.push((x, meta));
                    }
                    let ends = furthest(sounds.iter().map(|(x, _)| x.as_slice()));
                    let levels: Vec<f64> = steps.iter().map(|s| s.level).collect();
                    let octaves: Option<Vec<f64>> = steps.iter().map(|s| s.brightness.map(f64::log2)).collect();
                    let (loud, bright) = (change(&levels), octaves.as_deref().map(change));
                    let flag = verdict(ends, loud, bright);
                    let bowed = family == BOW || family == SECTION;
                    let moved = if bowed && spec.takes_modulation() {
                        Some(self.moved(family, name, key, spec, ends >= SAME)?)
                    } else {
                        None
                    };
                    let mut line = vec![
                        json!(family),
                        json!(name),
                        json!(spec.name),
                        json!(ends),
                        json!(loud.0),
                        json!(loud.1),
                        json!(bright.map(|b| b.0)),
                        json!(bright.map(|b| b.1)),
                        json!(flag),
                    ];
                    line.extend(moved.unwrap_or_else(|| vec![Value::Null; 5]));
                    changes.push(line);
                    // The sounds of a control that changes nothing are all
                    // one sound, so only the table names it.
                    if flag != "jump" {
                        continue;
                    }
                    let title = format!(
                        "{name}{} · {}",
                        if family == SECTION { " section" } else { "" },
                        spec.label
                    );
                    self.report.case(&Case {
                        title,
                        group: format!("Controls · {flag}"),
                        tracks: sounds
                            .into_iter()
                            .zip(&values)
                            .map(|((x, meta), &value)| Track::mono(spec.value_text(value as f32), x, meta))
                            .collect(),
                        note: format!(
                            "One note at five settings of {}, in equal steps of its travel, lowest first. Lowest to highest: level {:+.1} dB, brightness {}. The setting furthest from the lowest differs from it by {ends:.0} dB against the sound itself. Each setting is in controls.csv.",
                            spec.label,
                            loud.0,
                            bright.map_or_else(|| "not measured".to_owned(), |b| format!("{:+.2} octaves", b.0)),
                        ),
                        ..Case::default()
                    })?;
                }
            }
        }
        let flag_at = changes[0]
            .iter()
            .position(|name| name == "flag")
            .ok_or("the table of controls has no flag column")?;
        let quiet = changes.iter().filter(|line| line[flag_at] == "no change").count();
        self.remark(format!(
            "{quiet} of {} controls change nothing on one note (control-changes.csv)",
            changes.len() - 1
        ));
        csv_rows(&self.report.out.join("controls.csv"), &steps_table)?;
        csv_rows(&self.report.out.join("control-changes.csv"), &changes)?;
        Ok(())
    }

    /// The moved test of one control of a bowed voice: a note held for
    /// three seconds with an endless bow, while the wheel takes the control
    /// from its lowest to its highest setting in two seconds, against the
    /// same note with the wheel at rest. `acts` says that the stepped test
    /// found a difference.
    ///
    /// Gives the five moved columns of `control-changes.csv`.
    fn moved(
        &mut self,
        family: &str,
        name: &str,
        key: u16,
        spec: &'static ParamSpec,
        acts: bool,
    ) -> Result<Vec<Value>> {
        let play = Play {
            params: json!({ "bow_length": "Endless", spec.name: spec.min }),
            wheel: vec![(spec.name, 1.0)],
            off: true,
            ..Play::default()
        };
        let note: Event = vec![100, key, 100, 3200];
        let (flat, _) = self.play(family, name, std::slice::from_ref(&note), 3600, &play)?;
        let mut events = vec![note];
        events.extend((0..=100_u16).map(|i| vec![600 + 20 * i, 1, (f64::from(i) * 1.27).round() as u16]));
        let (x, meta) = self.play(family, name, &events, 3600, &play)?;
        let during = |x: &[f64]| frame(x, 0.6, 3.1).to_vec();
        let moved_apart = apart(&during(&flat), &during(&x));
        let after = |x: &[f64]| frame(x, 2.7, 3.1).to_vec();
        let bright = |x: &[f64]| centroid(&self.report.spectra.power(&after(x)));
        let octaves = bright(&x).zip(bright(&flat)).map(|(a, b)| (a / b).log2());
        let step = |x: &[f64]| {
            frame(x, 0.6, 2.7)
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0, f64::max)
        };
        // With no step in either there is no ratio to give.
        let (moving, resting) = (step(&x), step(&flat));
        let largest = (moving > 0.0 && resting > 0.0).then(|| 20.0 * (moving / resting).log10());
        let flag = held_flag(moved_apart, acts);
        // One instrument is always kept, so that a moved control can be
        // heard and not only read. Any other is kept when it is flagged.
        let shown = family == BOW && name == SHOWN;
        if shown || flag == "only at the start of a note" {
            self.report.case(&Case {
                title: format!("{name}{} · {}", if family == SECTION { " section" } else { "" }, spec.label),
                group: format!("Controls · {}", if flag.is_empty() { "moved" } else { flag }),
                tracks: vec![
                    Track::mono("Moved", x.clone(), meta),
                    Track::mono("At rest", flat.clone(), json!({ "control": spec.name })),
                ],
                cues: vec![("While it moves".into(), 0.6, 2.6)],
                note: format!(
                    "One held note. The wheel takes {} over its whole range from 0.6 to 2.6 s. Against the note at rest, at the end of the move: level {:+.1} dB, brightness {}. The two differ by {moved_apart:.0} dB against the sound itself.",
                    spec.label,
                    level(&after(&x)) - level(&after(&flat)),
                    octaves.map_or_else(|| "not measured".to_owned(), |o| format!("{o:+.2} octaves")),
                ),
                ..Case::default()
            })?;
        }
        Ok(vec![
            json!(moved_apart),
            json!(level(&after(&x)) - level(&after(&flat))),
            json!(octaves),
            json!(largest),
            json!(flag),
        ])
    }
}

#[cfg(test)]
mod tests;
