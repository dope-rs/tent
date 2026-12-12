mod css;
mod html;
mod indent;
mod text;
mod token;

use std::{env, fs, path::Path};

use proc_macro::TokenStream;
use proc_macro2::Span;
use syn::parse::{ParseStream, Parser};

use crate::css::Css;
use crate::html::Html;
use crate::indent::IndentNode;

enum Origin {
    Inline,
    File,
}

trait Language {
    type Line: IndentNode<Output = Self::Tree>;
    type Tree;

    fn parse(input: &str) -> Result<Vec<Self::Line>, String>;
    fn emit_markup(roots: Vec<Self::Tree>) -> Result<proc_macro2::TokenStream, String>;

    fn try_roots(input: &str) -> Result<Vec<Self::Tree>, String> {
        indent::try_build(Self::parse(input)?)
    }
}

impl Origin {
    fn drive<L: Language>(self, input: TokenStream) -> TokenStream {
        let literal: syn::LitStr = match syn::parse(input) {
            Ok(literal) => literal,
            Err(error) => return error.to_compile_error().into(),
        };
        let span = literal.span();
        let source = match self {
            Self::Inline => literal.value(),
            Self::File => {
                let dir = match env::var("CARGO_MANIFEST_DIR") {
                    Ok(dir) => dir,
                    Err(err) => {
                        return error(span, format!("tent: CARGO_MANIFEST_DIR unset: {err:?}"));
                    }
                };
                let path = Path::new(&dir).join(literal.value());
                match fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(err) => return error(span, format!("{}: {err}", path.display())),
                }
            }
        };
        match L::try_roots(&source).and_then(L::emit_markup) {
            Ok(tokens) => tokens.into(),
            Err(message) => error(span, message),
        }
    }
}

fn error(span: Span, message: String) -> TokenStream {
    syn::Error::new(span, message).to_compile_error().into()
}

#[proc_macro]
pub fn html(input: TokenStream) -> TokenStream {
    emit_html(input, false)
}

#[proc_macro]
pub fn html_into(input: TokenStream) -> TokenStream {
    emit_html(input, true)
}

fn emit_html(input: TokenStream, into: bool) -> TokenStream {
    let parser = |input: ParseStream<'_>| {
        let literal = input.parse::<syn::LitStr>()?;
        let argument = if input.is_empty() {
            None
        } else {
            input.parse::<syn::Token![,]>()?;
            let expr = input.parse::<syn::Expr>()?;
            input.parse::<Option<syn::Token![,]>>()?;
            Some(quote::quote! { #expr })
        };
        Ok((literal, argument))
    };
    let (literal, argument) = match parser.parse(input) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error().into(),
    };
    let result = Html::try_roots(&literal.value()).and_then(|roots| match (into, argument) {
        (true, Some(output)) => Html::emit_into(roots, output),
        (true, None) => Err("HTML: expected an output sink".into()),
        (false, Some(capacity)) => Html::emit_owned(roots, capacity),
        (false, None) => Html::emit_markup(roots),
    });
    match result {
        Ok(tokens) => tokens.into(),
        Err(message) => error(literal.span(), message),
    }
}

#[proc_macro]
pub fn load_html(input: TokenStream) -> TokenStream {
    Origin::File.drive::<Html>(input)
}

#[proc_macro]
pub fn css(input: TokenStream) -> TokenStream {
    Origin::Inline.drive::<Css>(input)
}

#[proc_macro]
pub fn load_css(input: TokenStream) -> TokenStream {
    Origin::File.drive::<Css>(input)
}
