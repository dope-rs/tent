//! HTML and CSS templates, turned into code when the program is compiled
//!
//! ```
//! use tent::Template as _;
//!
//! #[derive(tent::Template)]
//! #[template(source = r#"ul .towns
//!   - for (name, count) in towns
//!     li (name) ": " (count)"#)]
//! struct Towns {
//!     towns: Vec<(&'static str, u32)>,
//! }
//!
//! let mut page = String::new();
//! let towns = vec![("Oslo", 717_710), ("Bergen & Os", 291_940)];
//! let Ok(Ok(())) = Towns { towns }.write(&mut page);
//! assert_eq!(
//!     page,
//!     r#"<ul class="towns"><li>Oslo: 717710</li><li>Bergen &amp; Os: 291940</li></ul>"#
//! );
//! ```

use o3::{
    data::bytes::{text, write::swap},
    proof::decimal,
    store::vector,
};
use std::borrow;

pub use o3::data::bytes::write;
pub use tent_codegen::{Template, css, html, include_css};

mod address;

/// the letters that stay as they are, where the author vouches for the text: all of them
pub const RAW: u128 = u128::MAX;
/// the letters that stay as they are between two tags
pub const TEXT: u128 = !(1 << b'&' | 1 << b'<' | 1 << b'>');
/// the letters that stay as they are in an attribute
pub const ATTR: u128 = TEXT & !(1 << b'"' | 1 << b'\'');
/// the letters that stay as they are in an attribute that holds an address: a NUL goes too
pub const URL: u128 = ATTR & !1;

struct Marks;

impl<const SET: u128> swap::Words<SET> for Marks {
    const LIST: &'static [(u8, &'static str)] = {
        let skip = match SET {
            URL => 0,
            ATTR => 1,
            TEXT => 3,
            _ => 6,
        };
        let list: &[_; 6] = &[
            (0, "%00"),
            (b'"', "&quot;"),
            (b'\'', "&#x27;"),
            (b'&', "&amp;"),
            (b'<', "&lt;"),
            (b'>', "&gt;"),
        ];
        list.split_at(skip).1
    };
}

pub trait Template: Sized {
    type Error;
    fn write<W: write::Scribe>(self, out: &mut W) -> Result<Result<(), Self::Error>, W::Error>;

    /// for generated code: `(x)` in a template may be a page or a [`Value`], and both answer to this name
    fn stitch<const SET: u128, P: write::Phrase, W: write::Scribe, E: From<Self::Error>>(
        self,
        prefix: P,
        out: &mut W,
        _: &mut (),
    ) -> Result<Result<&'static str, E>, W::Error> {
        const { assert!(SET == TEXT || SET == RAW) }
        out.put(prefix)?;
        Ok(self.write(out)?.map(|()| "").map_err(E::from))
    }
}

impl<T: Template> Template for Option<T> {
    type Error = T::Error;

    fn write<W: write::Scribe>(self, out: &mut W) -> Result<Result<(), Self::Error>, W::Error> {
        match self {
            Some(page) => page.write(out),
            None => Ok(Ok(())),
        }
    }
}

pub trait Value {
    type Buffer: Default;
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut Self::Buffer) -> impl write::Phrase;

    /// for generated code, see [`Template::stitch`]
    #[inline(always)]
    fn stitch<'a, const SET: u128, P: write::Phrase, W: write::Scribe, E>(
        &'a self,
        prefix: P,
        _: &mut W,
        buf: &'a mut Self::Buffer,
    ) -> Result<Result<impl write::Phrase + use<'a, Self, SET, P, W, E>, E>, W::Error> {
        Ok(Ok((prefix, self.view::<SET>(buf))))
    }
}

impl<T: Value + ?Sized> Value for &T {
    type Buffer = T::Buffer;
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut Self::Buffer) -> impl write::Phrase {
        (**self).view::<SET>(buf)
    }
}

impl<T: Value> Value for Option<T> {
    type Buffer = T::Buffer;
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut Self::Buffer) -> impl write::Phrase {
        self.as_ref().map(|value| value.view::<SET>(buf))
    }
}

impl Value for str {
    type Buffer = ();
    #[inline(always)]
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        use crate::address::is_safe;
        use o3::data::bytes::write::swap::Text;
        let is_kept = SET != URL || is_safe(self);
        Text::<Marks, SET>::new(if is_kept { self } else { "#" })
    }
}

impl Value for String {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut ()) -> impl write::Phrase {
        self.as_str().view::<SET>(buf)
    }
}

impl Value for borrow::Cow<'_, str> {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut ()) -> impl write::Phrase {
        self.as_ref().view::<SET>(buf)
    }
}

impl Value for bool {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        *self
    }
}

impl Value for char {
    type Buffer = ([u8; 4], ());
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut Self::Buffer) -> impl write::Phrase {
        let text: &str = self.encode_utf8(&mut buf.0);
        text.view::<SET>(&mut buf.1)
    }
}

/// the most letters that an `f64` prints: `-5e-324` written out
const FLOAT: usize = 327;

impl Value for f64 {
    /// the `String` is for a float longer than the longest, which there is none
    type Buffer = (
        Option<text::Str<vector::Borne<u8, u16, FLOAT, vector::Copied>>>,
        String,
    );
    fn view<'a, const SET: u128>(&'a self, buf: &'a mut Self::Buffer) -> impl write::Phrase {
        use std::fmt::Write as _;
        let number = buf.0.insert(text::Str::prefix(""));
        match write!(number, "{self}") {
            Ok(()) => AsRef::<str>::as_ref(&*number),
            Err(_) => {
                buf.1 = self.to_string();
                buf.1.as_str()
            }
        }
    }
}

impl Value for u8 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for u16 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for u32 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for u64 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for u128 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for usize {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for i8 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for i16 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for i32 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for i64 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for i128 {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}

impl Value for isize {
    type Buffer = ();
    fn view<'a, const SET: u128>(&'a self, _: &'a mut ()) -> impl write::Phrase {
        decimal::Printer::new(*self)
    }
}
