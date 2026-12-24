pub(super) fn dashed(name: String) -> String {
    let mut out = String::new();
    let mut from = 0;
    for (index, ch) in name.char_indices() {
        if ch.is_uppercase() {
            out.push_str(&name[from..index]);
            out.push('-');
            out.extend(ch.to_lowercase());
            from = index + ch.len_utf8();
        }
    }
    if from == 0 {
        return name;
    }
    out.push_str(&name[from..]);
    out
}

pub(super) fn unquote(literal: &proc_macro2::Literal) -> Option<String> {
    let text = literal.to_string();
    let text = text.strip_prefix('"')?.strip_suffix('"')?;
    if !text.contains('\\') {
        return Some(text.to_owned());
    }
    use syn::Lit;
    match Lit::new(literal.clone()) {
        Lit::Str(string) => Some(string.value()),
        _ => None,
    }
}
