use std::marker::PhantomData;

use dizzy::DstNewtype;

/// A wrapper around `str` with no extra semantics. This type exists to test how `dizzy` deals with
/// complex generic parameters.
#[derive(DstNewtype)]
#[dizzy(invariant = dizzy::trivial, error = std::convert::Infallible)]
#[dizzy(constructor = const new)]
#[dizzy(owned = StrBuf(String))]
#[repr(transparent)]
struct Str<'a, 'b, T, U = ()> {
    __data: PhantomData<(T, U, &'a (), &'b ())>,
    inner: str,
}
