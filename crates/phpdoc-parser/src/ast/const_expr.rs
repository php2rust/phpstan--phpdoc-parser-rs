//! Port of the `PHPStan\PhpDocParser\Ast\ConstExpr` namespace: constant
//! expressions (literals, arrays and constant fetches).
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/ConstExpr/ConstExprNode.php src/Ast/ConstExpr/ConstExprArrayItemNode.php src/Ast/ConstExpr/ConstExprArrayNode.php src/Ast/ConstExpr/ConstExprFalseNode.php src/Ast/ConstExpr/ConstExprFloatNode.php src/Ast/ConstExpr/ConstExprIntegerNode.php src/Ast/ConstExpr/ConstExprNullNode.php src/Ast/ConstExpr/ConstExprStringNode.php src/Ast/ConstExpr/ConstExprTrueNode.php src/Ast/ConstExpr/ConstFetchNode.php src/Ast/ConstExpr/DoctrineConstExprStringNode.php

use std::fmt;

use php2rs_compatibility_tools::value::string::PhpString;

use super::{Attributes, impl_node, impl_node_enum};

/// `ConstExprNode`: one variant per class that the parsers return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstExprNode {
    /// `ConstExprArrayNode`
    Array(ConstExprArrayNode),
    /// `ConstExprFalseNode`
    False(ConstExprFalseNode),
    /// `ConstExprFloatNode`
    Float(ConstExprFloatNode),
    /// `ConstExprIntegerNode`
    Integer(ConstExprIntegerNode),
    /// `ConstExprNullNode`
    Null(ConstExprNullNode),
    /// `ConstExprStringNode`
    String(ConstExprStringNode),
    /// `ConstExprTrueNode`
    True(ConstExprTrueNode),
    /// `ConstFetchNode`
    ConstFetch(ConstFetchNode),
    /// `DoctrineConstExprStringNode`
    DoctrineString(DoctrineConstExprStringNode),
}

impl_node_enum!(ConstExprNode {
    Array,
    False,
    Float,
    Integer,
    Null,
    String,
    True,
    ConstFetch,
    DoctrineString,
});

impl ConstExprNode {
    /// The PHP class name without its namespace, e.g. `ConstExprTrueNode`.
    #[must_use]
    pub const fn class_name(&self) -> &'static str {
        match self {
            Self::Array(_) => "ConstExprArrayNode",
            Self::False(_) => "ConstExprFalseNode",
            Self::Float(_) => "ConstExprFloatNode",
            Self::Integer(_) => "ConstExprIntegerNode",
            Self::Null(_) => "ConstExprNullNode",
            Self::String(_) => "ConstExprStringNode",
            Self::True(_) => "ConstExprTrueNode",
            Self::ConstFetch(_) => "ConstFetchNode",
            Self::DoctrineString(_) => "DoctrineConstExprStringNode",
        }
    }
}

