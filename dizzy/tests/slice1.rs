use dizzy::DstNewtype;

const fn slice1_invariant<T>(input: &[T]) -> bool {
    !input.is_empty()
}

/// A non-empty slice.
#[derive(Debug, PartialEq, DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = slice1_invariant, constructor = pub const new)]
#[dizzy(constructor_mut = pub const new_mut)]
#[dizzy(unsafe_constructor_mut = pub const new_mut_unchecked)]
#[dizzy(getter = pub const get)]
#[dizzy(derive(CloneBoxed, IntoBoxed), clone_bounds = T: Clone)]
struct Slice1<T> {
    __zst_garbage: (),
    inner: [T],
}

#[test]
fn constructor() {
    assert!(Slice1::<()>::new(&[]).is_none());
    assert!(Slice1::<()>::new(&[()]).is_some());
}

#[test]
fn constructor_mut() {
    let mut buf: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8];
    let _slice1_mut: &mut Slice1<u8> = Slice1::new_mut(&mut buf).unwrap();
}

#[test]
fn unsafe_constructor_mut() {
    let mut buf: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8];
    // SAFETY: `buf` is clearly non-empty
    let _slice1_mut = unsafe { Slice1::new_mut_unchecked(&mut buf) };
}

#[test]
fn boxed_impls() {
    let boxed1: Box<Slice1<char>> = Slice1::new(&['a', 'b', 'c', 'd']).unwrap().into();
    let boxed2 = boxed1.clone();
    assert_eq!(boxed1, boxed2);
}
