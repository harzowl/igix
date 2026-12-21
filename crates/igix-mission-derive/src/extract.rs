//! Task schema, extractor and registration generation.

use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Field, Fields, Ident, Path, Type};

use crate::attr;

/// Parsed struct-level task declaration attributes.
struct TaskConfig {
    /// Task type variants owned by this schema.
    types: Vec<Ident>,

    /// Builder storage field receiving extracted records.
    store: Ident,

    /// Optional conversion applied before storage.
    convert: Option<Path>,
}

/// One struct field mapped to a declaration header or schema field.
struct FieldSpec {
    /// Rust field identifier.
    ident: Ident,

    /// Declared script field name when not the header.
    name: Option<String>,

    /// Field-type variant for schema fields.
    field_type: Option<Ident>,

    /// FieldReader method used for this field when not skipped.
    reader: Option<Ident>,

    /// Whether extraction consumes and discards the field.
    skip: bool,
}

/// Generates schema, extraction and registration implementations.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return Err(syn::Error::new(
            name.span(),
            "TaskExtractor can only be derived for structs",
        ));
    };
    let Fields::Named(fields) = data.fields else {
        return Err(syn::Error::new(
            name.span(),
            "TaskExtractor requires named fields",
        ));
    };

    let config = parse_config(&input.attrs)?;
    let specs = fields
        .named
        .into_iter()
        .map(parse_field)
        .collect::<syn::Result<Vec<_>>>()?;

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

/// Parses struct-level `#[task(...)]` attributes.
fn parse_config(attrs: &[syn::Attribute]) -> syn::Result<TaskConfig> {
    let mut types = None;
    let mut store = None;
    let mut convert = None;

    for attr in attr::matching(attrs, "task") {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("types") {
                types = Some(attr::ident_list(&meta)?);
            } else if meta.path.is_ident("store") {
                store = Some(attr::ident_value(&meta)?);
            } else if meta.path.is_ident("convert") {
                convert = Some(attr::path_value(&meta)?);
            } else {
                return Err(meta.error("expected types, store or convert"));
            }

            Ok(())
        })?;
    }

    let types = types.ok_or_else(|| {
        syn::Error::new(
            proc_macro2::Span::call_site(),
            "TaskExtractor needs types = [TaskTypeVariant, ...]",
        )
    })?;
    let store = store.ok_or_else(|| {
        syn::Error::new(
            proc_macro2::Span::call_site(),
            "TaskExtractor needs store = builder_field",
        )
    })?;

    if types.is_empty() {
        return Err(syn::Error::new(
            store.span(),
            "TaskExtractor needs at least one task type",
        ));
    }

    Ok(TaskConfig {
        types,
        store,
        convert,
    })
}

/// Parses one field's `#[task(...)]` mapping.
fn parse_field(field: Field) -> syn::Result<FieldSpec> {
    let ident = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(&field, "field needs a name"))?;
    let mut header = false;
    let mut name = None;
    let mut field_type = None;
    let mut skip = false;

    for attr in attr::matching(&field.attrs, "task") {
        attr.parse_nested_meta(|meta| {
            parse_field_attr(&meta, &mut header, &mut name, &mut field_type, &mut skip)
        })?;
    }

    if header {
        return header_spec(ident, name, field_type, skip);
    }

    let name =
        name.ok_or_else(|| syn::Error::new(ident.span(), "data field needs field = \"Name\""))?;
    let field_type = resolve_type(&ident, field_type, &field.ty)?;
    let reader = if skip {
        None
    } else {
        Some(reader_method(&ident, &field.ty)?)
    };

    Ok(FieldSpec {
        ident,
        name: Some(name),
        field_type: Some(field_type),
        reader,
        skip,
    })
}

/// Parses one field-level `#[task(...)]` key.
fn parse_field_attr(
    meta: &syn::meta::ParseNestedMeta<'_>,
    header: &mut bool,
    name: &mut Option<String>,
    field_type: &mut Option<Ident>,
    skip: &mut bool,
) -> syn::Result<()> {
    if meta.path.is_ident("header") {
        *header = true;
    } else if meta.path.is_ident("field") {
        *name = Some(attr::string_value(meta)?);
    } else if meta.path.is_ident("ty") {
        *field_type = Some(attr::ident_value(meta)?);
    } else if meta.path.is_ident("skip") {
        *skip = true;
    } else {
        return Err(meta.error("expected header, field, ty or skip"));
    }

    Ok(())
}

