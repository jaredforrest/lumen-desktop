fn surrogate(raw: &[u8], i: usize) -> Option<usize> {
    let number = std::str::from_utf8(&raw[i + 2..i + 6])
        .ok()
        .and_then(|value| u16::from_str_radix(value, 16).ok());
    let number = number?;
    if (0xD800..=0xDBFF).contains(&number) && i + 12 <= raw.len() && &raw[i + 6..i + 8] == b"\\u" {
        let next = std::str::from_utf8(&raw[i + 8..i + 12])
            .ok()
            .and_then(|value| u16::from_str_radix(value, 16).ok());
        if next.is_some_and(|next| (0xDC00..=0xDFFF).contains(&next)) {
            return Some(12);
        }
    }
    (0xD800..=0xDFFF).contains(&number).then_some(6)
}
pub(super) fn sanitize_lone_surrogates(raw: &[u8]) -> (Vec<u8>, bool) {
    let mut output = Vec::with_capacity(raw.len());
    let mut i = 0;
    let mut quoted = false;
    let mut changed = false;
    while i < raw.len() {
        if raw[i] == b'"' {
            quoted = !quoted;
            output.push(raw[i]);
            i += 1;
            continue;
        }
        if quoted && raw[i] == b'\\' && i + 1 < raw.len() {
            if raw[i + 1] == b'\\' {
                output.extend_from_slice(&raw[i..i + 2]);
                i += 2;
                continue;
            }
            if raw[i + 1] == b'u' && i + 6 <= raw.len() {
                match surrogate(raw, i) {
                    Some(12) => {
                        output.extend_from_slice(&raw[i..i + 12]);
                        i += 12;
                        continue;
                    }
                    Some(6) => {
                        output.extend_from_slice(b"\\uFDD0");
                        i += 6;
                        changed = true;
                        continue;
                    }
                    _ => (),
                }
            }
            output.extend_from_slice(&raw[i..i + 2]);
            i += 2;
            continue;
        }
        output.push(raw[i]);
        i += 1;
    }
    (output, changed)
}
