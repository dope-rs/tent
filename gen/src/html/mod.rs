use crate::reader;
use std::iter;

mod field;
mod run;

/// what the code of a template gives
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    /// a `String` of its own
    Inline,
    /// a page that cannot fail
    Sure,
    /// a page that can
    Fails,
}

enum Node<'a> {
    Element(Element<'a>),
    /// a whole line of text
    Row(&'a str, usize),
    Piece(Piece<'a>, usize),
    Let(proc_macro2::TokenStream),
    Block(Block<'a>),
}

/// what stands on a line beside names
enum Piece<'a> {
    Text(&'a str),
    Value(proc_macro2::TokenStream),
    /// HTML that its author vouches for
    Raw(proc_macro2::TokenStream),
}

struct Element<'a> {
    line: usize,
    tag: &'a str,
    fields: Vec<field::Field<'a>>,
    contents: Vec<Node<'a>>,
}

struct Block<'a> {
    line: usize,
    kind: Kind,
    head: proc_macro2::TokenStream,
    contents: Vec<Node<'a>>,
}

/// what a value is where it stands
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Text,
    Attr,
    Url,
    Code(&'static str),
}

#[derive(PartialEq)]
enum Kind {
    Loop,
    If,
    ElseIf,
    Else,
    Match,
    Arm,
}

/// how a value begins, in or behind the name of an element
const VALUE: [char; 4] = ['"', '\'', '(', '!'];

/// an element without an end, in which nothing stands
fn is_void(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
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

fn block<'a>(code: &str, line: usize) -> Result<Node<'a>, String> {
    use syn::{Stmt, parse2};
    let code = code.trim_end();
    let head = code
        .parse::<proc_macro2::TokenStream>()
        .map_err(|e| format!("expected Rust: {e}"))?;
    let kind = match code.split_whitespace().next() {
        Some("let") => {
            parse2::<Stmt>(quote::quote!(#head;))
                .map_err(|e| format!("expected let binding: {e}"))?;
            return Ok(Node::Let(head));
        }
        Some("for") => Kind::Loop,
        Some("if") => Kind::If,
        Some("match") => Kind::Match,
        Some("else") if code == "else" => Kind::Else,
        Some("else") => Kind::ElseIf,
        _ if code.ends_with("=>") => Kind::Arm,
        _ => return Err("expected for, if, else, let or match".into()),
    };
    let check = match kind {
        Kind::ElseIf | Kind::Else => quote::quote!(if true {} #head {}),
        Kind::Arm => quote::quote!(match () { #head {} }),
        _ => quote::quote!(#head {}),
    };
    parse2::<Stmt>(check).map_err(|e| format!("expected control expression: {e}"))?;
    Ok(Node::Block(Block {
        line,
        kind,
        head,
        contents: Vec::new(),
    }))
}

impl<'a> Piece<'a> {
    /// a text in quotes, `(value)` or `!{html}`
    fn read(from: &mut reader::Reader<'a>) -> Result<Option<Self>, String> {
        Ok(Some(match from.rest.as_bytes() {
            [b'"' | b'\'', ..] => Self::Text(from.quoted()?),
            [b'(', ..] => Self::Value(from.code(')')?),
            [b'!', b'{', ..] => {
                from.is_past("!");
                Self::Raw(from.code('}')?)
            }
            _ => return Ok(None),
        }))
    }

    /// the pieces that touch each other
    fn all(from: &mut reader::Reader<'a>) -> Result<Vec<Self>, String> {
        let mut pieces = Vec::new();
        while let Some(piece) = Self::read(from)? {
            pieces.push(piece);
        }
        if pieces.is_empty() {
            return Err(from.lost("a text in quotes, (value) or !{html}"));
        }
        from.part()?;
        Ok(pieces)
    }
}

impl<'a> Node<'a> {
    /// takes what stands behind it on its line, and what stands deeper
    fn adopt(&mut self, nodes: Vec<Self>) -> Result<(), String> {
        let contents = match self {
            Self::Element(Element { tag, .. }) if is_void(tag) && !nodes.is_empty() => {
                return Err(format!("nothing stands in `{tag}`"));
            }
            Self::Element(Element { contents, .. }) | Self::Block(Block { contents, .. }) => {
                contents
            }
            _ => return Err("expected an element or a line of Rust above".into()),
        };
        contents.extend(nodes);
        Ok(())
    }

    /// the rest of the line, value by value
    fn values(from: &mut reader::Reader<'a>) -> Result<Vec<Self>, String> {
        let mut nodes = Vec::new();
        while !from.rest.is_empty() {
            let pieces = Piece::all(from)?.into_iter();
            nodes.extend(pieces.map(|piece| Self::Piece(piece, from.line)));
        }
        Ok(nodes)
    }

    fn element(from: &mut reader::Reader<'a>) -> Result<Self, String> {
        let line = from.line;
        let mut tag = "div";
        if !from.rest.starts_with(['.', '#']) {
            tag = from.label(".#/")?;
            if !tag.starts_with(|sign: char| sign.is_ascii_alphabetic()) {
                return Err(format!(
                    "`{tag}` is no element: a text stands in quotes or behind |"
                ));
            }
        }
        let mut node = Self::Element(Element {
            line,
            tag,
            fields: field::Field::all(from, tag)?,
            contents: Vec::new(),
        });
        node.adopt(Self::values(from)?)?;
        Ok(node)
    }

    fn read(mut from: reader::Reader<'a>) -> Result<Vec<Self>, String> {
        if from.rest.starts_with(VALUE) {
            return Self::values(&mut from);
        }
        let node = if from.is_past("- ") {
            block(from.rest, from.line)?
        } else if from.is_past("|") {
            if !from.is_past(" ") && !from.rest.is_empty() {
                return Err(from.lost("a blank"));
            }
            Self::Row(from.rest, from.line)
        } else {
            Self::element(&mut from)?
        };
        Ok(vec![node])
    }

    /// the lines that stand as deep as the next one, each with what stands deeper in it
    fn level(
        lines: &mut iter::Peekable<impl Iterator<Item = reader::Reader<'a>>>,
    ) -> Result<Vec<Self>, String> {
        let mut nodes = Vec::new();
        let depth = lines.peek().map_or("", |next| next.depth);
        while let Some(from) = lines.next_if(|next| next.depth == depth) {
            let line = from.line;
            nodes.extend(Self::read(from).map_err(|error| format!("line {line}: {error}"))?);
            if let Some(next) = lines.peek()
                && next.depth.len() > depth.len()
                && next.depth.starts_with(depth)
                && let Some(last) = nodes.last_mut()
            {
                let line = next.line;
                last.adopt(Self::level(lines)?)
                    .map_err(|error| format!("line {line}: {error}"))?;
            }
        }
        Ok(nodes)
    }
}

pub(super) fn emit(text: &str, mode: Mode) -> Result<proc_macro2::TokenStream, String> {
    use crate::html::run::Run;
    let mut lines = reader::Reader::lines(text).peekable();
    let nodes = Node::level(&mut lines)?;
    if let Some(next) = lines.next() {
        return Err(format!("line {}: no line above stands as deep", next.line));
    }
    if nodes.is_empty() {
        return Err("line 1: expected a template".into());
    }
    Run::new(mode).emit(nodes)
}
