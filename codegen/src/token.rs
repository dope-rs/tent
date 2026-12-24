use proc_macro2::token_stream;
use std::iter;

pub(super) enum Token {
    Ident(String),
    Punct(char),
    Literal(proc_macro2::Literal),
    Group(proc_macro2::Group),
}

impl Token {
    fn from_tree(tree: proc_macro2::TokenTree) -> Self {
        match tree {
            proc_macro2::TokenTree::Ident(ident) => Self::Ident(ident.to_string()),
            proc_macro2::TokenTree::Punct(punct) => Self::Punct(punct.as_char()),
            proc_macro2::TokenTree::Literal(literal) => Self::Literal(literal),
            proc_macro2::TokenTree::Group(group) => Self::Group(group),
        }
    }

    pub(super) fn describe(self) -> String {
        match self {
            Self::Ident(text) => text,
            Self::Literal(literal) => literal.to_string(),
            Self::Group(group) => group.to_string(),
            Self::Punct(ch) => ch.to_string(),
        }
    }
}

pub(super) struct Line<'a> {
    pub(super) num: usize,
    pub(super) level: usize,
    pub(super) text: &'a str,
}

pub(super) struct Lines<'a>(iter::Enumerate<std::str::Lines<'a>>);

impl<'a> Lines<'a> {
    pub(super) fn new(input: &'a str) -> Self {
        Self(input.lines().enumerate())
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = Line<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        for (idx, raw) in &mut self.0 {
            let text = raw.trim_start();
            if !text.is_empty() && !text.starts_with('/') {
                return Some(Line {
                    num: idx + 1,
                    level: raw.len() - text.len(),
                    text: text.trim_end(),
                });
            }
        }
        None
    }
}

pub(super) fn stream(
    text: &str,
    num: usize,
    language: &str,
) -> Result<proc_macro2::TokenStream, String> {
    match text.parse::<proc_macro2::TokenStream>() {
        Ok(tokens) => Ok(tokens),
        Err(error) => Err(format!(
            "{language} line {num}: failed to tokenize: {error}"
        )),
    }
}

pub(super) struct Tokens(pub(super) token_stream::IntoIter);

impl Iterator for Tokens {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        Some(Token::from_tree(self.0.next()?))
    }
}
