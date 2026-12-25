use std::fmt;
use tent::Template as _;

/// the text of a value is the one that std gives it
fn same<T: tent::Value + fmt::Display>(value: T) {
    assert_eq!(
        tent::html!("(value)\n\"/\"\n!{value}"),
        format!("{value}/{value}")
    );
}

#[test]
fn values() {
    use std::borrow::Cow;
    same(u8::MAX);
    same(u16::MAX);
    same(u32::MAX);
    same(u64::MAX);
    same(u128::MAX);
    same(usize::MAX);
    same(i8::MIN);
    same(i16::MIN);
    same(i32::MIN);
    same(i64::MIN);
    same(i128::MIN);
    same(isize::MIN);
    same('\u{1f980}');
    same(String::from("\u{e9}"));
    same(Cow::Borrowed("\u{e9}"));
    for float in [1.25, -0.0, -f64::from_bits(1), f64::MIN, f64::NEG_INFINITY] {
        same(float);
    }
}

/// a value that is there or not, in a text and as an attribute, and in the order in which it stands
#[test]
fn maybe() {
    let (some, none, url) = (Some("<\""), None::<u8>, Some("x:"));
    assert_eq!(
        tent::html!("p (true) (&false) (some) (none) !{some}"),
        "<p>truefalse&lt;\"<\"</p>"
    );
    assert_eq!(
        tent::html!("input a?(true) b?(&false) c?(some) d?(none) href?(url) e"),
        "<input a c=\"&lt;&quot;\" href=\"#\" e>"
    );
    let mut calls = 0;
    let mut next = || {
        calls += 1;
        calls
    };
    assert_eq!(
        tent::html!("p a=(next()) b?(next() == 2) c?(Some(next())) (next())"),
        "<p a=\"1\" b c=\"3\">4</p>"
    );
    let flag = |is_on| written(Flag { is_on });
    assert_eq!(flag(Ok(true)).as_deref(), Ok("+<p a>b</p>"));
    assert_eq!(flag(Ok(false)).as_deref(), Ok("+<p>b</p>"));
    assert_eq!(flag(Err(7)), Err(7));
}

/// what goes as a word in a text, in an attribute, in one that holds an address, and nowhere
#[test]
fn escapes() {
    let text = "\0&<>\"'\u{e9}";
    assert_eq!(
        tent::html!("p title=(text) (text) !{text}\na href=(text)"),
        concat!(
            "<p title=\"\0&amp;&lt;&gt;&quot;&#x27;\u{e9}\">",
            "\0&amp;&lt;&gt;\"'\u{e9}\0&<>\"'\u{e9}</p>",
            "<a href=\"%00&amp;&lt;&gt;&quot;&#x27;\u{e9}\"></a>",
        )
    );
}

/// whether a text goes into an attribute that holds an address
fn is_kept(text: &str) -> bool {
    let page = tent::html!("a href=(text)");
    assert!(page == "<a href=\"#\"></a>" || !page.contains("\"#\""));
    page != "<a href=\"#\"></a>"
}

/// a name of letters, digits, `+`, `-` and `.` and a `:` make a scheme, blanks before it and breaks in it are lost
#[test]
fn addresses() {
    for url in [
        "HtTp://a",
        " h\nttPs://a",
        "MAILTO:a",
        "TeL:1",
        "a",
        "a/b:c",
        "//a:1",
        "?a:b",
        ":a",
    ] {
        assert!(is_kept(url), "{url:?}");
    }
    for url in [
        " \t\u{1f}JaVaScRiPt:a",
        "java\nscript:a",
        "data:a",
        "https+ext:a",
        "htt:a",
        "tell:a",
    ] {
        assert!(!is_kept(url), "{url:?}");
    }
    for letter in ('\0'..='\x7f').filter(|letter| *letter != ':') {
        let is_name = letter.is_ascii_alphanumeric() || "+-.\t\r\n".contains(letter);
        assert_eq!(is_kept(&format!("x{letter}:a")), !is_name, "{letter:?}");
        let is_first = letter.is_ascii_alphabetic() || letter <= ' ';
        assert_eq!(is_kept(&format!("{letter}x:a")), !is_first, "{letter:?}");
    }
}

/// where an address stands, of how many pieces, and where not
#[test]
fn places() {
    let url = "x:<";
    assert_eq!(
        tent::html!(
            r#"a HREF=(url)
img src=(url)
form action=(url)
button formaction=(url)
video poster=(url)
q cite=(url)
OBJECT data=(url)
use xlink:href=(url)
a href=" "(url)
a href="/to/"(url)"/of/"(url) (url)
a href=(url)"/"(url) "b"
a href="javascript:"!{1}
div data=(url) (url)"#
        ),
        concat!(
            r##"<a HREF="#"></a><img src="#"><form action="#"></form>"##,
            r##"<button formaction="#"></button><video poster="#"></video><q cite="#"></q>"##,
            r##"<OBJECT data="#"></OBJECT><use xlink:href="#"></use><a href=" #"></a>"##,
            r##"<a href="/to/x:&lt;/of/x:&lt;">x:&lt;</a><a href="#/x:&lt;">b</a>"##,
            r##"<a href="javascript:1"></a><div data="x:&lt;">x:&lt;</div>"##,
        )
    );
}

