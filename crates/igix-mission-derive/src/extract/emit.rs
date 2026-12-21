//! Schema, extraction and registration token emission.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Path};

use super::parse::{FieldSpec, TaskConfig};

/// Emits the static field schema implementation.
pub(super) fn emit_schema(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
    if specs.iter().any(|spec| spec.component) {
        emit_composed_schema(name, specs)
    } else {
        emit_flat_schema(name, specs)
    }
}

/// Emits a simple schema implementation without composed fragments.
fn emit_flat_schema(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
    let fields: Vec<TokenStream> = specs
        .iter()
        .filter_map(|spec| {
            let field_name = spec.name.as_deref()?;
            let field_type = spec.field_type.as_ref()?;

            Some(quote! {
                crate::schema::TaskFieldSpec::new(
                    #field_name,
                    crate::FieldType::#field_type,
                )
            })
        })
        .collect();

    quote! {
        impl crate::schema::TaskSchema for #name {
            const FIELDS: &'static [crate::schema::TaskFieldSpec] = &[#(#fields),*];
        }
    }
}

/// Emits a schema implementation that concatenates nested fragment schemas.
fn emit_composed_schema(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
    let length = schema_length(specs);
    let build = schema_build(length, specs);

    quote! {
        impl crate::schema::TaskSchema for #name {
            const FIELDS: &'static [crate::schema::TaskFieldSpec] = {
                #build
                &FIELDS
            };
        }
    }
}

/// Builds the static schema array constructor block.
fn schema_build(length: TokenStream, specs: &[FieldSpec]) -> TokenStream {
    let writes = schema_writes(specs);

    quote! {
        const N: usize = #length;
        const fn build() -> [crate::schema::TaskFieldSpec; N] {
            let mut out = [crate::schema::TaskFieldSpec::EMPTY; N];
            let mut cursor = 0_usize;
            #(#writes)*
            out
        }
        static FIELDS: [crate::schema::TaskFieldSpec; N] = build();
    }
}

