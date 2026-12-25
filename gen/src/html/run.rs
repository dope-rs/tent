use crate::{html, html::field};
use std::mem;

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
        nodes: Vec<html::Node<'_>>,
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
            use ::tent::{Maybe as _,Template as _,Value as _};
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

    /// what stands in front of a value; if that may jump away, it is written before
    fn front(&mut self, expr: &proc_macro2::TokenStream) -> proc_macro2::TokenStream {
        if is_jump(expr.clone()) {
            self.flush();
        }
        self.text();
        if self.parts.is_empty() {
            quote::quote!("")
        } else {
            mem::take(&mut self.parts)
        }
    }

    fn step(&mut self, call: proc_macro2::TokenStream) {
        self.steps.push(call);
        self.parts = quote::quote_spanned!(proc_macro2::Span::mixed_site()=>__part);
    }

    fn value(
        &mut self,
        front: proc_macro2::TokenStream,
        value: proc_macro2::TokenStream,
        set: proc_macro2::TokenStream,
    ) {
        let site = proc_macro2::Span::mixed_site();
        let error = match self.mode {
            html::Mode::Fails => quote::quote!(Self::Error),
            _ => quote::quote!(::core::convert::Infallible),
        };
        let call = self.check(quote::quote_spanned! {site=>
            #value.stitch::<{#set},_,_,#error>(#front,__tent,&mut ::core::default::Default::default())
        });
        self.step(match self.mode {
            html::Mode::Fails => quote::quote!(#call?),
            _ => sure(call),
        });
    }

    fn piece(
        &mut self,
        piece: html::Piece<'_>,
        place: html::Place,
        line: usize,
    ) -> Result<(), String> {
        let (code, set) = match piece {
            html::Piece::Text(text) => return self.put(text, place, line),
            html::Piece::Value(code) => (code, letters(place, line)?),
            html::Piece::Raw(code) => (code, quote::quote!(::tent::RAW)),
        };
        let front = self.front(&code);
        self.value(front, quote::quote!((#code)), set);
        Ok(())
    }

    /// an attribute, in which a value has to be of the kind that its sign asks for
    fn field(&mut self, field: field::Field<'_>, line: usize) -> Result<(), String> {
        use crate::html::field::Form;
        let name = field.name;
        let site = proc_macro2::Span::mixed_site();
        match field.form {
            Form::Bare => self.text.push_str(&format!(" {name}")),
            Form::Value(quote, pieces) => {
                self.text.push_str(&format!(" {name}={quote}"));
                for (piece, place) in pieces {
                    let (code, set) = match piece {
                        html::Piece::Text(text) => {
                            self.text.push_str(text);
                            continue;
                        }
                        html::Piece::Value(code) => (code, letters(place, line)?),
                        html::Piece::Raw(code) => (code, quote::quote!(::tent::RAW)),
                    };
                    let fits = fits(
                        quote::quote!(Value),
                        &format!(
                            "line {line}: `{name}=` takes a text or a number, and `{{Self}}` is neither"
                        ),
                        &format!(
                            "`{name}?(..)` is there or not, and a word is a text: `(if .. {{{{ \"true\" }}}} else {{{{ \"false\" }}}})`"
                        ),
                    );
                    let front = self.front(&code);
                    self.value(front, quote::quote!(#fits(&(#code))), set);
                }
                self.text.push(quote);
            }
            Form::Maybe(code, place) => {
                let set = letters(place, line)?;
                let fits = fits(
                    quote::quote!(Maybe),
                    &format!(
                        "line {line}: `{name}?(..)` takes a `bool`, or an `Option` of a text or a number, and `{{Self}}` is neither"
                    ),
                    &format!("a value that is always there stands behind `{name}=`"),
                );
                let front = self.front(&code);
                let bare = constant(&format!(" {name}"));
                let open = constant(&format!(" {name}=\""));
                self.step(quote::quote_spanned! {site=>
                    (#front,#fits(&(#code)).stand::<{#set}>(#bare,#open,&mut ::core::default::Default::default()))
                });
            }
        }
        Ok(())
    }

    /// a text as its author wrote it, unless it ends the element that it stands in
    fn put(&mut self, text: &str, place: html::Place, line: usize) -> Result<(), String> {
        let start = self.text.len();
        self.text.push_str(text);
        let html::Place::Code(tag) = place else {
            return Ok(());
        };
        let end = format!("</{tag}");
        let near = &self.text.as_bytes()[start.saturating_sub(end.len() - 1)..];
        let mut parts = near.windows(end.len());
        if parts.any(|part| part.eq_ignore_ascii_case(end.as_bytes())) {
            return Err(format!(
                "line {line}: escape the < in {end} inside {tag} text"
            ));
        }
        Ok(())
    }

    fn collect(&mut self, nodes: Vec<html::Node<'_>>, place: html::Place) -> Result<(), String> {
        let (mut is_if, mut is_row) = (false, false);
        for node in nodes {
            let (was_if, was_row) = (mem::take(&mut is_if), mem::take(&mut is_row));
            match node {
                html::Node::Row(text, line) => {
                    if was_row {
                        self.text.push('\n');
                    }
                    self.put(text, place, line)?;
                    is_row = true;
                }
                html::Node::Piece(piece, line) => self.piece(piece, place, line)?,
                html::Node::Let(code) => {
                    self.flush();
                    self.code.extend(quote::quote!(#code;));
                }
                html::Node::Block(block) => {
                    use crate::html::Kind;
                    if matches!(block.kind, Kind::Else | Kind::ElseIf) && !was_if {
                        return Err(format!("line {}: expected if before else", block.line));
                    }
                    is_if = matches!(block.kind, Kind::If | Kind::ElseIf);
                    self.block(block, place)?;
                }
                html::Node::Element(element) => self.element(element, place)?,
            }
        }
        Ok(())
    }

    fn block(&mut self, block: html::Block<'_>, place: html::Place) -> Result<(), String> {
        if block.contents.is_empty() {
            return Err(format!("line {}: expected an indented block", block.line));
        }
        self.flush();
        let mut body = Self::new(self.mode);
        body.collect(block.contents, place)?;
        body.flush();
        let (head, code) = (block.head, body.code);
        self.code.extend(quote::quote!(#head { #code }));
        Ok(())
    }

    fn element(&mut self, element: html::Element<'_>, place: html::Place) -> Result<(), String> {
        use crate::html::is_void;
        let html::Element {
            line,
            tag,
            fields,
            contents,
        } = element;
        if let html::Place::Code(name) = place {
            return Err(format!(
                "line {line}: {name} holds text alone, which stands behind |"
            ));
        }
        self.text.push('<');
        self.text.push_str(tag);
        for field in fields {
            self.field(field, line)?;
        }
        self.text.push('>');
        if is_void(tag) {
            return Ok(());
        }
        let inner = match tag.to_ascii_lowercase().as_str() {
            "script" => html::Place::Code("script"),
            "style" => html::Place::Code("style"),
            "xmp" | "iframe" | "noembed" | "noframes" | "noscript" | "plaintext" | "textarea"
            | "title" => html::Place::Attr,
            _ => place,
        };
        self.collect(contents, inner)?;
        self.text.push_str("</");
        self.text.push_str(tag);
        self.text.push('>');
        Ok(())
    }
}

/// which letters a value keeps in its place
fn letters(place: html::Place, line: usize) -> Result<proc_macro2::TokenStream, String> {
    match place {
        html::Place::Text => Ok(quote::quote!(::tent::TEXT)),
        html::Place::Attr => Ok(quote::quote!(::tent::ATTR)),
        html::Place::Url => Ok(quote::quote!(::tent::URL)),
        html::Place::Code(name) => Err(format!(
            "line {line}: for {name}, read the value from a data-.. attribute or use !{{..}} with text already safe here"
        )),
    }
}

/// a function that takes values of one kind alone, and says to the author at which attribute another one stands
fn fits(kind: proc_macro2::TokenStream, message: &str, label: &str) -> proc_macro2::TokenStream {
    quote::quote_spanned! {proc_macro2::Span::mixed_site()=> {
        #[diagnostic::on_unimplemented(message = #message, label = #label)]
        trait __Fits: ::tent::#kind {}
        #[diagnostic::do_not_recommend]
        impl<T: ::tent::#kind + ?Sized> __Fits for T {}
        fn __fits<T: __Fits + ?Sized>(value: &T) -> &(impl ::tent::#kind + ?Sized) {
            value
        }
        __fits
    }}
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