/// elements without an end, and those whose text nothing ends but their own end
#[test]
fn elements() {
    assert_eq!(
        tent::html!(
            "area\nbase\nbr\ncol\nembed\nhr\nimg\ninput\nlink\nmeta\nparam\nsource\ntrack\nwbr"
        ),
        concat!(
            "<area><base><br><col><embed><hr><img><input>",
            "<link><meta><param><source><track><wbr>",
        )
    );
    let text = "\"<";
    assert_eq!(
        tent::html!(
            "title (text)\ntextarea (text)\nxmp (text)\niframe (text)\nnoembed (text)\nnoframes (text)\nnoscript (text)\nplaintext (text)"
        ),
        [
            "title",
            "textarea",
            "xmp",
            "iframe",
            "noembed",
            "noframes",
            "noscript",
            "plaintext"
        ]
        .map(|name| format!("<{name}>&quot;&lt;</{name}>"))
        .concat()
    );
    assert_eq!(
        tent::html!(
            r#"script data-text=(text) "a < b" !{text}
STYLE
  !{text}
button onclick=!{text} style=!{text} srcdoc=!{text} onfocus="a < b""#
        ),
        concat!(
            r#"<script data-text="&quot;&lt;">a < b"<</script><STYLE>"<</STYLE>"#,
            r#"<button onclick=""<" style=""<" srcdoc=""<" onfocus="a < b"></button>"#,
        )
    );
}

/// names, attributes and texts of all forms letter by letter, and lines of all depths
#[test]
fn lines() {
    let r#type = "t";
    assert_eq!(
        tent::html!(
            r##"

// of no meaning
svg viewBox="0 0" data-foo-bar="x" title empty="" off
  #a
    .b
      (r#type)
  i #c .d .e (r"<&") (42) ('<') '"' ("<".to_owned())
| \n "raw" <br>
"last""##
        ),
        concat!(
            r#"<svg viewBox="0 0" data-foo-bar="x" title empty="" off>"#,
            r#"<div id="a"><div class="b">t</div></div>"#,
            r#"<i class="d e" id="c">&lt;&amp;42&lt;"&lt;</i></svg>\n "raw" <br>last"#,
        )
    );
    assert_eq!(
        tent::html!(
            r##"my-card.a-b.w-1/2#c.5 dataId="1" xlink:x="" @go.on='say "\d"' "it's"
  p title="a"(r#type)'b'!{"<"} (r#type)"b" "c"
  "a" (r#type)"##
        ),
        concat!(
            r#"<my-card class="a-b w-1/2 5" id="c" dataId="1" xlink:x="" @go.on='say "\d"'>it's"#,
            r#"<p title="atb<">tbc</p>at</my-card>"#,
        )
    );
    assert_eq!(
        tent::html!("| a \n|\n// b\n|  c\np\n\t'd'\n\ti \n| e"),
        "a \n\n c<p>d<i></i></p>e"
    );
}

/// Rust ends at its own bracket, whatever stands in its texts
#[test]
fn brackets() {
    assert_eq!(
        tent::html!(r##"(")") (')') ("\")") (r#"")"#) (1 /* ) */ + 1) (((3))) !{"}"} !{{ 4 }}"##),
        r#"))")")23}4"#
    );
}

/// what stands before a jump is written before it
#[test]
fn control() {
    let mut calls = 0;
    let page = tent::html!(
        r#"- for n in [1, 2, 3, 4]
  a ({ calls += 1; if n == 1 { continue } n })
  b (if n == 3 { break } else { n })
  - if n > 2
    i
  - else if let Some(m) = Some(n)
    (m)
  - else
    i"#
    );
    assert_eq!(
        (page.as_str(), calls),
        ("<a><a>2</a><b>2</b>2<a>3</a><b>", 3)
    );
}

#[derive(tent::Template)]
#[template(path = "tests/fixtures/rows.tent.html", error = u8)]
struct Rows<'a> {
    row: &'a str,
    rows: Result<[&'a str; 1], u8>,
}

#[derive(tent::Template)]
#[template(source = "main (child)", error = u8)]
struct Outer<'a> {
    child: Option<Rows<'a>>,
}

#[derive(tent::Template)]
#[template(source = "p a?(is_on?) 'b'", error = u8)]
struct Flag {
    is_on: Result<bool, u8>,
}

#[derive(tent::Template)]
#[template(source = "br")]
struct Unit;

#[derive(tent::Template)]
#[template(source = "p (id)\n- let next = { *calls += 1; 42 }\ni (next)")]
struct Counted<'a> {
    id: i32,
    calls: &'a mut usize,
}

fn written<T: tent::Template>(page: T) -> Result<String, T::Error> {
    let mut out = String::from("+");
    let Ok(done) = page.write(&mut out);
    done.map(|()| out)
}

/// a page from a file, one that is or is not in another, its error, and one that has no room
#[test]
fn pages() {
    use o3::data::bytes::write::Window;
    let page = |rows| Outer {
        child: Some(Rows { row: "&", rows }),
    };
    let said = written(page(Ok(["\u{e9} "])));
    assert_eq!(
        said.as_deref(),
        Ok("+<main>&amp;<p title=\"\u{e9} \">\u{e9}</p></main>")
    );
    assert_eq!(written(page(Err(7))), Err(7));
    assert_eq!(
        written(Outer { child: None }).as_deref(),
        Ok("+<main></main>")
    );
    assert_eq!(written(Unit).as_deref(), Ok("+<br>"));
    let (mut bytes, mut calls) = ([0; 12], 0);
    let mut out = Window::new(&mut bytes);
    let counted = Counted {
        id: i32::MIN,
        calls: &mut calls,
    };
    assert!(counted.write(&mut out).is_err());
    assert_eq!((out.count(), calls), (0, 0));
}

/// names of the code that a template becomes are none of its author's
#[test]
fn hygiene() {
    let (__tent, __html, value) = ("a", "b", "c");
    let page = tent::html!("(__tent)\n(__html)\n(value)\n- for __part in [\"d\"]\n  (__part) ");
    assert_eq!(page, "abcd");
}
