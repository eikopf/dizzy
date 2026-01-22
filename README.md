# `dizzy`

This crate provides the `DstNewtype` derive macro for defining newtypes of [_dynamically-sized types_ (DSTs)](https://doc.rust-lang.org/reference/dynamically-sized-types.html) and generating standard boilerplate methods and trait implementations.

For example, you could define a strictly ASCII string slice:
```rust
use dizzy::DstNewtype;

#[derive(PartialEq, DstNewtype)]
#[dizzy(invariant = str::is_ascii)]
#[dizzy(constructor = pub const from_str, getter = pub const as_str)]
#[dizzy(derive(Debug, Deref))]
#[repr(transparent)]
struct AsciiStr(str);

assert!(AsciiStr::from_str("").is_some());
assert!(AsciiStr::from_str("dizzy").is_some());
assert_eq!(AsciiStr::from_str("dizzy").unwrap().len(), 5);
assert_eq!(AsciiStr::from_str("λ"), None);
```

Or you could define a non-empty generic slice type:
```rust
use dizzy::DstNewtype;

#[derive(Debug, PartialEq)]
struct EmptySliceError;

const fn slice1_invariant<T>(slice: &[T]) -> Result<(), EmptySliceError> {
    match slice.is_empty() {
        true => Err(EmptySliceError),
        false => Ok(()),
    }
}

#[derive(Debug, PartialEq, DstNewtype)]
#[dizzy(invariant = slice1_invariant, error = EmptySliceError)]
#[dizzy(constructor = const new)]
#[dizzy(getter = const get)]
#[repr(transparent)]
struct Slice1<T> {
    inner: [T],
}

assert_eq!(Slice1::<()>::new(&[]), Err(EmptySliceError));
assert!(Slice1::new(&[()]).is_ok());
```

More examples can be found in the `tests/` directory.

## Attributes

By itself, applying `#[derive(DstNewtype)]` does almost nothing[^derive-dst-newtype-effects] except error if the `invariant` attribute has not been set. To generate methods and trait implementations, more attributes must be set using attributes of the forms `#[dizzy(<key> = <value>)]` and `#[dizzy(<key>(...))]`. These values can be set in multiple attributes, or within a single attribute delimited by commas.

### `invariant` and `error`
The `invariant` attribute must be set to the [path](https://doc.rust-lang.org/reference/expressions/path-expr.html) of a function, which must take a single parameter of type `&T` and return either `bool` or `Result<(), E>` (for the inner type `T` and designated error type `E`. It is the only mandatory attribute, since it describes which values of the inner type are valid as values of the subtype.

If the invariant function returns `Result<(), E>`, then the attribute `error = <ty>` (in which `<ty>` is the [type expression](https://doc.rust-lang.org/reference/types.html#r-type.name) corresponding to `E`) must be set; setting `error` when the invariant function returns `bool` will cause a compilation error.

The invariant function is considered *successful* if it returns either `true` or `Ok(())`, and *unsuccessful* if it returns either `false` or `Err(_)`. By definition, the subtype represents exactly the set of values of the inner type for which the invariant is successful.

### `constructor` and `constructor_mut`
The `constructor` attribute may be set to a [function descriptor](#function-descriptor), in which case a single corresponding method is generated with the following signature:
- `(&Inner) -> Result<&Self, E>` if the `error` attribute is defined as `E`.
- `(&Inner) -> Option<&Self>` otherwise.

This method will call the [invariant](#invariant-and-error) function on the input and successfully return `Some(&Self)` or `Ok(&Self)` if and only if the invariant succeeds. If the invariant returns some `Err(_)`, that value is immediately returned.

The `constructor_mut` attribute has the same syntax as `constructor`, with the only difference being that the generated method will have the following signature:
- `(&mut Inner) -> Result<&mut Self, E>` if the `error` attribute is defined as `E`.
- `(&mut Inner) -> Option<&mut Self>` otherwise.

### `unsafe_constructor` and `unsafe_constructor_mut`
The `unsafe_constructor` attribute may be set to a [function descriptor](#function-descriptor), in which case a single corresponding method is generated with the signature `(&Inner) -> &Self`. This method will be unsafe, with the precondition that the invariant function **must** hold for all inputs to the method.

This method will immediately convert from `&Inner` to `&Self` without necessarily checking that the invariant holds, although the invariant function may still be invoked for some optimization levels and feature flags.

The `unsafe_constructor_mut` has the same syntax as `unsafe_constructor`, with the only difference being that the generated method will have the signature `(&mut Inner) -> &mut Self`.

### `getter`
The `getter` attribute may be set to a [function descriptor](#function-descriptor), in which case a single corresponding method is generated with the signature `(&Self) -> &Inner`. This method simply returns a reference to the underlying value of the inner type.

### `derive`
The `derive` attribute takes the form `derive(<ident> (, <ident>)*)`, in which each identifier corresponds to a trait implementation. The valid identifiers are as follows:
- `CloneBoxed` will generate a `Clone` implementation for `Box<Self>` by calling `<Box<Inner> as From<&Inner>>::from` and converting the resulting `Box<Inner>` into a `Box<Self>`. This may require additional trait bounds on any generic parameters, which can be supplied with the `clone_bounds` attribute.
- `Debug` will generate a `Debug` implementation for `Self` by passing the underlying value to `<Inner as Debug>::fmt`.
- `Deref` will generate a `Deref` implementation for `Self` with `Item = Inner` by extracting the underlying value.
- `TryFrom` will generate a `TryFrom<&Inner>` implementation for `Self` with the same behaviour as the method generated by the `constructor` attribute. If the invariant function returns `bool`, the error type will be `()`.

### `clone_bounds`
The `clone_bounds` attribute may be set to a non-empty comma-separated list of [where clause items](https://doc.rust-lang.org/stable/reference/items/generics.html#r-items.generics.where), in which case they will be applied to all generated implementations of `Clone` involving `Self`.

## Syntax

Some attributes use custom syntax, which is described here. If a syntax term is not defined here, it is conventional Rust syntax and will be defined in [the Rust Reference](https://doc.rust-lang.org/stable/reference/).

### Function Descriptor
A _function descriptor_ describes the interface of a function without making reference to its parameters or return type. It has the following EBNF syntax grammar:

```custom,{class=ebnf}
function descriptor = [ visibility ], [ constness ], identifier ;
constness = "const" ;
visibility = ? The Rust Reference §12.6 ?;
identifier = ? The Rust Reference §2.3  ?;
```

## Mutability
In general, it is unsound to provide (safe) mutable access to the inner value of a newtype. As a simple example, consider the `AsciiStr` type defined above: if you had mutable access to the underlying `str` then you could very easily replace one of the bytes of the string with a byte outside the ASCII range. For this reason, `dizzy` does not provide facilities for automatically generating mutable getters[^mutable-constructors-are-allowed] or implementing the [`DerefMut`](core::ops::DerefMut) trait, among other potentially unsound operations.

[^derive-dst-newtype-effects]: This isn't quite true, since `DstNewtype` will produce an error if the subject item is not a struct with at least one member, and also if that struct does not have the `#[repr(transparent)]` attribute. That transparency check is particularly important because the rest of the crate relies on newtype structs having the same representation as their underlying types.

[^mutable-constructors-are-allowed]: The reverse is not true, and mutable constructors (sending `&mut Inner` to `&mut Self`) are perfectly sound; consider the example of [`str::from_utf8_mut`].
