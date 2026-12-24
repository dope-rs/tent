use crate::html;

/// what is written in one go, as far as it is known
pub(super) struct Run {
    mode: html::Mode,
    text: String,
    parts: proc_macro2::TokenStream,
    steps: Vec<proc_macro2::TokenStream>,
    code: proc_macro2::TokenStream,
}

impl Run {
    pub(super) fn new(mode: html::Mode) -> Self {
        Self {
            mode,
            text: String::new(),
            parts: proc_macro2::TokenStream::new(),
            steps: Vec::new(),
            code: proc_macro2::TokenStream::new(),
        }
    }

    pub(super) fn emit(
        mut self,
        nodes: Vec<html::Node>,
    ) -> Result<proc_macro2::TokenStream, String> {
        self.collect(nodes, html::Place::Text)?;
        let is_own = self.mode == html::Mode::Inline;
        if is_own && self.code.is_empty() && self.parts.is_empty() {
            let text = self.text;
            return Ok(quote::quote!(::std::string::String::from(#text)));
        }
        self.flush();
        let code = self.code;
        if !is_own {
            return Ok(code);
        }
        Ok(quote::quote_spanned! {proc_macro2::Span::mixed_site()=>
            use ::tent::{Value as _,Template as _};
            let mut __html = ::std::string::String::new();
            let __tent = &mut __html;
            #code
            __html
        })
    }

    fn append(&mut self, part: proc_macro2::TokenStream) {
        let left = &self.parts;
        self.parts = if left.is_empty() {
            part
        } else {
            quote::quote!((#left,#part))
        };
    }

    fn text(&mut self) {
        if !self.text.is_empty() {
            self.append(constant(&self.text));
            self.text.clear();
        }
    }

    /// what a call gives, its error on the way that the mode has for it
    fn check(&self, call: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
        match self.mode {
            html::Mode::Inline => sure(call),
            html::Mode::Sure => quote::quote!(#call?),
            html::Mode::Fails => {
                quote::quote_spanned!(proc_macro2::Span::mixed_site()=>match #call {
                    Ok(value)=>value,
                    Err(error)=>return Ok(Err(error)),
                })
            }
        }
    }

    fn flush(&mut self) {
        self.text();
        if self.parts.is_empty() {
            return;
        }
        let parts = &self.parts;
        let site = proc_macro2::Span::mixed_site();
        let mut write =
            self.check(quote::quote_spanned!(site=>::tent::write::Scribe::put(__tent,#parts)));
        while let Some(call) = self.steps.pop() {
            write = quote::quote_spanned!(site=>match #call { __part => #write });
        }
        self.code.extend(quote::quote!(#write;));
        self.parts = Default::default();
    }

    fn value(&mut self, expr: proc_macro2::TokenStream, set: proc_macro2::TokenStream) {
        if is_jump(expr.clone()) {
            self.flush();
        }
        self.text();
        let prefix = if self.parts.is_empty() {
            quote::quote!("")
        } else {
            use std::mem::take;
            take(&mut self.parts)
        };
        let site = proc_macro2::Span::mixed_site();
        let error = match self.mode {
            html::Mode::Fails => quote::quote!(Self::Error),
            _ => quote::quote!(::core::convert::Infallible),
        };
        let call = self.check(quote::quote_spanned! {site=>
            (#expr).stitch::<{#set},_,_,#error>(#prefix,__tent,&mut ::core::default::Default::default())
        });
        self.steps.push(match self.mode {
            html::Mode::Fails => quote::quote!(#call?),
            _ => sure(call),
        });
        self.parts = quote::quote_spanned!(site=>__part);
    }

    fn collect(&mut self, nodes: Vec<html::Node>, place: html::Place) -> Result<(), String> {
        let mut branch = false;
        for node in nodes {
            let mut next = false;
            match node {
                html::Node::Text(text, line) => {
                    let start = self.text.len();
                    self.text.push_str(&text);
                    if let html::Place::Code(tag @ ("script" | "style")) = place {
                        let end = if tag == "script" {
                            "</script"
                        } else {
                            "</style"
                        };
                        if self.text.as_bytes()[start.saturating_sub(end.len() - 1)..]
                            .windows(end.len())
                            .any(|part| part.eq_ignore_ascii_case(end.as_bytes()))
                        {
                            return Err(format!(
                                "HTML line {line}: escape the < in {end} inside {tag} text"
                            ));
                        }
                    }
                }
                html::Node::Expr(expr, raw, line) => {
                    let set = match place {
                        _ if raw => quote::quote!(::tent::RAW),
                        html::Place::Text => quote::quote!(::tent::TEXT),
                        html::Place::Attr => quote::quote!(::tent::ATTR),
                        html::Place::Url => quote::quote!(::tent::URL),
                        html::Place::Code(name) => {
                            return Err(format!(
                                "HTML line {line}: for {name}, read the value from a data-.. attribute or use !{{..}} with text already safe here"
                            ));
                        }
                    };
                    self.value(expr, set);
                }
                html::Node::Let(code) => {
                    self.flush();
                    self.code.extend(quote::quote!(#code;));
                }
                html::Node::Block {
                    head,
                    line,
                    kind,
                    contents,
                } => {
                    use crate::html::Kind;
                    if matches!(kind, Kind::Else | Kind::ElseIf) && !branch {
                        return Err(format!("HTML line {line}: expected if before else"));
                    }
                    next = matches!(kind, Kind::If | Kind::ElseIf);
                    if contents.is_empty() {
                        return Err(format!("HTML line {line}: expected an indented block"));
                    }
                    self.flush();
                    let mut body = Self::new(self.mode);
                    body.collect(contents, place)?;
                    body.flush();
                    let code = body.code;
                    self.code.extend(quote::quote!(#head { #code }));
                }
                html::Node::Element {
                    tag,
                    classes,
                    props,
                    contents,
                } => {
                    self.text.push('<');
                    self.text.push_str(&tag);
                    if !classes.is_empty() {
                        self.text.push_str(" class=\"");
                        self.text.push_str(&classes.join(" "));
                        self.text.push('"');
                    }
                    for (name, field, parts) in props {
                        self.text.push(' ');
                        self.text.push_str(&name);
                        if !parts.is_empty() {
                            self.text.push_str("=\"");
                            self.collect(
                                parts,
                                if matches!(place, html::Place::Code(_)) {
                                    place
                                } else {
                                    field
                                },
                            )?;
                            self.text.push('"');
                        }
                    }
                    self.text.push('>');
                    if matches!(
                        tag.as_str(),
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
                    ) {
                        continue;
                    }
                    let body = match tag.to_ascii_lowercase().as_str() {
                        _ if matches!(place, html::Place::Code(_)) => place,
                        "script" => html::Place::Code("script"),
                        "style" => html::Place::Code("style"),
                        "xmp" | "iframe" | "noembed" | "noframes" | "noscript" | "plaintext"
                        | "textarea" | "title" => html::Place::Attr,
                        _ => place,
                    };
                    self.collect(contents, body)?;
                    self.text.push_str("</");
                    self.text.push_str(&tag);
                    self.text.push('>');
                }
            }
            branch = next;
        }
        Ok(())
    }
}

/// what a call gives whose error is none
fn sure(call: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    quote::quote_spanned!(proc_macro2::Span::mixed_site()=>
        match #call { ::core::result::Result::Ok(part)=>part })
}

/// blocks of sixteen, each one load and one store; fewer letters lie in the code, more are copied
fn constant(text: &str) -> proc_macro2::TokenStream {
    use proc_macro2::Literal;
    if !matches!(text.len(), 5..=64) {
        return quote::quote!(#text);
    }
    let size = text.len().next_multiple_of(16);
    let text = Literal::byte_string(text.as_bytes());
    quote::quote_spanned! {proc_macro2::Span::mixed_site()=> {
        struct __Text;
        impl ::tent::write::Tells<#size> for __Text {
            const TEXT: ::tent::write::Fixed<#size> = ::tent::write::Fixed::new(#text);
        }
        ::tent::write::Told::<__Text, #size>::NEW
    }}
}

fn is_jump(tokens: proc_macro2::TokenStream) -> bool {
    use proc_macro2::TokenTree;
    tokens.into_iter().any(|t| match t {
        TokenTree::Group(group) => is_jump(group.stream()),
        TokenTree::Ident(word) => word == "break" || word == "continue" || word == "return",
        TokenTree::Punct(p) => p.as_char() == '?',
        _ => false,
    })
}
