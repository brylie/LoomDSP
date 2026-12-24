use super::*;
use crate::tuning::{BuiltIn, OCTAVE_CENTS};

/// The error `parse` gives for `text`.
fn refused(text: &str) -> ScalaError {
    parse(text).expect_err("refused")
}

/// A refusal at `line` for `reason`.
fn at(line: usize, reason: ScalaReason) -> ScalaError {
    ScalaError {
        line: Some(line),
        reason,
    }
}

/// Cents, ratios, and whole numbers each read as the format says: a point
/// makes cents, `n/d` and `n` are ratios.
#[test]
fn pitches_read_as_cents_ratios_and_whole_numbers() {
    let cents = |token: &str| parse_pitch(token).map(|pitch| pitch.cents());
    assert_eq!(cents("701.955"), Ok(701.955));
    assert_eq!(cents("408."), Ok(408.0));
    assert_eq!(cents(".5"), Ok(0.5));
    assert_eq!(cents("+100.0"), Ok(100.0));
    assert_eq!(cents("-5.0"), Ok(-5.0));
    assert_eq!(cents("3/2"), Ok(crate::tuning::cents(1.5)));
    assert_eq!(cents("2"), Ok(OCTAVE_CENTS));
    assert_eq!(cents("10/20"), Ok(-OCTAVE_CENTS));
    assert_eq!(
        parse_pitch("3/2").map(|pitch| pitch.token().to_owned()),
        Ok("3/2".to_owned())
    );
}

/// Hostile tokens are refused for the right reason, and none panics.
#[test]
fn hostile_pitches_are_refused() {
    let error = |token: &str| parse_pitch(token).expect_err(token);
    let past_u64 = "184467440737095516160";
    assert_eq!(error(&format!("{past_u64}/1")), PitchError::NumberTooLarge);
    assert_eq!(error(&format!("1/{past_u64}")), PitchError::NumberTooLarge);
    assert_eq!(error("1/0"), PitchError::ZeroDenominator);
    assert_eq!(error("0/0"), PitchError::ZeroDenominator);
    assert_eq!(error("0"), PitchError::ZeroNumerator);
    assert_eq!(error("0/5"), PitchError::ZeroNumerator);
    for token in [
        "1e5",
        "1.0e5",
        "inf",
        "nan",
        "NaN",
        "-inf",
        "0x10",
        "-3/2",
        "+3/2",
        "3/2/2",
        "/2",
        "3/",
        ".",
        "-.",
        "1..2",
        "",
        "abc",
        "1,5",
        "½",
    ] {
        assert_eq!(error(token), PitchError::NotAPitch, "{token:?}");
    }
    assert_eq!(error("80000.0"), PitchError::AboveLimit);
    assert_eq!(error(&format!("{}.0", "9".repeat(60))), PitchError::AboveLimit);
    // The largest ratio, u64::MAX over 1, is 2^64 as an f64: 64 octaves, the
    // limit itself, so no ratio passes it.
    assert_eq!(
        parse_pitch("18446744073709551615/1").map(|pitch| pitch.cents()),
        Ok(MAX_PITCH_CENTS)
    );
    assert_eq!(error(&"1".repeat(MAX_PITCH_CHARS + 1)), PitchError::NotAPitch);
    // -0.0 reads, and the rising rule refuses it in a file.
    assert_eq!(parse_pitch("-0.0").map(|pitch| pitch.cents()), Ok(0.0));
}

/// A 12-note just file gives exactly the cents of the built-in 5-limit set,
/// since both work a ratio out the same way.
#[test]
fn a_just_file_equals_the_built_in_set() {
    let text = "! just.scl\n!\nJust 5-limit\n 12\n!\n16/15\n9/8\n6/5\n5/4\n4/3\n45/32\n3/2\n8/5\n5/3\n9/5\n15/8\n2/1\n";
    let file = parse(text).expect("reads");
    assert_eq!(file.description(), "Just 5-limit");
    assert_eq!(file.tuning(), &BuiltIn::Just5Limit.tuning());
    assert_eq!(file.pitches().len(), 12);
    assert_eq!(file.pitches()[11].token(), "2/1");
}

