use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Error, GenericArgument, Generics, Ident, Index, Member, Path,
    PathArguments, ReturnType, Token, Type, TypeTuple, Visibility, WhereClause, WherePredicate,
    parenthesized,
    parse::{Parse, ParseStream},
    parse_quote,
    punctuated::Punctuated,
    spanned::Spanned,
    token::Paren,
};

mod keyword {
    syn::custom_keyword!(constructor);
    syn::custom_keyword!(constructor_mut);
    syn::custom_keyword!(derive);
    syn::custom_keyword!(error);
    syn::custom_keyword!(getter);
    syn::custom_keyword!(invariant);
    syn::custom_keyword!(owned);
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
    let generics = &input.generics;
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

    // CONSTRUCTORS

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

    // GETTER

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

    // TRAIT IMPLS

    // we don't deduplicate trait names here, and instead rely on the compiler to report duplicate
    // trait implementations explicitly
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
            )
        })
        .collect::<Vec<_>>();

    // OWNED TYPE
    let owned_type = match opts.owned.clone() {
        Some(NewtypeDescriptor {
            visibility,
            ident: name,
            paren_token: _,
            inner: owned_inner_ty,
        }) => {
            let owned_newtype_member: Ident = parse_quote! { __dizzy_owned_inner };
            let doc_string = format!("An owned [`{}`]", ident);

            let phantom_ty_param = make_phantom_type(generics);

            let where_clause_from = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #owned_inner_ty: for<'__dizzy> #lib::convert::From<&'__dizzy #inner_ty> },
            );

            let where_clause_deref = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #owned_inner_ty: #lib::ops::Deref<Target = #inner_ty> },
            );

            let where_clause_deref_mut = concat_predicate(
                Some(where_clause_deref.clone()),
                parse_quote! { #owned_inner_ty: #lib::ops::DerefMut },
            );

            let where_clause_as_ref = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #owned_inner_ty: #lib::convert::AsRef<#inner_ty> },
            );

            let where_clause_as_mut = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #owned_inner_ty: #lib::convert::AsMut<#inner_ty> },
            );

            let where_clause_borrow = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #owned_inner_ty: #lib::convert::Borrow<#inner_ty> },
            );

            let where_clause_to_owned = concat_predicate(
                where_clause.cloned(),
                parse_quote! { #inner_ty: #lib::ToOwned<Owned = #owned_inner_ty> },
            );

            // we don't implement From<&Owned> for &Newtype or From<&mut Owned> for &mut Newtype
            // here because both Vec and String don't implement these traits; instead they rely on
            // the Deref, DerefMut, AsRef, and AsMut traits for the same functionality

            // TODO: implement traits:
            // - From<&'a Owned> for Cow<'a, Newtype>
            // - AsRef<Newtype> for Owned
            // - AsMut<Newtype> for Owned

            quote! {
                #[doc = #doc_string]
                #visibility struct #name #generics {
                    __data: #lib::marker::PhantomData<#phantom_ty_param>,
                    #owned_newtype_member: #owned_inner_ty,
                }

                impl #impl_generics #lib::convert::From<& #ident #ty_generics> for #name #ty_generics #where_clause_from {
                    fn from(value: & #ident #ty_generics) -> Self {
                        let inner = <#owned_inner_ty as #lib::convert::From<& #inner_ty>>::from(&value.#newtype_member);
                        Self { __data: #lib::marker::PhantomData, #owned_newtype_member: inner }
                    }
                }

                impl #impl_generics #lib::convert::From<&mut #ident #ty_generics> for #name #ty_generics #where_clause_from {
                    fn from(value: &mut #ident #ty_generics) -> Self {
                        let inner = <#owned_inner_ty as #lib::convert::From<& #inner_ty>>::from(&value.#newtype_member);
                        Self { __data: #lib::marker::PhantomData, #owned_newtype_member: inner }
                    }
                }

                impl #impl_generics #lib::ops::Deref for #name #ty_generics #where_clause_deref {
                    type Target = #ident #ty_generics;

                    #[inline(always)]
                    fn deref(&self) -> &Self::Target {
                        let inner_ref: &#inner_ty = <#owned_inner_ty as #lib::ops::Deref>::deref(&self.#owned_newtype_member);
                        // SAFETY: transmuting from &Inner to &Newtype is known to be sound, as
                        // enforced by the #[repr(transparent)] requirement
                        unsafe { #lib::mem::transmute::<&#inner_ty, &#ident #ty_generics>(inner_ref) }
                    }
                }

                impl #impl_generics #lib::ops::DerefMut for #name #ty_generics #where_clause_deref_mut {
                    #[inline(always)]
                    fn deref_mut(&mut self) -> &mut Self::Target {
                        let inner_mut: &mut #inner_ty = <#owned_inner_ty as #lib::ops::DerefMut>::deref_mut(&mut self.#owned_newtype_member);
                        // SAFETY: transmuting from &mut Inner to &mut Newtype is known to be sound, as
                        // enforced by the #[repr(transparent)] requirement
                        unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut #ident #ty_generics>(inner_mut) }
                    }
                }

                impl #impl_generics #lib::convert::AsRef<#ident #ty_generics> for #name #ty_generics #where_clause_as_ref {
                    #[inline(always)]
                    fn as_ref(&self) -> &#ident #ty_generics {
                        let inner_ref = <#owned_inner_ty as #lib::convert::AsRef<#inner_ty>>::as_ref(&self.#owned_newtype_member);
                        // SAFETY: transmuting from &Inner to &Newtype is known to be sound, as
                        // enforced by the #[repr(transparent)] requirement
                        unsafe { #lib::mem::transmute::<&#inner_ty, &#ident #ty_generics>(inner_ref) }
                    }
                }

                impl #impl_generics #lib::convert::AsMut<#ident #ty_generics> for #name #ty_generics #where_clause_as_mut {
                    #[inline(always)]
                    fn as_mut(&mut self) -> &mut #ident #ty_generics {
                        let inner_mut = <#owned_inner_ty as #lib::convert::AsMut<#inner_ty>>::as_mut(&mut self.#owned_newtype_member);
                        // SAFETY: transmuting from &mut Inner to &mut Newtype is known to be sound, as
                        // enforced by the #[repr(transparent)] requirement
                        unsafe { #lib::mem::transmute::<&mut #inner_ty, &mut #ident #ty_generics>(inner_mut) }
                    }
                }

                impl #impl_generics #lib::borrow::Borrow<#ident #ty_generics> for #name #ty_generics #where_clause_borrow {
                    #[inline(always)]
                    fn borrow(&self) -> &#ident #ty_generics {
                        let borrowed = <#owned_inner_ty as #lib::borrow::Borrow<#inner_ty>>::borrow(&self.#owned_newtype_member);
                        // SAFETY: this is a transmute from &Inner to &Newtype, which be sound given
                        // the enforced #[repr(transparent)] attribute on DST newtypes
                        unsafe { #lib::mem::transmute::<&#inner_ty, &#ident #ty_generics>(borrowed) }
                    }
                }

                impl #impl_generics #lib::ToOwned for #ident #ty_generics #where_clause_to_owned {
                    type Owned = #name #ty_generics;

                    #[inline(always)]
                    fn to_owned(&self) -> Self::Owned {
                        let owned = <#inner_ty as #lib::ToOwned>::to_owned(&self.#newtype_member);
                        #name { __data: #lib::marker::PhantomData, #owned_newtype_member: owned }
                    }
                }
            }
        }
        None => quote! {},
    };

    // RESULT

    Ok(quote! {
        #impl_constructor
        #impl_constructor_mut
        #impl_unsafe_constructor
        #impl_unsafe_constructor_mut
        #impl_getter
        #(#trait_impls)*
        #owned_type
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
// - refactor comments and docs to replace all usages of "Self" with a more descriptive term
// - provide a way for the user to add documentation for the generated methods and types
//   - this could probably be wrapped up in a way that allows the user to pass arbitrary
//     attributes, since doc comments are just syntax sugar for attributes
// - add #[inline] and #[inline(always)] attributes to all appropriate generated methods
// - generate trait impls for the owned type based on whether or not the DST implements those
//   traits (e.g. impl Debug for SelfBuf if impl Debug for Self)
// - more derives:
//   - impl TryFrom<&mut Inner> for &mut Self ("TryFromMut")
//   - impl AsRef<Inner> for Self             ("AsRef")
// - cull trait bounds if they aren't necessary? e.g. if the inner type is str, additional bounds
//   for the derives are unnecessary. maybe do a check to see if the inner type has any generic
//   parameters, and if not then skip codegen for the necessary bounds?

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
    /// The descriptor of the owned type to be generated.
    owned: Option<NewtypeDescriptor>,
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
                Arg::Owned {
                    owned_token: token,
                    eq_token: _,
                    descriptor,
                } => try_set!(owned = descriptor, "owned", token.span),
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
    /// An argument of the form `constructor = <fn-descriptor>`.
    Constructor {
        constructor_token: keyword::constructor,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `constructor_mut = <fn-descriptor>`.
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
    /// An argument of the form `getter = <fn-descriptor>`.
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
    /// An argument of the form `owned = <type-descriptor>`
    Owned {
        owned_token: keyword::owned,
        eq_token: Token![=],
        descriptor: NewtypeDescriptor,
    },
    /// An argument of the form `unsafe_constructor = <fn-descriptor>`.
    UnsafeConstructor {
        unsafe_constructor_token: keyword::unsafe_constructor,
        eq_token: Token![=],
        descriptor: FnDescriptor,
    },
    /// An argument of the form `unsafe_constructor_mut = <fn-descriptor>`.
    UnsafeConstructorMut {
        unsafe_constructor_mut_token: keyword::unsafe_constructor_mut,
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
        } else if lookahead.peek(keyword::owned) {
            Ok(Self::Owned {
                owned_token: input.parse()?,
                eq_token: input.parse()?,
                descriptor: input.parse()?,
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

/// A description of the interface of a generated newtype without reference to generic parameters.
#[derive(Clone)]
#[allow(dead_code)]
struct NewtypeDescriptor {
    visibility: Visibility,
    ident: Ident,
    paren_token: Paren,
    inner: Type,
}

impl Parse for NewtypeDescriptor {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        Ok(Self {
            visibility: input.parse()?,
            ident: input.parse()?,
            paren_token: parenthesized!(content in input),
            inner: content.parse()?,
        })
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
    /// Implements [`From<&Self>`] and [`From<&mut Self>`] for `Box<Self>`.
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
    ) -> TokenStream {
        let lib = lib_path();
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let NewtypeMember {
            member: newtype_member,
            ty: inner_ty,
        } = member;

        match self {
            TraitName::CloneBoxed(_) => {
                let where_clause = concat_predicate(
                    where_clause.cloned(),
                    parse_quote! { #lib::Box<#inner_ty>: for<'z> #lib::convert::From<&'z #inner_ty> },
                );

                quote! {
                    impl #impl_generics #lib::clone::Clone for #lib::Box<#def_name #ty_generics> #where_clause {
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
            TraitName::Debug(_) => {
                let where_clause = concat_predicate(
                    where_clause.cloned(),
                    parse_quote! { #inner_ty: #lib::fmt::Debug },
                );

                quote! {
                    impl #impl_generics #lib::fmt::Debug for #def_name #ty_generics #where_clause {
                        #[inline(always)]
                        fn fmt(&self, f: &mut #lib::fmt::Formatter<'_>) -> #lib::Result<(), #lib::fmt::Error> {
                            <#inner_ty as #lib::fmt::Debug>::fmt(&self.#newtype_member, f)
                        }
                    }
                }
            }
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
                        &value.#newtype_member
                    }
                }
            },
            TraitName::IntoBoxed(_) => {
                let where_clause = concat_predicate(
                    where_clause.cloned(),
                    parse_quote! { #lib::Box<#inner_ty>: for<'z> #lib::convert::From<&'z #inner_ty> },
                );

                quote! {
                    impl #impl_generics #lib::convert::From<&#def_name #ty_generics> for #lib::Box<#def_name #ty_generics> #where_clause {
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

                    impl #impl_generics #lib::convert::From<&mut #def_name #ty_generics> for #lib::Box<#def_name #ty_generics> #where_clause {
                        #[inline(always)]
                        fn from(value: &mut #def_name #ty_generics) -> Self {
                            let shared_ref: &#def_name #ty_generics = value;
                            Self::from(shared_ref)
                        }
                    }
                }
            }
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

/// Returns `true` if the given type might be generic with respect to the given [`Generics`]. This
/// is used to decide whether it is sound to elide certain bounds on generated trait
/// implementations.
#[allow(dead_code)]
fn type_may_be_generic(ty: &Type, generics: &Generics) -> bool {
    match ty {
        Type::Path(ty) => match ty.path.get_ident() {
            Some(ident) => generics.type_params().any(|param| &param.ident == ident),
            None => match ty.path.segments.iter().last() {
                None => true,
                Some(segment) => match &segment.arguments {
                    PathArguments::None => false,
                    PathArguments::AngleBracketed(args) => args.args.iter().any(|arg| match arg {
                        GenericArgument::Type(ty) => type_may_be_generic(ty, generics),
                        _ => false,
                    }),
                    PathArguments::Parenthesized(args) => {
                        let ret_ty_is_generic = match &args.output {
                            ReturnType::Default => false,
                            ReturnType::Type(_, ty) => type_may_be_generic(ty, generics),
                        };

                        ret_ty_is_generic
                            || args
                                .inputs
                                .iter()
                                .any(|ty| type_may_be_generic(ty, generics))
                    }
                },
            },
        },
        Type::Array(ty) => type_may_be_generic(&ty.elem, generics),
        Type::BareFn(ty) => {
            let ret_ty_is_generic = match &ty.output {
                ReturnType::Default => false,
                ReturnType::Type(_, ty) => type_may_be_generic(ty, generics),
            };

            ret_ty_is_generic
                || ty
                    .inputs
                    .iter()
                    .any(|arg| type_may_be_generic(&arg.ty, generics))
        }
        Type::Group(ty) => type_may_be_generic(&ty.elem, generics),
        Type::Never(_) => false,
        Type::Paren(ty) => type_may_be_generic(&ty.elem, generics),
        Type::Ptr(ty) => type_may_be_generic(&ty.elem, generics),
        Type::Reference(ty) => type_may_be_generic(&ty.elem, generics),
        Type::Slice(ty) => type_may_be_generic(&ty.elem, generics),
        Type::TraitObject(_) => false,
        Type::Tuple(ty) => ty.elems.iter().any(|ty| type_may_be_generic(ty, generics)),
        Type::ImplTrait(_) | Type::Infer(_) | Type::Macro(_) | Type::Verbatim(_) => true,
        _ => unimplemented!(),
    }
}

/// Converts a list of generic parameters into a single type that can be used as the parameter type
/// for [`PhantomData`](std::marker::PhantomData).
fn make_phantom_type(generics: &Generics) -> Type {
    let mut tuple: TypeTuple = parse_quote! { () };

    // every type parameter is encoded as its identifier and appended
    for type_param in generics.type_params() {
        let ident = &type_param.ident;
        tuple.elems.push(Type::Path(parse_quote! { #ident }));
    }

    // every const parameter is encoded as the array `[(); {param}]` and appended
    for const_param in generics.const_params() {
        let ident = &const_param.ident;
        tuple.elems.push(parse_quote! { [(); #ident] });
    }

    // each lifetime parameter is encoded as a reference `&{lifetime} ()` and appended
    for lifetime_param in generics.lifetimes() {
        let lifetime = &lifetime_param.lifetime;
        tuple.elems.push(parse_quote! { &#lifetime () });
    }

    Type::Tuple(tuple)
}

/// Appends the given predicate to the given clause if any, otherwise constructs a new clause with
/// the given predicate.
fn concat_predicate(clause: Option<WhereClause>, predicate: WherePredicate) -> WhereClause {
    match clause {
        Some(mut clause) => {
            clause.predicates.push(predicate);
            clause
        }
        None => WhereClause {
            where_token: Default::default(),
            predicates: Punctuated::from_iter(std::iter::once(predicate)),
        },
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
