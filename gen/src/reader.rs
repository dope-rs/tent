/// reads a line of a template from its front to its end
pub(super) struct Reader<'a> {
    pub(super) line: usize,
    /// the blanks that the line begins with
    pub(super) depth: &'a str,
    /// what has not been read
    pub(super) rest: &'a str,
}

const BLANKS: [char; 2] = [' ', '\t'];

impl<'a> Reader<'a> {
    /// one for each line that is neither empty nor a comment
    pub(super) fn lines(text: &'a str) -> impl Iterator<Item = Self> {
        let lines = text.lines().enumerate().map(|(at, line)| {
            let rest = line.trim_start_matches(BLANKS);
            Self {
                line: at + 1,
                depth: &line[..line.len() - rest.len()],
                rest,
            }
        });
        lines.filter(|line| !line.rest.is_empty() && !line.rest.starts_with("//"))
    }

    /// what was expected, and what stands here
    pub(super) fn lost(&self, want: &str) -> String {
        match self.rest.chars().next() {
            Some(sign) => format!("expected {want}, got `{sign}`"),
            None => format!("expected {want}, got the end of the line"),
        }
    }

    /// passes `sign`, if it stands here
    pub(super) fn is_past(&mut self, sign: &str) -> bool {
        let rest = self.rest.strip_prefix(sign);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// passes the blanks in front of the next word
    pub(super) fn part(&mut self) -> Result<(), String> {
        let rest = self.rest.trim_start_matches(BLANKS);
        if rest.len() == self.rest.len() && !rest.is_empty() {
            return Err(self.lost("a blank"));
        }
        self.rest = rest;
        Ok(())
    }

    /// a name, which ends in front of a blank, a value or one of `ends`
    pub(super) fn name(&mut self, ends: &str) -> Result<&'a str, String> {
        let is_end = |sign| " \t=?\"'<>(){}!".contains(sign) || ends.contains(sign);
        let size = self.rest.find(is_end).unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(size);
        if name.is_empty() {
            return Err(self.lost("a name"));
        }
        self.rest = rest;
        Ok(name)
    }

    /// the name of an element, a class or an id, which a class or an id may touch
    pub(super) fn label(&mut self, ends: &str) -> Result<&'a str, String> {
        let name = self.name(ends)?;
        if !self.rest.starts_with(['.', '#']) {
            self.part()?;
        }
        Ok(name)
    }

    /// a text, up to the quote that it begins with
    pub(super) fn quoted(&mut self) -> Result<&'a str, String> {
        let (quote, text) = self.rest.split_at(1);
        let Some((text, rest)) = text.split_once(quote) else {
            return Err(format!("no {quote} ends this text on its line"));
        };
        self.rest = rest;
        Ok(text)
    }

    /// an expression between two brackets; which one is the last, Rust's own lexer knows
    pub(super) fn code(&mut self, end: char) -> Result<proc_macro2::TokenStream, String> {
        for (at, _) in self.rest.match_indices(end) {
            use proc_macro2::TokenTree;
            let (code, rest) = self.rest.split_at(at + 1);
            if let Ok(code) = code.parse::<proc_macro2::TokenStream>()
                && let Some(TokenTree::Group(group)) = code.into_iter().next()
            {
                use syn::{Expr, parse2};
                self.rest = rest;
                let code = group.stream();
                return match parse2::<Expr>(code.clone()) {
                    Ok(_) => Ok(code),
                    Err(error) => Err(format!("expected expression: {error}")),
                };
            }
        }
        Err(format!("no `{end}` ends this Rust on its line"))
    }
}
