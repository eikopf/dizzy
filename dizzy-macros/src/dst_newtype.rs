use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Error, Ident, Index, Member, Path, Token, Type, Visibility,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    spanned::Spanned,
};

mod keyword {
    syn::custom_keyword!(constructor);
    syn::custom_keyword!(error);
    syn::custom_keyword!(getter);
    syn::custom_keyword!(invariant);
    syn::custom_keyword!(transparent);
    syn::custom_keyword!(unsafe_constructor);
}

pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    // if the input doesn't have the repr(transparent) attribute, insert it. this is necessary
    // because we otherwise have no guarantee that transmuting from the inner type to the newtype
    // is sound
    if !input.attrs.iter().any(attr_is_repr_transparent) {
        return Err(Error::new(
            input.span(),
            "`DstNewtype` requires the subject type to be `#[repr(transparent)]`",
        ));
    }

    let ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let NewtypeMember {
        member: newtype_member,
        ty: inner_ty,
    } = NewtypeMember::try_from(&input.data)?;

    let mut dizzy_args = Vec::new();
    for attr in input.attrs {
        if attr.path().is_ident("dizzy") {
            let args =
                attr.parse_args_with(Punctuated::<Arg, Token![,]>::parse_separated_nonempty)?;

            dizzy_args.extend(args)
        }
    }

    let opts = DstNewtypeOpts::from_args(dizzy_args.into_iter())?;
    let invariant = opts
        .invariant
        .ok_or_else(|| Error::new(ident.span(), "missing dizzy `invariant` attribute"))?;

    let impl_constructor = match (opts.constructor.clone(), opts.error_type.clone()) {
        (
            Some(FnDescriptor {
                visibility,
                constness,
                ident: name,
            }),
            Some(error_ty),
        ) => quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness fn #name (input: &#inner_ty) -> Result<&Self, #error_ty> {
                    match #invariant (input) {
                        Err(error) => Err(error),
                        Ok(()) => Ok({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { core::mem::transmute::<&#inner_ty, &Self>(input) }
                        }),
                    }
                }
            }
        },
        (
            Some(FnDescriptor {
                visibility,
                constness,
                ident: name,
            }),
            None,
        ) => quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness fn #name (input: &#inner_ty) -> Option<&Self> {
                    match #invariant (input) {
                        false => None,
                        true => Some({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { core::mem::transmute::<&#inner_ty, &Self>(input) }
                        }),
                    }
                }
            }
        },
        _ => quote! {},
    };

    let impl_unsafe_constructor = match (opts.unsafe_constructor.clone(), opts.error_type) {
        (
            Some(FnDescriptor {
                visibility,
                constness,
                ident: name,
            }),
            Some(_),
        ) => quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness unsafe fn #name (input: &#inner_ty) -> &Self {
                    debug_assert!(#invariant(input).is_ok());
                    // SAFETY: we have enforced repr(transparent) for Self, so this transmute must
                    // be sound.
                    unsafe { core::mem::transmute::<&#inner_ty, &Self>(input) }
                }
            }
        },
        (
            Some(FnDescriptor {
                visibility,
                constness,
                ident: name,
            }),
            None,
        ) => quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness unsafe fn #name (input: &#inner_ty) -> &Self {
                    debug_assert!(#invariant(input));
                    // SAFETY: we have enforced repr(transparent) for Self, so this transmute must
                    // be sound.
                    unsafe { core::mem::transmute::<&#inner_ty, &Self>(input) }
                }
            }
        },
        _ => quote! {},
    };

    let impl_getter = if let Some(FnDescriptor {
        visibility,
        constness,
        ident: name,
    }) = opts.getter
    {
        quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness fn #name (&self) -> &#inner_ty {
                    &self.#newtype_member
                }
            }
        }
    } else {
        quote! {}
    };

    Ok(quote! {
        #impl_constructor
        #impl_unsafe_constructor
        #impl_getter
    })
}

struct NewtypeMember {
    member: Member,
    ty: Type,
}

impl<'a> TryFrom<&'a Data> for NewtypeMember {
    type Error = Error;

    fn try_from(value: &'a Data) -> Result<Self, Self::Error> {
        match value {
            Data::Enum(data_enum) => {
                let span = data_enum.enum_token.span;
                Err(Error::new(span, "expected a struct but got an enum"))
            }
            Data::Union(data_union) => {
                let span = data_union.union_token.span;
                Err(Error::new(span, "expected a struct but got a union"))
            }
            Data::Struct(data_struct) => {
                // here there are two cases:
                // 1. the struct has 0 fields; this is an error
                // 2. the struct has 1 or more fields, in which case the last field must be the DST
                //    member. the fact that this final field is an actual DST is *not* enforced
                //    here, and must instead be enforced by the #[repr(transparent)] attribute

                let span = data_struct.struct_token.span;
                let fields = &data_struct.fields;

                match fields.len() {
                    0 => Err(Error::new(span, "expected at least one struct field")),
                    _ => {
                        let field = fields.iter().last().unwrap();
                        let ty = field.ty.clone();
                        let member = field.ident.clone().map(Member::Named).unwrap_or_else(|| {
                            Member::Unnamed(Index {
                                index: (fields.len() as u32) - 1,
                                span: ty.span(),
                            })
                        });

                        Ok(NewtypeMember { member, ty })
                    }
                }
            }
        }
    }
}

