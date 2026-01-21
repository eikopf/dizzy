#![doc = include_str!("../../README.md")]

pub use dizzy_macros::DstNewtype;

/// The trivial invariant.
///
/// This function will always return `Ok(())`.
#[inline(always)]
pub const fn trivial<T: ?Sized>(_: &T) -> Result<(), core::convert::Infallible> {
    Ok(())
}
