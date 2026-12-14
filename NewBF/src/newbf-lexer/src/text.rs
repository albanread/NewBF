//! N34: the text of string and character literals: escapes and the layout of
//! `"""` literals, shared by the parser (interpolated strings) and sema.

/// The value of the escape whose text after the backslash starts `rest`, and
/// the bytes it takes: `n`, `x41`, `u{1F600}`, …. `None` for an unknown one.
pub fn escape_value(rest: &str) -> Option<(u32, usize)> {
    let c = rest.chars().next()?;
    let simple = match c {
        '0' => 0,
        'a' => 7,
        'b' => 8,
        't' => 9,
        'n' => 10,
        'v' => 11,
        'f' => 12,
        'r' => 13,
        '\\' | '"' | '\'' => c as u32,
        'x' => {
            let hex = rest.get(1..3)?;
            return u32::from_str_radix(hex, 16).ok().map(|v| (v, 3));
        }
        'u' => {
            let body = rest.strip_prefix("u{")?;
            let end = body.find('}')?;
            let v = u32::from_str_radix(&body[..end], 16).ok()?;
            return char::from_u32(v).map(|_| (v, end + 3));
        }
        _ => return None,
    };
    Some((simple, 1))
}

/// N43: `u{D800}` .. `u{DFFF}`: half of a pair of UTF-16, and no character by
/// itself; `'\u{D800}'` is a `char16`.
pub fn surrogate(rest: &str) -> Option<u32> {
    let body = rest.strip_prefix("u{")?;
    let v = u32::from_str_radix(&body[..body.find('}')?], 16).ok()?;
    (0xD800..0xE000).contains(&v).then_some(v)
}

/// The same as a character of a string. (N47: `\xFF` is a byte, and no
/// character: until [`bytes`] it stands as one of the last of plane 16, which
/// no text has.)
pub fn escape_char(rest: &str) -> Option<(char, usize)> {
    let (v, n) = escape_value(rest)?;
    let v = if rest.starts_with('x') && v > 0x7F { BYTE + v } else { v };
    char::from_u32(v).map(|c| (c, n))
}

const BYTE: u32 = 0x10_FE00;

/// N47: the bytes of a literal's text.
pub fn bytes(text: &str) -> std::borrow::Cow<'_, [u8]> {
    let byte = |c: char| (c as u32).checked_sub(BYTE).filter(|b| (0x80..0x100).contains(b));
    if !text.contains(|c| byte(c).is_some()) {
        return text.as_bytes().into();
    }
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        match byte(c) {
            Some(b) => out.push(b as u8),
            None => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out.into()
}

/// The content of a `"""` literal whose text between the delimiters is
/// `body`: the byte range that holds its lines, and the indentation (that of
/// the closing delimiter's line) each line starts with. The line break after
/// the opening delimiter and the one before the closing one are not content.
/// `None` for a literal on one line.
pub fn multiline_layout(body: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let first = body.find('\n')?;
    let last = body.rfind('\n')?;
    let header = &body[last + 1..];
    if !body[..first].trim().is_empty() || !header.trim().is_empty() {
        return None;
    }
    if first == last {
        return Some((first + 1..first + 1, header));
    }
    let end = if body[..last].ends_with('\r') { last - 1 } else { last };
    Some((first + 1..end, header))
}

/// How many bytes of `line` are the indentation `header`.
pub fn indent_len(line: &str, header: &str) -> usize {
    line.bytes().zip(header.bytes()).take_while(|(a, b)| a == b).count()
}

/// N47: the text whose [`bytes`] are these.
pub fn of_bytes(bytes: impl IntoIterator<Item = u8>) -> String {
    bytes.into_iter().filter_map(|b| if b < 0x80 { Some(b as char) } else { char::from_u32(BYTE + b as u32) }).collect()
}
