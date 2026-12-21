//! Shared attribute parsing and metadata emission helpers for the derives.

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Attribute, Data, DeriveInput, Expr, Fields, Ident, LitInt, LitStr, Path, Variant};

/// Returns every attribute with the requested path identifier.
pub(crate) fn matching<'a>(attrs: &'a [Attribute], name: &str) -> Vec<&'a Attribute> {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident(name))
        .collect()
}

/// Parses a string literal value.
pub(crate) fn string_value(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<String> {
    Ok(meta.value()?.parse::<LitStr>()?.value())
}

/// Parses a positive integer literal.
pub(crate) fn positive_int(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<usize> {
    let literal = meta.value()?.parse::<LitInt>()?;
    let value = literal.base10_parse::<usize>()?;

    if value == 0 {
        return Err(syn::Error::new(literal.span(), "value must be positive"));
    }

    Ok(value)
}

/// Parses one identifier value.
pub(crate) fn ident_value(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<Ident> {
    meta.value()?.parse::<Ident>()
}

/// Parses one path expression from an attribute value.
pub(crate) fn path_value(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<Path> {
    meta.value()?.parse::<Path>()
}

/// Parses an array of identifiers from an expression attribute value.
pub(crate) fn ident_list(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<Vec<Ident>> {
    let expression: Expr = meta.value()?.parse()?;
    let Expr::Array(array) = expression else {
        return Err(syn::Error::new(
            expression.span(),
            "expected an array of identifiers",
        ));
    };
    let mut values = Vec::with_capacity(array.elems.len());

    for element in array.elems {
        let Expr::Path(path) = element else {
            return Err(syn::Error::new(element.span(), "expected an identifier"));
        };
        let Some(ident) = path.path.get_ident() else {
            return Err(syn::Error::new(path.span(), "expected an identifier"));
        };

        values.push(ident.clone());
    }

    Ok(values)
}

/// Validated non-generic unit enum name and variants.
pub(crate) struct UnitEnum {
    /// Enum type identifier receiving generated metadata.
    pub(crate) name: Ident,

    /// Unit variants in declaration order.
    pub(crate) variants: Vec<Variant>,
}

/// Borrowed variant identifiers and serialized names for metadata emission.
pub(crate) struct MetadataInputs<'a> {
    /// Variant identifiers in declaration order.
    pub(crate) idents: Vec<&'a Ident>,

    /// Serialized names matching the variant identifiers by index.
    pub(crate) names: Vec<&'a str>,
}

/// Parsed enum name and entries returned by `enum_entries`.
pub(crate) struct EnumEntries<T> {
    /// Enum type identifier receiving generated metadata.
    pub(crate) name: Ident,

    /// Parsed entries in declaration order.
    pub(crate) entries: Vec<T>,
}

/// One variant identifier paired with its serialized wire name.
pub(crate) struct VariantIdentity {
    /// Variant identifier used in generated match arms.
    pub(crate) ident: Ident,

    /// Serialized name checked for duplicates.
    pub(crate) name: String,
}

impl VariantIdentity {
    /// Builds one variant identity from its identifier and serialized wire name.
    pub(crate) fn new(ident: &Ident, name: &str) -> Self {
        Self {
            ident: ident.clone(),
            name: name.to_owned(),
        }
    }
}

impl UnitEnum {
    /// Validates a non-generic unit enum and returns its name and variants.
    pub(crate) fn parse(input: DeriveInput, derive_name: &str) -> syn::Result<Self> {
        let name = input.ident;
        let Data::Enum(data) = input.data else {
            return Err(syn::Error::new(
                name.span(),
                format!("{derive_name} can only be derived for enums"),
            ));
        };

        if !input.generics.params.is_empty() {
            return Err(syn::Error::new(
                input.generics.span(),
                format!("{derive_name} does not support generic enums"),
            ));
        }

        if data.variants.is_empty() {
            return Err(syn::Error::new(
                name.span(),
                format!("{derive_name} needs at least one variant"),
            ));
        }

        for variant in &data.variants {
            if !matches!(variant.fields, Fields::Unit) {
                return Err(syn::Error::new_spanned(
                    &variant.fields,
                    format!("{derive_name} variants must be unit variants"),
                ));
            }
        }

        Ok(Self {
            name,
            variants: data.variants.into_iter().collect(),
        })
    }
}

impl<'a> MetadataInputs<'a> {
    /// Collects borrowed variant identifiers and serialized names for emission.
    pub(crate) fn collect<T>(
        variants: &'a [T],
        ident: fn(&'a T) -> &'a Ident,
        name: fn(&'a T) -> &'a str,
    ) -> Self {
        Self {
            idents: variants.iter().map(ident).collect(),
            names: variants.iter().map(name).collect(),
        }
    }
}

impl<T> EnumEntries<T> {
    /// Parses enum variants, resolves names and rejects duplicate spellings.
    pub(crate) fn parse(
        input: DeriveInput,
        derive_name: &str,
        label: &str,
        parse: fn(Variant) -> syn::Result<T>,
        identity: fn(&T) -> VariantIdentity,
    ) -> syn::Result<Self> {
        let unit = UnitEnum::parse(input, derive_name)?;
        let entries = unit
            .variants
            .into_iter()
            .map(parse)
            .collect::<syn::Result<Vec<_>>>()?;
        let names: Vec<VariantIdentity> = entries.iter().map(identity).collect();

        check_unique(&names, label)?;

        Ok(Self {
            name: unit.name,
            entries,
        })
    }
}

/// Rejects two variants claiming the same serialized name.
fn check_unique(entries: &[VariantIdentity], label: &str) -> syn::Result<()> {
    let mut seen = BTreeSet::new();

    for entry in entries {
        if !seen.insert(entry.name.as_str()) {
            return Err(syn::Error::new_spanned(
                &entry.ident,
                format!("duplicate {label} name {:?}", entry.name),
            ));
        }
    }

    Ok(())
}

/// Emits common enum metadata methods plus derive-specific methods.
pub(crate) fn enum_metadata(
    name: &Ident,
    idents: &[&Ident],
    names: &[&str],
    extra: TokenStream,
) -> TokenStream {
    let constants = constants_tokens(idents, names);
    let as_str = as_str_tokens(idents, names);
    let from_name = from_name_tokens(idents, names);
    let display = display_tokens(name);

    quote! {
        impl #name {
            #constants
            #as_str
            #from_name
            #extra
        }

        #display
    }
}

/// Emits the `ALL` and `NAMES` metadata constants.
fn constants_tokens(idents: &[&Ident], names: &[&str]) -> TokenStream {
    quote! {
        /// Every variant in declaration order.
        pub const ALL: &'static [Self] = &[#(Self::#idents),*];

        /// Serialized names matching [`Self::ALL`] by index.
        pub const NAMES: &'static [&'static str] = &[#(#names),*];
    }
}

/// Emits the serialized name accessor.
fn as_str_tokens(idents: &[&Ident], names: &[&str]) -> TokenStream {
    quote! {
        /// Returns the serialized wire name for this variant.
        pub const fn as_str(self) -> &'static str {
            match self {
                #(Self::#idents => #names,)*
            }
        }
    }
}

/// Emits the serialized name lookup.
fn from_name_tokens(idents: &[&Ident], names: &[&str]) -> TokenStream {
    quote! {
        /// Resolves a serialized wire name; unknown names stay `None`.
        pub fn from_name(name: &str) -> Option<Self> {
            match name {
                #(#names => Some(Self::#idents),)*
                _ => None,
            }
        }
    }
}

/// Emits the display implementation backed by `as_str`.
fn display_tokens(name: &Ident) -> TokenStream {
    quote! {
        impl ::core::fmt::Display for #name {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
    }
}
