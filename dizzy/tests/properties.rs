//! Property tests which compare the generated code against a model over plain vectors.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use dizzy::DstNewtype;
use proptest::prelude::*;

/// The index of the first item which is greater than its successor.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Descent(usize);

fn is_sorted<T: Ord>(items: &[T]) -> Result<(), Descent> {
    match items.windows(2).position(|pair| pair[0] > pair[1]) {
        Some(index) => Err(Descent(index)),
        None => Ok(()),
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = is_sorted, error = Descent)]
#[dizzy(constructor = new, constructor_mut = new_mut, getter = get)]
#[dizzy(unsafe_constructor = new_unchecked, unsafe_constructor_mut = new_mut_unchecked)]
#[dizzy(derive(AsRef, CloneBoxed, Deref, Into, IntoBoxed, TryFrom))]
#[dizzy(owned = #[derive(PartialEq, Eq, PartialOrd, Ord, Hash)] SortedVec(Vec<T>))]
#[dizzy(owned_constructor = from_vec, into_inner = into_vec)]
#[dizzy(derive_owned(Debug, IntoBoxed))]
struct Sorted<T: Ord> {
    __zst: (),
    items: [T],
}

/// Finds the expected result by brute force, independently of the invariant function.
fn expected_verdict(items: &[u8]) -> Result<(), Descent> {
    for i in 0..items.len() {
        if i + 1 < items.len() && items[i] > items[i + 1] {
            return Err(Descent(i));
        }
    }
    Ok(())
}

fn any_items() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![prop::collection::vec(0..4u8, 0..6), sorted_items()]
}

fn sorted_items() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(0..4u8, 0..6).prop_map(|mut items| {
        items.sort();
        items
    })
}

/// Boxes each item, so that Miri can detect values which are leaked or dropped twice.
#[allow(clippy::vec_box)]
fn boxed_items(items: &[u8]) -> Vec<Box<u8>> {
    items.iter().copied().map(Box::new).collect()
}

/// A conversion which should preserve the value of a [`SortedVec`], except for `Increment`.
#[derive(Debug, Clone)]
enum Op {
    Clone,
    ToOwned,
    FromRef,
    FromMut,
    CowFromOwned,
    CowFromNewtype,
    IntoBoxed,
    IntoBoxedFromRef,
    IntoBoxedFromMut,
    CloneBoxed,
    IntoInner,
    Increment,
}

impl Op {
    fn apply(&self, mut sut: SortedVec<Box<u8>>) -> SortedVec<Box<u8>> {
        match self {
            Op::Clone => sut.clone(),
            Op::ToOwned => (*sut).to_owned(),
            Op::FromRef => SortedVec::from(&*sut),
            Op::FromMut => SortedVec::from(&mut *sut),
            Op::CowFromOwned => Cow::from(&sut).into_owned(),
            Op::CowFromNewtype => Cow::from(&*sut).into_owned(),
            Op::IntoBoxed => (*Box::<Sorted<_>>::from(sut)).to_owned(),
            Op::IntoBoxedFromRef => (*Box::<Sorted<_>>::from(&*sut)).to_owned(),
            Op::IntoBoxedFromMut => (*Box::<Sorted<_>>::from(&mut *sut)).to_owned(),
            Op::CloneBoxed => {
                let boxed = Box::<Sorted<_>>::from(sut);
                let cloned = boxed.clone();
                drop(boxed);
                (*cloned).to_owned()
            }
            Op::IntoInner => SortedVec::from_vec(sut.into_vec()).unwrap(),
            Op::Increment => {
                // this preserves the invariant because it is monotonic
                sut.items.iter_mut().for_each(|item| **item += 1);
                sut
            }
        }
    }
}

