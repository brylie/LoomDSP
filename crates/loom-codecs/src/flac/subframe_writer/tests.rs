//! Which kind of subframe a sound gets. A wrong choice loses nothing, so a round
//! trip cannot see it.

use super::{BitWriter, Kind, Subframe, Window};
use crate::signals::{noise, note, ramp, square};

/// The name of the kind, and how many bits were cut off. The size that the
/// choice was made by has to be the number of bits that are written.
fn planned(samples: Vec<i32>) -> (&'static str, u32) {
    let count = samples.len();
    let subframe = Subframe::plan(samples, 16, &mut Window::default());
    let mut out = BitWriter::default();
    subframe.write(&mut out);
    // Counts the bits: the ones that do not fill a byte are found by adding one
    // at a time until a byte comes.
    let whole = out.bytes().len() as u64;
    let mut more = 0;
    while out.bytes().len() as u64 == whole {
        out.unsigned(0, 1);
        more += 1;
    }
    assert_eq!(subframe.bits, (whole + 1) * 8 - more);
    assert!(
        subframe.bits <= 16 * count as u64 + 8,
        "longer than the samples as they are"
    );
    let name = match subframe.kind {
        Kind::Constant(_) => "constant",
        Kind::Verbatim => "verbatim",
        Kind::Fixed(_) => "fixed",
        Kind::Linear(..) => "linear",
    };
    (name, subframe.wasted)
}

/// Each kind of sound gets its kind of subframe.
#[test]
fn each_sound_gets_its_kind() {
    assert_eq!(planned(vec![0; 4096]), ("constant", 0));
    assert_eq!(planned(vec![-7; 4096]), ("constant", 0));
    assert_eq!(planned(vec![5]), ("constant", 0));
    assert_eq!(planned(noise(4096, 16, 1)), ("verbatim", 0));
    assert_eq!(planned(ramp(4096, 3)), ("fixed", 0));
    assert_eq!(planned(note(4096, 16, 1, 1.0)), ("linear", 0));
    let wasted = |samples: Vec<i32>| samples.iter().map(|sample| sample & !7).collect();
    assert_eq!(planned(wasted(noise(4096, 16, 1))), ("verbatim", 3));
    assert_eq!(planned(wasted(note(4096, 16, 1, 1.0))).1, 3);
    // Every size of a block, with samples that do not fit a byte.
    for count in 2..60 {
        planned(note(count, 16, 1, 1.0));
        planned(square(count, 16, 4));
    }
}
