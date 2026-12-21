//! Task taxonomy enum metadata generation.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Ident};

use crate::attr;

/// One task-type variant with its script name and metadata.
struct TypeVariant {
    /// Enum variant identifier.
    ident: Ident,

    /// Serialized task type name.
    name: String,

    /// Gameplay family variant.
    family: Ident,

    /// Shared placement variant when this task creates a world placement.
    placement: Option<Ident>,
}

/// Validates the enum and generates taxonomy metadata methods.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let parsed = crate::attr::EnumEntries::parse(
        input,
        "TaskType",
        "task type",
        parse_variant,
        |variant| attr::VariantIdentity::new(&variant.ident, &variant.name),
    )?;
    let metadata = attr::MetadataInputs::collect(
        &parsed.entries,
        |variant| &variant.ident,
        |variant| variant.name.as_str(),
    );
    let family = family_tokens(&metadata.idents, &parsed.entries);
    let placement = placement_tokens(&metadata.idents, &parsed.entries);
    let extra = quote! {
        #family
        #placement
    };

    Ok(attr::enum_metadata(
        &parsed.name,
        &metadata.idents,
        &metadata.names,
        extra,
    ))
}

/// Parses one `#[task(...)]` annotated variant.
fn parse_variant(variant: syn::Variant) -> syn::Result<TypeVariant> {
    let mut name = None;
    let mut family = None;
    let mut placement = None;

    for attr in attr::matching(&variant.attrs, "task") {
        attr.parse_nested_meta(|meta| {
            parse_task_attr(&meta, &mut name, &mut family, &mut placement)
        })?;
    }

    let Some(family) = family else {
        return Err(syn::Error::new_spanned(
            &variant.ident,
            "task type variant needs family = Variant",
        ));
    };

    Ok(TypeVariant {
        name: name.unwrap_or_else(|| variant.ident.to_string()),
        ident: variant.ident,
        family,
        placement,
    })
}

/// Reads `name`, `family` and `placement` from one task attribute entry.
fn parse_task_attr(
    meta: &syn::meta::ParseNestedMeta<'_>,
    name: &mut Option<String>,
    family: &mut Option<Ident>,
    placement: &mut Option<Ident>,
) -> syn::Result<()> {
    if meta.path.is_ident("name") {
        *name = Some(attr::string_value(meta)?);
    } else if meta.path.is_ident("family") {
        *family = Some(attr::ident_value(meta)?);
    } else if meta.path.is_ident("placement") {
        *placement = Some(attr::ident_value(meta)?);
    } else {
        return Err(meta.error("expected name, family or placement"));
    }

    Ok(())
}

/// Emits the task family accessor.
fn family_tokens(idents: &[&Ident], variants: &[TypeVariant]) -> TokenStream {
    let families: Vec<&Ident> = variants.iter().map(|variant| &variant.family).collect();

    quote! {
        /// Returns the gameplay family owned by this task type.
        pub const fn family(self) -> crate::TaskFamily {
            match self {
                #(Self::#idents => crate::TaskFamily::#families,)*
            }
        }
    }
}

/// Emits the shared placement metadata accessor.
fn placement_tokens(idents: &[&Ident], variants: &[TypeVariant]) -> TokenStream {
    let placements: Vec<TokenStream> = variants
        .iter()
        .map(|variant| match &variant.placement {
            Some(placement) => quote!(Some(crate::TaskPlacement::#placement)),
            None => quote!(None),
        })
        .collect();

    quote! {
        /// Returns shared placement metadata when the task creates one.
        pub const fn placement(self) -> Option<crate::TaskPlacement> {
            match self {
                #(Self::#idents => #placements,)*
            }
        }
    }
}
