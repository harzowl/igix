//! Field-type enum metadata generation.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Ident};

use crate::attr::{self, EnumEntries, MetadataInputs, VariantIdentity};

/// One field-type variant and its script spelling and flattened width.
struct FieldVariant {
    /// Enum variant identifier.
    ident: Ident,

    /// Declared script type spelling.
    name: String,

    /// Number of flattened runtime values consumed.
    width: usize,
}

/// Validates the enum and generates metadata methods.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let parsed = EnumEntries::parse(
        input,
        "TaskFieldType",
        "field type",
        parse_variant,
        |variant| VariantIdentity::new(&variant.ident, &variant.name),
    )?;
    let metadata = MetadataInputs::collect(&parsed.entries, field_ident, field_name);
    let width = width_tokens(&metadata.idents, &parsed.entries);

    Ok(attr::enum_metadata(
        &parsed.name,
        &metadata.idents,
        &metadata.names,
        width,
    ))
}

/// Borrows one variant identifier for metadata emission.
fn field_ident(variant: &FieldVariant) -> &Ident {
    &variant.ident
}

/// Borrows one serialized field name for metadata emission.
fn field_name(variant: &FieldVariant) -> &str {
    variant.name.as_str()
}

/// Parses one annotated enum variant into its metadata.
fn parse_variant(variant: syn::Variant) -> syn::Result<FieldVariant> {
    let mut explicit = None;
    let mut width = 1;

    for attr in attr::matching(&variant.attrs, "field") {
        attr.parse_nested_meta(|meta| parse_field_attr(&meta, &mut explicit, &mut width))?;
    }

    Ok(FieldVariant {
        name: explicit.unwrap_or_else(|| variant.ident.to_string()),
        ident: variant.ident,
        width,
    })
}

/// Reads `name = "..."` and `width = N` overrides from one field attribute.
fn parse_field_attr(
    meta: &syn::meta::ParseNestedMeta<'_>,
    explicit: &mut Option<String>,
    width: &mut usize,
) -> syn::Result<()> {
    if meta.path.is_ident("name") {
        if explicit.is_some() {
            return Err(meta.error("field name is already set"));
        }

        *explicit = Some(attr::string_value(meta)?);
    } else if meta.path.is_ident("width") {
        *width = attr::positive_int(meta)?;
    } else {
        return Err(meta.error("expected name = \"...\" or width = N"));
    }

    Ok(())
}

/// Emits the flattened value width accessor.
fn width_tokens(idents: &[&Ident], variants: &[FieldVariant]) -> TokenStream {
    let widths: Vec<usize> = variants.iter().map(|variant| variant.width).collect();

    quote! {
        /// Returns the flattened runtime value count consumed by one field.
        pub const fn width(self) -> usize {
            match self {
                #(Self::#idents => #widths,)*
            }
        }
    }
}
