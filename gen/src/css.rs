use crate::{token, tree};

pub(super) enum Css {
    Rule {
        names: Vec<String>,
        children: Vec<Self>,
    },
    Declaration {
        property: String,
        value: String,
    },
}

/// how far a line has been read
enum State {
    StandBy,
    Prefix(char),
    Selector(String),
    Accumulated(String),
    Punctuated(String),
    Value(String),
    Done(Css),
}

impl tree::Nest for Css {
    fn adopt(&mut self, children: Vec<Css>) -> Result<(), String> {
        match self {
            Self::Rule { children: slot, .. } => *slot = children,
            Self::Declaration { property, .. } => {
                return Err(format!(
                    "CSS: declaration `{property}` cannot have children"
                ));
            }
        }
        Ok(())
    }
}

impl Css {
    pub(super) fn emit(input: &str) -> Result<proc_macro2::TokenStream, String> {
        use crate::{token::Lines, tree::Tree};
        let mut vars = Vec::new();
        let mut content = Vec::new();
        for line in Lines::new(input) {
            if let Some(rest) = line.text.strip_prefix('$')
                && let Some((name, value)) = rest.split_once(':')
            {
                use std::cmp::Reverse;
                let name = name.trim();
                vars.push((
                    Reverse(name.len()),
                    line.num,
                    format!("${name}"),
                    value.trim(),
                ));
            } else {
                content.push(line);
            }
        }
        vars.sort_unstable();

        let mut nodes = Tree::new();
        for line in content {
            use crate::token::stream;
            use std::borrow::Cow;
            let mut text = Cow::Borrowed(line.text);
            for (_, _, name, value) in &vars {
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
            let tokens = stream(&text, num, "CSS")?;
            if !tokens.is_empty() {
                match Self::parse(token::Tokens(tokens.into_iter())) {
                    Ok(item) => nodes.push(&line, item)?,
                    Err(error) => return Err(format!("CSS line {num}: {error}")),
                }
            }
        }
        let mut css = String::new();
        Self::render(nodes.finish()?, &[], &mut css)?;
        Ok(quote::quote! { #css })
    }

    fn parse(tokens: token::Tokens) -> Result<Self, String> {
        let mut names = Vec::new();
        let mut state = State::StandBy;
        for token in tokens {
            use crate::{text::dashed, token::Token};
            state = match (state, token) {
                (State::StandBy, Token::Punct('@')) => State::Prefix('@'),
                (State::StandBy, Token::Ident(ident)) => State::Selector(ident),
                (State::StandBy, Token::Punct(p @ ('.' | '#' | '&'))) => {
                    State::Punctuated(p.to_string())
                }
                (State::Prefix(prefix), Token::Ident(ident)) => {
                    State::Selector(format!("{prefix}{}", dashed(ident)))
                }
                (State::Selector(sel), Token::Punct('.')) => State::Punctuated(format!("{sel} .")),
                (State::Selector(name) | State::Accumulated(name), Token::Punct(',')) => {
                    names.push(name);
                    State::Punctuated(String::new())
                }
                (State::Selector(sel), Token::Punct(':')) => State::Value(sel),
                (State::Value(property), Token::Literal(value)) => State::Done(Self::Declaration {
                    property: dashed(property),
                    value: Self::quoted(value)?,
                }),
                (State::Selector(prev), Token::Literal(lit)) => {
                    State::Accumulated(format!("{prev} {}", Self::quoted(lit)?))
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
        match state {
            State::Done(item) => Ok(item),
            State::Selector(name) | State::Accumulated(name) => {
                names.push(name);
                Ok(Self::Rule {
                    names,
                    children: Vec::new(),
                })
            }
            _ => Err("CSS: incomplete line".to_string()),
        }
    }

    fn quoted(literal: proc_macro2::Literal) -> Result<String, String> {
        use crate::text::unquote;
        match unquote(&literal) {
            Some(value) => Ok(value),
            None => Err(format!("CSS: unexpected `{literal}`")),
        }
    }

    fn render(items: Vec<Self>, parents: &[String], out: &mut String) -> Result<(), String> {
        let mut decls = Vec::new();
        for item in items {
            match item {
                Self::Rule { names, children } => {
                    if children.is_empty() {
                        continue;
                    }
                    if matches!(names.first(), Some(name) if name.starts_with("@media")) {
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
}
