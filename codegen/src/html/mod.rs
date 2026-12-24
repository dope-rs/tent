use crate::{token, tree};
use std::iter;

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

enum Node {
    Element {
        tag: String,
        classes: Vec<String>,
        props: Vec<(String, Place, Vec<Self>)>,
        contents: Vec<Self>,
    },
    Text(String, usize),
    Expr(proc_macro2::TokenStream, bool, usize),
    Let(proc_macro2::TokenStream),
    Block {
        line: usize,
        kind: Kind,
        head: proc_macro2::TokenStream,
        contents: Vec<Self>,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Text,
    Attr,
    Url,
    Code(&'static str),
}

fn field(tag: &str, name: String) -> (String, Place) {
    let lower = name.to_ascii_lowercase();
    let place = match lower.as_str() {
        "href" | "src" | "action" | "formaction" | "poster" | "cite" | "xlink:href" => Place::Url,
        "data" if tag.eq_ignore_ascii_case("object") => Place::Url,
        "style" => Place::Code("a style attribute"),
        "srcdoc" => Place::Code("srcdoc"),
        _ if lower.starts_with("on") => Place::Code("an event attribute"),
        _ if name == "viewBox" => return (name, Place::Attr),
        _ => {
            use crate::text::dashed;
            return (dashed(name), Place::Attr);
        }
    };
    (name, place)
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

fn block(text: &str, line: usize) -> Result<Node, String> {
    use syn::Stmt;
    let head = token::stream(text, line, "HTML")?;
    let kind = match text.split_whitespace().next() {
        Some("let") => {
            syn::parse2::<Stmt>(quote::quote!(#head;))
                .map_err(|e| format!("HTML line {line}: expected let binding: {e}"))?;
            return Ok(Node::Let(head));
        }
        Some("for") => Kind::Loop,
        Some("if") => Kind::If,
        Some("match") => Kind::Match,
        Some("else") if text == "else" => Kind::Else,
        Some("else") => Kind::ElseIf,
        _ if text.ends_with("=>") => Kind::Arm,
        _ => {
            return Err(format!(
                "HTML line {line}: expected for, if, else, let or match"
            ));
        }
    };
    let check = match kind {
        Kind::ElseIf | Kind::Else => quote::quote!(if true {} #head {}),
        Kind::Arm => quote::quote!(match () { #head {} }),
        _ => quote::quote!(#head {}),
    };
    syn::parse2::<Stmt>(check)
        .map_err(|e| format!("HTML line {line}: expected control expression: {e}"))?;
    Ok(Node::Block {
        line,
        kind,
        head,
        contents: Vec::new(),
    })
}

impl tree::Nest for Node {
    fn adopt(&mut self, children: Vec<Self>) -> Result<(), String> {
        match self {
            Self::Element { contents, .. } if contents.is_empty() => *contents = children,
            Self::Block { contents, .. } => *contents = children,
            _ => return Err("expected a parent tag or a control block".into()),
        }
        Ok(())
    }
}

fn expr(code: proc_macro2::TokenStream, raw: bool, line: usize) -> Result<Node, String> {
    use syn::Expr;
    syn::parse2::<Expr>(code.clone()).map_err(|err| format!("expected expression: {err}"))?;
    Ok(Node::Expr(code, raw, line))
}

fn value(
    part: token::Token,
    tokens: &mut iter::Peekable<token::Tokens>,
    line: usize,
) -> Result<Option<Node>, String> {
    use crate::text::unquote;
    match part {
        token::Token::Literal(lit) => match unquote(&lit) {
            Some(text) => Ok(Some(Node::Text(text, line))),
            None => expr(quote::quote!(#lit), false, line).map(Some),
        },
        token::Token::Punct('!') => {
            use proc_macro2::Delimiter;
            if let Some(token::Token::Group(group)) = tokens.next()
                && group.delimiter() == Delimiter::Brace
            {
                expr(group.stream(), true, line).map(Some)
            } else {
                Err("expected !{expression}".into())
            }
        }
        token::Token::Group(group) if group.stream().is_empty() => Ok(None),
        token::Token::Group(group) => expr(group.stream(), false, line).map(Some),
        other => Err(format!("expected value, got {}", other.describe())),
    }
}

fn tag(tokens: token::Tokens, line: usize) -> Result<Node, String> {
    let mut tokens = tokens.peekable();
    let tag = match tokens.next_if(|t| !matches!(t, token::Token::Punct('.' | '#'))) {
        None => "div".into(),
        Some(token::Token::Ident(tag)) => tag,
        Some(part) => {
            let child = value(part, &mut tokens, line)?.ok_or("expected a nonempty expression")?;
            return match tokens.next() {
                None => Ok(child),
                Some(extra) => Err(format!("expected end of line, got {}", extra.describe())),
            };
        }
    };
    let mut classes = Vec::new();
    let mut props = Vec::new();
    let mut contents = Vec::new();
    while let Some(part) = tokens.next() {
        match part {
            token::Token::Punct(mark @ ('.' | '#')) => {
                let Some(token::Token::Ident(ident)) = tokens.next() else {
                    return Err(format!("expected name after {mark}"));
                };
                if mark == '.' {
                    classes.push(ident);
                } else {
                    props.push(("id".to_string(), Place::Attr, vec![Node::Text(ident, line)]));
                }
            }
            token::Token::Ident(mut ident) => {
                if ident.eq_ignore_ascii_case("xlink")
                    && matches!(tokens.peek(), Some(token::Token::Punct(':')))
                {
                    tokens.next();
                    let Some(token::Token::Ident(local)) = tokens.next() else {
                        return Err("expected name after xlink:".into());
                    };
                    ident.push(':');
                    ident.push_str(&local);
                }
                let (name, mut place) = field(&tag, ident);
                let mut parts = Vec::new();
                if matches!(tokens.peek(), Some(token::Token::Punct('='))) {
                    tokens.next();
                    let Some(part) = tokens.next() else {
                        return Err(format!("expected value for {name}"));
                    };
                    parts.extend(value(part, &mut tokens, line)?);
                    if place == Place::Url
                        && let [Node::Text(prefix, _)] = parts.as_slice()
                        && let Some(token::Token::Group(group)) =
                            tokens.next_if(|t| matches!(t, token::Token::Group(_)))
                    {
                        if prefix.bytes().any(|b| b > b' ') {
                            place = Place::Attr;
                        }
                        parts.push(expr(group.stream(), false, line)?);
                    }
                }
                props.push((name, place, parts));
            }
            part => contents
                .push(value(part, &mut tokens, line)?.ok_or("expected a nonempty expression")?),
        }
    }
    Ok(Node::Element {
        tag,
        classes,
        props,
        contents,
    })
}

pub(super) fn emit(input: &str, mode: Mode) -> Result<proc_macro2::TokenStream, String> {
    use crate::{html::run::Run, token::Lines, tree::Tree};
    let mut nodes = Tree::new();
    for line in Lines::new(input) {
        let num = line.num;
        let node = if let Some(text) = line.text.strip_prefix("| ") {
            Node::Text(text.to_owned(), num)
        } else if let Some(text) = line.text.strip_prefix("- ") {
            block(text, num)?
        } else {
            let code = token::stream(line.text, num, "HTML")?;
            if code.is_empty() {
                continue;
            }
            tag(token::Tokens(code.into_iter()), num)
                .map_err(|e| format!("HTML line {num}: {e}"))?
        };
        nodes.push(&line, node)?;
    }
    let nodes = nodes.finish()?;
    if nodes.is_empty() {
        return Err("HTML line 1: expected a template".into());
    }
    Run::new(mode).emit(nodes)
}
