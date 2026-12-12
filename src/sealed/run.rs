use std::fmt::NumBuffer;

use crate::{Literal, sealed};

pub struct Run<'out, 'text> {
    out: &'out mut String,
    end: usize,
    after: &'text str,
}

impl<'out, 'text> Run<'out, 'text> {
    pub fn try_new(out: &'out mut String, before: &str, after: &'text str) -> Option<Self> {
        let len = (before.len() + after.len()).checked_add(11)?;
        if len > out.capacity() - out.len() {
            return None;
        }
        // SAFETY: the complete run fits the exclusive spare capacity.
        let end = unsafe { sealed::write(out, out.len(), [before], Literal(&[])) };
        Some(Self { out, end, after })
    }

    pub fn i32(mut self, value: i32) {
        let mut number = NumBuffer::new();
        let digits = value.format_into(&mut number);
        // SAFETY: the exclusive loan retains room for all 11 digits/sign bytes and the suffix.
        self.end = unsafe { sealed::write(self.out, self.end, [digits, self.after], Literal(&[])) };
    }
}

impl Drop for Run<'_, '_> {
    fn drop(&mut self) {
        // SAFETY: end covers initialized UTF-8, just the prefix on break or continue.
        unsafe { self.out.as_mut_vec().set_len(self.end) };
    }
}
