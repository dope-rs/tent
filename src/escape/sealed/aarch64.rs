use std::arch::asm;

pub(super) struct Mask(pub(super) u64);

impl Mask {
    pub(super) const SHIFT: u32 = 2;
    pub(super) const WIDTH: usize = 16;

    pub(super) unsafe fn scan<const ATTRIBUTE: bool>(bytes: &[u8], idx: &mut usize) -> Self {
        let mask;
        unsafe {
            asm!(
                "sub {remaining}, {len}, {idx}",
                "mov {keep}, #0x1111111111111111",
                "movi d2, #{low}",
                "movi d3, #0x00ff00ff00000000",
                "ext v3.16b, v3.16b, v3.16b, #8",
                "movi v1.16b, #0x20",
                "cmp {remaining}, #16",
                "b.lo 3f",
                "2:",
                "ldr q0, [{ptr}, {idx}]",
                "eor v0.16b, v0.16b, v1.16b",
                "tbl v0.16b, {{v2.16b, v3.16b}}, v0.16b",
                "shrn v0.8b, v0.8h, #4",
                "fmov {mask}, d0",
                "and {mask}, {mask}, {keep}",
                "cbnz {mask}, 4f",
                "add {idx}, {idx}, #16",
                "sub {remaining}, {remaining}, #16",
                "cmp {remaining}, #16",
                "b.hs 2b",
                "cbz {remaining}, 4f",
                "3:",
                "mov {mask}, #16",
                "sub {mask}, {mask}, {remaining}",
                "lsl {mask}, {mask}, #2",
                "lsl {keep}, {keep}, {mask}",
                "sub {idx}, {len}, #16",
                "mov {remaining}, #16",
                "b 2b",
                "4:",
                ptr = in(reg) bytes.as_ptr(),
                len = in(reg) bytes.len(),
                idx = inout(reg) *idx,
                remaining = out(reg) _,
                keep = out(reg) _,
                mask = out(reg) mask,
                low = const if ATTRIBUTE { 0xffff000000ff0000u64 } else { 0x00ff000000000000u64 },
                out("v0") _,
                out("v1") _,
                out("v2") _,
                out("v3") _,
                options(readonly, nostack),
            );
        }
        Self(mask)
    }
}