/// Computes the total constant field count expression for one schema.
fn schema_length(specs: &[FieldSpec]) -> TokenStream {
    let length_terms: Vec<TokenStream> = specs
        .iter()
        .filter_map(|spec| {
            if spec.component {
                let ty = &spec.ty;

                return Some(quote!(<#ty as crate::schema::TaskSchema>::FIELDS.len()));
            }

            let _ = spec.name.as_deref()?;
            let _ = spec.field_type.as_ref()?;

            Some(quote!(1_usize))
        })
        .collect();

    if length_terms.is_empty() {
        quote!(0_usize)
    } else {
        quote!(#(#length_terms)+*)
    }
}

/// Builds schema array population statements for every field and fragment.
fn schema_writes(specs: &[FieldSpec]) -> Vec<TokenStream> {
    specs
        .iter()
        .filter_map(|spec| {
            if spec.component {
                let ty = &spec.ty;

                return Some(component_write(ty));
            }

            let field_name = spec.name.as_deref()?;
            let field_type = spec.field_type.as_ref()?;

            Some(quote! {
                out[cursor] = crate::schema::TaskFieldSpec::new(
                    #field_name,
                    crate::FieldType::#field_type,
                );
                cursor += 1;
            })
        })
        .collect()
}

/// Builds the loop copying one nested fragment schema into the flat array.
fn component_write(ty: &syn::Type) -> TokenStream {
    quote! {
        let component = <#ty as crate::schema::TaskSchema>::FIELDS;
        let mut index = 0_usize;
        while index < component.len() {
            out[cursor] = component[index];
            cursor += 1;
            index += 1;
        }
    }
}

/// Emits the typed field reader implementation.
pub(super) fn emit_extract(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
    let body = extract_body(specs);

    quote! {
        impl crate::schema::TaskExtract for #name {
            fn extract(
                call: &::igix_qvm::RecordedCall,
                header: crate::TaskHeader,
                task_type: crate::TaskType,
            ) -> Result<Self, crate::MissionError> {
                #body
            }
        }
    }
}

/// Builds the generated extract function body tokens.
fn extract_body(specs: &[FieldSpec]) -> TokenStream {
    let reader = quote! {
        let mut reader = crate::value::FieldReader::new(
            &call.script,
            call.pc,
            task_type.as_str(),
            &call.arguments[3..],
        );
    };

    fragment_body(specs, reader, quote!(&mut reader))
}

/// Builds a fragment extraction body using an already-open reader.
pub(super) fn fragment_body(
    specs: &[FieldSpec],
    reader: TokenStream,
    borrow: TokenStream,
) -> TokenStream {
    let read_steps: Vec<TokenStream> = specs
        .iter()
        .filter_map(|spec| {
            if spec.component {
                Some(component_read_step(spec, &borrow))
            } else {
                spec.name
                    .as_deref()
                    .map(|field_name| read_step(spec, field_name))
            }
        })
        .collect();
    let initializers: Vec<TokenStream> = specs.iter().map(initializer).collect();

    quote! {
        #reader
        #(#read_steps)*
        let record = Self { #(#initializers),* };
        Ok(record)
    }
}

/// Emits one schema field read step.
fn read_step(spec: &FieldSpec, field_name: &str) -> TokenStream {
    let ident = &spec.ident;
    let field_type = spec
        .field_type
        .as_ref()
        .expect("schema fields always carry a field type");

    if spec.skip {
        return quote! {
            reader.skip_typed(#field_name, crate::FieldType::#field_type.width())?;
            let #ident = ();
        };
    }

    let method = spec
        .reader
        .as_ref()
        .expect("non-skipped fields carry a reader method");

    quote! { let #ident = reader.#method(#field_name)?; }
}

/// Emits one composed fragment read step.
fn component_read_step(spec: &FieldSpec, borrow: &TokenStream) -> TokenStream {
    let ident = &spec.ident;
    let ty = &spec.ty;

    quote! {
        let #ident = <#ty as crate::schema::TaskFragment>::extract_fragment(#borrow)?;
    }
}

/// Emits one struct field initializer.
fn initializer(spec: &FieldSpec) -> TokenStream {
    let ident = &spec.ident;

    if spec.component {
        return quote!(#ident);
    }

    if spec.name.is_none() {
        if ident == "header" {
            quote!(#ident)
        } else {
            quote!(#ident: header)
        }
    } else if spec.skip {
        quote!(#ident: ())
    } else {
        quote!(#ident)
    }
}

/// Emits inventory registrations for every task type owned by the struct.
pub(super) fn emit_registrations(name: &Ident, config: &TaskConfig) -> TokenStream {
    let store = &config.store;
    let converted = match &config.convert {
        Some(convert) => quote!(#convert(task_type, task)),
        None => quote!(task),
    };
    let blocks: Vec<TokenStream> = config
        .types
        .iter()
        .map(|variant| registration_block(name, variant, store, &converted))
        .collect();

    quote!(#(#blocks)*)
}

/// Emits one inventory registration and builder storage block.
fn registration_block(
    name: &Ident,
    variant: &Ident,
    store: &Path,
    converted: &TokenStream,
) -> TokenStream {
    let mut store_expr = quote!(builder);

    for segment in &store.segments {
        let ident = &segment.ident;
        store_expr = quote!(#store_expr.#ident);
    }

    quote! {
        const _: () = {
            fn extract_task(
                call: &::igix_qvm::RecordedCall,
                header: crate::TaskHeader,
                task_type: crate::TaskType,
                builder: &mut crate::builder::Builder,
            ) -> Result<(), crate::MissionError> {
                let task = <#name as crate::schema::TaskExtract>::extract(
                    call, header, task_type,
                )?;
                let stored = #converted;
                #store_expr.push(stored);
                Ok(())
            }

            ::inventory::submit! {
                crate::schema::TaskRegistration::new(
                    crate::TaskType::#variant,
                    <#name as crate::schema::TaskSchema>::FIELDS,
                    extract_task,
                )
            }
        };
    }
}
