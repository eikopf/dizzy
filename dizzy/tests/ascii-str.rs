use dizzy::DstNewtype;

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = str::is_ascii)]
#[dizzy(constructor = pub new)]
#[dizzy(unsafe_constructor = pub new_unchecked)]
#[dizzy(getter = const get)]
#[dizzy(owned = /** An owned [`AsciiStr`] */ #[derive(Debug)] pub AsciiString(String))]
#[dizzy(derive(AsRef, Debug, Deref, TryFrom))]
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
