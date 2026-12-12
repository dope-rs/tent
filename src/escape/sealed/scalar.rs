pub(super) struct Mask(pub(super) u64);

impl Mask {
    pub(super) const SHIFT: u32 = 0;
    pub(super) const WIDTH: usize = 1;

    pub(super) unsafe fn scan<const ATTRIBUTE: bool>(_: &[u8], _: &mut usize) -> Self {
        Self(1)
    }
}
