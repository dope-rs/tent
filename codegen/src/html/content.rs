use proc_macro2::{Literal, Span, TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use std::mem;

use crate::text;

pub(crate) enum Value {
    Static(String),
    Dynamic(TokenStream),
}

impl Value {
    pub(super) fn from_literal(literal: Literal) -> Self {
        if let Some(text) = text::unquote(&literal) {
            Self::Static(text)
        } else {
            Self::Dynamic(TokenTree::Literal(literal).into())
        }
    }

    pub(super) fn from_tokens(tokens: TokenStream) -> Self {
        let mut iter = tokens.clone().into_iter();
        if let Some(TokenTree::Literal(literal)) = iter.next()
            && iter.next().is_none()
            && let Some(text) = text::unquote(&literal)
        {
            Self::Static(text)
        } else {
            Self::Dynamic(tokens)
        }
    }
}

pub(crate) enum Content {
    Fragment(Vec<Self>),
    Element {
        tag: String,
        classes: Vec<String>,
        properties: Vec<(String, Option<Value>)>,
        contents: Vec<Self>,
    },
    Text(Value),
    RawText(TokenStream),
    For {
        var: TokenStream,
        iter: TokenStream,
        contents: Vec<Self>,
    },
    If {
        condition: TokenStream,
        contents: Vec<Self>,
        else_branch: Option<Box<Tail>>,
    },
}

pub(crate) enum Tail {
    If {
        condition: TokenStream,
        contents: Vec<Content>,
        else_branch: Option<Box<Self>>,
    },
    Else {
        contents: Vec<Content>,
    },
}

enum Fragment {
    Literal(String),
    Number(TokenStream),
    Code(TokenStream),
}

impl Fragment {
    fn emit(self) -> TokenStream {
        match self {
            Self::Literal(text) => quote_spanned! {Span::mixed_site()=>
                __tent.put(#text)?;
            },
            Self::Number(value) => quote_spanned! {Span::mixed_site()=>
                __tent.put_i32(#value)?;
            },
            Self::Code(code) => code,
        }
    }
}

#[derive(Default)]
struct Output {
    html: String,
    statements: Vec<Fragment>,
    bytes: usize,
    owned: bool,
}

impl Output {
    fn len(&self) -> usize {
        self.bytes + self.html.len()
    }

    fn flush(&mut self) {
        if !self.html.is_empty() {
            self.bytes += self.html.len();
            self.statements
                .push(Fragment::Literal(mem::take(&mut self.html)));
        }
    }

    fn tokens(segments: impl IntoIterator<Item = Fragment>) -> TokenStream {
        let mut parts = segments.into_iter().peekable();
        let mut code = TokenStream::new();
        while let Some(part) = parts.next() {
            if let Fragment::Literal(before) = &part
                && let Some(Fragment::Number(value)) =
                    parts.next_if(|part| matches!(part, Fragment::Number(_)))
            {
                let after = match parts.next_if(|part| matches!(part, Fragment::Literal(_))) {
                    Some(Fragment::Literal(text)) => text,
                    _ => String::new(),
                };
                code.extend(quote_spanned! {Span::mixed_site()=>
                    if let ::core::option::Option::Some(__run) = ::tent::Run::try_new(__tent, #before, #after) {
                        __run.i32(#value);
                    } else {
                        __tent.put(#before)?;
                        __tent.put_i32(#value)?;
                        __tent.put(#after)?;
                    }
                });
            } else {
                code.extend(part.emit());
            }
        }
        code
    }

    fn emit(output: TokenStream, segments: impl IntoIterator<Item = Fragment>) -> TokenStream {
        let code = Self::tokens(segments);
        quote_spanned! {Span::mixed_site()=>
            {
                use ::tent::{Html as _, Sink as _};
                let __tent: &mut _ = #output;
                #code
            }
        }
    }

    fn emit_owned(mut self, capacity: TokenStream) -> TokenStream {
        self.flush();
        let mut segments = self.statements.into_iter();
        let (prefix, first) = match segments.next() {
            Some(Fragment::Literal(prefix)) => (prefix, None),
            first => (String::new(), first),
        };
        let render = Self::emit(
            quote_spanned! {Span::mixed_site()=> &mut __tent},
            first.into_iter().chain(segments),
        );
        quote_spanned! {Span::mixed_site()=>
            {
                let mut __tent = ::tent::Prefix::new(#prefix).try_string(#capacity)?;
                #render;
                __tent
            }
        }
    }
}

impl Value {
    fn collect(&self, output: &mut Output, attr: bool) {
        match self {
            Self::Static(text) => output.html.push_str(text),
            Self::Dynamic(expr) => {
                output.flush();
                if output.owned
                    && !attr
                    && let Ok(syn::Expr::Cast(cast)) = syn::parse2::<syn::Expr>(expr.clone())
                    && matches!(*cast.ty, syn::Type::Path(ref ty) if ty.qself.is_none() && ty.path.is_ident("i32"))
                {
                    output.statements.push(Fragment::Number(expr.clone()));
                    return;
                }
                output
                    .statements
                    .push(Fragment::Code(quote_spanned! {Span::mixed_site()=>
                        (#expr).try_escaped::<#attr, _>(__tent)?;
                    }));
            }
        }
    }
}

impl Content {
    pub(super) fn to_output(&self, target: TokenStream) -> TokenStream {
        let mut output = self.statements(false);
        output.flush();
        Output::emit(target, output.statements)
    }

    pub(super) fn to_markup(&self, capacity: Option<TokenStream>) -> TokenStream {
        let output = self.statements(capacity.is_some());
        if let Some(capacity) = capacity {
            return output.emit_owned(capacity);
        }
        if output.statements.is_empty() {
            let html = output.html;
            return quote! { ::std::borrow::Cow::<'static, str>::Borrowed(#html) };
        }
        let bytes = output.len();
        let output = output.emit_owned(quote! { #bytes });
        quote! { ::std::borrow::Cow::<'static, str>::Owned(#output) }
    }

    fn statements(&self, owned: bool) -> Output {
        let mut output = Output {
            owned,
            ..Output::default()
        };
        self.collect(&mut output, false);
        output
    }

    fn block(contents: &[Self], quotes: bool, owned: bool) -> Output {
        let mut output = Output {
            owned,
            ..Output::default()
        };
        for child in contents {
            child.collect(&mut output, quotes);
        }
        output.flush();
        output
    }

    fn collect(&self, output: &mut Output, quotes: bool) {
        match self {
            Self::Fragment(children) => {
                for child in children {
                    child.collect(output, quotes);
                }
            }
            Self::Element {
                tag,
                classes,
                properties: props,
                contents,
            } => {
                Self::open_tag(tag, classes, props, output);
                if !Self::is_void(tag) {
                    let quotes = quotes
                        || matches!(
                            tag.to_ascii_lowercase().as_str(),
                            "script"
                                | "style"
                                | "xmp"
                                | "iframe"
                                | "noembed"
                                | "noframes"
                                | "noscript"
                                | "plaintext"
                                | "textarea"
                                | "title"
                        );
                    for child in contents {
                        child.collect(output, quotes);
                    }
                    output.html.push_str("</");
                    output.html.push_str(tag);
                    output.html.push('>');
                }
            }
            Self::Text(value) => value.collect(output, quotes),
            Self::RawText(expr) => {
                output.flush();
                output
                    .statements
                    .push(Fragment::Code(quote_spanned! {Span::mixed_site()=>
                        (#expr).try_raw(__tent)?;
                    }));
            }
            Self::For {
                var,
                iter,
                contents,
            } => {
                output.flush();
                let body = Self::block(contents, quotes, output.owned);
                output.bytes += body.bytes;
                let body = Output::tokens(body.statements);
                output
                    .statements
                    .push(Fragment::Code(quote! { for #var in #iter { #body } }));
            }
            Self::If {
                condition: cond,
                contents,
                else_branch: tail,
            } => {
                output.flush();
                let (branch, bytes) =
                    Self::if_branch(cond, contents, tail.as_deref(), quotes, output.owned);
                output.bytes += bytes;
                output.statements.push(Fragment::Code(branch));
            }
        }
    }

    fn if_branch(
        cond: &TokenStream,
        contents: &[Self],
        tail: Option<&Tail>,
        quotes: bool,
        owned: bool,
    ) -> (TokenStream, usize) {
        let body = Self::block(contents, quotes, owned);
        let bytes = body.bytes;
        let body = Output::tokens(body.statements);
        match tail {
            Some(branch) => {
                let (tail, end) = branch.else_arm(quotes, owned);
                (quote! { if #cond { #body } else #tail }, bytes.max(end))
            }
            None => (quote! { if #cond { #body } }, bytes),
        }
    }

    fn open_tag(
        tag: &str,
        classes: &[String],
        props: &[(String, Option<Value>)],
        output: &mut Output,
    ) {
        output.html.push('<');
        output.html.push_str(tag);
        if !classes.is_empty() {
            output.html.push_str(" class=\"");
            output.html.push_str(&classes.join(" "));
            output.html.push('"');
        }
        for (name, value) in props {
            output.html.push(' ');
            output.html.push_str(name);
            let Some(value) = value else {
                continue;
            };
            output.html.push_str("=\"");
            value.collect(output, true);
            output.html.push('"');
        }
        output.html.push('>');
    }

    fn is_void(tag: &str) -> bool {
        matches!(
            tag,
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
        )
    }
}

impl Tail {
    fn else_arm(&self, quotes: bool, owned: bool) -> (TokenStream, usize) {
        match self {
            Self::If {
                condition: cond,
                contents,
                else_branch: tail,
            } => Content::if_branch(cond, contents, tail.as_deref(), quotes, owned),
            Self::Else { contents } => {
                let body = Content::block(contents, quotes, owned);
                let bytes = body.bytes;
                let body = Output::tokens(body.statements);
                (quote! { { #body } }, bytes)
            }
        }
    }
}
