//! These types check that the generated code compiles for various kinds of generic parameter.

#![deny(warnings)]
#![allow(dead_code, clippy::infallible_try_from)]

use std::marker::PhantomData;

use dizzy::DstNewtype;

fn any_slice<T>(_: &[T]) -> bool {
    true
}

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
}
