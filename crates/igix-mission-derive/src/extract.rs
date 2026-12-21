//! Task schema, extractor and registration generation.

use proc_macro2::TokenStream;
use quote::quote;
use syn::DeriveInput;

mod emit;
mod parse;

use emit::{emit_extract, emit_registrations, emit_schema, fragment_body};
use parse::{FieldSpec, ParsedStruct, TaskConfig, validate_headers};

/// Parsed struct name, optional configuration and field specs.
struct ParsedDerive {
    /// Rust struct name.
    name: syn::Ident,

    /// Extractor configuration when deriving a full task struct.
    config: Option<TaskConfig>,

    /// Parsed field specifications.
    specs: Vec<FieldSpec>,
}

/// Parses struct parts, optional config and field specs for one derive.
fn parse_derive(input: DeriveInput, derive: &str) -> syn::Result<ParsedDerive> {
    let parsed = ParsedStruct::parse(input, derive)?;
    let config = match derive {
        "TaskExtractor" => Some(TaskConfig::parse(&parsed.attrs)?),
        _ => None,
    };
    let specs = parsed
        .fields
        .named
        .into_iter()
        .map(FieldSpec::parse)
        .collect::<syn::Result<Vec<_>>>()?;

    Ok(ParsedDerive {
        name: parsed.name,
        config,
        specs,
    })
}

/// Generates schema, extraction and registration implementations.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let parsed = parse_derive(input, "TaskExtractor")?;
    let name = parsed.name;
    let config = parsed
        .config
        .ok_or_else(|| syn::Error::new(name.span(), "TaskExtractor needs configuration"))?;
    let specs = parsed.specs;

    validate_headers(&specs)?;

    let schema = emit_schema(&name, &specs);
    let extract = emit_extract(&name, &specs);
    let registrations = emit_registrations(&name, &config);

    Ok(quote! {
        #schema
        #extract
        #registrations
    })
}

/// Generates schema and fragment extraction for one nested task component.
pub(crate) fn expand_fragment(input: DeriveInput) -> syn::Result<TokenStream> {
    let parsed = parse_derive(input, "TaskFragment")?;
    let name = parsed.name;
    let specs = parsed.specs;

    if specs
        .iter()
        .any(|spec| spec.name.is_none() && !spec.component)
    {
        return Err(syn::Error::new(
            name.span(),
            "TaskFragment cannot declare a header field",
        ));
    }

    let schema = emit_schema(&name, &specs);
    let body = fragment_body(&specs, TokenStream::new(), quote!(reader));
    let extract = quote! {
        impl crate::schema::TaskFragment for #name {
            fn extract_fragment(
                reader: &mut crate::value::FieldReader<'_>,
            ) -> Result<Self, crate::MissionError> {
                #body
            }
        }
    };

    Ok(quote! {
        #schema
        #extract
    })
}
