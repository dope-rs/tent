use proc_macro2::TokenStream;

use crate::Language;
use crate::indent::IndentNode;
use crate::text;
use crate::token::{self, Token};

mod content;
use content::{Content, Tail, Value};

enum Line {
    Content(Content),
    Else {
        condition: Option<TokenStream>,
        contents: Vec<Content>,
    },
}

pub(super) struct Node {
    level: usize,
    content: Line,
}

impl IndentNode for Node {
    type Output = Content;

    fn level(&self) -> usize {
        self.level
    }

    fn try_adopt(&mut self, children: Vec<Content>) -> Result<(), String> {
        let slot = match &mut self.content {
            Line::Content(Content::Element { contents, .. }) if contents.is_empty() => contents,
            Line::Content(Content::For { contents, .. } | Content::If { contents, .. })
            | Line::Else { contents, .. } => contents,
            _ => return Err("HTML: this line cannot hold a nested block".to_string()),
        };
        *slot = children;
        Ok(())
    }

    fn try_finish(siblings: Vec<Self>) -> Result<Vec<Content>, String> {
        let mut out = Vec::with_capacity(siblings.len());
        let mut tail = None;
        for node in siblings {
            match node.content {
                Line::Content(mut content) => {
                    if let Content::If {
                        else_branch: slot, ..
                    } = &mut content
                    {
                        *slot = tail.take();
                    } else if tail.is_some() {
                        return Err("HTML: else without a preceding if".to_string());
                    }
                    out.push(content);
                }
                Line::Else {
                    condition: cond,
                    contents,
                } => {
                    let branch = match cond {
                        Some(cond) => Tail::If {
                            condition: cond,
                            contents,
                            else_branch: tail.take(),
                        },
                        None => {
                            if tail.is_some() {
                                return Err("HTML: else without a preceding if".to_string());
                            }
                            Tail::Else { contents }
                        }
                    };
                    tail = Some(Box::new(branch));
                }
            }
        }
        if tail.is_some() {
            return Err("HTML: else without a preceding if".to_string());
        }
        out.reverse();
        Ok(out)
    }
}

enum State {
    StandBy,
    HasTag,
    PropertyValue(String),
    ClassName,
    Id,
    Done(Content),
}

pub(super) struct Html;

impl Html {
    pub(super) fn emit_into(
        roots: Vec<Content>,
        output: TokenStream,
    ) -> Result<TokenStream, String> {
        Ok(Self::root(roots)?.to_output(output))
    }

    pub(super) fn emit_owned(
        roots: Vec<Content>,
        capacity: TokenStream,
    ) -> Result<TokenStream, String> {
        Ok(Self::root(roots)?.to_markup(Some(capacity)))
    }

    fn attr_name(name: &str) -> String {
        if name == "viewBox" {
            name.to_string()
        } else {
            text::dashed(name)
        }
    }

    fn directive(num: usize, level: usize, trimmed: &str) -> Result<Option<Node>, String> {
        let expr = |text: &str| {
            text.trim()
                .parse::<TokenStream>()
                .map_err(|error| format!("HTML line {num}: failed to tokenize: {error}"))
        };
        let content = if let Some(rest) = trimmed.strip_prefix("- for ") {
            let (var, iter) = rest.split_once(" in ").ok_or_else(|| {
                format!("HTML line {num}: `- for VAR in EXPR` expected, got `{trimmed}`")
            })?;
            Line::Content(Content::For {
                var: expr(var)?,
                iter: expr(iter)?,
                contents: Vec::new(),
            })
        } else if let Some(rest) = trimmed.strip_prefix("- else if ") {
            Line::Else {
                condition: Some(expr(rest)?),
                contents: Vec::new(),
            }
        } else if trimmed == "- else" {
            Line::Else {
                condition: None,
                contents: Vec::new(),
            }
        } else if let Some(rest) = trimmed.strip_prefix("- if ") {
            Line::Content(Content::If {
                condition: expr(rest)?,
                contents: Vec::new(),
                else_branch: None,
            })
        } else if let Some(rest) = trimmed.strip_prefix("| ") {
            Line::Content(Content::Text(Value::Static(rest.to_string())))
        } else {
            return Ok(None);
        };
        Ok(Some(Node { level, content }))
    }

