//! Literal boundaries, including nested template interpolation and regular expressions.

pub(super) fn regex_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut class = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' | b'\r' => return None,
            b'\\' => i += 2,
            b'[' => {
                class = true;
                i += 1;
            }
            b']' => {
                class = false;
                i += 1;
            }
            b'/' if !class => {
                i += 1;
                while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                return Some(i);
            }
            _ => i += 1,
        }
    }
    None
}

pub(super) fn template_end(bytes: &[u8], start: usize) -> usize {
    // Zero denotes a template frame; nonzero denotes interpolation brace depth.
    let mut frames = vec![0usize];
    let mut i = start + 1;
    while i < bytes.len() {
        let Some(frame) = frames.last_mut() else {
            return i;
        };
        if *frame == 0 {
            match bytes[i] {
                b'\\' => i = (i + 2).min(bytes.len()),
                b'`' => {
                    frames.pop();
                    i += 1;
                }
                b'$' if bytes.get(i + 1) == Some(&b'{') => {
                    frames.push(1);
                    i += 2;
                }
                _ => i += 1,
            }
        } else {
            match bytes[i] {
                b'`' => {
                    frames.push(0);
                    i += 1;
                }
                b'"' | b'\'' => i = quoted_end(bytes, i),
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    i += 2;
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    i += 2;
                    while i + 1 < bytes.len() && &bytes[i..i + 2] != b"*/" {
                        i += 1;
                    }
                    i = (i + 2).min(bytes.len());
                }
                b'/' if regex_start(bytes, i) => i = regex_end(bytes, i).unwrap_or(i + 1),
                b'{' => {
                    *frame += 1;
                    i += 1;
                }
                b'}' => {
                    *frame -= 1;
                    if *frame == 0 {
                        frames.pop();
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        if frames.len() > 64 {
            return bytes.len();
        }
        if frames.is_empty() {
            return i;
        }
    }
    bytes.len()
}
fn regex_start(bytes: &[u8], start: usize) -> bool {
    let mut end = start;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end == 0 || b"{(=[,:;!?&|+-*%<>".contains(&bytes[end - 1]) {
        return true;
    }
    let mut word = end;
    while word > 0 && bytes[word - 1].is_ascii_alphabetic() {
        word -= 1;
    }
    matches!(
        &bytes[word..end],
        b"return" | b"throw" | b"case" | b"yield" | b"void" | b"typeof"
    )
}
fn quoted_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
        } else if bytes[i] == quote {
            return i + 1;
        } else {
            i += 1;
        }
    }
    bytes.len()
}
