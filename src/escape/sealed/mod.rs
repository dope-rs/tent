use std::num::NonZeroU64;

use crate::{Literal, Sink, escape::Text};

cfg_select! {
    all(target_arch = "aarch64", target_feature = "neon") => {
        mod aarch64;
        use aarch64::Mask;
    }
    all(target_arch = "x86_64", target_feature = "sse2") => {
        mod x86_64;
        use x86_64::Mask;
    }
    _ => {
        mod scalar;
        use scalar::Mask;
    }
}

pub(super) fn escape<const WIDE: bool, const ATTRIBUTE: bool, S: Sink + ?Sized>(
    Text(text): Text<'_, WIDE>,
    output: &mut S,
) -> Result<(), S::Error> {
    let bytes = text.as_bytes();
    let mut idx = 0;
    let mut start = 0;
    while idx < bytes.len() {
        let Mask(mut mask) = if WIDE {
            unsafe { Mask::scan::<ATTRIBUTE>(bytes, &mut idx) }
        } else {
            Mask(1)
        };
        let Some(mut pending) = NonZeroU64::new(mask) else {
            break;
        };
        loop {
            let next = idx + (pending.trailing_zeros() >> Mask::SHIFT) as usize;
            mask = pending.get() & (pending.get() - 1);
            let prefix = || {
                if S::COUNT {
                    ""
                } else {
                    unsafe { text.get_unchecked(start..next) }
                }
            };
            'candidate: {
                match unsafe { *bytes.get_unchecked(next) } {
                    b'&' => output.put_entity(prefix(), Literal(b"&amp;")),
                    b'<' => output.put_entity(prefix(), Literal(b"&lt;")),
                    b'>' => output.put_entity(prefix(), Literal(b"&gt;")),
                    b'"' if ATTRIBUTE => output.put_entity(prefix(), Literal(b"&quot;")),
                    b'\'' if ATTRIBUTE => output.put_entity(prefix(), Literal(b"&#x27;")),
                    _ => break 'candidate,
                }?;
                if !S::COUNT {
                    start = next + 1;
                }
            }
            pending = match NonZeroU64::new(mask) {
                Some(pending) => pending,
                None => break,
            };
        }
        idx += if WIDE { Mask::WIDTH } else { 1 };
    }
    if !S::COUNT && start < text.len() {
        output.put(unsafe { text.get_unchecked(start..) })?;
    }
    Ok(())
}
