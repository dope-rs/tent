use crate::{html, reader};

/// an attribute
pub(super) struct Field<'a> {
    pub(super) name: &'a str,
    pub(super) form: Form<'a>,
}

pub(super) enum Form<'a> {
    /// the name alone
    Bare,
    /// `name=..`: quotes that no text in the value has, and its pieces, each in its place
    Value(char, Vec<(html::Piece<'a>, html::Place)>),
    /// `name?(..)`: there or not
    Maybe(proc_macro2::TokenStream, html::Place),
}

impl<'a> Field<'a> {
    /// the attributes of an element: `.class` and `#id` for short, the others as in HTML
    pub(super) fn all(from: &mut reader::Reader<'a>, tag: &str) -> Result<Vec<Self>, String> {
        use crate::html::VALUE;
        let mut classes = Vec::new();
        let mut fields = Vec::new();
        while !from.rest.is_empty() && !from.rest.starts_with(VALUE) {
            if from.is_past(".") {
                if !classes.is_empty() {
                    classes.push(html::Piece::Text(" "));
                }
                classes.push(html::Piece::Text(from.label(".#")?));
            } else if from.is_past("#") {
                let id = html::Piece::Text(from.label(".#")?);
                fields.push(Self::new(tag, "id", vec![id])?);
            } else {
                fields.push(Self::read(from, tag)?);
            }
        }
        if !classes.is_empty() {
            fields.insert(0, Self::new(tag, "class", classes)?);
        }
        for (at, Self { name, .. }) in fields.iter().enumerate() {
            let mut others = fields[..at].iter();
            if others.any(|other| other.name.eq_ignore_ascii_case(name)) {
                return Err(format!(
                    "`{name}` stands twice, a browser takes the first alone"
                ));
            }
        }
        Ok(fields)
    }

    fn read(from: &mut reader::Reader<'a>, tag: &str) -> Result<Self, String> {
        let name = from.name("/")?;
        if name.starts_with(|sign: char| sign.is_ascii_digit()) {
            return Err(format!("`{name}` is no attribute: a text stands in quotes"));
        }
        if from.is_past("=") {
            return Self::new(tag, name, html::Piece::all(from)?);
        }
        let mut form = Form::Bare;
        if from.is_past("?") {
            if !from.rest.starts_with('(') {
                return Err(from.lost("a bracket behind ?"));
            }
            form = Form::Maybe(from.code(')')?, place(tag, name));
        }
        from.part()?;
        Ok(Self { name, form })
    }

    fn new(tag: &str, name: &'a str, pieces: Vec<html::Piece<'a>>) -> Result<Self, String> {
        let places = match place(tag, name) {
            html::Place::Url => address(&pieces)?,
            place => vec![place; pieces.len()],
        };
        let has = |quote| {
            let mut pieces = pieces.iter();
            pieces.any(|piece| matches!(piece, html::Piece::Text(text) if text.contains(quote)))
        };
        let quote = if has('"') { '\'' } else { '"' };
        if has(quote) {
            return Err(format!(
                "`{name}` has both quotes in it: write one as &quot;"
            ));
        }
        let form = Form::Value(quote, pieces.into_iter().zip(places).collect());
        Ok(Self { name, form })
    }
}

/// what a value in this attribute is
fn place(tag: &str, name: &str) -> html::Place {
    match name.to_ascii_lowercase().as_str() {
        "href" | "src" | "action" | "formaction" | "poster" | "cite" | "xlink:href" => {
            html::Place::Url
        }
        "data" if tag.eq_ignore_ascii_case("object") => html::Place::Url,
        "style" => html::Place::Code("a style attribute"),
        "srcdoc" => html::Place::Code("srcdoc"),
        small if small.starts_with("on") => html::Place::Code("an event attribute"),
        _ => html::Place::Attr,
    }
}

/// what a value is behind this text, which begins an address
fn behind(text: &str) -> html::Place {
    let text = text.trim_start_matches(|sign| sign <= ' ');
    match text.split_once(':') {
        _ if text.is_empty() => html::Place::Url,
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("javascript") => {
            html::Place::Code("a javascript: address")
        }
        _ => html::Place::Attr,
    }
}

/// a value that begins an address is looked at for its scheme, so none behind it may finish one
fn address(pieces: &[html::Piece<'_>]) -> Result<Vec<html::Place>, String> {
    let mut next = Some(html::Place::Url);
    let mut places = Vec::new();
    for piece in pieces {
        places.push(next.unwrap_or(html::Place::Attr));
        next = match (piece, next) {
            (html::Piece::Text(text), Some(html::Place::Url)) => Some(behind(text)),
            (html::Piece::Text(text), None) => match text.find([':', '/', '?', '#']) {
                Some(at) if text[at..].starts_with(':') => {
                    return Err("a value is no scheme: write it, or give a whole address".into());
                }
                at => at.map(|_at| html::Place::Attr),
            },
            (html::Piece::Text(_), _) => next,
            (_, Some(html::Place::Url)) => None,
            (_, Some(_)) => next,
            (_, None) => {
                return Err("two values of an address need a `/`, `?` or `#` between".into());
            }
        };
    }
    Ok(places)
}