/// `ConstExprArrayItemNode`: `key => value`, or a value alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstExprArrayItemNode {
    /// `key`
    pub key: Option<Box<ConstExprNode>>,
    /// `value`
    pub value: Box<ConstExprNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConstExprArrayItemNode {
    /// `new ConstExprArrayItemNode($key, $value)`.
    #[must_use]
    pub fn new(key: Option<ConstExprNode>, value: ConstExprNode) -> Self {
        Self {
            key: key.map(Box::new),
            value: Box::new(value),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConstExprArrayItemNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key {
            Some(key) => write!(f, "{key} => {}", self.value),
            None => write!(f, "{}", self.value),
        }
    }
}

/// `ConstExprArrayNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstExprArrayNode {
    /// `items`
    pub items: Vec<ConstExprArrayItemNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConstExprArrayNode {
    /// `new ConstExprArrayNode($items)`.
    #[must_use]
    pub fn new(items: Vec<ConstExprArrayItemNode>) -> Self {
        Self {
            items,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConstExprArrayNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        write_joined(f, &self.items, ", ")?;
        f.write_str("]")
    }
}

/// Writes `items` separated by `separator`, as PHP's `implode()`.
pub(crate) fn write_joined<T: fmt::Display>(
    f: &mut fmt::Formatter<'_>,
    items: &[T],
    separator: &str,
) -> fmt::Result {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_str(separator)?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

macro_rules! keyword_node {
    ($(#[$doc:meta] $name:ident => $text:literal),+ $(,)?) => {
        $(
            #[$doc]
            #[derive(Debug, Clone, Default, PartialEq, Eq)]
            pub struct $name {
                /// The node's attributes.
                pub attributes: Attributes,
            }

            impl $name {
                /// A node without attributes.
                #[must_use]
                pub fn new() -> Self {
                    Self::default()
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str($text)
                }
            }
        )+
    };
}

keyword_node!(
    /// `ConstExprFalseNode`
    ConstExprFalseNode => "false",
    /// `ConstExprNullNode`
    ConstExprNullNode => "null",
    /// `ConstExprTrueNode`
    ConstExprTrueNode => "true",
);

macro_rules! literal_node {
    ($(#[$doc:meta] $name:ident),+ $(,)?) => {
        $(
            #[$doc]
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub struct $name {
                /// `value`, as written (for integers: in decimal).
                pub value: String,
                /// The node's attributes.
                pub attributes: Attributes,
            }

            impl $name {
                /// A node for `value`.
                pub fn new(value: impl Into<String>) -> Self {
                    Self {
                        value: value.into(),
                        attributes: Attributes::default(),
                    }
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(&self.value)
                }
            }
        )+
    };
}

literal_node!(
    /// `ConstExprFloatNode`
    ConstExprFloatNode,
    /// `ConstExprIntegerNode`
    ConstExprIntegerNode,
);

/// `ConstExprStringNode::SINGLE_QUOTED` and `DOUBLE_QUOTED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteType {
    /// `SINGLE_QUOTED` (1)
    SingleQuoted = 1,
    /// `DOUBLE_QUOTED` (2)
    DoubleQuoted = 2,
}

/// `ConstExprStringNode`. The value is bytes, as in PHP: an escape such as
/// `"\xff"` gives a value that is not UTF-8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstExprStringNode {
    /// `value`, unescaped.
    pub value: PhpString,
    /// `quoteType`
    pub quote_type: QuoteType,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConstExprStringNode {
    /// `new ConstExprStringNode($value, $quoteType)`.
    pub fn new(value: impl Into<PhpString>, quote_type: QuoteType) -> Self {
        Self {
            value: value.into(),
            quote_type,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConstExprStringNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self.quote_type {
            QuoteType::SingleQuoted => {
                let mut out = Vec::with_capacity(self.value.len() + 2);
                out.push(b'\'');
                for &b in self.value.iter() {
                    if b == b'\'' || b == b'\\' {
                        out.push(b'\\');
                    }
                    out.push(b);
                }
                out.push(b'\'');
                out
            }
            QuoteType::DoubleQuoted => {
                let mut out = vec![b'"'];
                out.extend(escape_double_quoted_string(&self.value));
                out.push(b'"');
                out
            }
        };
        f.write_str(&String::from_utf8_lossy(&text))
    }
}

/// `escapeDoubleQuotedString()`: `addcslashes($value, "\n\r\t\f\v$\"\\")`,
/// then each control byte and each byte of an invalid UTF-8 sequence as
/// `\xhh`. Upstream finds those bytes with a pattern of one-byte matches
/// and look-arounds on the escaped string; each byte is tested here
/// against the same alternatives.
fn escape_double_quoted_string(value: &[u8]) -> Vec<u8> {
    let mut escaped = Vec::with_capacity(value.len());
    for &b in value {
        match b {
            b'\n' => escaped.extend_from_slice(b"\\n"),
            b'\r' => escaped.extend_from_slice(b"\\r"),
            b'\t' => escaped.extend_from_slice(b"\\t"),
            0x0c => escaped.extend_from_slice(b"\\f"),
            0x0b => escaped.extend_from_slice(b"\\v"),
            b'$' | b'"' | b'\\' => {
                escaped.push(b'\\');
                escaped.push(b);
            }
            _ => escaped.push(b),
        }
    }
    let mut out = Vec::with_capacity(escaped.len());
    for i in 0..escaped.len() {
        let b = escaped[i];
        if needs_hex_escape(&escaped, i) {
            out.extend_from_slice(format!("\\x{b:02x}").as_bytes());
        } else {
            out.push(b);
        }
    }
    out
}

/// Whether byte `i` of `s` matches upstream's pattern of control bytes and
/// invalid UTF-8.
fn needs_hex_escape(s: &[u8], i: usize) -> bool {
    let at = |offset: isize| -> Option<u8> {
        i.checked_add_signed(offset).and_then(|j| s.get(j).copied())
    };
    let is = |offset: isize, lo: u8, hi: u8| at(offset).is_some_and(|b| (lo..=hi).contains(&b));
    let cont = |offset: isize| is(offset, 0x80, 0xbf);
    let b = s[i];
    // Control characters; invalid UTF-8 bytes.
    if matches!(b, 0x00..=0x08 | 0x0E..=0x1F | 0xC0..=0xC1 | 0xF5..=0xFF) {
        return true;
    }
    // Overlong encodings of prior code points.
    if (b == 0xe0 && is(1, 0x80, 0x9f)) || (b == 0xf0 && is(1, 0x80, 0x8f)) {
        return true;
    }
    // Invalid UTF-8 sequence starts.
    if (matches!(b, 0xc2..=0xdf) && !cont(1))
        || (matches!(b, 0xe0..=0xef) && !(cont(1) && cont(2)))
        || (matches!(b, 0xf0..=0xf4) && !(cont(1) && cont(2) && cont(3)))
    {
        return true;
    }
    if !(0x80..=0xbf).contains(&b) {
        return false;
    }
    // Invalid UTF-8 sequence middle.
    if is(-1, 0x00, 0x7f) || is(-1, 0xf5, 0xff) {
        return true;
    }
    // Overlong sequence: no lead byte before it.
    let lead_before = is(-1, 0xc2, 0xdf)
        || is(-1, 0xe0, 0xef)
        || (is(-2, 0xe0, 0xef) && cont(-1))
        || is(-1, 0xf0, 0xf4)
        || (is(-2, 0xf0, 0xf4) && cont(-1))
        || (is(-3, 0xf0, 0xf4) && cont(-2) && cont(-1));
    if !lead_before {
        return true;
    }
    // Short 3 byte sequence; short 4 byte sequences.
    (is(-1, 0xe0, 0xef) && !cont(1))
        || (is(-1, 0xf0, 0xf4) && !(cont(1) && cont(2)))
        || (is(-2, 0xf0, 0xf4) && cont(-1) && !cont(1))
}

/// `ConstFetchNode`: `CLASS::NAME`, or `NAME` when the class is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstFetchNode {
    /// `className`: the class name for class constants, or empty.
    pub class_name: String,
    /// `name`
    pub name: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConstFetchNode {
    /// `new ConstFetchNode($className, $name)`.
    pub fn new(class_name: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
            name: name.into(),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConstFetchNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.class_name.is_empty() {
            f.write_str(&self.name)
        } else {
            write!(f, "{}::{}", self.class_name, self.name)
        }
    }
}

/// `DoctrineConstExprStringNode`: a Doctrine annotation string, where `""`
/// stands for one `"`. In PHP it extends `ConstExprStringNode` with
/// `quoteType` `DOUBLE_QUOTED`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineConstExprStringNode {
    /// `value`, unescaped.
    pub value: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineConstExprStringNode {
    /// `new DoctrineConstExprStringNode($value)`.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            attributes: Attributes::default(),
        }
    }

    /// `quoteType`: always `DOUBLE_QUOTED`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a property of the instance upstream")]
    pub const fn quote_type(&self) -> QuoteType {
        QuoteType::DoubleQuoted
    }

    /// `unescape($value)`: the text between the quotes, with `""` read as
    /// `"`.
    #[must_use]
    pub fn unescape(value: &str) -> String {
        let inner = value
            .get(1..value.len().saturating_sub(1))
            .unwrap_or_default();
        inner.replace("\"\"", "\"")
    }
}

impl fmt::Display for DoctrineConstExprStringNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", self.value.replace('"', "\"\""))
    }
}

impl_node!(
    ConstExprArrayItemNode,
    ConstExprArrayNode,
    ConstExprFalseNode,
    ConstExprFloatNode,
    ConstExprIntegerNode,
    ConstExprNullNode,
    ConstExprStringNode,
    ConstExprTrueNode,
    ConstFetchNode,
    DoctrineConstExprStringNode,
);
