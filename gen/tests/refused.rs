//! what no template can say, and the word that its author reads

#[path = "../src/html/mod.rs"]
mod html;
#[path = "../src/reader.rs"]
mod reader;

fn check(rows: &[(&str, &str)]) {
    for (text, want) in rows {
        use crate::html::Mode;
        for mode in [Mode::Inline, Mode::Sure, Mode::Fails] {
            use crate::html::emit;
            let said = emit(text, mode).err().unwrap_or_default();
            assert!(said.starts_with(want), "{text:?}: {said:?}");
        }
    }
}

/// lines that are neither an element, nor a value, nor text, nor Rust
#[test]
fn lines() {
    check(&[
        ("", "line 1: expected a template"),
        ("\n// a", "line 1: expected a template"),
        ("/a", "line 1: expected a name, got `/`"),
        ("|a", "line 1: expected a blank, got `a`"),
        ("|\ta", "line 1: expected a blank, got `\t`"),
        (
            "é",
            "line 1: `é` is no element: a text stands in quotes or behind |",
        ),
        ("p\n    a\n  b", "line 3: no line above stands as deep"),
        ("p\n  a\n\tb", "line 3: no line above stands as deep"),
        (
            "'a'\n  b",
            "line 2: expected an element or a line of Rust above",
        ),
        (
            "| a\n  b",
            "line 2: expected an element or a line of Rust above",
        ),
        (
            "- let a = 1\n  b",
            "line 2: expected an element or a line of Rust above",
        ),
        ("- while a", "line 1: expected for, if, else, let or match"),
        ("- for a", "line 1: expected control expression: "),
        ("- let = a", "line 1: expected let binding: "),
        ("- if a", "line 1: expected an indented block"),
        ("- else\n  a", "line 1: expected if before else"),
        (
            "- if a\n  b\nbr\n- else\n  c",
            "line 4: expected if before else",
        ),
    ]);
}

/// names and values that touch what they should not, or do not end
#[test]
fn words() {
    let value = "line 1: expected a text in quotes, (value) or !{html}, got ";
    check(&[
        ("p'a'", "line 1: expected a blank, got `'`"),
        ("p(a)", "line 1: expected a blank, got `(`"),
        ("br/", "line 1: expected a blank, got `/`"),
        ("p?(a)", "line 1: expected a blank, got `?`"),
        ("p .a?(b)", "line 1: expected a blank, got `?`"),
        ("p #a?(b)", "line 1: expected a blank, got `?`"),
        ("p a?(b)'c'", "line 1: expected a blank, got `'`"),
        ("p a? (b)", "line 1: expected a bracket behind ?, got ` `"),
        ("p a?='b'", "line 1: expected a bracket behind ?, got `=`"),
        ("p a?(b", "line 1: no `)` ends this Rust on its line"),
        ("p 'a'b", "line 1: expected a blank, got `b`"),
        ("p a/", "line 1: expected a blank, got `/`"),
        ("p .", "line 1: expected a name, got the end of the line"),
        ("p <b>", "line 1: expected a name, got `<`"),
        ("p {a}", "line 1: expected a name, got `{`"),
        ("p a = 'b'", "line 1: expected a name, got `=`"),
        (
            "p 42",
            "line 1: `42` is no attribute: a text stands in quotes",
        ),
        ("p a=b", &format!("{value}`b`")),
        ("p a=", &format!("{value}the end of the line")),
        ("p a= 'b'", &format!("{value}` `")),
        ("p 'a' b", &format!("{value}`b`")),
        ("p !(a)", &format!("{value}`!`")),
        ("p 'a", "line 1: no ' ends this text on its line"),
        ("p (a", "line 1: no `)` ends this Rust on its line"),
        ("p (\")", "line 1: no `)` ends this Rust on its line"),
        ("p (a // )", "line 1: no `)` ends this Rust on its line"),
        ("p !{a", "line 1: no `}` ends this Rust on its line"),
        ("p ()", "line 1: expected expression: "),
        ("p (a b)", "line 1: expected expression: "),
    ]);
}

/// what a browser would lose, or take for something else
#[test]
fn losses() {
    let place = |name| format!("line 1: for {name}, read the value from a data-.. attribute");
    let between = "line 1: two values of an address need a `/`, `?` or `#` between";
    let scheme = "line 1: a value is no scheme: write it, or give a whole address";
    check(&[
        ("br 'a'", "line 1: nothing stands in `br`"),
        ("p\n  IMG\n    a", "line 3: nothing stands in `IMG`"),
        (
            "p.a class='b'",
            "line 1: `class` stands twice, a browser takes the first alone",
        ),
        (
            "p #a ID='b'",
            "line 1: `ID` stands twice, a browser takes the first alone",
        ),
        (
            "p a='\"'\"'\"",
            "line 1: `a` has both quotes in it: write one as &quot;",
        ),
        (
            "script\n  a",
            "line 2: script holds text alone, which stands behind |",
        ),
        (
            "STYLE\n  - if a\n    b",
            "line 3: style holds text alone, which stands behind |",
        ),
        (
            "script '</SCRIPT'",
            "line 1: escape the < in </script inside script text",
        ),
        (
            "style\n  | a\n  | </style",
            "line 3: escape the < in </style inside style text",
        ),
        ("script (a)", &place("script")),
        ("p style=(a)", &place("a style attribute")),
        ("p srcdoc=(a)", &place("srcdoc")),
        ("p onClick='a'(b)", &place("an event attribute")),
        ("p onclick?(a)", &place("an event attribute")),
        ("a href=' JavaScript:'(a)", &place("a javascript: address")),
        ("a href=(a)(b)", between),
        ("a href=(a)'.b'(c)", between),
        ("a href=!{a}(b)", between),
        ("a href=(a)':b'", scheme),
        ("a href=(a)'b:/c'", scheme),
    ]);
}
