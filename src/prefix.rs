use std::collections::TryReserveError;

use crate::{Literal, sealed};

#[doc(hidden)]
pub struct Prefix<'a>(&'a str);

impl<'a> Prefix<'a> {
    pub const fn new(text: &'a str) -> Self {
        Self(text)
    }

    pub fn try_string(self, capacity: usize) -> Result<String, TryReserveError> {
        let mut out = String::new();
        sealed::append::<true, 0>(&mut out, self.0, Literal(&[]), capacity)?;
        Ok(out)
    }
}
