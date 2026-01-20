use dizzy::DstNewtype;

const fn slice1_invariant<T>(input: &[T]) -> bool {
    !input.is_empty()
}

/// A non-empty slice.
#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = slice1_invariant, constructor = pub const new)]
#[dizzy(getter = pub const get)]
struct Slice1<T> {
    __zst_garbage: (),
    inner: [T],
}

#[test]
fn constructor() {
    assert!(Slice1::<()>::new(&[]).is_none());
    assert!(Slice1::<()>::new(&[()]).is_some());
}
