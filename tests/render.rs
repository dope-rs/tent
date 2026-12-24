use std::{array, convert, fmt};
use tent::Template as _;

#[derive(tent::Template)]
#[template(path = "tests/fixtures/basic.tent.html")]
struct Basic;

#[derive(tent::Template)]
#[template(path = "tests/fixtures/list.tent.html")]
struct List<'a> {
    items: array::IntoIter<&'a str, 1>,
}

#[derive(tent::Template)]
#[template(path = "tests/fixtures/rows.tent.html", error = u8)]
struct Rows<'a> {
    row: &'a str,
    rows: Result<[&'a str; 1], u8>,
}

#[derive(tent::Template)]
#[template(
    source = "section\n  - for row in rows\n    p dataId=(row.0)\n      (row.1)\n      !{row.0}\nbr"
)]
struct Table<'a> {
    rows: &'a [(i32, &'a str)],
}

#[test]
fn nesting() {
    let out: String = tent::html!("div\n  span \"hello\"");
    assert_eq!(out, "<div><span>hello</span></div>");
    let out = tent::html!(".card\n  .title \"Hi\"");
    assert_eq!(
        out,
        "<div class=\"card\"><div class=\"title\">Hi</div></div>"
    );
    let r#type = "world";
    assert_eq!(tent::html!("span (r#type)"), "<span>world</span>");
}

fn number<T: tent::Value + fmt::Display>(values: &[T]) {
    for value in values {
        use std::hint::black_box;
        let value = black_box(value);
        let out = tent::html!("(value)\n\"/\"\n!{value}");
        assert_eq!(out, format!("{value}/{value}"));
    }
}

#[test]
fn integers() {
    number(&[0, u8::MAX]);
    number(&[0, u16::MAX]);
    number(&[0, u32::MAX]);
    number(&[0, u64::MAX]);
    number(&[0, u128::MAX]);
    number(&[0, usize::MAX]);
    number(&[i8::MIN, i8::MAX]);
    number(&[i16::MIN, i16::MAX]);
    number(&[i32::MIN, 0, i32::MAX]);
    for power in 0..=9 {
        let n = 10i32.pow(power);
        number(&[1 - n, -n, n - 1, n]);
    }
    for bit in 1..31 {
        let n = 1i32 << bit;
        number(&[1 - n, -n, n - 1, n]);
    }
    number(&[i64::MIN, i64::MAX]);
    number(&[i128::MIN, i128::MAX]);
    number(&[isize::MIN, isize::MAX]);
}

#[test]
fn reuse() {
    let message = String::from("é<&>\"'abcdefghijklmnop");
    let rows = [(i32::MIN, message.as_str()), (0, "plain")];
    let expected = "prefix<section><p data-id=\"-2147483648\">é&lt;&amp;&gt;\"'abcdefghijklmnop-2147483648</p><p data-id=\"0\">plain0</p></section><br>";
    let mut output = String::with_capacity(expected.len());
    output.push_str("prefix");
    let pointer = output.as_ptr();
    let Ok(Ok(())) = Table { rows: &rows }.write(&mut output);
    drop(message);
    assert_eq!(output, expected);
    assert_eq!(output.as_ptr(), pointer);
}

#[test]
fn page() {
    #[derive(tent::Template)]
    #[template(source = r#"| <!DOCTYPE html>
html lang="en"
  head
    title "Fortunes"
  body
    table
      tr
        th "id"
        th "message"
      - for (id, text) in rows
        tr
          td (id)
          td (text)"#)]
    struct Fortunes<'a> {
        rows: &'a [(i32, String)],
    }
    let rows: Vec<_> = (0..201)
        .map(|n| (n, format!("Row {n} — it's \"good\" & <cheap>")))
        .collect();
    let mut expected = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><title>Fortunes</title></head><body><table><tr><th>id</th><th>message</th></tr>",
    );
    for (id, _) in &rows {
        expected.push_str(&format!(
            "<tr><td>{id}</td><td>Row {id} — it's \"good\" &amp; &lt;cheap&gt;</td></tr>"
        ));
    }
    expected.push_str("</table></body></html>");
    let mut out = Vec::with_capacity(expected.len());
    let start = out.as_ptr();
    let Ok(Ok(())) = Fortunes { rows: &rows }.write(&mut out);
    assert_eq!(out, expected.as_bytes());
    assert_eq!(out.as_ptr(), start);
}

