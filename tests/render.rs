mod common;
use std::collections::TryReserveError;
use std::hint::black_box;

#[test]
fn html_static_nesting() {
    let out = tent::html!("div\n  span \"hello\"");
    assert!(matches!(out, std::borrow::Cow::Borrowed(_)));
    assert_eq!(&*out, "<div><span>hello</span></div>");
}

#[test]
fn html_classes_and_nesting() {
    let out = tent::html!(".card\n  .title \"Hi\"");
    assert_eq!(
        &*out,
        "<div class=\"card\"><div class=\"title\">Hi</div></div>"
    );
}

#[test]
fn html_interpolates() -> Result<(), TryReserveError> {
    let name = "world";
    let out = tent::html!("span (name)");
    assert_eq!(&*out, "<span>world</span>");
    Ok(())
}

#[test]
fn html_integer_boundaries() -> Result<(), TryReserveError> {
    common::integers(&[0, u8::MAX])?;
    common::integers(&[0, u16::MAX])?;
    common::integers(&[0, u32::MAX])?;
    common::integers(&[0, u64::MAX])?;
    common::integers(&[0, usize::MAX])?;
    common::integers(&[i8::MIN, i8::MAX])?;
    common::integers(&[i16::MIN, i16::MAX])?;
    common::integers(&[i32::MIN, i32::MAX])?;
    common::integers(&[i64::MIN, i64::MAX])?;
    common::integers(&[isize::MIN, isize::MAX])?;
    Ok(())
}

#[test]
fn html_reuses_capacity() -> Result<(), TryReserveError> {
    let message = String::from("é<&>\"'abcdefghijklmnop");
    let rows = [(i32::MIN, message.as_str()), (0, "plain")];
    let expected = "prefix<div data-id=\"-2147483648\">é&lt;&amp;&gt;\"'abcdefghijklmnop-2147483648</div><div data-id=\"0\">plain0</div>";
    let mut output = String::from("prefix");
    output.try_reserve_exact(expected.len() - output.len())?;
    let pointer = output.as_ptr();
    let capacity = output.capacity();
    let mut calls = 0;
    tent::html_into!(
        "- for (id, message) in &rows\n  div dataId=(id)\n    (message)\n    !{id}",
        {
            calls += 1;
            &mut output
        },
    );
    drop(message);
    assert_eq!(output, expected);
    assert_eq!(output.as_ptr(), pointer);
    assert_eq!(output.capacity(), capacity);
    assert_eq!(calls, 1);
    let mut rejected = common::Reject(0);
    let mut count = 0;
    assert_eq!(common::reject(&mut rejected, &mut count), Err(7));
    assert_eq!((rejected.0, count), (3, 1));
    Ok(())
}

#[test]
fn html_counts_primitives() -> Result<(), TryReserveError> {
    let message = String::from("é<&>\"'");
    let mut rows = black_box([(i32::MIN, message.as_str()), (0, "")]);
    let len = common::length(&rows);
    rows.reverse();
    let mut output = String::new();
    output.try_reserve_exact(len)?;
    common::render(&rows, &mut output)?;
    drop(message);
    assert_eq!(
        output,
        "<section><p data-id=\"0\">0</p><p data-id=\"-2147483648\">é&lt;&amp;&gt;\"'-2147483648</p></section><br>"
    );
    assert_eq!(output.len(), len);
    Ok(())
}

#[test]
fn html_output_hygiene() -> Result<(), TryReserveError> {
    let __tent = String::from("abcdefghijklmnop<&>\"'é");
    let mut output = String::new();
    tent::html_into!("p title=(__tent) (__tent)", &mut output);
    assert_eq!(
        output,
        "<p title=\"abcdefghijklmnop&lt;&amp;&gt;&quot;&#x27;é\">abcdefghijklmnop&lt;&amp;&gt;\"'é</p>"
    );
    assert_eq!(__tent, "abcdefghijklmnop<&>\"'é");
    assert_eq!(
        tent::html!("p (__tent)"),
        "<p>abcdefghijklmnop&lt;&amp;&gt;\"'é</p>"
    );
    assert_eq!(
        tent::html!(
            "ScRiPt\n  - for value in [&__tent]\n    - if false\n      (value)\n    - else\n      (value)"
        ),
        "<ScRiPt>abcdefghijklmnop&lt;&amp;&gt;&quot;&#x27;é</ScRiPt>"
    );
    let mut output = String::new();
    tent::html_into!("- for __tent in [\"<\", \"&\"]\n  p (__tent)", &mut output,);
    assert_eq!(output, "<p>&lt;</p><p>&amp;</p>");
    Ok(())
}

