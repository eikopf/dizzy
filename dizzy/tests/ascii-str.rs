use std::borrow::Cow;

use dizzy::DstNewtype;

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = str::is_ascii)]
#[dizzy(constructor = pub new)]
#[dizzy(unsafe_constructor = pub new_unchecked)]
#[dizzy(getter = const get)]
#[dizzy(owned = /** An owned [`AsciiStr`] */ #[derive(Debug)] pub AsciiString(String))]
#[dizzy(owned_constructor = pub from_string, into_inner = pub into_string)]
#[dizzy(derive(AsRef, Debug, Deref, Into, TryFrom))]
pub struct AsciiStr(str);

#[test]
fn safe_constructor() {
    const VALID_INPUTS: [&str; 4] = ["", "foo", "\t", "twas brillig, and the slithy toves"];

    for input in VALID_INPUTS {
        assert!(AsciiStr::new(input).is_some());
    }

    const INVALID_INPUTS: [&str; 4] = ["λ", "϶", "؎", "✨"];

    for input in INVALID_INPUTS {
        assert!(AsciiStr::new(input).is_none());
    }
}

#[test]
fn unsafe_constructor() {
    const VALID_INPUTS: [&str; 4] = ["", "foo", "\t", "twas brillig, and the slithy toves"];

    for input in VALID_INPUTS {
        // SAFETY: these inputs are obviously valid ascii
        let _ = unsafe { AsciiStr::new_unchecked(input) };
    }
}

#[test]
fn getter() {
    const INPUTS: [&str; 7] = [
        "",
        "abcdefghi",
        " \t\n ",
        "\x00\x00\x00",
        "                            ",
        "0009876543333321",
        "5b0abf46-d161-4d92-925d-fd1c277343bd",
    ];

    for input in INPUTS {
        let ascii_str = AsciiStr::new(input).unwrap();
        assert_eq!(ascii_str.get(), input);
    }
}

#[test]
fn debug_impl() {
    // check that the Debug impl just forwards to the Debug impl on str

    let s = AsciiStr::new("").unwrap();
    assert_eq!(format!("{s:?}"), "\"\"");

    let s = AsciiStr::new("foo").unwrap();
    assert_eq!(format!("{s:?}"), "\"foo\"");
}

#[test]
fn deref_impl() {
    let s = AsciiStr::new("hello, world!").unwrap();
    assert!(!s.is_empty());
    assert_eq!(s.len(), 13);
    assert!(s.is_ascii());
}

#[test]
fn try_from_impl() {
    assert!(<&AsciiStr>::try_from("").is_ok());
    assert!(<&AsciiStr>::try_from("lorem ipsum").is_ok());
    assert!(<&AsciiStr>::try_from("ω").is_err_and(|()| true));
}

#[test]
fn try_from_mut_impl() {
    let mut valid = String::from("lorem ipsum");
    assert!(<&mut AsciiStr>::try_from(valid.as_mut_str()).is_ok());

    let mut invalid = String::from("ω");
    assert!(<&mut AsciiStr>::try_from(invalid.as_mut_str()).is_err());
}

#[test]
fn into_impl() {
    let s = AsciiStr::new("hello").unwrap();
    let inner: &str = s.into();
    assert_eq!(inner, "hello");
}

#[test]
fn conversions_preserve_the_input_lifetime() {
    fn round_trip<'a>(input: &'a str) -> &'a str {
        let ascii: &'a AsciiStr = input.try_into().unwrap();
        ascii.into()
    }

    let input = String::from("hello");
    assert_eq!(round_trip(&input), "hello");
}

#[test]
fn owned_constructor_agrees_with_invariant() {
    for c in '\0'..='\u{2ff}' {
        let input = format!("a{c}z");
        let is_ascii = input.is_ascii();
        assert_eq!(AsciiString::from_string(input).is_ok(), is_ascii);
    }
}

#[test]
fn owned_round_trip_does_not_reallocate() {
    let input = String::from("hello");
    let ptr = input.as_ptr();
    let output = AsciiString::from_string(input).unwrap().into_string();
    assert_eq!(output, "hello");
    assert_eq!(output.as_ptr(), ptr);
}

#[test]
fn owned_constructor_returns_rejected_input() {
    let input = String::from("λ");
    let ptr = input.as_ptr();
    let rejected = AsciiString::from_string(input).unwrap_err();
    assert_eq!(rejected, "λ");
    assert_eq!(rejected.as_ptr(), ptr);
}

#[test]
fn cow_from_newtype() {
    let s = AsciiStr::new("hello").unwrap();
    let cow: Cow<'_, AsciiStr> = s.into();
    assert!(matches!(cow, Cow::Borrowed(_)));
    assert_eq!(cow.get(), "hello");
}
