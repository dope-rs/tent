mod length;

use std::{collections::TryReserveError, fmt::Display, hint::black_box};

pub(super) fn integers<T: tent::Html + Display>(values: &[T]) -> Result<(), TryReserveError> {
    for value in values {
        let value = black_box(value);
        let out = tent::html!("(value)\n\"/\"\n!{value}");
        assert_eq!(out, format!("{value}/{value}"));
    }
    Ok(())
}

pub(super) fn render<S: tent::Sink>(rows: &[(i32, &str)], output: &mut S) -> Result<(), S::Error> {
    tent::html_into!(
        "section\n  - for row in rows\n    p dataId=(row.0)\n      (row.1)\n      !{row.0}\nbr",
        output,
    );
    Ok(())
}

pub(super) fn length(rows: &[(i32, &str)]) -> usize {
    let mut length = length::Length(0);
    let Ok(()) = render(rows, &mut length);
    length.0
}

pub(super) struct Reject(pub usize);

impl tent::Sink for Reject {
    type Error = u8;

    fn put(&mut self, text: &str) -> Result<(), Self::Error> {
        self.0 += text.len();
        Ok(())
    }

    fn put_entity<const N: usize>(
        &mut self,
        _: &str,
        _: tent::Literal<'_, N>,
    ) -> Result<(), Self::Error> {
        Err(7)
    }
}

pub(super) fn reject(output: &mut Reject, calls: &mut usize) -> Result<(), u8> {
    tent::html_into!(
        r#"p ({ *calls += 1; "prefix&tail" }) ({ *calls += 1; "later" })"#,
        output,
    );
    Ok(())
}