#[test]
fn short() {
    use o3::{data::bytes::write::Window, proof::outcome::Dearth};
    #[derive(tent::Template)]
    #[template(source = "p (id) (text)\n- let next = { *calls += 1; 42 }\ni (next)")]
    struct Row<'a> {
        id: i32,
        text: &'a str,
        calls: &'a mut usize,
    }
    let mut bytes = [0; 12];
    let mut out = Window::new(&mut bytes);
    let mut calls = 0;
    let row = Row {
        id: i32::MIN,
        text: "x&y",
        calls: &mut calls,
    };
    let (need, spare) = (25, 12);
    assert_eq!(row.write(&mut out), Err(Dearth { need, spare }));
    assert_eq!(out.count(), 0);
    assert_eq!(calls, 0);
}

#[test]
fn addresses() {
    for url in [
        "javascript:alert(1)",
        " \t\u{001f}JaVaScRiPt:foo",
        "java\nscript:",
        " data:text/html,..",
        "vB\tScR\ript:",
        "https+ext:thing",
    ] {
        assert_eq!(
            tent::html!(
                "a href=(url)\nimg src=(url)\nform action=(url)\nbutton formaction=(url)\nvideo poster=(url)\nq cite=(url)\nOBJECT data=(url)"
            ),
            "<a href=\"#\"></a><img src=\"#\"><form action=\"#\"></form><button formaction=\"#\"></button><video poster=\"#\"></video><q cite=\"#\"></q><OBJECT data=\"#\"></OBJECT>"
        );
    }
    for url in [
        "HtTp://host",
        " h\nttPs://host",
        "MAILTO:abc",
        "TeL:123",
        "/javascript:",
        "?q=x:y",
        "#a:b",
        "//host",
        "local",
    ] {
        assert_eq!(
            tent::html!("a href=(url)"),
            format!("<a href=\"{url}\"></a>")
        );
    }
}

#[test]
fn places() {
    let url = Some(String::from("javascript:alert(1)"));
    assert_eq!(
        tent::html!("svg\n  use xlink:href=(url)\na HREF=(url)"),
        "<svg><use xlink:href=\"#\"></use></svg><a HREF=\"#\"></a>"
    );
    let code = "go(&quot;y&quot;)";
    let end = "</script>";
    assert_eq!(
        tent::html!(
            r#"script dataText=(end) "go()"
a href=" " (url)"#
        ),
        "<script data-text=\"&lt;/script&gt;\">go()</script><a href=\" #\"></a>"
    );
    assert_eq!(
        tent::html!(
            r#"script "if (a < b && c > d) go();"
style
  | a > b { color: red }
button onclick=!{code} onfocus="go()""#
        ),
        "<script>if (a < b && c > d) go();</script><style>a > b { color: red }</style><button onclick=\"go(&quot;y&quot;)\" onfocus=\"go()\"></button>"
    );
}

