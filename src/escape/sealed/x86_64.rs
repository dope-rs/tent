use std::arch::asm;

static ESCAPE_MASKS: [u128; 5] = [
    u128::from_ne_bytes([0xfe; 16]),
    u128::from_ne_bytes([0x26; 16]),
    u128::from_ne_bytes([0xfd; 16]),
    u128::from_ne_bytes([0x3c; 16]),
    u128::from_ne_bytes([0x22; 16]),
];

pub(super) struct Mask(pub(super) u64);

impl Mask {
    pub(super) const SHIFT: u32 = 0;
    pub(super) const WIDTH: usize = 16;

    pub(super) unsafe fn scan<const ATTRIBUTE: bool>(bytes: &[u8], idx: &mut usize) -> Self {
        let mask;
        unsafe {
            asm!(
                "mov {remaining}, {len}",
                "sub {remaining}, {idx}",
                "mov {keep:e}, 65535",
                ".if {attribute}",
                "movdqa xmm3, xmmword ptr [rip + {table}]",
                ".endif",
                "movdqa xmm4, xmmword ptr [rip + {table} + 16]",
                "movdqa xmm5, xmmword ptr [rip + {table} + 32]",
                "movdqa xmm6, xmmword ptr [rip + {table} + 48]",
                ".if {attribute}",
                "movdqa xmm7, xmmword ptr [rip + {table} + 64]",
                ".endif",
                "cmp {remaining}, 16",
                "jb 3f",
                "2:",
                "movdqu xmm0, xmmword ptr [{ptr} + {idx}]",
                "movdqa xmm1, xmm0",
                ".if {attribute}",
                "pand xmm1, xmm3",
                ".endif",
                "pcmpeqb xmm1, xmm4",
                "movdqa xmm2, xmm0",
                "pand xmm2, xmm5",
                "pcmpeqb xmm2, xmm6",
                "por xmm2, xmm1",
                ".if {attribute}",
                "pcmpeqb xmm0, xmm7",
                "por xmm2, xmm0",
                ".endif",
                "pmovmskb ecx, xmm2",
                "and ecx, {keep:e}",
                "jnz 4f",
                "add {idx}, 16",
                "sub {remaining}, 16",
                "cmp {remaining}, 16",
                "jae 2b",
                "test {remaining}, {remaining}",
                "jz 4f",
                "3:",
                "mov ecx, 16",
                "sub rcx, {remaining}",
                "shl {keep:e}, cl",
                "mov {idx}, {len}",
                "sub {idx}, 16",
                "mov {remaining}, 16",
                "jmp 2b",
                "4:",
                ptr = in(reg) bytes.as_ptr(),
                len = in(reg) bytes.len(),
                idx = inout(reg) *idx,
                remaining = out(reg) _,
                keep = out(reg) _,
                table = sym ESCAPE_MASKS,
                attribute = const ATTRIBUTE as u8,
                out("rcx") mask,
                out("xmm0") _,
                out("xmm1") _,
                out("xmm2") _,
                out("xmm3") _,
                out("xmm4") _,
                out("xmm5") _,
                out("xmm6") _,
                out("xmm7") _,
                options(readonly, nostack),
            );
        }
        Self(mask)
    }
}
