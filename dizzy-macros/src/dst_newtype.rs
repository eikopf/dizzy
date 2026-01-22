use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Error, Generics, Ident, Index, Member, Path, Token, Type,
    Visibility, WhereClause, WherePredicate, parenthesized,
    parse::{Parse, ParseStream},
    parse_quote,
    punctuated::Punctuated,
    spanned::Spanned,
    token::Paren,
};

mod keyword {
    syn::custom_keyword!(clone_bounds);
    syn::custom_keyword!(constructor);
    syn::custom_keyword!(constructor_mut);
    syn::custom_keyword!(derive);
    syn::custom_keyword!(error);
    syn::custom_keyword!(getter);
    syn::custom_keyword!(invariant);
    syn::custom_keyword!(transparent);
    syn::custom_keyword!(unsafe_constructor);
    syn::custom_keyword!(unsafe_constructor_mut);

    syn::custom_keyword!(CloneBoxed);
    syn::custom_keyword!(Debug);
    syn::custom_keyword!(Deref);
    syn::custom_keyword!(Into);
    syn::custom_keyword!(IntoBoxed);
    syn::custom_keyword!(TryFrom);
}

pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    if !input.attrs.iter().any(attr_is_repr_transparent) {
        return Err(Error::new(
            input.span(),
            "`DstNewtype` requires the subject type to be `#[repr(transparent)]`",
        ));
    }

    let lib = lib_path();
    let ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let member = NewtypeMember::try_from(&input.data)?;
    let NewtypeMember {
        member: newtype_member,
        ty: inner_ty,
    } = member.clone();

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
                #visibility #constness fn #name (input: &#inner_ty) -> #lib::Result<&Self, #error_ty> {
                    match #invariant (input) {
                        #lib::Err(error) => #lib::Err(error),
                        #lib::Ok(()) => #lib::Ok({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { #lib::mem::transmute::<&#inner_ty, &Self>(input) }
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
                #visibility #constness fn #name (input: &#inner_ty) -> #lib::Option<&Self> {
                    match #invariant (input) {
                        false => #lib::None,
                        true => #lib::Some({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { #lib::mem::transmute::<&#inner_ty, &Self>(input) }
                        }),
                    }
                }
            }
        },
        _ => quote! {},
    };

    let impl_constructor_mut = match (opts.constructor_mut.clone(), opts.error_type.clone()) {
        (
            Some(FnDescriptor {
                visibility,
                constness,
                ident: name,
            }),
            Some(error_ty),
        ) => quote! {
            impl #impl_generics #ident #ty_generics #where_clause {
                #visibility #constness fn #name (input: &mut #inner_ty) -> #lib::Result<&mut Self, #error_ty> {
                    match #invariant (input) {
                        #lib::Err(error) => #lib::Err(error),
                        #lib::Ok(()) => #lib::Ok({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut Self>(input) }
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
                #visibility #constness fn #name (input: &mut #inner_ty) -> #lib::Option<&mut Self> {
                    match #invariant (input) {
                        false => #lib::None,
                        true => #lib::Some({
                            // SAFETY: we have enforced repr(transparent) for Self, so this
                            // transmute must be sound.
                            unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut Self>(input) }
                        }),
                    }
                }
            }
        },
        _ => quote! {},
    };

    let impl_unsafe_constructor = match (opts.unsafe_constructor.clone(), opts.error_type.clone()) {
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
                    unsafe { #lib::mem::transmute::<&#inner_ty, &Self>(input) }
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
                    unsafe { #lib::mem::transmute::<&#inner_ty, &Self>(input) }
                }
            }
        },
        _ => quote! {},
    };

    let impl_unsafe_constructor_mut =
        match (opts.unsafe_constructor_mut.clone(), opts.error_type.clone()) {
            (
                Some(FnDescriptor {
                    visibility,
                    constness,
                    ident: name,
                }),
                Some(_),
            ) => quote! {
                impl #impl_generics #ident #ty_generics #where_clause {
                    #visibility #constness unsafe fn #name (input: &mut #inner_ty) -> &mut Self {
                        debug_assert!(#invariant(input).is_ok());
                        // SAFETY: we have enforced repr(transparent) for Self, so this transmute must
                        // be sound.
                        unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut Self>(input) }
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
                    #visibility #constness unsafe fn #name (input: &mut #inner_ty) -> &mut Self {
                        debug_assert!(#invariant(input));
                        // SAFETY: we have enforced repr(transparent) for Self, so this transmute must
                        // be sound.
                        unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut Self>(input) }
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

    let trait_impls = opts
        .traits
        .into_iter()
        .map(|trait_name| {
            trait_name.render_with(
                ident.clone(),
                &input.generics,
                &invariant,
                &member,
                opts.error_type.as_ref(),
                opts.clone_bounds.as_ref(),
            )
        })
        .collect::<Vec<_>>();

    Ok(quote! {
        #impl_constructor
        #impl_constructor_mut
        #impl_unsafe_constructor
        #impl_unsafe_constructor_mut
        #impl_getter
        #(#trait_impls)*
    })
}

#[derive(Clone)]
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
// - corresponding owned types (i.e. *Buf types as in PathBuf)
// - a generalised mechanism for adding bounds to derived traits
// - more derives:
//   - impl AsRef<Inner> for Self            ("AsRef")
//   - impl ToOwned<Item = SelfBuf> for Self ("ToOwned")

#[derive(Default)]
struct DstNewtypeOpts {
    /// The path to the invariant function.
    invariant: Option<Path>,
    /// The error type `E` of the invariant function if it returns `Result<(), E>`.
    error_type: Option<Type>,
    /// The descriptor of the safe constructor to be generated.
    constructor: Option<FnDescriptor>,
    /// The descriptor of the safe mutable constructor to be generated.
    constructor_mut: Option<FnDescriptor>,
    /// The descriptor of the unsafe constructor to be generated.
    unsafe_constructor: Option<FnDescriptor>,
    /// The descriptor of the unsafe mutable constructor to be generated.
    unsafe_constructor_mut: Option<FnDescriptor>,
    /// The descriptor of the getter method to be generated.
    getter: Option<FnDescriptor>,
    /// The trait names to be implemented.
    traits: Vec<TraitName>,
    /// The trait bounds used when implementing `Clone` for `Box<Self>`.
    clone_bounds: Option<Punctuated<WherePredicate, Token![,]>>,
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
                Arg::CloneBounds {
                    clone_bounds_token: token,
                    eq_token: _,
                    bounds,
                } => try_set!(clone_bounds = bounds, "clone_bounds", token.span),
                Arg::Constructor {
                    constructor_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(constructor = descriptor, "constructor", token.span),
                Arg::ConstructorMut {
                    constructor_mut_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(constructor_mut = descriptor, "constructor_mut", token.span),
                // we allow multiple derive arguments to occur, and just collect all the trait
                // names into a single vector
                Arg::Derive { trait_names, .. } => opts.traits.extend(trait_names),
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
                Arg::UnsafeConstructorMut {
                    unsafe_constructor_mut_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(
                    unsafe_constructor_mut = descriptor,
                    "unsafe_constructor_mut",
                    token.span
                ),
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
    /// An argument of the form `clone_bounds = <where-predicate> (, <where-predicate>)*`
    CloneBounds {
        clone_bounds_token: keyword::clone_bounds,
        eq_token: Token![=],
        bounds: Punctuated<WherePredicate, Token![,]>,
    },
    /// An argument of the form `constructor = <descriptor>`.
    Constructor {
        constructor_token: keyword::constructor,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `constructor_mut = <descriptor>`.
    ConstructorMut {
        constructor_mut_token: keyword::constructor_mut,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `derive(<trait-name> (, <trait-name>)*)`
    Derive {
        derive_token: keyword::derive,
        paren_token: Paren,
        trait_names: Punctuated<TraitName, Token![,]>,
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
    /// An argument of the form `unsafe_constructor_mut = <descriptor>`.
    UnsafeConstructorMut {
        unsafe_constructor_mut_token: keyword::unsafe_constructor_mut,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
}

impl Parse for Arg {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(keyword::clone_bounds) {
            Ok(Self::CloneBounds {
                clone_bounds_token: input.parse()?,
                eq_token: input.parse()?,
                bounds: Punctuated::parse_separated_nonempty(input)?,
            })
        } else if lookahead.peek(keyword::constructor) {
            Ok(Self::Constructor {
                constructor_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
            })
        } else if lookahead.peek(keyword::constructor_mut) {
            Ok(Self::ConstructorMut {
                constructor_mut_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
            })
        } else if lookahead.peek(keyword::derive) {
            let content;
            Ok(Self::Derive {
                derive_token: input.parse()?,
                paren_token: parenthesized!(content in input),
                trait_names: content.parse_terminated(TraitName::parse, Token![,])?,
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
        } else if lookahead.peek(keyword::unsafe_constructor_mut) {
            Ok(Self::UnsafeConstructorMut {
                unsafe_constructor_mut_token: input.parse()?,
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

/// The name of a trait that can be automatically implemented for a newtype.
#[allow(dead_code)]
enum TraitName {
    /// Implements [`Clone`] for `Box<Self>` via `Box<Inner>`.
    CloneBoxed(keyword::CloneBoxed),
    /// Implements [`Debug`] for `Self` via `Inner`.
    Debug(keyword::Debug),
    /// Implements [`Deref`](std::ops::Deref) for `Self` with `Item = Inner`.
    Deref(keyword::Deref),
    /// Implements [`From<&Self>`] for `Inner`.
    Into(keyword::Into),
    /// Implements [`From<&Self>`] for `Box<Self>`.
    IntoBoxed(keyword::IntoBoxed),
    /// Implements [`TryFrom<&Inner>`] for `&Self`.
    TryFrom(keyword::TryFrom),
}

impl Parse for TraitName {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(keyword::CloneBoxed) {
            Ok(Self::CloneBoxed(input.parse()?))
        } else if lookahead.peek(keyword::Debug) {
            Ok(Self::Debug(input.parse()?))
        } else if lookahead.peek(keyword::Deref) {
            Ok(Self::Deref(input.parse()?))
        } else if lookahead.peek(keyword::Into) {
            Ok(Self::Into(input.parse()?))
        } else if lookahead.peek(keyword::IntoBoxed) {
            Ok(Self::IntoBoxed(input.parse()?))
        } else if lookahead.peek(keyword::TryFrom) {
            Ok(Self::TryFrom(input.parse()?))
        } else {
            Err(lookahead.error())
        }
    }
}

impl TraitName {
    fn render_with(
        &self,
        def_name: Ident,
        generics: &Generics,
        invariant: &Path,
        member: &NewtypeMember,
        error_ty: Option<&Type>,
        clone_bounds: Option<&Punctuated<WherePredicate, Token![,]>>,
    ) -> TokenStream {
        let lib = lib_path();
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let NewtypeMember {
            member: newtype_member,
            ty: inner_ty,
        } = member;

        // construct where clause from existing where clause and additional bounds
        let where_clause_with_clone_bounds = match (where_clause, clone_bounds) {
            (Some(clause), Some(bounds)) => {
                let mut clause = clause.clone();
                clause.predicates.extend(bounds.clone());
                Some(clause)
            }
            (None, Some(predicates)) => Some(WhereClause {
                where_token: parse_quote!(where),
                predicates: predicates.clone(),
            }),
            (Some(clause), None) => Some(clause.clone()),
            (None, None) => None,
        };

        match self {
            TraitName::CloneBoxed(_) => {
                quote! {
                    impl #impl_generics #lib::clone::Clone for #lib::Box<#def_name #ty_generics> #where_clause_with_clone_bounds {
                        #[inline(always)]
                        fn clone(&self) -> Self {
                            let cloned = <#lib::Box<#inner_ty> as #lib::convert::From<&#inner_ty>>::from(&self.#newtype_member);

                            // SAFETY: this is sound because the inner type and newtype have the same
                            // layout, and the raw pointer obtained from a Box satisfies all the
                            // preconditions of Box::from_raw
                            unsafe {
                                let ptr = #lib::Box::into_raw(cloned);
                                #lib::Box::from_raw(ptr as *mut #def_name #ty_generics)
                            }
                        }
                    }
                }
            }
            TraitName::Debug(_) => quote! {
                impl #impl_generics #lib::fmt::Debug for #def_name #ty_generics #where_clause {
                    #[inline(always)]
                    fn fmt(&self, f: &mut #lib::fmt::Formatter<'_>) -> #lib::Result<(), #lib::fmt::Error> {
                        <#inner_ty as #lib::fmt::Debug>::fmt(&self.#newtype_member, f)
                    }
                }
            },
            TraitName::Deref(_) => quote! {
                impl #impl_generics #lib::ops::Deref for #def_name #ty_generics #where_clause {
                    type Target = #inner_ty;

                    #[inline(always)]
                    fn deref(&self) -> &Self::Target {
                        &self.#newtype_member
                    }
                }
            },
            TraitName::Into(_) => quote! {
                impl #impl_generics #lib::convert::From<&#def_name #ty_generics> for &#inner_ty #where_clause {
                    #[inline(always)]
                    fn from(value: &#def_name #ty_generics) -> Self {
                        &self.#newtype_member
                    }
                }
            },
            TraitName::IntoBoxed(_) => quote! {
                impl #impl_generics #lib::convert::From<&#def_name #ty_generics> for #lib::Box<#def_name #ty_generics>
                    #where_clause_with_clone_bounds {
                    #[inline(always)]
                    fn from(value: &#def_name #ty_generics) -> Self {
                        let cloned = <#lib::Box::<#inner_ty> as #lib::convert::From<&#inner_ty>>::from(&value.#newtype_member);

                        // SAFETY: this is sound because the inner type and newtype have the same
                        // layout, and the raw pointer obtained from a Box satisfies all the
                        // preconditions of Box::from_raw
                        unsafe {
                            let ptr = #lib::Box::into_raw(cloned);
                            #lib::Box::from_raw(ptr as *mut #def_name #ty_generics)
                        }
                    }
                }
            },
            TraitName::TryFrom(_) => {
                let conversion_error_ty = match error_ty {
                    Some(ty) => ty,
                    None => &parse_quote! { () },
                };

                let try_from_body = match error_ty {
                    Some(_) => quote! {
                        match #invariant(value) {
                            #lib::Ok(()) => #lib::Ok({
                                // SAFETY: the invariant holds and this type is a repr(transparent)
                                // wrapper of the inner type
                                unsafe { #lib::mem::transmute::<&#inner_ty, Self>(value) }
                            }),
                            #lib::Err(error) => #lib::Err(error),
                        }
                    },
                    None => quote! {
                        match #invariant(value) {
                            true => #lib::Ok({
                                // SAFETY: the invariant holds and this type is a repr(transparent)
                                // wrapper of the inner type
                                unsafe { #lib::mem::transmute::<&#inner_ty, Self>(value) }
                            }),
                            false => #lib::Err(()),
                        }
                    },
                };

                quote! {
                    impl #impl_generics #lib::convert::TryFrom<&#inner_ty> for &#def_name #ty_generics #where_clause {
                        type Error = #conversion_error_ty;

                        #[inline(always)]
                        fn try_from(value: &#inner_ty) -> #lib::Result<Self, Self::Error> {
                            #try_from_body
                        }
                    }
                }
            }
        }
    }
}

/// Returns the path to the `lib` facade module.
fn lib_path() -> Path {
    parse_quote! { ::dizzy::lib }
}

/// Returns `true` iff `input` matches `#[repr(transparent)]`
fn attr_is_repr_transparent(input: &Attribute) -> bool {
    input.path().is_ident("repr") && input.parse_args_with(keyword::transparent::parse).is_ok()
}