#[test]
fn html_appends_static() -> Result<(), TryReserveError> {
    let mut output = String::from("prefix");
    tent::html_into!("p \"text\"", &mut output);
    assert_eq!(output, "prefix<p>text</p>");
    Ok(())
}

#[test]
fn html_escapes_text() -> Result<(), TryReserveError> {
    let empty = common::length(&[(0, "")]);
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
        assert_eq!(
            common::length(&[(0, text)]) - empty,
            expected.len() - "<span></span>".len()
        );
    }
    Ok(())
}

#[test]
fn html_raw_skips_escaping() -> Result<(), TryReserveError> {
    let markup = "<b>x</b>";
    let out = tent::html!("span !{markup}");
    assert_eq!(&*out, "<span><b>x</b></span>");
    Ok(())
}

#[test]
fn html_if_else_branches() -> Result<(), TryReserveError> {
    let body = tent::html!("div\n  - if 1 > 0\n    b \"yes\"\n  - else\n    b \"no\"");
    assert_eq!(body, "<div><b>yes</b></div>");
    Ok(())
}

#[test]
fn html_after_else_if() -> Result<(), TryReserveError> {
    let value = 1;
    let out = tent::html!(
        "div\n  - if value == 0\n    b \"zero\"\n  - else if value == 1\n    b \"one\"\n  - else\n    b \"other\"\n  - if value > 0\n    i \"positive\""
    );
    assert_eq!(out, "<div><b>one</b><i>positive</i></div>");
    Ok(())
}

#[test]
fn html_loads_nested() {
    let out = tent::load_html!("tests/fixtures/basic.tent.html");
    assert_eq!(
        out,
        "<html><head><title>Test Page</title></head><body><h1>Hello!</h1><p>World</p></body></html>"
    );
}

#[test]
fn css_nests_selectors() {
    let css: &str = tent::css!(".box\n  color: \"red\"");
    assert_eq!(css, ".box {color: red;}");
}

#[test]
fn css_scoped_media() {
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
fn css_media_selectors() {
    let css = tent::css!("@media \"screen\"\n  .a, .b\n    &:hover, .icon\n      color: \"red\"");
    assert_eq!(
        css,
        "@media screen {.a:hover, .a .icon, .b:hover, .b .icon {color: red;}}"
    );
}

#[test]
fn html_grouped_expressions() -> Result<(), TryReserveError> {
    let out = tent::html!(r#"p title=("<&".to_owned()) ("<&".to_owned())"#);
    assert_eq!(out, "<p title=\"&lt;&amp;\">&lt;&amp;</p>");
    Ok(())
}

#[test]
fn html_grouped_literal() {
    let out = tent::html!(
        r#"p #value disabled empty="" title=() ("<&")
| \n "raw""#
    );
    assert!(matches!(out, std::borrow::Cow::Borrowed(_)));
    assert_eq!(
        out,
        "<p id=\"value\" disabled empty=\"\" title><&</p>\\n \"raw\""
    );
}

#[test]
fn html_dynamic_and_raw() -> Result<(), TryReserveError> {
    let out = tent::html!(r##"p r"<&" 42 !{"<b>"}"##);
    assert_eq!(out, "<p>&lt;&amp;42<b></p>");
    Ok(())
}

#[test]
fn html_decimal_run() -> Result<(), TryReserveError> {
    for reserve in [0, 256] {
        let mut calls = 0;
        let out = tent::html!(
            "- for value in [1, i32::MIN, 0]\n  td (({ calls += 1; if value == 1 { continue } value }) as i32)",
            reserve,
        );
        assert_eq!(out, "<td><td>-2147483648</td><td>0</td>");
        assert_eq!(calls, 3);
    }
    Ok(())
}
