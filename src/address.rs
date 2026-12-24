pub(super) fn is_safe(text: &str) -> bool {
    let mut name = [0; 7];
    let mut slots = name.iter_mut();
    for byte in text.bytes() {
        match byte {
            0..=b' ' if slots.len() == 7 => continue,
            b'\t' | b'\r' | b'\n' => continue,
            b':' if slots.len() != 7 => {
                return matches!(
                    &name,
                    b"http\0\0\0" | b"https\0\0" | b"mailto\0" | b"tel\0\0\0\0"
                );
            }
            b'a'..=b'z' | b'A'..=b'Z' => {}
            b'0'..=b'9' | b'+' | b'-' | b'.' if slots.len() != 7 => {}
            _ => return true,
        }
        if let Some(slot) = slots.next() {
            *slot = byte.to_ascii_lowercase();
        }
    }
    true
}