#[test]
fn path() {
    let id = "javascript:\"><script>";
    assert_eq!(
        tent::html!(r#"a href="/users/" (id)"#),
        "<a href=\"/users/javascript:&quot;&gt;&lt;script&gt;\"></a>"
    );
    assert_eq!(
        tent::html!("div data=(id) (id)"),
        "<div data=\"javascript:&quot;&gt;&lt;script&gt;\">javascript:\"&gt;&lt;script&gt;</div>"
    );
}

#[test]
fn hygiene() {
    let __tent = String::from("abcdefghijklmnop<&>\"'é");
    assert_eq!(
        tent::html!("p title=(__tent) (__tent)"),
        "<p title=\"abcdefghijklmnop&lt;&amp;&gt;&quot;&#x27;é\">abcdefghijklmnop&lt;&amp;&gt;\"'é</p>"
    );
    assert_eq!(__tent, "abcdefghijklmnop<&>\"'é");
    assert_eq!(
        tent::html!(
            "ScRiPt\n  - for value in [&__tent]\n    - if false\n      !{value}\n    - else\n      !{value}"
        ),
        "<ScRiPt>abcdefghijklmnop<&>\"'é</ScRiPt>"
    );
    assert_eq!(
        tent::html!("- for __tent in [\"<\", \"&\"]\n  p (__tent)"),
        "<p>&lt;</p><p>&amp;</p>"
    );
}

#[test]
fn escape_text() {
    for (text, expected) in [
        ("", "<span></span>"),
        ("abcdefghijklmnop", "<span>abcdefghijklmnop</span>"),
        (r#""'"'"'"'"'"'"'"'"#, r#"<span>"'"'"'"'"'"'"'"'</span>"#),
        (
            "abcdefghijklmnopabcdefghijklmnop<abcdefghijklmnop",
            "<span>abcdefghijklmnopabcdefghijklmnop&lt;abcdefghijklmnop</span>",
        ),
        ("abcdefgh1234567<&", "<span>abcdefgh1234567&lt;&amp;</span>"),
        (
            "abcdefghijklmnoé<&>",
            "<span>abcdefghijklmnoé&lt;&amp;&gt;</span>",
        ),
        (
            "\"#######<<=======",
            "<span>\"#######&lt;&lt;=======</span>",
        ),
        (
            "<>&\"'<>&\"'<>&\"'<>&\"'",
            "<span>&lt;&gt;&amp;\"'&lt;&gt;&amp;\"'&lt;&gt;&amp;\"'&lt;&gt;&amp;\"'</span>",
        ),
        ("é漢🦀", "<span>é漢🦀</span>"),
        ("'&<>\"", "<span>'&amp;&lt;&gt;\"</span>"),
        (
            "é&漢<🦀>é\"漢'🦀",
            "<span>é&amp;漢&lt;🦀&gt;é\"漢'🦀</span>",
        ),
    ] {
        assert_eq!(tent::html!("span (text)"), expected);
    }
}

#[test]
fn escape_runs() {
    for len in 16..=65 {
        let mut input = String::new();
        let mut attr = String::new();
        let mut text = String::new();
        for i in 0..len {
            let (byte, field, body) = [
                ('&', "&amp;", "&amp;"),
                ('<', "&lt;", "&lt;"),
                ('>', "&gt;", "&gt;"),
                ('\'', "&#x27;", "'"),
                ('"', "&quot;", "\""),
                ('x', "x", "x"),
                ('y', "y", "y"),
            ][i % 7];
            input.push(byte);
            attr.push_str(field);
            text.push_str(body);
        }
        assert_eq!(
            tent::html!("p title=(input) (input)"),
            format!("<p title=\"{attr}\">{text}</p>")
        );
    }
}

#[test]
fn files() -> Result<(), convert::Infallible> {
    #[derive(tent::Template)]
    #[template(source = "main (child)",error=u8)]
    struct Outer<'a> {
        child: Option<Rows<'a>>,
    }
    let mut output = String::from("pre");
    let Ok(()) = Basic.write(&mut output)?;
    assert_eq!(
        output,
        "pre<html><head><title>Test Page</title></head><body><h1>Hello!</h1><p>World</p></body></html>"
    );
    let mut body = Vec::new();
    Rows {
        row: "&",
        rows: Ok(["é"]),
    }
    .write(&mut body)?
    .expect("rows");
    assert_eq!(body, "&amp;<p title=\"é\">é</p>".as_bytes());
    assert_eq!(
        Outer {
            child: Some(Rows {
                row: "",
                rows: Err(7)
            })
        }
        .write(&mut body)?,
        Err(7)
    );
    Ok(())
}

#[test]
fn values() {
    use std::borrow::Cow;
    let name = Some(Cow::Borrowed("é&"));
    let none: Option<u32> = None;
    let quote = '"';
    let header = List {
        items: ["&"].into_iter(),
    };
    let out = tent::html!("ul (header)\np title=(quote) (name) (none) (true) ('<') (1.25) ('🦀')");
    assert_eq!(
        out,
        "<ul><li>&amp;</li></ul><p title=\"&quot;\">é&amp;true&lt;1.25🦀</p>"
    );
    let markup = "<b>x</b>";
    assert_eq!(tent::html!("span !{markup}"), "<span><b>x</b></span>");
    for n in [-f64::from_bits(1), f64::MAX, f64::NEG_INFINITY, -0.0] {
        assert_eq!(tent::html!("(n)"), n.to_string());
    }
}

#[test]
fn branches() {
    let value = Some(1);
    let out = tent::html!(
        "div\n  - if value == Some(0)\n    b \"zero\"\n  - else if let Some(n) = value\n    b (n)\n  - else\n    b \"other\"\n  - if value.is_some()\n    i \"positive\""
    );
    assert_eq!(out, "<div><b>1</b><i>positive</i></div>");
    let out = tent::html!("- match value\n  - Some(n) =>\n    b (n)\n  - None =>\n    br");
    assert_eq!(out, "<b>1</b>");
}

#[test]
fn groups() {
    let out = tent::html!(r#"p title=("<&".to_owned()) ("<&".to_owned())"#);
    assert_eq!(out, "<p title=\"&lt;&amp;\">&lt;&amp;</p>");
    let out = tent::html!(
        r#"p #value disabled empty="" title=() ("<&")
| \n "raw""#
    );
    assert_eq!(
        out,
        "<p id=\"value\" disabled empty=\"\" title>&lt;&amp;</p>\\n \"raw\""
    );
    assert_eq!(
        tent::html!(r##"p r"<&" 42 !{"<b>"}"##),
        "<p>&lt;&amp;42<b></p>"
    );
}

#[test]
fn control() {
    let mut calls = 0;
    let out = tent::html!(
        "- for value in [1, i32::MIN, 0]\n  td (({ calls += 1; if value == 1 { continue } value }) as i32)"
    );
    assert_eq!(out, "<td><td>-2147483648</td><td>0</td>");
    assert_eq!(calls, 3);
}

#[test]
fn css_nesting() {
    let css: &str = tent::css!(
        r#".box
  color: "\x72e\u{64}""#
    );
    assert_eq!(css, ".box {color: red;}");
}

#[test]
fn scoped_media() {
    let css = tent::css!(
        r#".box
  color: $color
  @media "screen"
    marginTop: "1px"
    &:hover, .icon
      padding: "0"
$color: "red""#
    );
    assert_eq!(
        css,
        "@media screen {.box:hover, .box .icon {padding: 0;}.box {margin-top: 1px;}}.box {color: red;}"
    );
}

#[test]
fn media_group() {
    let css = tent::css!("@media \"screen\"\n  .a, .b\n    &:hover, .icon\n      color: \"red\"");
    assert_eq!(
        css,
        "@media screen {.a:hover, .a .icon, .b:hover, .b .icon {color: red;}}"
    );
}

#[test]
fn css_siblings() {
    use tent::include_css;
    assert_eq!(
        include_css!("tests/fixtures/ampersand.tent.css"),
        ".btn:hover {opacity: 0.8;}.btn:active {transform: scale(0.98);}.btn.primary {background: blue;}.btn.danger {background: red;}.btn-icon {margin-right: 4px;}.btn::before {content: '';}.btn {padding: 8px 16px;border-radius: 4px;}"
    );
}
