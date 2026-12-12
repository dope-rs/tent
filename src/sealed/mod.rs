use std::{collections::TryReserveError, ptr};

use crate::Literal;

pub(super) mod run;

pub(crate) fn append<const EXACT: bool, const N: usize>(
    out: &mut String,
    text: &str,
    suffix: Literal<N>,
    capacity: usize,
) -> Result<(), TryReserveError> {
    let len = text.len() + N;
    if EXACT {
        out.try_reserve_exact(capacity.max(len))?;
    } else {
        if len == 0 {
            return Ok(());
        }
        out.try_reserve(len)?;
    }
    // SAFETY: reservation admits this complete, disjoint UTF-8 append.
    unsafe {
        let end = write(out, out.len(), [text], suffix);
        out.as_mut_vec().set_len(end);
    }
    Ok(())
}

unsafe fn write<const M: usize, const N: usize>(
    out: &mut String,
    mut len: usize,
    parts: [&str; M],
    suffix: Literal<N>,
) -> usize {
    // SAFETY: the caller admitted these exact disjoint UTF-8 bytes into the spare allocation.
    unsafe {
        let dst = out.as_mut_vec().as_mut_ptr();
        for part in parts {
            if !part.is_empty() {
                ptr::copy_nonoverlapping(part.as_ptr(), dst.add(len), part.len());
                len += part.len();
            }
        }
        if N != 0 {
            dst.add(len).cast::<[u8; N]>().write(*suffix.0);
        }
    }
    len + N
}
