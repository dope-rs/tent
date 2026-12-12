//! Tent is a lightweight HTML/CSS template engine driven by compile-time macros such as [`html!`].
//! Templates use significant indentation for nesting; quoted strings are literal text, `(expr)`
//! interpolates an expression (HTML-escaped by default), and `!{expr}` interpolates raw, unescaped markup.

use core::fmt::NumBuffer;
use std::{borrow::Cow, collections::TryReserveError};

/// Control-flow lines begin with `-`: `- for x in iter`, `- if cond`, and `- else`.
///
/// ```text
/// ul
///   - for f in fortunes
///     li (f.message)
/// ```
pub use tent_codegen::html;
pub use tent_codegen::{css, html_into, load_css, load_html};

mod escape;
mod prefix;
mod sealed;
#[doc(hidden)]
pub use prefix::Prefix;
#[doc(hidden)]
pub use sealed::run::Run;

pub struct Literal<'a, const N: usize>(&'a [u8; N]);

impl<'a, const N: usize> Literal<'a, N> {
    pub fn as_bytes(&self) -> &'a [u8; N] {
        self.0
    }
}

pub trait Sink {
    type Error;

    const COUNT: bool = false;

    fn put(&mut self, text: &str) -> Result<(), Self::Error>;

    fn put_entity<const N: usize>(
        &mut self,
        prefix: &str,
        literal: Literal<'_, N>,
    ) -> Result<(), Self::Error>;

    fn put_escaped<const ATTRIBUTE: bool>(&mut self, text: &str) -> Result<(), Self::Error> {
        if Self::COUNT {
            self.put(text)?;
        }
        escape::write::<ATTRIBUTE, _>(text, self)
    }

    fn put_i32(&mut self, value: i32) -> Result<(), Self::Error> {
        self.put(value.format_into(&mut NumBuffer::new()))
    }
}

impl Sink for String {
    type Error = TryReserveError;

    fn put(&mut self, text: &str) -> Result<(), Self::Error> {
        sealed::append::<false, 0>(self, text, Literal(&[]), 0)
    }

    fn put_entity<const N: usize>(
        &mut self,
        prefix: &str,
        literal: Literal<'_, N>,
    ) -> Result<(), Self::Error> {
        sealed::append::<false, N>(self, prefix, literal, 0)
    }
}

pub trait Html {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error>;
    fn try_raw<S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        self.try_escaped::<true, _>(out)
    }
}

impl Html for str {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put_escaped::<ATTRIBUTE>(self)
    }

    fn try_raw<S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self)
    }
}

impl Html for String {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        self.as_str().try_escaped::<ATTRIBUTE, _>(out)
    }

    fn try_raw<S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        self.as_str().try_raw(out)
    }
}

impl Html for Cow<'_, str> {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        self.as_ref().try_escaped::<ATTRIBUTE, _>(out)
    }

    fn try_raw<S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        self.as_ref().try_raw(out)
    }
}

impl<T: Html + ?Sized> Html for &T {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        (*self).try_escaped::<ATTRIBUTE, _>(out)
    }

    fn try_raw<S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        (*self).try_raw(out)
    }
}

impl Html for bool {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(if *self { "true" } else { "false" })
    }
}

impl Html for u8 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for u16 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for u32 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for u64 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for usize {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for i8 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for i16 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for i32 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put_i32(*self)
    }
}

impl Html for i64 {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}

impl Html for isize {
    fn try_escaped<const ATTRIBUTE: bool, S: Sink>(&self, out: &mut S) -> Result<(), S::Error> {
        out.put(self.format_into(&mut NumBuffer::new()))
    }
}