fn any_op() -> impl Strategy<Value = Op> {
    prop::sample::select(vec![
        Op::Clone,
        Op::ToOwned,
        Op::FromRef,
        Op::FromMut,
        Op::CowFromOwned,
        Op::CowFromNewtype,
        Op::IntoBoxed,
        Op::IntoBoxedFromRef,
        Op::IntoBoxedFromMut,
        Op::CloneBoxed,
        Op::IntoInner,
        Op::Increment,
    ])
}

proptest! {
    #[test]
    fn constructors_agree_with_the_model(mut items in any_items()) {
        let expected = expected_verdict(&items);
        let expected_slice = std::ptr::from_ref(items.as_slice());

        // each constructor must refer to exactly the same memory as its input
        prop_assert_eq!(Sorted::new(&items).map(|s| s.get() as *const _), expected.map(|()| expected_slice));
        prop_assert_eq!(
            <&Sorted<u8>>::try_from(&*items).map(|s| <&[u8]>::from(s) as *const _),
            expected.map(|()| expected_slice)
        );
        prop_assert_eq!(Sorted::new_mut(&mut items).map(|s| s.as_ref() as *const _), expected.map(|()| expected_slice));
        prop_assert_eq!(
            <&mut Sorted<u8>>::try_from(&mut *items).map(|s| &**s as *const _),
            expected.map(|()| expected_slice)
        );
        // the input is returned if it's rejected, so its allocation is preserved in either case
        let (actual_items, actual) = match SortedVec::from_vec(items) {
            Ok(sorted) => (sorted.into_vec(), Ok(())),
            Err((items, error)) => (items, Err(error)),
        };
        prop_assert_eq!(actual, expected);
        prop_assert_eq!(std::ptr::from_ref(actual_items.as_slice()), expected_slice);
    }

    #[test]
    fn unsafe_constructors_agree_with_safe_constructors(mut items in sorted_items()) {
        let mut copy = items.clone();
        // SAFETY: `items` is sorted
        prop_assert_eq!(unsafe { Sorted::new_unchecked(&items) }, Sorted::new(&copy).unwrap());
        // SAFETY: `items` is sorted
        prop_assert_eq!(unsafe { Sorted::new_mut_unchecked(&mut items) }, Sorted::new_mut(&mut copy).unwrap());
    }

    #[test]
    fn conversions_preserve_the_value(
        ops in prop::collection::vec(any_op(), 0..8),
        mut model in sorted_items(),
    ) {
        let mut sut = SortedVec::from_vec(boxed_items(&model)).unwrap();
        for op in ops {
            sut = op.apply(sut);
            if matches!(op, Op::Increment) {
                model.iter_mut().for_each(|item| *item += 1);
            }
            prop_assert_eq!(sut.get(), &boxed_items(&model));
        }
    }

    /// `Borrow` requires that `Eq`, `Ord`, and `Hash` are equivalent for owned and borrowed values.
    #[test]
    fn owned_keys_can_be_found_by_borrowed_values(
        keys in prop::collection::vec(sorted_items(), 0..8),
        query in sorted_items(),
    ) {
        let owned_keys = || keys.iter().cloned().map(|key| (SortedVec::from_vec(key).unwrap(), ()));
        let hash_map: HashMap<_, _> = owned_keys().collect();
        let btree_map: BTreeMap<_, _> = owned_keys().collect();

        for query in keys.iter().chain([&query]) {
            let expected = keys.contains(query);
            let query = Sorted::new(query).unwrap();
            prop_assert_eq!(hash_map.contains_key(query), expected);
            prop_assert_eq!(btree_map.contains_key(query), expected);
        }
    }

    #[test]
    fn debug_impls_agree_with_the_newtype(items in sorted_items()) {
        let sorted = Sorted::new(&items).unwrap();
        let owned = sorted.to_owned();
        prop_assert_eq!(format!("{owned:?}"), format!("{sorted:?}"));
        prop_assert_eq!(format!("{owned:#?}"), format!("{sorted:#?}"));
        prop_assert_eq!(format!("{owned:03x?}"), format!("{sorted:03x?}"));
    }
}
