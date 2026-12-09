//! Port of `PHPStan\PhpDocParser\Parser\IntegerLiteralNormalizer`.
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/IntegerLiteralNormalizer.php

/// `IntegerLiteralNormalizer::normalizeToDecimal($literal)`: an integer
/// literal in any base, such as `0x1F`, `0b101`, `0o17` or `017`, as a
/// decimal number of any size, such as `31`.
#[must_use]
pub fn normalize_to_decimal(literal: &str) -> String {
    let literal: String = literal.chars().filter(|&c| c != '_').collect();
    let mut sign = "";
    let mut literal = literal.as_str();
    if let Some(first) = literal.chars().next()
        && (first == '-' || first == '+')
    {
        sign = if first == '-' { "-" } else { "" };
        literal = &literal[1..];
    }
    let prefix = literal.get(..2).unwrap_or(literal).to_ascii_lowercase();
    let (base, digits) = match prefix.as_str() {
        "0x" => (16, &literal[2..]),
        "0b" => (2, &literal[2..]),
        "0o" => (8, &literal[2..]),
        _ if literal.starts_with('0') && literal.bytes().all(|b| (b'0'..=b'7').contains(&b)) => {
            (8, literal)
        }
        _ => (10, literal),
    };
    let decimal = if base == 10 {
        digits.trim_start_matches('0').to_owned()
    } else {
        // decimal digits, least significant first
        let mut decimal_digits: Vec<u32> = vec![0];
        for character in digits.chars() {
            // intval($character, $base): an invalid digit reads as 0
            let mut carry = character.to_digit(base).unwrap_or(0);
            for digit in &mut decimal_digits {
                let product = *digit * base + carry;
                *digit = product % 10;
                carry = product / 10;
            }
            while carry > 0 {
                decimal_digits.push(carry % 10);
                carry /= 10;
            }
        }
        decimal_digits
            .iter()
            .rev()
            .filter_map(|&d| char::from_digit(d, 10))
            .collect::<String>()
            .trim_start_matches('0')
            .to_owned()
    };
    if decimal.is_empty() {
        return "0".to_owned();
    }
    format!("{sign}{decimal}")
}
