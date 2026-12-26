//! These types check that the generated code compiles for various kinds of generic parameter.

#![deny(warnings)]
#![allow(dead_code, clippy::infallible_try_from)]

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use dizzy::DstNewtype;

fn any_slice<T>(_: &[T]) -> bool {
    true
}

#[derive(Debug)]
struct CopyVec<T: Copy>(Vec<T>);

impl<T: Copy> std::ops::Deref for CopyVec<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

/// The owned type is only well-formed if it repeats the where clause.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = any_slice)]
#[dizzy(owned = CopyBuf(CopyVec<T>), owned_constructor = new, into_inner = into_inner)]
struct CopySlice<T>([T])
where
    T: Copy;

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = str::is_ascii, constructor = new, owned = FlaggedString(String))]
struct FlaggedStr<const FLAG: bool, const CHAR: char>(str);

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = str::is_ascii, constructor = new, owned = TaggedString(String))]
struct TaggedStr<T: ?Sized, U: ?Sized>(PhantomData<T>, PhantomData<U>, str);

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = any_slice, constructor = new, derive(Debug, CloneBoxed, IntoBoxed))]
#[dizzy(owned = Items(Vec<I::Item>), derive_owned(Debug, IntoBoxed))]
struct ItemSlice<I: Iterator>([I::Item]);

/// Every conversion and constructor must tolerate an uninhabited error type without warning.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = dizzy::trivial, error = std::convert::Infallible)]
#[dizzy(constructor = new, constructor_mut = new_mut, derive(TryFrom))]
#[dizzy(owned = TrivialString(String), owned_constructor = from_string)]
struct TrivialStr(str);

/// The lifetime of the constructor's output can't be elided, and `T: 'a` is only implied.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = any_slice, constructor = new, constructor_mut = new_mut)]
#[dizzy(unsafe_constructor = new_unchecked, unsafe_constructor_mut = new_mut_unchecked)]
#[dizzy(getter = get, derive(AsRef, CloneBoxed, Debug, Deref, Into, IntoBoxed, TryFrom))]
#[dizzy(owned = RefVec(Vec<&'a T>), derive_owned(Debug, IntoBoxed))]
struct RefSlice<'a, T>([&'a T]);

/// `T: 'a` is implied by the newtype, but not by the inner type of the owned type.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = str::is_ascii, owned = RefTaggedString(String))]
struct RefTaggedStr<'a, T>(PhantomData<&'a T>, str);

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = any_slice, constructor = new, owned = ArrayVec(Vec<[u8; N]>))]
struct ArraySlice<const N: usize>([[u8; N]]);

/// `PathBuf` doesn't implement `AsMut<Path>`.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = Path::is_absolute, constructor = new, owned = AbsolutePathBuf(PathBuf))]
struct AbsolutePath(Path);

/// `CString` implements neither `DerefMut` nor `AsMut<CStr>`.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = any_c_str, constructor = new, owned = TrivialCString(CString))]
struct TrivialCStr(CStr);

fn any_c_str(_: &CStr) -> bool {
    true
}

/// `Self` must refer to the newtype regardless of where the invariant is called.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = Self::is_valid, constructor = new, derive(TryFrom),)]
#[dizzy(owned = SelfVec(Vec<T>), owned_constructor = from_vec)]
struct SelfSlice<T>([T]);

impl<T> SelfSlice<T> {
    fn is_valid(items: &[T]) -> bool {
        !items.is_empty()
    }
}

/// The invariant may be generic over the type of its parameter, rather than its referent.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = is_ascii, constructor = new, constructor_mut = new_mut, derive(TryFrom))]
#[dizzy(unsafe_constructor_mut = new_mut_unchecked)]
#[dizzy(owned = ByValueString(String), owned_constructor = from_string)]
struct ByValueStr(str);

fn is_ascii(input: impl AsRef<str>) -> bool {
    input.as_ref().is_ascii()
}

#[test]
fn owned_types_are_usable() {
    let flagged: FlaggedString<true, 'a'> = FlaggedStr::new("x").unwrap().to_owned();
    assert_eq!(&flagged.0, "x");

    let tagged: TaggedString<str, [u8]> = TaggedStr::new("x").unwrap().to_owned();
    assert_eq!(&tagged.2, "x");

    let items: Items<std::vec::IntoIter<u8>> = ItemSlice::new(&[1, 2]).unwrap().to_owned();
    assert_eq!(format!("{items:?}"), "[1, 2]");

    let copies = CopyBuf::new(CopyVec(vec![1, 2])).unwrap();
    assert_eq!(copies.into_inner().0, [1, 2]);

    let refs: RefVec<'_, u8> = RefSlice::new(&[&1, &2]).unwrap().to_owned();
    assert_eq!(refs.get(), &[&1, &2]);

    let arrays: ArrayVec<2> = ArraySlice::new(&[[1, 2]]).unwrap().to_owned();
    assert_eq!(arrays.0, [[1, 2]]);

    let c_string: TrivialCString = TrivialCStr::new(c"x").unwrap().to_owned();
    assert_eq!(&c_string.0, c"x");

    #[cfg(unix)]
    {
        let path: AbsolutePathBuf = AbsolutePath::new(Path::new("/x")).unwrap().to_owned();
        assert_eq!(&path.0, Path::new("/x"));
    }
}
