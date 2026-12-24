//! Checks that every bipolar parameter shows its sign (module-faces.md,
//! rule 8; panel-widgets.md, Number).

use super::*;

/// Parameters whose range runs below 0 but that do not show a sign, each
/// with the reason. A value that reads as a choice, a note name, or words
/// carries no number to sign.
const UNSIGNED_BIPOLAR: &[(ParamKey, &str)] = &[];

/// Whether a parameter reads as something other than a number: a choice's
/// name, a note name, or words for its sides ("Dark 40%", "L 30%"). Such
/// text has no number to sign, so the registry refuses `signed` on it.
fn reads_as_words(param: &kudelma_core::ParamSpec) -> bool {
    let options = &param.options;
    !options.choices.is_empty() || options.note_name || options.centred.is_some() || options.mix_words.is_some()
}

/// Whether a parameter can be negative: its range, or one of its control
/// ranges, runs below 0.
fn can_be_negative(param: &kudelma_core::ParamSpec) -> bool {
    param.min < 0.0 || param.options.ranges.iter().any(|range| range.min < 0.0)
}

/// Every parameter that can be negative and reads as a number is marked
/// signed, so 0 reads "+0.00", or is listed in [`UNSIGNED_BIPOLAR`] with a reason. A
/// parameter that cannot be negative is never signed. The test modules
/// are checked too, as a shipped module would be. Names every miss at
/// once, so one run gives the whole list.
#[test]
fn bipolar_parameters_show_their_sign() {
    let mut missing = Vec::new();
    for descriptor in crate::ALL.iter().chain(crate::test_modules::ALL) {
        for param in descriptor.params {
            let exempt = UNSIGNED_BIPOLAR
                .iter()
                .any(|(key, _)| key.is_of(descriptor) && key.name() == param.name);
            if can_be_negative(param) && !reads_as_words(param) && !param.options.signed && !exempt {
                missing.push(format!(
                    "{}.{} ({} to {})",
                    descriptor.id, param.name, param.min, param.max
                ));
            }
            assert!(
                !(param.options.signed && exempt),
                "{}.{} is signed and listed as unsigned",
                descriptor.id,
                param.name
            );
        }
    }
    assert!(
        missing.is_empty(),
        "bipolar parameters with no sign:\n{}",
        missing.join("\n")
    );
}

/// Every exemption names a parameter that exists and can be negative, so
/// the list does not keep a stale entry.
#[test]
fn unsigned_bipolar_entries_are_bipolar() {
    for (key, reason) in UNSIGNED_BIPOLAR {
        assert!(
            !reason.trim().is_empty(),
            "{}.{} needs a reason",
            key.descriptor().id,
            key.name()
        );
        assert!(
            can_be_negative(key.spec()),
            "{}.{} cannot be negative",
            key.descriptor().id,
            key.name()
        );
    }
}
