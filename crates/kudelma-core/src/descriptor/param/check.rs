//! The registry's check of a parameter's names and words: which kinds of
//! text may stand together, and on which ranges.

use super::{DbSpan, ParamSpec};
use crate::descriptor::lint::is_blank;

impl ParamSpec {
    /// Checks the choices held back ([`ParamSpec::held_back`]): each is a
    /// place the parameter has, given once, no count filters the choices,
    /// and the default is offered unless nothing is.
    fn check_held_back(&self) -> Result<(), String> {
        let held = self.options.held_back;
        let count = self.options.choices.len();
        let why = if held.is_empty() {
            return Ok(());
        } else if self.options.count_choices.is_some() {
            "a count already picks which choices it offers"
        } else if held.iter().any(|&place| place as usize >= count) {
            "a place held back has no choice name"
        } else if (1..held.len()).any(|at| held[..at].contains(&held[at])) {
            "a place is held back twice"
        } else if !self.offered_choices().contains(&self.default_text().as_str()) {
            "the default is held back while another choice is offered"
        } else {
            return Ok(());
        };
        Err(format!("parameter `{}`: {why}", self.name))
    }

    /// Checks the choice names: only on a whole-number parameter, one per
    /// value, and none empty. Checks centred words too: only on a range from
    /// below 0 to above it, with no names, and no word empty. Checks a value
    /// that reads in dB ([`ParamSpec::reads_in_db`]): only on a range from 0
    /// to 1, with a span that is finite and above 0, and with no centred
    /// words, percent, or decibel mapping beside it. Checks a value that
    /// reads in whole units ([`ParamSpec::reads_whole`]): it has a unit and
    /// a word for one, none of the other kinds of text, and no names. The
    /// registry runs this check. Checks the choices held back too.
    pub fn check_choices(&self) -> Result<(), String> {
        let problem = |text: &str| Err(format!("parameter `{}`: {text}", self.name));
        self.check_held_back()?;
        let decibels = self.options.mapping.reads_in_decibels();
        let other_text = self.options.centred.is_some()
            || self.options.mix_words.is_some()
            || self.options.db_span.is_some()
            || self.options.whole_one.is_some()
            || self.reads_as_percent()
            || !self.options.choices.is_empty();
        if self.options.note_name && (other_text || decibels) {
            return problem("a value that reads as a note has no other kind of text or names");
        }
        // A gain in decibels may have a word for 0, in place of its "−∞ dB",
        // and so may a percent, "Off" in place of "0%". The words for 0 and
        // for 1 take the place of a number, so no other words stand beside
        // them.
        let words = self.options.centred.is_some()
            || self.options.mix_words.is_some()
            || self.options.db_span.is_some()
            || self.options.whole_one.is_some()
            || self.options.share_of_range
            || !self.options.choices.is_empty();
        if let Some(word) = self.options.zero_word
            && (is_blank(word) || !(self.min <= 0.0 && self.max >= 0.0) || self.options.note_name || words)
        {
            return problem(
                "a word for 0 needs a range that holds 0, no other kind of text but decibels or a percent, and no names",
            );
        }
        if let Some(word) = self.options.one_word
            && (is_blank(word)
                || !self.options.percent
                || !(self.min <= 1.0 && self.max >= 1.0)
                || self.options.note_name
                || decibels
                || words)
        {
            return problem("a word for 1 needs a percent whose range holds 1, no other kind of text, and no names");
        }
        if let Some(one) = self.options.whole_one {
            if is_blank(self.unit) || is_blank(one) {
                return problem("a value that reads in whole units needs a unit and a word for one");
            }
            if self.options.centred.is_some()
                || self.options.db_span.is_some()
                || self.reads_as_percent()
                || self.options.mapping.reads_in_decibels()
                || !self.options.choices.is_empty()
            {
                return problem(
                    "a value that reads in whole units has no centred words, dB span, percent, decibel mapping, or names",
                );
            }
        }
        if let Some(db_span) = self.options.db_span {
            if self.min != 0.0 || self.max != 1.0 {
                return problem("a value that reads in dB needs a range from 0 to 1");
            }
            let spans = match &db_span {
                DbSpan::Fixed(span) => core::slice::from_ref(span),
                DbSpan::PerChoice { spans, .. } => spans,
            };
            if spans.is_empty() || !spans.iter().all(|span| span.is_finite() && *span > 0.0) {
                return problem("a value that reads in dB needs a span that is finite and above 0");
            }
            if self.options.centred.is_some() || self.reads_as_percent() || self.options.mapping.reads_in_decibels() {
                return problem("a value that reads in dB has no centred words, percent, or decibel mapping");
            }
        }
        if let Some(centred) = self.options.centred {
            if !(self.min < 0.0 && self.max > 0.0) {
                return problem("centred words need a range from below 0 to above it");
            }
            if !self.options.choices.is_empty() {
                return problem("a parameter has choice names or centred words, not both");
            }
            if [centred.below, centred.centre, centred.above]
                .iter()
                .any(|word| is_blank(word))
            {
                return problem("a centred word is empty");
            }
            // A typed word is a longer form of its side's word, "Left" for
            // "L", so the shown word and the typed one name the same side.
            for (typed, word) in [
                (centred.below_typed, centred.below),
                (centred.above_typed, centred.above),
            ] {
                if !typed.is_empty()
                    && !(typed.len() > word.len() && typed.to_lowercase().starts_with(&word.to_lowercase()))
                {
                    return problem("a centred typed word must start with its side's word and be longer");
                }
            }
        }
        if self.options.signed
            && (self.min >= 0.0
                || self.options.centred.is_some()
                || self.options.mix_words.is_some()
                || self.options.note_name
                || self.options.zero_word.is_some()
                || !self.options.choices.is_empty())
        {
            return problem(
                "a signed value needs a range that runs below 0, and no centred words, mix words, note name, word for 0, or names",
            );
        }
        if let Some(words) = self.options.mix_words {
            if self.options.centred.is_some()
                || self.options.db_span.is_some()
                || self.options.whole_one.is_some()
                || self.options.percent
                || self.options.mapping.reads_in_decibels()
                || !self.options.choices.is_empty()
            {
                return problem(
                    "mix words have no centred words, dB span, whole units, percent, decibel mapping, or names",
                );
            }
            if [words.dry, words.middle, words.wet].iter().any(|word| is_blank(word)) {
                return problem("a mix word is empty");
            }
            if !(words.middle_width > 0.0 && words.middle_width < 0.5) {
                return problem("a mix middle width must be above 0 and below 0.5");
            }
        }
        let names = self.options.choices;
        if names.is_empty() {
            return Ok(());
        }
        if !self.options.integer {
            return problem("choice names need a whole-number parameter");
        }
        let values = self.max - self.min + 1.0;
        if values != names.len() as f32 {
            return problem(&format!(
                "{} choice names for {values} values; give one name per value",
                names.len()
            ));
        }
        if (1..names.len()).any(|at| names[..at].contains(&names[at])) {
            return problem("two choices have the same name, and a patch file tells them apart by it");
        }
        if names.iter().any(|name| is_blank(name)) {
            return problem("a choice name is empty");
        }
        Ok(())
    }
}
