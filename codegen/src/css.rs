use std::borrow::Cow;
use std::cmp::Reverse;

use proc_macro2::{Literal, TokenStream};
use quote::quote;

use crate::Language;
use crate::indent::IndentNode;
use crate::text;
use crate::token::{self, Token};

pub(super) enum Item {
    Node {
        names: Vec<String>,
        children: Vec<Self>,
    },
    Declaration {
        property: String,
        value: String,
    },
}

impl Item {
    fn scope(parents: &[String], names: Vec<String>) -> Vec<String> {
        if parents.is_empty() {
            return names;
        }
        let mut scoped = Vec::new();
        for parent in parents {
            for name in &names {
                let mut selector = String::with_capacity(parent.len() + name.len() + 1);
                selector.push_str(parent);
                if let Some(rest) = name.strip_prefix('&') {
                    selector.push_str(rest);
                } else {
                    selector.push(' ');
                    selector.push_str(name);
                }
                scoped.push(selector);
            }
        }
        scoped
    }

    fn open(names: &[String], out: &mut String) {
        for (index, name) in names.iter().enumerate() {
            if index != 0 {
                out.push_str(", ");
            }
            out.push_str(name);
        }
        out.push_str(" {");
    }

    fn render(items: Vec<Self>, parents: &[String], out: &mut String) -> Result<(), String> {
        let mut decls = Vec::new();
        for item in items {
            match item {
                Self::Node { names, children } => {
                    if children.is_empty() {
                        continue;
                    }
                    if names.first().is_some_and(|name| name.starts_with("@media")) {
                        Self::open(&names, out);
                        Self::render(children, parents, out)?;
                        out.push('}');
                    } else {
                        Self::render(children, &Self::scope(parents, names), out)?;
                    }
                }
                Self::Declaration { property, value } => decls.push((property, value)),
            }
        }
        if !decls.is_empty() {
            if parents.is_empty() {
                return Err("CSS: top-level declaration".to_string());
            }
            Self::open(parents, out);
            for (property, value) in decls {
                out.push_str(&property);
                out.push_str(": ");
                out.push_str(&value);
                out.push(';');
            }
            out.push('}');
        }
        Ok(())
    }
}

pub(super) struct Node {
    level: usize,
    item: Item,
}

impl IndentNode for Node {
    type Output = Item;

    fn level(&self) -> usize {
        self.level
    }

    fn try_finish(siblings: Vec<Self>) -> Result<Vec<Item>, String> {
        Ok(siblings.into_iter().rev().map(|node| node.item).collect())
    }

    fn try_adopt(&mut self, children: Vec<Item>) -> Result<(), String> {
        match &mut self.item {
            Item::Node { children: slot, .. } => *slot = children,
            Item::Declaration { property, .. } => {
                return Err(format!(
                    "CSS: declaration `{property}` cannot have children"
                ));
            }
        }
        Ok(())
    }
}

enum State {
    StandBy,
    Prefix(char),
    Selector(String),
    Accumulated(String),
    Punctuated(String),
    Value(String),
    Done(Item),
}

impl Node {
    fn parse(level: usize, tokens: Vec<Token>) -> Result<Self, String> {
        let quoted = |literal: Literal| {
            text::unquote(&literal).ok_or_else(|| format!("CSS: unexpected `{literal}`"))
        };
        let mut names = Vec::new();
        let mut state = State::StandBy;
        for token in tokens {
            state = match (state, token) {
                (State::StandBy, Token::Punct('@')) => State::Prefix('@'),
                (State::StandBy, Token::Ident(ident)) => State::Selector(ident),
                (State::StandBy, Token::Punct(p @ ('.' | '#' | '&'))) => {
                    State::Punctuated(p.to_string())
                }
                (State::Prefix(prefix), Token::Ident(ident)) => {
                    State::Selector(format!("{prefix}{}", text::dashed(&ident)))
                }
                (State::Selector(sel), Token::Punct('.')) => State::Punctuated(format!("{sel} .")),
                (State::Selector(name) | State::Accumulated(name), Token::Punct(',')) => {
                    names.push(name);
                    State::Punctuated(String::new())
                }
                (State::Selector(sel), Token::Punct(':')) => State::Value(sel),
                (State::Value(property), Token::Literal(value)) => State::Done(Item::Declaration {
                    property: text::dashed(&property),
                    value: quoted(value)?,
                }),
                (State::Selector(prev), Token::Literal(lit)) => {
                    State::Accumulated(format!("{prev} {}", quoted(lit)?))
                }
                (State::Selector(prev) | State::Accumulated(prev), Token::Ident(ident)) => {
                    State::Accumulated(format!("{prev} {ident}"))
                }
                (State::Punctuated(prev), Token::Ident(ident)) => {
                    State::Accumulated(format!("{prev}{ident}"))
                }
                (State::Accumulated(prev), Token::Punct('-')) => {
                    State::Punctuated(format!("{prev}-"))
                }
                (State::Accumulated(prev), Token::Punct(p)) => {
                    State::Punctuated(format!("{prev} {p}"))
                }
                (State::Punctuated(prev), Token::Punct(p)) => {
                    State::Punctuated(format!("{prev}{p}"))
                }
                (State::Selector(prev), Token::Group(group))
                | (State::Accumulated(prev), Token::Group(group))
                | (State::Punctuated(prev), Token::Group(group)) => {
                    State::Accumulated(format!("{prev}{group}"))
                }
                (_, token) => {
                    return Err(format!("CSS: unexpected `{}`", token.describe()));
                }
            };
        }

        let item = match state {
            State::Done(item) => item,
            State::Selector(name) | State::Accumulated(name) => {
                names.push(name);
                Item::Node {
                    names,
                    children: Vec::new(),
                }
            }
            _ => return Err("CSS: incomplete line".to_string()),
        };
        Ok(Self { level, item })
    }
}

pub(super) struct Css;

impl Language for Css {
    type Line = Node;
    type Tree = Item;

    fn parse(input: &str) -> Result<Vec<Node>, String> {
        let mut vars = Vec::new();
        let mut content = Vec::new();
        for line in token::lines(input) {
            if let Some(rest) = line.text.strip_prefix('$')
                && let Some((name, value)) = rest.split_once(':')
            {
                vars.push((format!("${}", name.trim()), value.trim()));
            } else {
                content.push(line);
            }
        }
        vars.sort_by_key(|v| Reverse(v.0.len()));

        let mut nodes = Vec::new();
        for line in content {
            let mut text = Cow::Borrowed(line.text);
            for (name, value) in &vars {
                let Some((head, tail)) = text.split_once(name) else {
                    continue;
                };
                let mut out = String::with_capacity(head.len() + value.len() + tail.len());
                out.push_str(head);
                for part in tail.split(name) {
                    out.push_str(value);
                    out.push_str(part);
                }
                text = Cow::Owned(out);
            }
            let num = line.num;
            let tokens = token::parse(&text).map_err(|e| format!("CSS line {num}: {e}"))?;
            if tokens.is_empty() {
                continue;
            }
            nodes
                .push(Node::parse(line.level, tokens).map_err(|e| format!("CSS line {num}: {e}"))?);
        }
        Ok(nodes)
    }

    fn emit_markup(roots: Vec<Item>) -> Result<TokenStream, String> {
        let mut css = String::new();
        Item::render(roots, &[], &mut css)?;
        Ok(quote! { #css })
    }
}
