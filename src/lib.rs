//! HTML and CSS templates, turned into code when the program is compiled
//!
//! ```
//! let (name, count) = ("Bergen & Os", 3);
//! let page = tent::html!(r#"
//! // a line is an element, and what stands deeper goes into it; this one is for the reader alone
//! // behind | and a blank the rest of the line is text as it is
//! | <!DOCTYPE html>
//! // a name, #id, .class, and attributes: with a text, with a value, alone
//! section #town .card .wide lang="no" title=(name) hidden
//!   // "text", (expression) escaped for its place, !{expression} as it is
//!   p "There are " (count) " ways to " (name) !{"<br>"}
//!   // no name: a div; dataId: data-id; an address may go on behind its text
//!   .more dataId=(count)
//!     a href="/towns/" (count) "more"
//! "#);
//! assert_eq!(page, concat!(
//!     r#"<!DOCTYPE html>"#,
//!     r#"<section class="card wide" id="town" lang="no" title="Bergen &amp; Os" hidden>"#,
//!     r#"<p>There are 3 ways to Bergen &amp; Os<br></p>"#,
//!     r#"<div class="more" data-id="3"><a href="/towns/3">more</a></div>"#,
//!     r#"</section>"#,
//! ));
//! ```
//!
//! ```
//! let towns = [("Oslo", Some(717_710)), ("Os", Some(14_000)), ("Moss", None)];
//! let page = tent::html!(r#"
//! // behind - and a blank stands Rust: for, if, else, match, let
//! - for (name, count) in towns
//!   - let is_short = name.len() < 3
//!   li
//!     - if is_short
//!       i (name)
//!     - else
//!       (name)
//!     - match count
//!       - Some(count) if count > 100_000 =>
//!         b (count)
//!       - Some(count) =>
//!         (count)
//!       - None =>
//!         "?"
//! "#);
//! assert_eq!(page, "<li>Oslo<b>717710</b></li><li><i>Os</i>14000</li><li>Moss?</li>");
//! ```
//!
//! ```
//! use tent::Template as _;
//!
//! // in place of `source` a file: `path = "src/town.tent.html"`, from the folder of Cargo.toml on
//! #[derive(tent::Template)]
//! #[template(source = r#"li (name) ": " (count)"#)]
//! struct Town {
//!     name: &'static str,
//!     count: u32,
//! }
//!
//! #[derive(tent::Template)]
//! #[template(source = r#"
//! ul
//!   - for town in towns
//!     // a page in a page
//!     (town)
//! "#)]
//! struct Towns {
//!     towns: Vec<Town>,
//! }
//!
//! // into a `String` or a `Vec<u8>`
//! let mut page = String::new();
//! let towns = vec![Town { name: "Oslo", count: 717_710 }, Town { name: "Os", count: 14_000 }];
//! let Ok(Ok(())) = Towns { towns }.write(&mut page);
//! assert_eq!(page, "<ul><li>Oslo: 717710</li><li>Os: 14000</li></ul>");
//! ```
//!
//! ```
//! use std::num::ParseIntError;
//! use tent::Template as _;
//!
//! // with an `error` a `?` may stand in the template
//! #[derive(tent::Template)]
//! #[template(error = ParseIntError, source = "p (count.parse::<u32>()?)")]
//! struct Count {
//!     count: &'static str,
//! }
//!
//! let Ok(done) = Count { count: "many" }.write(&mut String::new());
//! assert!(done.is_err());
//! ```
//!
//! ```
//! // http, https, mailto, tel and addresses of the same site stay, any other becomes #
//! let link = "javascript:alert(1)";
//! assert_eq!(tent::html!(r#"a href=(link) "go""#), r##"<a href="#">go</a>"##);
//! ```
//!
//! ```compile_fail
//! // in script, style, srcdoc, onclick and its like a value does not compile: `!{name}` vouches for it
//! let name = "Os";
//! tent::html!("button onclick=(name)");
//! ```
//!
//! ```
//! let sheet = tent::css!(r##"
//! // a name for a value, and & for the rule above
//! $blue: "#00f"
//! .card, .note
//!   color: $blue
//!   marginTop: "1px"
//!   &:hover
//!     color: "red"
//!   @media "print"
//!     display: "none"
//! "##);
//! assert_eq!(sheet, concat!(
//!     ".card:hover, .note:hover {color: red;}",
//!     "@media print {.card, .note {display: none;}}",
//!     ".card, .note {color: #00f;margin-top: 1px;}",
//! ));
//! ```

use o3::{
    data::bytes::{text, write::swap},
    proof::decimal,
    store::vector,
};
use std::borrow;

pub use o3::data::bytes::write;
pub use tent_gen::{Template, css, html, include_css};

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
