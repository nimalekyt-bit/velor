#[must_use]
pub fn pseudolocalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    out.push('[');
    for ch in input.chars() {
        let mapped = match ch {
            'a' => 'á',
            'e' => 'é',
            'i' => 'í',
            'o' => 'ó',
            'u' => 'ú',
            'A' => 'Á',
            'E' => 'É',
            'O' => 'Ó',
            _ => ch,
        };
        out.push(mapped);
    }
    let pad = (input.chars().count() / 3).max(2);
    for _ in 0..pad {
        out.push('~');
    }
    out.push(']');
    out
}