/// Builds the extracted header field specification.
fn header_spec(
    ident: Ident,
    name: Option<String>,
    field_type: Option<Ident>,
    skip: bool,
) -> syn::Result<FieldSpec> {
    if name.is_some() || field_type.is_some() || skip {
        return Err(syn::Error::new(
            ident.span(),
            "header fields cannot declare field metadata",
        ));
    }

    Ok(FieldSpec {
        ident,
        name: None,
        field_type: None,
        reader: None,
        skip: false,
    })
}

/// Resolves a field-type variant from an annotation or Rust field type.
fn resolve_type(ident: &Ident, explicit: Option<Ident>, ty: &Type) -> syn::Result<Ident> {
    if let Some(explicit) = explicit {
        return Ok(explicit);
    }

    let inferred = type_name(ty).ok_or_else(|| {
        syn::Error::new(
            ty.span(),
            "unsupported field type; add ty = FieldTypeVariant",
        )
    })?;
    let variant = match inferred.as_str() {
        "ObjectPosition" => "ObjectPos",
        "ColorRgb" => "Rgb",
        "OrientationAngles" => "Real32x9",
        "i32" => "Int32",
        "bool" => "Bool8",
        "f32" => "Real32",
        _ => {
            return Err(syn::Error::new(
                ty.span(),
                "ambiguous field type; add ty = FieldTypeVariant",
            ));
        }
    };

    Ok(Ident::new(variant, ident.span()))
}

/// Resolves the FieldReader method matching one Rust field type.
fn reader_method(ident: &Ident, ty: &Type) -> syn::Result<Ident> {
    let inferred = type_name(ty)
        .ok_or_else(|| syn::Error::new(ty.span(), "unsupported field type for generated reader"))?;
    let method = match inferred.as_str() {
        "ObjectPosition" => "position",
        "ColorRgb" => "color",
        "OrientationAngles" => "orientation",
        "String" => "string",
        "i32" => "int",
        "bool" => "bool",
        "f32" => "float",
        other => {
            return Err(syn::Error::new(
                ty.span(),
                format!("unsupported generated reader for {other}"),
            ));
        }
    };

    Ok(Ident::new(method, ident.span()))
}

/// Returns the final path segment of a named Rust type.
fn type_name(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else {
        return None;
    };

    path.path
        .segments
        .last()
        .map(|segment| segment.ident.to_string())
}

/// Ensures the struct declares exactly one header field.
fn validate_headers(specs: &[FieldSpec]) -> syn::Result<()> {
    let count = specs.iter().filter(|spec| spec.name.is_none()).count();

    if count != 1 {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "TaskExtractor needs exactly one #[task(header)] field",
        ));
    }

    Ok(())
}

/// Emits the static field schema implementation.
fn emit_schema(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
    let fields: Vec<TokenStream> = specs
        .iter()
        .filter_map(|spec| {
            let field_name = spec.name.as_deref()?;
            let field_type = spec.field_type.as_ref()?;

            Some(quote! {
                crate::schema::TaskFieldSpec {
                    name: #field_name,
                    field_type: crate::FieldType::#field_type,
                }
            })
        })
        .collect();

    quote! {
        impl crate::schema::TaskSchema for #name {
            const FIELDS: &'static [crate::schema::TaskFieldSpec] = &[#(#fields),*];
        }
    }
}

/// Emits the typed field reader implementation.
fn emit_extract(name: &Ident, specs: &[FieldSpec]) -> TokenStream {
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
    let read_steps: Vec<TokenStream> = specs
        .iter()
        .filter_map(|spec| spec.name.as_deref().map(|field_name| (spec, field_name)))
        .map(|(spec, field_name)| read_step(spec, field_name))
        .collect();
    let initializers: Vec<TokenStream> = specs.iter().map(initializer).collect();

    quote! {
        let mut reader = crate::value::FieldReader::new(
            &call.script,
            call.pc,
            task_type.as_str(),
            &call.arguments[3..],
        );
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

/// Emits one struct field initializer.
fn initializer(spec: &FieldSpec) -> TokenStream {
    let ident = &spec.ident;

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
fn emit_registrations(name: &Ident, config: &TaskConfig) -> TokenStream {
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
    store: &Ident,
    converted: &TokenStream,
) -> TokenStream {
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
                builder.#store.push(stored);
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
