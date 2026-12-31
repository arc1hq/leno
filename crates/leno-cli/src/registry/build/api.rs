//! Public signatures of a file, to compare two versions of it. Attributes and
//! argument names are left out, since a change to them breaks nobody.

use std::collections::BTreeMap;

use quote::ToTokens;
use syn::{Fields, FnArg, ImplItem, Item, Pat, Visibility};

/// The signature of a name that comes from another file.
pub const REEXPORT: &str = "use";

pub fn of(file: &syn::File) -> BTreeMap<String, String> {
    let mut api = Api::default();
    for item in &file.items {
        api.item(item);
    }
    api.0
}

#[derive(Default)]
struct Api(BTreeMap<String, String>);

impl Api {
    fn put(&mut self, name: String, signature: &impl ToTokens) {
        self.0.insert(name, signature.to_token_stream().to_string());
    }

    fn item(&mut self, item: &Item) {
        if let Item::Fn(item) = item
            && is_public(&item.vis)
        {
            self.put(item.sig.ident.to_string(), &signature(&item.sig));
        } else if let Item::Struct(item) = item
            && is_public(&item.vis)
        {
            self.fields(item);
            self.derives(&item.ident, &item.attrs);
        } else if let Item::Enum(item) = item
            && is_public(&item.vis)
        {
            let mut plain = item.clone();
            plain.attrs.clear();
            for variant in &mut plain.variants {
                variant.attrs.clear();
                variant.fields.iter_mut().for_each(|f| f.attrs.clear());
            }
            self.put(item.ident.to_string(), &plain);
            self.derives(&item.ident, &item.attrs);
        } else if let Item::Trait(item) = item
            && is_public(&item.vis)
        {
            let mut plain = item.clone();
            plain.attrs.clear();
            self.put(item.ident.to_string(), &plain);
        } else if let Item::Type(item) = item
            && is_public(&item.vis)
        {
            let mut plain = item.clone();
            plain.attrs.clear();
            self.put(item.ident.to_string(), &plain);
        } else if let Item::Const(item) = item
            && is_public(&item.vis)
        {
            self.put(item.ident.to_string(), &item.ty);
        } else if let Item::Static(item) = item
            && is_public(&item.vis)
        {
            self.put(item.ident.to_string(), &item.ty);
        } else if let Item::Use(item) = item
            && is_public(&item.vis)
        {
            self.reexports(&item.tree);
        } else if let Item::Impl(item) = item {
            self.implementation(item);
        }
    }

    /// Apps build a struct without private fields by naming all of them, so a new one breaks them.
    /// A struct with a private field they cannot build.
    fn fields(&mut self, item: &syn::ItemStruct) {
        let name = &item.ident;
        let private = item.fields.iter().any(|field| !is_public(&field.vis));
        let mut names: Vec<_> = item
            .fields
            .iter()
            .enumerate()
            .map(|(at, field)| field_name(at, field))
            .collect();
        let shape = if private {
            "with private fields".to_owned()
        } else if let Fields::Unnamed(_) = item.fields {
            format!("({})", names.join(", "))
        } else if names.is_empty() {
            String::new()
        } else {
            names.sort();
            format!("{{ {} }}", names.join(", "))
        };
        let generics = item.generics.to_token_stream().to_string();
        let parts = ["struct", &generics, &shape].into_iter();
        let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
        self.0.insert(name.to_string(), parts.join(" "));
        for (at, field) in item.fields.iter().enumerate() {
            if is_public(&field.vis) {
                let field_name = field_name(at, field);
                self.put(format!("{name}.{field_name}"), &field.ty);
            }
        }
    }

    fn derives(&mut self, name: &syn::Ident, attributes: &[syn::Attribute]) {
        for attribute in attributes {
            if !attribute.path().is_ident("derive") {
                continue;
            }
            // A derive that does not parse is the compiler's to report.
            let _ = attribute.parse_nested_meta(|meta| {
                if let Some(of) = meta.path.segments.last() {
                    self.0
                        .insert(format!("{} for {name}", of.ident), String::new());
                }
                Ok(())
            });
        }
    }

    fn implementation(&mut self, item: &syn::ItemImpl) {
        let ty = item.self_ty.to_token_stream().to_string();
        let ty = ty.split_whitespace().next().unwrap_or(&ty);
        if let Some((of, _)) = &item.trait_ {
            if let Some(of) = of.segments.last() {
                let name = format!("{} for {ty}", of.to_token_stream());
                self.0.insert(name, String::new());
            }
            return;
        }
        for member in &item.items {
            if let ImplItem::Fn(member) = member
                && is_public(&member.vis)
            {
                self.put(
                    format!("{ty}::{}", member.sig.ident),
                    &signature(&member.sig),
                );
            } else if let ImplItem::Const(member) = member
                && is_public(&member.vis)
            {
                self.put(format!("{ty}::{}", member.ident), &member.ty);
            }
        }
    }

    fn reexports(&mut self, tree: &syn::UseTree) {
        if let syn::UseTree::Path(path) = tree {
            self.reexports(&path.tree);
        } else if let syn::UseTree::Group(group) = tree {
            for tree in &group.items {
                self.reexports(tree);
            }
        } else if let syn::UseTree::Name(name) = tree {
            self.0.insert(name.ident.to_string(), REEXPORT.to_owned());
        } else if let syn::UseTree::Rename(name) = tree {
            self.0.insert(name.rename.to_string(), REEXPORT.to_owned());
        }
    }
}

fn signature(signature: &syn::Signature) -> syn::Signature {
    let mut plain = signature.clone();
    for input in &mut plain.inputs {
        if let FnArg::Typed(input) = input {
            input.attrs.clear();
            *input.pat = Pat::Wild(syn::PatWild {
                attrs: Vec::new(),
                underscore_token: syn::token::Underscore::default(),
            });
        }
    }
    plain
}

fn field_name(at: usize, field: &syn::Field) -> String {
    field
        .ident
        .as_ref()
        .map_or_else(|| at.to_string(), ToString::to_string)
}

fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}
