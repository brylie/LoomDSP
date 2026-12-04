//! Compile-time promises. A host builds a tuning and its scales on its control
//! thread and moves them to its audio thread, so each must be `Send`, and
//! `Copy` so that a copy never allocates. Adding a field that breaks either
//! fails the build here.

use crate::{scale, tuning};

/// Compiles only for a type that is `Send`.
const fn is_send<T: Send>() {}
/// Compiles only for a type that is `Copy`.
const fn is_copy<T: Copy>() {}

const _: () = {
    is_send::<tuning::Tuning>();
    is_send::<scale::Scale>();
    is_send::<scale::ScaleSet>();

    is_copy::<tuning::Tuning>();
    is_copy::<tuning::BuiltIn>();
    is_copy::<scale::Scale>();
    is_copy::<scale::ScaleSet>();
};
