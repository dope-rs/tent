//! template macros for Tent
//!
//! ```text
//! html
//!     head
//!         title "Test Page"
//!     body
//!         h1 "Hello!"
//!         p "World"
//! ```

mod css;
mod html;
mod source;
mod text;
mod token;
mod tree;

fn derive(input: syn::DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    use quote::quote_spanned;
    use syn::{Data, Fields};
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return Err(syn::Error::new(name.span(), "expected a struct"));
    };
    let fields = match data.fields {
        Fields::Named(list) => {
            let names = list.named.iter().filter_map(|field| field.ident.as_ref());
            quote_spanned! {proc_macro2::Span::mixed_site()=> let Self { #(#names),* } = self; }
        }
        Fields::Unit => quote::quote!(),
        _ => return Err(syn::Error::new(name.span(), "expected named fields")),
    };
    let mut source = None;
    let mut error = None;
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("template")) {
        attr.parse_nested_meta(|meta| {
            let is_file = meta.path.is_ident("path");
            if meta.path.is_ident("error") && error.is_none() {
                use syn::Type;
                error = Some(meta.value()?.parse::<Type>()?);
            } else if source.is_none() && (is_file || meta.path.is_ident("source")) {
                let text = meta.value()?.parse::<syn::LitStr>()?;
                source = Some(if is_file {
                    source::Source::read(&text)?
                } else {
                    source::Source::inline(&text)
                });
            } else {
                return Err(meta.error("expected one path or source and optional error"));
            }
            Ok(())
        })?;
    }
    let Some(source) = source else {
        return Err(syn::Error::new(
            name.span(),
            "expected #[template(path = ...)] or #[template(source = ...)]",
        ));
    };
    let mode = match error {
        None => html::Mode::Sure,
        Some(_) => html::Mode::Fails,
    };
    let page = html::emit(&source.text, mode);
    let page = source.track(page)?;
    let (params, args, clause) = input.generics.split_for_impl();
    let site = proc_macro2::Span::mixed_site();
    let (error, body) = match error {
        None => (
            quote::quote!(::core::convert::Infallible),
            quote::quote! { #page Ok(Ok(())) },
        ),
        Some(error) => (
            quote::quote!(#error),
            quote_spanned! {site=>
                match (|| -> Result<Result<(), __W::Error>, Self::Error> {
                    #page
                    Ok(Ok(()))
                })() {
                    Ok(result) => result.map(Ok),
                    Err(error) => Ok(Err(error)),
                }
            },
        ),
    };
    Ok(quote_spanned! {site=>
        impl #params ::tent::Template for #name #args #clause {
            type Error = #error;
            fn write<__W: ::tent::write::Scribe>(self, __tent: &mut __W)
                -> ::core::result::Result<::core::result::Result<(), Self::Error>, __W::Error>
            {
                use ::core::result::Result::{self,Ok,Err};
                use ::tent::{Template as _, Value as _};
                #fields
                #body
            }
        }
    })
}

fn answer(code: syn::Result<proc_macro2::TokenStream>) -> proc_macro::TokenStream {
    code.unwrap_or_else(syn::Error::into_compile_error).into()
}

/// a struct as a page, its fields are the names in the template
#[proc_macro_derive(Template, attributes(template))]
pub fn template(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    answer(derive(syn::parse_macro_input!(input as syn::DeriveInput)))
}

/// inline HTML template
#[proc_macro]
pub fn html(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let source = source::Source::inline(&syn::parse_macro_input!(input as syn::LitStr));
    let page = html::emit(&source.text, html::Mode::Inline);
    answer(source.track(page).map(|page| quote::quote!({ #page })))
}

/// inline CSS template
#[proc_macro]
pub fn css(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let source = source::Source::inline(&syn::parse_macro_input!(input as syn::LitStr));
    let sheet = css::Css::emit(&source.text);
    answer(source.track(sheet).map(|sheet| quote::quote!({ #sheet })))
}

/// CSS template from a file
#[proc_macro]
pub fn include_css(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let source = match source::Source::read(&syn::parse_macro_input!(input as syn::LitStr)) {
        Ok(source) => source,
        Err(error) => return answer(Err(error)),
    };
    let sheet = css::Css::emit(&source.text);
    answer(source.track(sheet).map(|sheet| quote::quote!({ #sheet })))
}