    fn parse_tag(tokens: Vec<Token>) -> Result<Content, String> {
        let mut state = State::StandBy;
        let mut tag: Option<String> = None;
        let mut classes: Vec<String> = Vec::new();
        let mut props = Vec::new();
        let mut contents: Vec<Content> = Vec::new();

        let mut tokens = tokens.into_iter().peekable();
        while let Some(mut token) = tokens.next() {
            if matches!(token, Token::Punct('!'))
                && let Some(group) = tokens.next_if_map(|next| match next {
                    Token::Group(group) => Ok(group),
                    other => Err(other),
                })
            {
                token = Token::RawGroup(group.stream());
            }
            state = match (state, token) {
                (State::StandBy, Token::Ident(ident)) => {
                    tag = Some(ident);
                    State::HasTag
                }
                (State::StandBy, Token::Literal(lit)) => {
                    State::Done(Content::Text(Value::from_literal(lit)))
                }
                (State::StandBy, Token::Group(group)) => {
                    State::Done(Content::Text(Value::from_tokens(group.stream())))
                }
                (State::StandBy, Token::RawGroup(group)) => State::Done(Content::RawText(group)),
                (State::StandBy, Token::Punct('.')) => {
                    tag = Some("div".to_string());
                    State::ClassName
                }
                (State::StandBy, Token::Punct('#')) => {
                    tag = Some("div".to_string());
                    State::Id
                }
                (State::HasTag, Token::Punct('.')) => State::ClassName,
                (State::HasTag, Token::Punct('#')) => State::Id,
                (State::HasTag, Token::Ident(ident)) => {
                    let name = Self::attr_name(&ident);
                    if tokens
                        .next_if(|tok| matches!(tok, Token::Punct('=')))
                        .is_some()
                    {
                        State::PropertyValue(name)
                    } else {
                        props.push((name, None));
                        State::HasTag
                    }
                }
                (State::PropertyValue(name), Token::Literal(lit)) => {
                    props.push((name, Some(Value::from_literal(lit))));
                    State::HasTag
                }
                (State::PropertyValue(name), Token::Group(group)) => {
                    let inner = group.stream();
                    let value = (!inner.is_empty()).then(|| Value::from_tokens(inner));
                    props.push((name, value));
                    State::HasTag
                }
                (State::HasTag, Token::Literal(lit)) => {
                    contents.push(Content::Text(Value::from_literal(lit)));
                    State::HasTag
                }
                (State::HasTag, Token::Group(group)) => {
                    contents.push(Content::Text(Value::from_tokens(group.stream())));
                    State::HasTag
                }
                (State::HasTag, Token::RawGroup(group)) => {
                    contents.push(Content::RawText(group));
                    State::HasTag
                }
                (State::ClassName, Token::Ident(ident)) => {
                    classes.push(ident);
                    State::HasTag
                }
                (State::Id, Token::Ident(ident)) => {
                    props.push(("id".to_string(), Some(Value::Static(ident))));
                    State::HasTag
                }
                (_, token) => return Err(format!("HTML: unexpected `{}`", token.describe())),
            };
        }

        if let State::Done(content) = state {
            return Ok(content);
        }
        let tag = tag.ok_or_else(|| "HTML: line has no tag".to_string())?;
        Ok(Content::Element {
            tag,
            classes,
            properties: props,
            contents,
        })
    }

    fn root(mut roots: Vec<Content>) -> Result<Content, String> {
        if roots.len() > 1 {
            Ok(Content::Fragment(roots))
        } else {
            roots
                .pop()
                .ok_or_else(|| "HTML: empty template".to_string())
        }
    }
}

impl Language for Html {
    type Line = Node;
    type Tree = Content;

    fn parse(input: &str) -> Result<Vec<Node>, String> {
        let mut nodes = Vec::new();
        for line in token::lines(input) {
            if let Some(node) = Self::directive(line.num, line.level, line.text)? {
                nodes.push(node);
                continue;
            }
            let tokens =
                token::parse(line.text).map_err(|e| format!("HTML line {}: {e}", line.num))?;
            if tokens.is_empty() {
                continue;
            }
            let content =
                Self::parse_tag(tokens).map_err(|e| format!("HTML line {}: {e}", line.num))?;
            nodes.push(Node {
                level: line.level,
                content: Line::Content(content),
            });
        }
        Ok(nodes)
    }

    fn emit_markup(roots: Vec<Content>) -> Result<TokenStream, String> {
        Ok(Self::root(roots)?.to_markup(None))
    }
}