// TODO: add the following:
// - mutable safe and unsafe constructors
// - impl Clone for Box<Self>
// - impl TryFrom<&Inner>
// - Deref (and maybe DerefMut?) to inner
// - other derives via the inner type (e.g. Debug, Display)?
//   - in particular, build up the infrastructure to add additional trait derives in the future,
//     since i expect this to be extended in future
// - corresponding owned types (i.e. *Buf types as in PathBuf)

#[derive(Default)]
struct DstNewtypeOpts {
    /// The path to the invariant function.
    invariant: Option<Path>,
    /// The error type `E` of the invariant function if it returns `Result<(), E>`.
    error_type: Option<Type>,
    /// The visibility and name of the safe constructor to be generated.
    constructor: Option<FnDescriptor>,
    /// The visibility and name of the unsafe constructor to be generated.
    unsafe_constructor: Option<FnDescriptor>,
    /// The descriptor of the getter method to be generated.
    getter: Option<FnDescriptor>,
}

impl DstNewtypeOpts {
    fn from_args(args: impl Iterator<Item = Arg>) -> syn::Result<Self> {
        let mut errors = Vec::new();
        let mut opts = DstNewtypeOpts::default();

        macro_rules! try_set {
            ($key:ident = $value:expr, $name:literal, $span:expr) => {
                match opts.$key {
                    Some(_) => errors.push(Error::new(
                        $span,
                        format!("duplicate dizzy attribute `{}`", $name),
                    )),
                    None => {
                        opts.$key = Some($value);
                    }
                }
            };
        }

        for arg in args {
            match arg {
                Arg::Constructor {
                    constructor_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(constructor = descriptor, "constructor", token.span),
                Arg::Error {
                    error_token: token,
                    eq_token: _,
                    ty,
                } => try_set!(error_type = ty, "error", token.span),
                Arg::Getter {
                    getter_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(getter = descriptor, "getter", token.span),
                Arg::Invariant {
                    invariant_token: token,
                    eq_token: _,
                    path,
                } => try_set!(invariant = path, "invariant", token.span),
                Arg::UnsafeConstructor {
                    unsafe_constructor_token: token,
                    eq_token: _,
                    descriptor,
                } => {
                    try_set!(
                        unsafe_constructor = descriptor,
                        "unsafe_constructor",
                        token.span
                    )
                }
            }
        }

        let mut errors = errors.into_iter();
        match errors.next() {
            None => Ok(opts),
            Some(head) => {
                let mut combined = head;

                for error in errors {
                    combined.combine(error);
                }

                Err(combined)
            }
        }
    }
}

/// The `dizzy` attribute arguments on a type deriving `DstNewtype`.
#[allow(dead_code)]
enum Arg {
    /// An argument of the form `constructor = <descriptor>`.
    Constructor {
        constructor_token: keyword::constructor,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `error = <ty>`.
    Error {
        error_token: keyword::error,
        eq_token: Token![=],
        ty: Type,
    },
    /// An argument of the form `getter = <descriptor>`.
    Getter {
        getter_token: keyword::getter,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `invariant = <path>`.
    Invariant {
        invariant_token: keyword::invariant,
        eq_token: Token![=],
        path: Path,
    },
    /// An argument of the form `unsafe_constructor = <descriptor>`.
    UnsafeConstructor {
        unsafe_constructor_token: keyword::unsafe_constructor,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
}

impl Parse for Arg {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(keyword::constructor) {
            Ok(Self::Constructor {
                constructor_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
            })
        } else if lookahead.peek(keyword::error) {
            Ok(Self::Error {
                error_token: input.parse()?,
                eq_token: input.parse()?,
                ty: input.parse()?,
            })
        } else if lookahead.peek(keyword::getter) {
            Ok(Self::Getter {
                getter_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
            })
        } else if lookahead.peek(keyword::invariant) {
            Ok(Self::Invariant {
                invariant_token: input.parse()?,
                eq_token: input.parse()?,
                path: input.parse()?,
            })
        } else if lookahead.peek(keyword::unsafe_constructor) {
            Ok(Self::UnsafeConstructor {
                unsafe_constructor_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
            })
        } else {
            Err(lookahead.error())
        }
    }
}

/// An untyped description of the interface of a generated function.
#[derive(Clone)]
struct FnDescriptor {
    visibility: Visibility,
    constness: Option<Token![const]>,
    ident: Ident,
}

impl Parse for FnDescriptor {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            visibility: input.parse()?,
            constness: input.parse()?,
            ident: input.parse()?,
        })
    }
}

/// Returns `true` iff `input` matches `#[repr(transparent)]`
fn attr_is_repr_transparent(input: &Attribute) -> bool {
    input.path().is_ident("repr") && input.parse_args_with(keyword::transparent::parse).is_ok()
}

// /// Returns `true` iff `T` is [`Sized`].
// const fn is_sized<T: ?Sized>() -> bool {
//     // this trick is roughly what the `impls` crate uses, just specialised for Sized bounds
//
//     trait NotSized {
//         const SIZEDNESS: bool = false;
//     }
//
//     impl<T: ?Sized> NotSized for T {}
//
//     struct Wrapper<T: ?Sized>(core::marker::PhantomData<T>);
//
//     trait IsSized {
//         const SIZEDNESS: bool = true;
//     }
//
//     // implicit T: Sized bound
//     impl<T> IsSized for Wrapper<T> {}
//
//     Wrapper::<T>::SIZEDNESS
// }
