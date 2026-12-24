/// a template as its author wrote it, and where a word about it belongs
pub(super) struct Source {
    pub(super) text: String,
    span: proc_macro2::Span,
    /// names the file, so that rustc comes back when it changes
    track: proc_macro2::TokenStream,
}

impl Source {
    pub(super) fn inline(text: &syn::LitStr) -> Self {
        Self {
            text: text.value(),
            span: text.span(),
            track: proc_macro2::TokenStream::new(),
        }
    }

    pub(super) fn read(path: &syn::LitStr) -> syn::Result<Self> {
        use std::{env::var_os, fs::read_to_string, path::PathBuf};
        let span = path.span();
        let Some(dir) = var_os("CARGO_MANIFEST_DIR") else {
            return Err(syn::Error::new(span, "tent: CARGO_MANIFEST_DIR unset"));
        };
        let file = PathBuf::from(dir).join(path.value());
        let text = read_to_string(&file)
            .map_err(|error| syn::Error::new(span, format!("{}: {error}", file.display())))?;
        let Some(file) = file.to_str() else {
            return Err(syn::Error::new(span, "tent: non-UTF-8 template path"));
        };
        let track = quote::quote! { const _: &str = ::core::include_str!(#file); };
        Ok(Self { text, span, track })
    }

    /// the code that came of it, behind the name of its file
    pub(super) fn track(
        self,
        code: Result<proc_macro2::TokenStream, String>,
    ) -> syn::Result<proc_macro2::TokenStream> {
        let Self { span, track, .. } = self;
        let code = code.map_err(|error| syn::Error::new(span, error))?;
        Ok(quote::quote!(#track #code))
    }
}
