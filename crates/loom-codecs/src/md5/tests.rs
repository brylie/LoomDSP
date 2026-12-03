//! The digest against the test suite of RFC 1321, A.5.

use super::Md5;

/// The digest of `text`, in hexadecimal.
fn hex(text: &str) -> String {
    let mut md5 = Md5::new();
    md5.update(text.as_bytes());
    md5.finish().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Every message of the RFC's test suite.
#[test]
fn the_test_suite_of_the_rfc() {
    for (text, digest) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ] {
        assert_eq!(hex(text), digest, "{text}");
    }
}

/// The digest does not depend on how the bytes are cut into pieces.
#[test]
fn pieces_give_the_same_digest() {
    let bytes: Vec<u8> = (0..1000).map(|i| (i * 7 % 251) as u8).collect();
    let mut whole = Md5::new();
    whole.update(&bytes);
    let whole = whole.finish();
    for size in [1, 3, 55, 56, 63, 64, 65, 127, 999] {
        let mut pieces = Md5::new();
        for piece in bytes.chunks(size) {
            pieces.update(piece);
        }
        assert_eq!(pieces.finish(), whole, "pieces of {size}");
    }
}
