use crate::Sink;

mod sealed;

struct Text<'a, const WIDE: bool>(&'a str);

pub(super) fn write<const ATTRIBUTE: bool, S: Sink + ?Sized>(
    text: &str,
    output: &mut S,
) -> Result<(), S::Error> {
    if u16::from_le(1) == 1 && text.len() >= 16 {
        sealed::escape::<true, ATTRIBUTE, _>(Text(text), output)
    } else {
        sealed::escape::<false, ATTRIBUTE, _>(Text(text), output)
    }
}
