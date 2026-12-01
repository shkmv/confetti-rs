extern crate proc_macro;
use proc_macro::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{parse_macro_input, Attribute, Data, DeriveInput, Fields, Lit, Meta, NestedMeta};

/// Derives the FromConf and ToConf traits for struct types
///
/// This attribute allows a struct to be serialized to and deserialized from
/// configuration format using the confetti-rs library.
///
/// # Example
///
/// ```rust
/// use confetti_derive::ConfMap;
///
/// #[derive(ConfMap, Debug)]
/// struct ServerConfig {
///     port: i32,
///     host: String,
///     #[conf_map(name = "max-connections")]
///     max_connections: Option<i32>,
/// }
/// ```
///
/// # Attributes
///
/// - `#[conf_map(name = "field-name")]`: Specify a custom name for the field in the configuration
#[proc_macro_derive(ConfMap, attributes(conf_map))]
pub fn derive_conf_map(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let name_str = name.to_string();

    let (impl_from_conf, impl_to_conf) = match &input.data {
        Data::Struct(data_struct) => {
            match &data_struct.fields {
                Fields::Named(fields_named) => {
                    let from_conf_fields = fields_named.named.iter().map(|field| {
                        let field_name = field.ident.as_ref().unwrap();
                        let conf_name =
                            get_conf_name_from_attrs(&field.attrs, &field_name.to_string());
                        let when_missing = if is_option_type(&field.ty) {
                            quote! { None }
                        } else {
                            quote! {
                                return Err(confetti_rs::mapper::MapperError::MissingField(#conf_name.to_string()))
                            }
                        };

                        quote! {
                            #field_name: match directive.children.iter().find(|d| d.name.value == #conf_name) {
                                Some(child) => confetti_rs::mapper::ValueConverter::from_conf_args(&child.arguments)?,
                                None => #when_missing,
                            }
                        }
                    });

                    let to_conf_fields = fields_named.named.iter().map(|field| {
                        let field_name = field.ident.as_ref().unwrap();
                        let conf_name =
                            get_conf_name_from_attrs(&field.attrs, &field_name.to_string());
                        // A `None` option writes no child at all.
                        let value = if is_option_type(&field.ty) {
                            quote! { self.#field_name.as_ref() }
                        } else {
                            quote! { Some(&self.#field_name) }
                        };

                        quote! {
                            if let Some(value) = #value {
                                children.push(confetti_rs::ConfDirective {
                                    name: confetti_rs::ConfArgument {
                                        value: #conf_name.to_string(),
                                        span: 0..0,
                                        is_quoted: false,
                                        is_triple_quoted: false,
                                        is_expression: false,
                                    },
                                    arguments: confetti_rs::mapper::ValueConverter::to_conf_args(value)?,
                                    children: vec![],
                                });
                            }
                        }
                    });

                    let from_impl = quote! {
                        impl confetti_rs::FromConf for #name {
                            fn from_directive(directive: &confetti_rs::ConfDirective) -> Result<Self, confetti_rs::MapperError> {
                                if directive.name.value != #name_str {
                                    return Err(confetti_rs::MapperError::ParseError(
                                        format!("Expected directive name {}, found {}", #name_str, directive.name.value)
                                    ));
                                }

                                Ok(Self {
                                    #(#from_conf_fields),*
                                })
                            }
                        }
                    };

                    let to_impl = quote! {
                        impl confetti_rs::ToConf for #name {
                            fn to_directive(&self) -> Result<confetti_rs::ConfDirective, confetti_rs::MapperError> {
                                let mut children = Vec::new();

                                #(#to_conf_fields)*

                                Ok(confetti_rs::ConfDirective {
                                    name: confetti_rs::ConfArgument {
                                        value: #name_str.to_string(),
                                        span: 0..0,
                                        is_quoted: false,
                                        is_triple_quoted: false,
                                        is_expression: false,
                                    },
                                    arguments: vec![],
                                    children,
                                })
                            }
                        }
                    };

                    (from_impl, to_impl)
                }
                _ => {
                    // Only supports named fields
                    return syn::Error::new(
                        data_struct.fields.span(),
                        "ConfMap can only be derived for structs with named fields",
                    )
                    .to_compile_error()
                    .into();
                }
            }
        }
        _ => {
            // Only supports structs
            return syn::Error::new(input.span(), "ConfMap can only be derived for structs")
                .to_compile_error()
                .into();
        }
    };

    let expanded = quote! {
        #impl_from_conf

        #impl_to_conf
    };

    expanded.into()
}

// Helper functions

fn get_conf_name_from_attrs(attrs: &[Attribute], default_name: &str) -> String {
    for attr in attrs {
        if attr.path.is_ident("conf_map") {
            if let Ok(Meta::List(meta_list)) = attr.parse_meta() {
                for nested_meta in meta_list.nested.iter() {
                    if let NestedMeta::Meta(Meta::NameValue(name_value)) = nested_meta {
                        if name_value.path.is_ident("name") {
                            if let Lit::Str(lit_str) = &name_value.lit {
                                return lit_str.value();
                            }
                        }
                    }
                }
            }
        }
    }

    // Return the field name as default
    default_name.to_string()
}

fn is_option_type(ty: &syn::Type) -> bool {
    if let syn::Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            return segment.ident == "Option";
        }
    }
    false
}
