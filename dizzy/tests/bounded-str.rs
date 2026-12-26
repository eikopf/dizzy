use dizzy::DstNewtype;

#[derive(Debug, PartialEq)]
enum TryFromStrError {
    Empty,
    TooLarge(usize),
}

/// Checks that the given string is at least 1 and at most 255 bytes in length.
fn bounded_str_invariant(value: &str) -> Result<(), TryFromStrError> {
    match value.len() {
        0 => Err(TryFromStrError::Empty),
        1..256 => Ok(()),
        n => Err(TryFromStrError::TooLarge(n)),
    }
}

#[derive(Debug, PartialEq, DstNewtype)]
#[repr(transparent)]
#[dizzy(invariant = bounded_str_invariant)]
#[dizzy(constructor = /** Fallibly converts from a [`str`] reference. */ pub try_from_str)]
#[dizzy(error = TryFromStrError)]
#[dizzy(owned = #[derive(Debug, PartialEq)] BoundedString(String))]
#[dizzy(owned_constructor = try_from_string)]
struct BoundedStr(str);

#[test]
fn constructor_errors() {
    let mut buf = String::new();
    assert_eq!(BoundedStr::try_from_str(&buf), Err(TryFromStrError::Empty));

    for _ in 1..256 {
        buf.push('.');
        assert!(BoundedStr::try_from_str(&buf).is_ok());
    }

    buf.push('.');
    assert_eq!(buf.len(), 256);
    assert_eq!(
        BoundedStr::try_from_str(&buf),
        Err(TryFromStrError::TooLarge(256))
    );
}

#[test]
fn owned_constructor_errors() {
    let try_from_len = |len| BoundedString::try_from_string(".".repeat(len));

    assert_eq!(
        try_from_len(0),
        Err((String::new(), TryFromStrError::Empty))
    );
    assert!(try_from_len(1).is_ok());
    assert!(try_from_len(255).is_ok());
    assert_eq!(
        try_from_len(256),
        Err((".".repeat(256), TryFromStrError::TooLarge(256)))
    );
}
