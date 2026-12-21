#![deny(unsafe_code)]

//! Derive macros for mission task types, field types and extractors.
//!
//! Task declarations own their script names, families, placements and field
//! order through attributes. The derives generate lookup metadata, schema
//! tables, typed readers and inventory registrations so parsers and consumers
//! do not maintain parallel name or field lists.

mod attr;
mod extract;
mod field_type;
mod task_type;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Derives field metadata from a unit enum.
///
/// `#[field(name = "...")]` overrides the script spelling and
/// `#[field(width = N)]` overrides the flattened value width; defaults derive
/// from the variant identifier and width one.
#[proc_macro_derive(TaskFieldType, attributes(field))]
pub fn derive_task_field_type(input: TokenStream) -> TokenStream {
    expand(input, field_type::expand)
}

/// Derives task taxonomy metadata from a unit enum.
///
/// Every variant declares `#[task(family = Variant)]`; optional
/// `#[task(name = "...")]` overrides the wire name and
/// `#[task(placement = Variant)]` supplies placement metadata.
#[proc_macro_derive(TaskType, attributes(task))]
pub fn derive_task_type(input: TokenStream) -> TokenStream {
    expand(input, task_type::expand)
}

/// Derives a task field schema, extractor and builder registration.
///
/// The struct attribute `#[task(types = [Variant, ...], store = field,
/// convert = path)]` lists the owned task types, the builder store receiving
/// extracted records and an optional conversion function taking
/// `(TaskType, TaskRecord)`. Each data field declares
/// `#[task(field = "Name", ty = Variant)]` or `#[task(header)]`;
/// `#[task(skip)]` consumes a declared field using width metadata without
/// storing it.
#[proc_macro_derive(TaskExtractor, attributes(task))]
pub fn derive_task_extractor(input: TokenStream) -> TokenStream {
    expand(input, extract::expand)
}

/// Derives a composable task-schema fragment for a nested task record.
#[proc_macro_derive(TaskFragment, attributes(task))]
pub fn derive_task_fragment(input: TokenStream) -> TokenStream {
    expand(input, extract::expand_fragment)
}

/// Parses a derive input and runs its expansion, reporting errors as tokens.
fn expand(
    input: TokenStream,
    expand: fn(DeriveInput) -> syn::Result<proc_macro2::TokenStream>,
) -> TokenStream {
    let parsed = parse_macro_input!(input as DeriveInput);

    match expand(parsed) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_field_type_names_are_rejected() {
        let input: DeriveInput = syn::parse_str(
            "enum Kind { #[field(name = \"Same\")] First, #[field(name = \"Same\")] Second }",
        )
        .expect("parse");
        let error = field_type::expand(input).expect_err("duplicate field type");

        assert!(error.to_string().contains("duplicate field type name"));
    }

    #[test]
    fn duplicate_task_type_names_are_rejected() {
        let input: DeriveInput = syn::parse_str(
            "enum Kind { #[task(family = Other, name = \"Same\")] First, #[task(family = Other, name = \"Same\")] Second }",
        )
        .expect("parse");
        let error = task_type::expand(input).expect_err("duplicate task type");

        assert!(error.to_string().contains("duplicate task type name"));
    }

    #[test]
    fn non_unit_variants_are_rejected() {
        let input: DeriveInput = syn::parse_str("enum Kind { First(u8) }").expect("parse");
        let error = field_type::expand(input).expect_err("non-unit variant");

        assert!(error.to_string().contains("unit variants"));
    }

    #[test]
    fn extractor_requires_one_header_field() {
        let input: DeriveInput = syn::parse_str(
            "#[task(types = [Building], store = buildings)] struct Record { #[task(field = \"Value\")] value: i32 }",
        )
        .expect("parse");
        let error = extract::expand(input).expect_err("missing header");

        assert!(error.to_string().contains("exactly one"));
    }
}