/// A file of equal cents gives the equal tuning.
#[test]
fn equal_cents_give_the_equal_tuning() {
    let text = (1..=19)
        .map(|k| format!("{:.6}\n", 1200.0 * f64::from(k) / 19.0))
        .collect::<String>();
    let file = parse(&format!("19 equal\n19\n{text}")).expect("reads");
    let equal = Tuning::equal(19, OCTAVE_CENTS).expect("valid");
    assert_eq!(file.tuning().count(), 19);
    for (read, exact) in file.tuning().classes().iter().zip(equal.classes()) {
        assert!((read - exact).abs() < 1e-5, "{read} {exact}");
    }
}

/// A period that is not an octave: a tritave, 3/1.
#[test]
fn a_tritave_is_a_period() {
    let file = parse("Bohlen-Pierce\n2\n9/7\n3/1\n").expect("reads");
    assert_eq!(file.tuning().count(), 2);
    assert_eq!(file.tuning().period_cents(), crate::tuning::cents(3.0));
}

/// Comments, an empty description, blank lines anywhere, text after a pitch,
/// and every kind of line end all read.
#[test]
fn what_real_files_hold_reads() {
    let text = "! a.scl\r\n!\r\n\r\n \t2 \r\n!\r\n\r\n  5/4   E\\\r\n\t2/1 octave\r\n\r\n\r\n! end\r\n";
    let file = parse(text).expect("reads");
    assert_eq!(file.description(), "");
    assert_eq!(file.pitches().len(), 2);
    assert_eq!(file.pitches()[0].token(), "5/4");
    // A lone CR, and a byte order mark.
    let file = parse("\u{feff}Two\r2\r5/4\r2/1").expect("reads");
    assert_eq!(file.description(), "Two");
    assert_eq!(file.tuning().count(), 2);
}

/// The description is the first line that is not a comment, even when it is
/// empty, as the format writes no description.
#[test]
fn an_empty_description_keeps_its_place() {
    let file = parse("!\n\n1\n2/1\n").expect("reads");
    assert_eq!(file.description(), "");
    assert_eq!(file.tuning().count(), 1);
}

/// Each refusal names its line, counted from 1 with comments and blank
/// lines.
#[test]
fn each_refusal_names_its_line() {
    assert_eq!(refused("Name\n!\ntwelve\n"), at(3, ScalaReason::NoCount));
    assert_eq!(refused("Name\n"), at(1, ScalaReason::NoCount));
    assert_eq!(refused(""), at(1, ScalaReason::NoCount));
    assert_eq!(refused("! only\n! comments\n"), at(1, ScalaReason::NoCount));
    assert_eq!(refused("Name\n0\n"), at(2, ScalaReason::NoNotes));
    assert_eq!(refused("Name\n80\n"), at(2, ScalaReason::TooManyNotes("80".into())));
    assert_eq!(
        refused(&format!("Name\n{}\n", "9".repeat(100))),
        at(2, ScalaReason::TooManyNotes("9".repeat(81)))
    );
    assert_eq!(
        refused("Name\n2\nabc def\n2/1\n"),
        at(3, ScalaReason::Pitch("abc".into(), PitchError::NotAPitch))
    );
    assert_eq!(
        refused("Name\n2\n3/0\n2/1\n"),
        at(3, ScalaReason::Pitch("3/0".into(), PitchError::ZeroDenominator))
    );
    assert_eq!(refused("Name\n3\n5/4\n9/8\n2/1\n"), at(4, ScalaReason::NotRising));
    assert_eq!(refused("Name\n2\n-0.0\n2/1\n"), at(3, ScalaReason::NotAboveUnison));
    assert_eq!(refused("Name\n1\n-5.0\n"), at(3, ScalaReason::NotAboveUnison));
    assert_eq!(refused("Name\n1\n0.0000001\n"), at(3, ScalaReason::PeriodTooSmall));
    assert_eq!(refused("Name\n2\n5/4\n9/8\n"), at(4, ScalaReason::PeriodNotHighest));
    assert_eq!(refused("Name\n2\n5/4\n5/4\n"), at(4, ScalaReason::PeriodNotHighest));
    assert_eq!(
        refused("Name\n3\n5/4\n2/1\n\n! end\n"),
        at(6, ScalaReason::TooFewPitches { count: 3, found: 2 })
    );
    assert_eq!(
        refused("Name\n1\n2/1\n\n3/1\n"),
        at(5, ScalaReason::ExtraPitch { count: 1 })
    );
}

