//! Attribute and field parsing for task extractor derives.

use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Field, Fields, Ident, Path, Type};

use crate::attr;

/// Parsed struct-level task declaration attributes.
pub(super) struct TaskConfig {
    /// Task type variants owned by this schema.
    pub(super) types: Vec<Ident>,

    /// Builder storage field path receiving extracted records.
    pub(super) store: Path,

    /// Optional conversion applied before storage.
    pub(super) convert: Option<Path>,
}

/// One struct field mapped to a declaration header or schema field.
pub(super) struct FieldSpec {
    /// Rust field identifier.
    pub(super) ident: Ident,

    /// Declared script field name when not the header.
    pub(super) name: Option<String>,

    /// Field-type variant for schema fields.
    pub(super) field_type: Option<Ident>,

    /// FieldReader method used for this field when not skipped.
    pub(super) reader: Option<Ident>,

    /// Whether extraction consumes and discards the field.
    pub(super) skip: bool,

    /// Whether this field is a composed fragment read through `TaskFragment`.
    pub(super) component: bool,

    /// Rust field type used when reading a component fragment.
    pub(super) ty: Type,
}

/// Parsed name, attributes and named fields of a derived struct.
pub(super) struct ParsedStruct {
    /// Rust struct name.
    pub(super) name: Ident,

    /// Struct-level attributes.
    pub(super) attrs: Vec<syn::Attribute>,

    /// Named data fields.
    pub(super) fields: syn::FieldsNamed,
}

impl ParsedStruct {
    /// Parses the name, attributes and named fields from a derived struct.
    pub(super) fn parse(input: DeriveInput, derive: &str) -> syn::Result<Self> {
        let name = input.ident;
        let attrs = input.attrs;
        let Data::Struct(data) = input.data else {
            return Err(syn::Error::new(
                name.span(),
                format!("{derive} can only be derived for structs"),
            ));
        };
        let Fields::Named(fields) = data.fields else {
            return Err(syn::Error::new(
                name.span(),
                format!("{derive} requires named fields"),
            ));
        };

        Ok(Self {
            name,
            attrs,
            fields,
        })
    }
}

impl TaskConfig {
    /// Parses struct-level `#[task(...)]` attributes.
    pub(super) fn parse(attrs: &[syn::Attribute]) -> syn::Result<Self> {
        let mut types = None;
        let mut store = None;
        let mut convert = None;

        for attr in attr::matching(attrs, "task") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("types") {
                    types = Some(attr::ident_list(&meta)?);
                } else if meta.path.is_ident("store") {
                    store = Some(attr::path_value(&meta)?);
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

        Ok(Self {
            types,
            store,
            convert,
        })
    }
}

/// Parsed field-level `#[task(...)]` attributes before spec construction.
#[derive(Default)]
struct FieldAttributes {
    /// Whether this field carries the task header.
    header: bool,

    /// Declared script field name.
    name: Option<String>,

    /// Explicit field-type variant.
    field_type: Option<Ident>,

    /// Whether the reader skips this field value.
    skip: bool,

    /// Whether this field composes a nested fragment.
    component: bool,
}

impl FieldSpec {
    /// Parses one field's `#[task(...)]` mapping.
    pub(super) fn parse(field: Field) -> syn::Result<Self> {
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| syn::Error::new_spanned(&field, "field needs a name"))?;
        let mut attrs = FieldAttributes::default();
        let ty = field.ty.clone();

        for attr in attr::matching(&field.attrs, "task") {
            attr.parse_nested_meta(|meta| parse_field_attr(&meta, &mut attrs))?;
        }

        if attrs.header {
            return header_spec(ident, attrs.name, attrs.field_type, attrs.skip);
        }

        if attrs.component {
            return component_spec(ident, attrs, ty);
        }

        data_field_spec(ident, attrs, &field.ty, ty)
    }
}

/// Builds one composed fragment field spec.
fn component_spec(ident: Ident, attrs: FieldAttributes, ty: Type) -> syn::Result<FieldSpec> {
    if attrs.name.is_some() || attrs.field_type.is_some() || attrs.skip {
        return Err(syn::Error::new(
            ident.span(),
            "component fields cannot declare field metadata",
        ));
    }

    Ok(FieldSpec {
        ident,
        name: None,
        field_type: None,
        reader: None,
        skip: false,
        component: true,
        ty,
    })
}

/// Builds one ordinary schema field spec from parsed attributes.
fn data_field_spec(
    ident: Ident,
    attrs: FieldAttributes,
    field_ty: &Type,
    ty: Type,
) -> syn::Result<FieldSpec> {
    let name = attrs
        .name
        .ok_or_else(|| syn::Error::new(ident.span(), "data field needs field = \"Name\""))?;
    let field_type = resolve_type(&ident, attrs.field_type, field_ty)?;
    let reader = if attrs.skip {
        None
    } else {
        Some(reader_method(&ident, field_ty)?)
    };

    Ok(FieldSpec {
        ident,
        name: Some(name),
        field_type: Some(field_type),
        reader,
        skip: attrs.skip,
        component: false,
        ty,
    })
}

/// Parses one field-level `#[task(...)]` key into the attribute state.
fn parse_field_attr(
    meta: &syn::meta::ParseNestedMeta<'_>,
    attrs: &mut FieldAttributes,
) -> syn::Result<()> {
    if meta.path.is_ident("header") {
        attrs.header = true;
    } else if meta.path.is_ident("field") {
        attrs.name = Some(attr::string_value(meta)?);
    } else if meta.path.is_ident("ty") {
        attrs.field_type = Some(attr::ident_value(meta)?);
    } else if meta.path.is_ident("skip") {
        attrs.skip = true;
    } else if meta.path.is_ident("component") {
        attrs.component = true;
    } else {
        return Err(meta.error("expected header, field, ty, skip or component"));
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
        component: false,
        ty: field_type_type(),
    })
}

/// Placeholder Rust type for a header field that is never read through the reader.
fn field_type_type() -> Type {
    syn::parse_quote!(crate::TaskHeader)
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
        "OrientationAngles" => "RealSingleNineAxis",
        "i32" => "IntWord",
        "bool" => "BoolByte",
        "f32" => "RealSingle",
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
pub(super) fn validate_headers(specs: &[FieldSpec]) -> syn::Result<()> {
    let count = specs
        .iter()
        .filter(|spec| spec.name.is_none() && !spec.component)
        .count();

    if count != 1 {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "TaskExtractor needs exactly one #[task(header)] field",
        ));
    }

    Ok(())
}
