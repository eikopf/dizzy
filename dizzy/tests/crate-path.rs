use reexport::renamed::DstNewtype;

mod reexport {
    pub use ::dizzy as renamed;
}

#[derive(DstNewtype)]
#[repr(transparent)]
#[dizzy(crate = crate::reexport::renamed)]
#[dizzy(invariant = str::is_ascii, constructor = new, derive(Debug))]
struct AsciiStr(str);

#[test]
fn constructor() {
    assert!(AsciiStr::new("a").is_some());
    assert!(AsciiStr::new("λ").is_none());
}
