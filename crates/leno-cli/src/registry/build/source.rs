//! What one source file says about itself.

use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};

use super::api;

pub type Set = BTreeSet<String>;

const LICENSE: &str = "// SPDX-License-Identifier: ";
/// These work in the kit and break in an app, or hide what a file needs.
const FORBIDDEN: [&str; 8] = [
    "crate::",
    "super::super",
    "super::*",
    "include!",
    "include_str!",
    "include_bytes!",
    "env!",
    "option_env!",
];

#[derive(Default)]
pub struct Source {
    pub text: String,
    pub license: Option<String>,
    pub faults: Vec<String>,
    /// Types, functions and macros defined at the top level.
    pub defines: Set,
    /// Impls whose type is not defined here.
    pub adds: Vec<Added>,
    /// Public signatures by name.
    pub api: BTreeMap<String, String>,
    pub names: Names,
}

pub struct Added {
    pub ty: String,
    /// `None` for `impl Type`.
    pub of: Option<String>,
    pub methods: Set,
}

/// Read from raw tokens, so that macro bodies count.
#[derive(Default)]
pub struct Names {
    pub idents: Set,
    /// `x` in `super::x`, or in `kit::x` for code outside the kit.
    pub kit: Set,
    /// `x` in `.x(` and `Type::x`.
    pub calls: Set,
    /// First segments of paths.
    pub roots: Set,
}

impl Source {
    /// `kit` is the library name of the kit's own crate.
    pub fn read(text: String, kit: &str) -> Result<Self, String> {
        let file = syn::parse_file(&text).map_err(|error| error.to_string())?;
        let mut source = Self {
            license: text
                .lines()
                .find_map(|line| line.strip_prefix(LICENSE))
                .map(|license| license.trim().to_owned()),
            api: api::of(&file),
            faults: forbidden(&text, kit),
            ..Self::default()
        };
        if source.license.is_none() {
            source.faults.push(format!("has no line `{LICENSE}..`"));
        }
        for item in &file.items {
            source.define(item);
        }
        for item in &file.items {
            source.add(item);
        }
        let mut hidden = Hidden::default();
        hidden.visit_file(&file);
        source.faults.append(&mut hidden.faults);
        source.names.scan(file.into_token_stream(), "super");
        source.text = text;
        Ok(source)
    }

    fn define(&mut self, item: &syn::Item) {
        use syn::Item as I;
        let name = if let I::Fn(item) = item {
            &item.sig.ident
        } else if let I::Struct(item) = item {
            &item.ident
        } else if let I::Enum(item) = item {
            &item.ident
        } else if let I::Union(item) = item {
            &item.ident
        } else if let I::Trait(item) = item {
            &item.ident
        } else if let I::Type(item) = item {
            &item.ident
        } else if let I::Const(item) = item {
            &item.ident
        } else if let I::Static(item) = item {
            &item.ident
        } else if let I::Macro(syn::ItemMacro {
            ident: Some(ident), ..
        }) = item
        {
            ident
        } else {
            return;
        };
        self.defines.insert(name.to_string());
    }

    fn add(&mut self, item: &syn::Item) {
        let syn::Item::Impl(item) = item else { return };
        let Some(ty) = type_name(&item.self_ty) else {
            return;
        };
        if self.defines.contains(&ty) {
            return;
        }
        let of = item
            .trait_
            .as_ref()
            .and_then(|(path, _)| path.segments.last())
            .map(|segment| segment.ident.to_string());
        let methods = item.items.iter().filter_map(|item| {
            let name = if let syn::ImplItem::Fn(item) = item {
                &item.sig.ident
            } else if let syn::ImplItem::Const(item) = item {
                &item.ident
            } else {
                return None;
            };
            Some(name.to_string())
        });
        self.adds.push(Added {
            methods: methods.collect(),
            ty,
            of,
        });
    }
}

fn type_name(ty: &syn::Type) -> Option<String> {
    let mut ty = ty;
    while let syn::Type::Reference(inner) = ty {
        ty = &inner.elem;
    }
    let syn::Type::Path(path) = ty else {
        return None;
    };
    Some(path.path.segments.last()?.ident.to_string())
}

fn forbidden(text: &str, kit: &str) -> Vec<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut faults = Vec::new();
    for (number, line) in (1..).zip(text.lines()) {
        for found in FORBIDDEN.iter().copied().chain([kit]) {
            let starts = line
                .match_indices(found)
                .any(|(at, _)| !line[..at].ends_with(word));
            if starts {
                faults.push(format!("line {number} uses `{found}`"));
            }
        }
    }
    faults
}

/// Faults that need the syntax tree.
#[derive(Default)]
struct Hidden {
    faults: Vec<String>,
}

impl<'ast> Visit<'ast> for Hidden {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        self.faults
            .push(format!("has a module `{}` inside", item.ident));
        visit::visit_item_mod(self, item);
    }

    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        let path = attribute.path();
        let cfg = path.is_ident("cfg") || path.is_ident("cfg_attr");
        if path.is_ident("test") || cfg && mentions(attribute.meta.to_token_stream(), "test") {
            self.faults
                .push("has test code. Tests belong in the kit's crate".to_owned());
        }
    }
}

fn mentions(tokens: TokenStream, name: &str) -> bool {
    tokens.into_iter().any(|token| {
        if let TokenTree::Group(group) = token {
            mentions(group.stream(), name)
        } else if let TokenTree::Ident(ident) = token {
            ident == name
        } else {
            false
        }
    })
}

impl Names {
    /// `root` is what paths into the kit start with.
    pub fn scan(&mut self, tokens: TokenStream, root: &str) {
        let tokens: Vec<_> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            if let TokenTree::Group(group) = token {
                self.scan(group.stream(), root);
            } else if let TokenTree::Ident(ident) = token {
                self.ident(&ident.to_string(), at, &tokens, root);
            }
        }
    }

    fn ident(&mut self, name: &str, at: usize, tokens: &[TokenTree], root: &str) {
        let before = |back: usize| at.checked_sub(back).and_then(|at| tokens.get(at));
        let leads = is(tokens.get(at + 1), ':') && is(tokens.get(at + 2), ':');
        let first = !(is(before(1), ':') && is(before(2), ':'));
        if name == root && leads {
            self.heads(tokens.get(at + 3));
        }
        if first && (leads || is_ident(before(1), "use")) {
            self.roots.insert(name.to_owned());
        }
        // `x.name(`, `x.name::<` and `Type::name`, but not the field `x.name`.
        let method = is(before(1), '.') && (leads || is_call(tokens.get(at + 1)));
        let typed = !first
            && matches!(before(3), Some(TokenTree::Ident(ty)) if ty.to_string().starts_with(char::is_uppercase));
        if method || typed {
            self.calls.insert(name.to_owned());
        }
        self.idents.insert(name.to_owned());
    }

    fn heads(&mut self, next: Option<&TokenTree>) {
        if let Some(TokenTree::Ident(name)) = next {
            self.kit.insert(name.to_string());
        } else if let Some(TokenTree::Group(group)) = next {
            let mut first = true;
            for token in group.stream() {
                if let TokenTree::Ident(name) = &token
                    && first
                {
                    self.kit.insert(name.to_string());
                }
                first = is(Some(&token), ',');
            }
        }
    }
}

fn is(token: Option<&TokenTree>, char: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == char)
}

fn is_ident(token: Option<&TokenTree>, name: &str) -> bool {
    matches!(token, Some(TokenTree::Ident(ident)) if ident == name)
}

fn is_call(token: Option<&TokenTree>) -> bool {
    matches!(token, Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis)
}
