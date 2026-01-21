#![no_std]

use dizzy::DstNewtype;

const fn str1_invariant(s: &str) -> bool {
    !s.is_empty()
}

#[derive(PartialEq, DstNewtype)]
#[dizzy(invariant = str1_invariant)]
#[dizzy(constructor = pub const new)]
#[dizzy(derive(Debug))]
#[repr(transparent)]
struct Str1(str);

#[test]
fn constructor() {
    assert_eq!(Str1::new(""), None);
    assert!(Str1::new("1").is_some())
}
