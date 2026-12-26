use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod dst_newtype;

/// Generates methods and trait implementations for a newtype of a dynamically-sized type.
///
/// See the documentation of the `dizzy` crate for a description of the `#[dizzy(...)]` attributes.
#[proc_macro_derive(DstNewtype, attributes(dizzy))]
pub fn derive_dst_newtype(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    dst_newtype::expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