/// 64 notes read, and 65 are refused at the count.
#[test]
fn a_file_holds_at_most_64_notes() {
    let file = |count: usize| {
        let pitches = (1..=count).map(|k| format!("{}.0\n", k * 10)).collect::<String>();
        parse(&format!("Many\n{count}\n{pitches}"))
    };
    assert_eq!(file(64).expect("reads").tuning().count(), 64);
    assert_eq!(
        file(65).expect_err("refused"),
        at(2, ScalaReason::TooManyNotes("65".into()))
    );
}

/// A long line's token is held cut, so it does not travel whole in the
/// error.
#[test]
fn a_long_token_is_held_cut() {
    let long = "x".repeat(64 * 1024);
    let error = refused(&format!("Name\n1\n{long}\n"));
    assert_eq!(error.line, Some(3));
    let ScalaReason::Pitch(token, PitchError::NotAPitch) = error.reason else {
        panic!("{error:?}");
    };
    assert_eq!(token.chars().count(), MAX_QUOTED_CHARS);
}

/// Bytes become text: UTF-8 with its byte order mark dropped, Latin-1
/// otherwise, and bytes with a NUL are not text.
#[test]
fn bytes_decode_as_utf8_or_latin1() {
    assert_eq!(decode(b"\xEF\xBB\xBFA\n").as_deref(), Ok("A\n"));
    assert_eq!(decode("Größe".as_bytes()).as_deref(), Ok("Größe"));
    assert_eq!(decode(b"Gr\xF6\xDFe").as_deref(), Ok("Größe"));
    assert_eq!(
        decode(b"A\0B"),
        Err(ScalaError {
            line: None,
            reason: ScalaReason::NotText,
        })
    );
    assert_eq!(decode(b"").as_deref(), Ok(""));
    assert_eq!(
        parse(&decode(b"\xEF\xBB\xBF").expect("text")),
        Err(at(1, ScalaReason::NoCount))
    );
}

/// Building a tuning from pitches refuses what a tuning cannot hold.
#[test]
fn tuning_of_refuses_what_a_tuning_cannot_hold() {
    let pitches = |tokens: &[&str]| -> Vec<Pitch> { tokens.iter().map(|t| parse_pitch(t).expect(t)).collect() };
    assert_eq!(tuning_of(&[]), Err(BuildError::NoNotes));
    assert_eq!(
        tuning_of(&pitches(&["5/4", "9/8", "2/1"])),
        Err(BuildError::NotRising(1))
    );
    assert_eq!(
        tuning_of(&pitches(&["5/4", "6/5"])),
        Err(BuildError::PeriodNotHighest(1))
    );
    let many: Vec<String> = (1..=65).map(|k| format!("{k}.0")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(tuning_of(&pitches(&many)), Err(BuildError::TooManyNotes));
    assert_eq!(tuning_of(&pitches(&["2/1"])).map(|t| t.count()), Ok(1));
    assert_eq!(tuning_of(&pitches(&["-5.0", "2/1"])), Err(BuildError::NotRising(0)));
    assert_eq!(tuning_of(&pitches(&["0.0"])), Err(BuildError::NotRising(0)));
}

/// The period must be at least 1 cent: a smaller one would overflow the
/// quantiser's count of periods. 1 cent itself is read.
#[test]
fn a_period_under_1_cent_is_refused() {
    let pitches = |tokens: &[&str]| -> Vec<Pitch> { tokens.iter().map(|t| parse_pitch(t).expect(t)).collect() };
    assert_eq!(tuning_of(&pitches(&["0.0000001"])), Err(BuildError::PeriodTooSmall(0)));
    assert_eq!(tuning_of(&pitches(&["0.2", "0.5"])), Err(BuildError::PeriodTooSmall(1)));
    assert_eq!(
        tuning_of(&pitches(&["1.0"])).map(|t| t.period_cents()),
        Ok(MIN_PERIOD_CENTS)
    );
    assert_eq!(refused("Tiny\n2\n0.2\n0.5\n"), at(4, ScalaReason::PeriodTooSmall));
}
