//! The worked example of `docs/learn/how-flac-works.md`.

use crate::support::{build::Bits, read, write};

/// Eight samples, the residual they leave, and the bits it is written in.
#[test]
fn the_worked_example() {
    let samples = [10, 12, 15, 18, 20, 23, 25, 28];
    let residual: Vec<i32> = samples.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(residual, [2, 3, 3, 2, 3, 2, 3]);
    // Doubled, as none is negative, then in unary and two low bits.
    let code = |residual: i32| {
        let folded = residual * 2;
        format!("{}1{:02b}", "0".repeat((folded >> 2) as usize), folded & 3)
    };
    assert_eq!(code(2), "0100");
    assert_eq!(code(3), "0110");
    let coded: usize = residual.iter().map(|residual| code(*residual).len()).sum();
    assert_eq!(coded, 28);
    // The header, the first sample, the method, the partitions, and the
    // parameter come before them.
    assert_eq!(8 + 16 + 2 + 4 + 4 + coded, 62);
    assert_eq!(8 * 16, 128);
    // A stream with just these bits gives the samples back.
    let bits = residual.iter().fold(
        Bits::default()
            .put(0b00_1001, 7)
            .put(0, 1)
            .put(10, 16)
            .put(0, 2)
            .put(0, 4)
            .put(2, 4),
        |bits, residual| {
            bits.unary(((*residual * 2) >> 2) as usize)
                .put(i64::from(*residual) * 2, 2)
        },
    );
    assert_eq!(bits.bytes().len(), 8);
    let frame = crate::support::build::Frame::mono(8, bits);
    let stream = crate::support::build::Stream::mono(vec![frame]).bytes();
    assert_eq!(read(&stream).unwrap().channels, [samples]);
    // So does the stream that the writer makes of them.
    let own = write(48_000, 16, &[samples.to_vec()]);
    assert_eq!(read(&own).unwrap().channels, [samples]);
}
