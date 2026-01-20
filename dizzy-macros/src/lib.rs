use proc_macro::TokenStream;
use syn::{Data, DeriveInput, Member, Type, parse_macro_input};

mod dst_newtype;

//
// #[derive(DstNewtype)]
// #[dizzy(constructor = "new")]
// #[dizzy(constructor_visibility = pub(crate))]
// #[dizzy(unsafe_constructor = "new_unchecked")]
// struct Ascii([u8]);
//

#[proc_macro_derive(DstNewtype, attributes(dizzy))]
pub fn derive_dst_newtype(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    dst_newtype::expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
