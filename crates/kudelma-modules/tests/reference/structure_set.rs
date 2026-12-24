//! Reference renders of the structure set's modules.

use super::*;

/// Reference render for `core.struct.input`: silence at the top level.
#[test]
fn struct_input() {
    Harness::new(&structure::INPUT)
        .seconds(0.01)
        .check(reference!("struct_input"));
}

/// `core.struct.output` has no outputs, so there is nothing to render;
/// the harness still runs it at every block size.
#[test]
fn struct_output() {
    Harness::new(&structure::OUTPUT).seconds(0.01).check_block_sizes();
}

/// The swap fade: its law is checked in `structure/tests.rs`; here it
/// renders the same at every block size.
#[test]
fn struct_fade() {
    Harness::new(&structure::FADE).seconds(0.02).check_block_sizes();
}
