#![cfg_attr(not(any(feature = "std", test)), no_std)]
#![doc = include_str!("../README.md")]

#[cfg(feature = "alloc")]
extern crate alloc;

pub use dizzy_macros::DstNewtype;

/// A facade module for reexporting items from `std` and `alloc`.
#[doc(hidden)]
pub mod lib {
    mod core {
        #[cfg(not(feature = "std"))]
        pub use core::*;
        #[cfg(feature = "std")]
        pub use std::*;
    }

    pub use self::core::borrow;
    pub use self::core::clone;
    pub use self::core::convert;
    pub use self::core::debug_assert;
    pub use self::core::default;
    pub use self::core::fmt;
    pub use self::core::marker;
    pub use self::core::mem;
    pub use self::core::ops;
    pub use self::core::option;
    pub use self::core::result;
    pub use self::core::str;

    pub use self::core::option::Option::{self, None, Some};
    pub use self::core::result::Result::{self, Err, Ok};

    #[cfg(all(feature = "alloc", not(feature = "std")))]
    pub use alloc::borrow::{Cow, ToOwned};
    #[cfg(feature = "std")]
    pub use std::borrow::{Cow, ToOwned};

    #[cfg(all(feature = "alloc", not(feature = "std")))]
    pub use alloc::boxed::Box;
    #[cfg(feature = "std")]
    pub use std::boxed::Box;

    #[cfg(all(feature = "alloc", not(feature = "std")))]
    pub use alloc::string::String;
    #[cfg(feature = "std")]
    pub use std::string::String;

    #[cfg(all(feature = "alloc", not(feature = "std")))]
    pub use alloc::vec::Vec;
    #[cfg(feature = "std")]
    pub use std::vec::Vec;

    /// Causes a type inference error for `Sized` types.
    ///
    /// Every type implements `FinalFieldMustBeUnsized<()>`, but `Sized` types also implement
    /// `FinalFieldMustBeUnsized<IsSized>`, so `<T as FinalFieldMustBeUnsized<_>>` is ambiguous if
    /// and only if `T` is known to be `Sized`.
    pub trait FinalFieldMustBeUnsized<Marker> {
        fn check() {}
    }

    pub struct IsSized;

    impl<T: ?Sized> FinalFieldMustBeUnsized<()> for T {}
    impl<T> FinalFieldMustBeUnsized<IsSized> for T {}
}

/// The trivial invariant.
///
/// This function will always return `Ok(())`.
#[inline(always)]
pub const fn trivial<T: ?Sized>(_: &T) -> Result<(), core::convert::Infallible> {
    Ok(())
}

/// Regression tests for code which must be rejected by the compiler. Note that the error codes are
/// only checked on nightly toolchains.
///
/// `TryFrom` must not extend the lifetime of its input:
/// ```compile_fail,E0597
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = str::is_ascii, derive(TryFrom))]
/// struct AsciiStr(str);
///
/// let ascii: &'static AsciiStr = {
///     let string = String::from("hello");
///     string.as_str().try_into().unwrap()
/// };
/// ```
///
/// ```compile_fail,E0597
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = str::is_ascii, derive(TryFrom))]
/// struct AsciiStr(str);
///
/// let ascii: &'static mut AsciiStr = {
///     let mut string = String::from("hello");
///     string.as_mut_str().try_into().unwrap()
/// };
/// ```
///
/// The final field must be the DST, rather than a ZST following a non-ZST:
/// ```compile_fail,E0283
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = dizzy::trivial, error = std::convert::Infallible)]
/// struct Newtype(u64, ());
/// ```
///
/// ```compile_fail,E0283
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = dizzy::trivial, error = std::convert::Infallible)]
/// struct Newtype<T>(T, ());
/// ```
///
/// A generic final field might be a ZST, but then `rustc` rejects any preceding non-ZST:
/// ```compile_fail,E0690
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = dizzy::trivial, error = std::convert::Infallible)]
/// struct Newtype<T: ?Sized>(u64, T);
/// ```
///
/// The attributes for methods on the owned type are meaningless without `owned`:
/// ```compile_fail
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = str::is_ascii, owned_constructor = new)]
/// struct AsciiStr(str);
/// ```
///
/// ```compile_fail
/// #[derive(dizzy::DstNewtype)]
/// #[repr(transparent)]
/// #[dizzy(invariant = str::is_ascii, into_inner = into_inner)]
/// struct AsciiStr(str);
/// ```
#[cfg(doctest)]
struct CompileFail;
