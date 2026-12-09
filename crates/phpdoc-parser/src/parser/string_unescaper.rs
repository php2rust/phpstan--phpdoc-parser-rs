//! Port of `PHPStan\PhpDocParser\Parser\StringUnescaper`: the value of a
//! quoted string token.
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/StringUnescaper.php

/// `StringUnescaper::unescapeString($string)`: the value of a string token.
///
/// The bytes between the quotes of a single- or double-quoted string
/// token, with its escape sequences read. A double-quoted string can give bytes that are not
/// UTF-8 (`"\xff"`).
#[must_use]
pub fn unescape_string(string: &str) -> Vec<u8> {
    let bytes = string.as_bytes();
    let inner = if bytes.len() >= 2 {
        &bytes[1..bytes.len() - 1]
    } else {
        &[][..]
    };
    if bytes.first() == Some(&b'\'') {
        return replace_single_quoted(inner);
    }
    parse_escape_sequences(&replace_all(inner, b"\\\"", b"\""))
}

/// `str_replace(['\\\\', '\\\''], ['\\', '\''], ...)`: each search
/// string over the whole subject in turn.
fn replace_single_quoted(s: &[u8]) -> Vec<u8> {
    replace_all(&replace_all(s, b"\\\\", b"\\"), b"\\'", b"'")
}

fn replace_all(s: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// `parseEscapeSequences()`: replaces each match of
/// `~\\([\\nrtfve]|[xX][0-9a-fA-F]{1,2}|[0-7]{1,3}|u\{([0-9a-fA-F]+)\})~`.
fn parse_escape_sequences(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\'
            && let Some((replacement, len)) = escape_at(&s[i + 1..])
        {
            out.extend(replacement);
            i += 1 + len;
            continue;
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// The replacement for the escape after a backslash, and its length.
fn escape_at(s: &[u8]) -> Option<(Vec<u8>, usize)> {
    let first = *s.first()?;
    let simple = match first {
        b'\\' => Some(b'\\'),
        b'n' => Some(b'\n'),
        b'r' => Some(b'\r'),
        b't' => Some(b'\t'),
        b'f' => Some(0x0c),
        b'v' => Some(0x0b),
        b'e' => Some(0x1b),
        _ => None,
    };
    if let Some(byte) = simple {
        return Some((vec![byte], 1));
    }
    if first == b'x' || first == b'X' {
        let digits = s[1..]
            .iter()
            .take(2)
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        if digits > 0 {
            let value = digits_value(&s[1..=digits], 16);
            return Some((vec![u8::try_from(value % 256).unwrap_or(0)], 1 + digits));
        }
        return None;
    }
    if (b'0'..=b'7').contains(&first) {
        let digits = s
            .iter()
            .take(3)
            .take_while(|b| (b'0'..=b'7').contains(b))
            .count();
        let value = digits_value(&s[..digits], 8);
        // chr() takes the value modulo 256.
        return Some((vec![u8::try_from(value % 256).unwrap_or(0)], digits));
    }
    if first == b'u' && s.get(1) == Some(&b'{') {
        let digits = s[2..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
        if digits > 0 && s.get(2 + digits) == Some(&b'}') {
            let value = digits_value(&s[2..2 + digits], 16);
            return Some((code_point_to_utf8(value), 3 + digits));
        }
    }
    None
}

/// `hexdec()` and `octdec()` of valid digits, saturating where PHP would
/// turn to a float.
fn digits_value(digits: &[u8], base: u64) -> u64 {
    digits.iter().fold(0_u64, |acc, &d| {
        let digit = u64::from(char::from(d).to_digit(16).unwrap_or(0));
        acc.saturating_mul(base).saturating_add(digit)
    })
}

/// `codePointToUtf8()`.
fn code_point_to_utf8(num: u64) -> Vec<u8> {
    let byte = |v: u64| u8::try_from(v & 0xff).unwrap_or(0);
    if num <= 0x7f {
        return vec![byte(num)];
    }
    if num <= 0x7ff {
        return vec![byte((num >> 6) + 0xc0), byte((num & 0x3f) + 0x80)];
    }
    if num <= 0xffff {
        return vec![
            byte((num >> 12) + 0xe0),
            byte(((num >> 6) & 0x3f) + 0x80),
            byte((num & 0x3f) + 0x80),
        ];
    }
    if num <= 0x001f_ffff {
        return vec![
            byte((num >> 18) + 0xf0),
            byte(((num >> 12) & 0x3f) + 0x80),
            byte(((num >> 6) & 0x3f) + 0x80),
            byte((num & 0x3f) + 0x80),
        ];
    }
    // Invalid UTF-8 codepoint escape sequence: Codepoint too large
    vec![0xef, 0xbf, 0xbd]
}
