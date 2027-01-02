//! Port of `PHPStan\PhpDocParser\Lexer\Lexer`: splits a PHPDoc into
//! tokens.
//!
//! PHP builds one pattern from the token patterns, each followed by
//! `(*MARK:<type>)`, and reads the marks out of `preg_match_all()`. PCRE
//! verbs are not translated by php-pcre, so here every token pattern is
//! one capturing group instead, and the number of the group that matched
//! is the token type. The patterns are upstream's, unchanged; with `/A`,
//! `preg_match_all()` matches each token where the previous one ended and
//! stops at the first place where no pattern matches, so the rest of the
//! input then gives no tokens, as in PHP.
//!
//! Upstream: phpstan/phpdoc-parser src/Lexer/Lexer.php

use std::fmt;
use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;

use crate::ParserConfig;

/// The token types, `Lexer::TOKEN_*`, with upstream's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum TokenKind {
    /// `TOKEN_REFERENCE`
    Reference = 0,
    /// `TOKEN_UNION`
    Union = 1,
    /// `TOKEN_INTERSECTION`
    Intersection = 2,
    /// `TOKEN_NULLABLE`
    Nullable = 3,
    /// `TOKEN_OPEN_PARENTHESES`
    OpenParentheses = 4,
    /// `TOKEN_CLOSE_PARENTHESES`
    CloseParentheses = 5,
    /// `TOKEN_OPEN_ANGLE_BRACKET`
    OpenAngleBracket = 6,
    /// `TOKEN_CLOSE_ANGLE_BRACKET`
    CloseAngleBracket = 7,
    /// `TOKEN_OPEN_SQUARE_BRACKET`
    OpenSquareBracket = 8,
    /// `TOKEN_CLOSE_SQUARE_BRACKET`
    CloseSquareBracket = 9,
    /// `TOKEN_COMMA`
    Comma = 10,
    /// `TOKEN_VARIADIC`
    Variadic = 11,
    /// `TOKEN_DOUBLE_COLON`
    DoubleColon = 12,
    /// `TOKEN_DOUBLE_ARROW`
    DoubleArrow = 13,
    /// `TOKEN_EQUAL`
    Equal = 14,
    /// `TOKEN_OPEN_PHPDOC`
    OpenPhpdoc = 15,
    /// `TOKEN_CLOSE_PHPDOC`
    ClosePhpdoc = 16,
    /// `TOKEN_PHPDOC_TAG`
    PhpdocTag = 17,
    /// `TOKEN_DOCTRINE_TAG`
    DoctrineTag = 18,
    /// `TOKEN_FLOAT`
    Float = 19,
    /// `TOKEN_INTEGER`
    Integer = 20,
    /// `TOKEN_SINGLE_QUOTED_STRING`
    SingleQuotedString = 21,
    /// `TOKEN_DOUBLE_QUOTED_STRING`
    DoubleQuotedString = 22,
    /// `TOKEN_DOCTRINE_ANNOTATION_STRING`
    DoctrineAnnotationString = 23,
    /// `TOKEN_IDENTIFIER`
    Identifier = 24,
    /// `TOKEN_THIS_VARIABLE`
    ThisVariable = 25,
    /// `TOKEN_VARIABLE`
    Variable = 26,
    /// `TOKEN_HORIZONTAL_WS`
    HorizontalWs = 27,
    /// `TOKEN_PHPDOC_EOL`
    PhpdocEol = 28,
    /// `TOKEN_OTHER`
    Other = 29,
    /// `TOKEN_END`
    End = 30,
    /// `TOKEN_COLON`
    Colon = 31,
    /// `TOKEN_WILDCARD`
    Wildcard = 32,
    /// `TOKEN_OPEN_CURLY_BRACKET`
    OpenCurlyBracket = 33,
    /// `TOKEN_CLOSE_CURLY_BRACKET`
    CloseCurlyBracket = 34,
    /// `TOKEN_NEGATED`
    Negated = 35,
    /// `TOKEN_ARROW`
    Arrow = 36,
    /// `TOKEN_COMMENT`
    Comment = 37,
}

impl TokenKind {
    /// `Lexer::TOKEN_LABELS[$type]`, the name parse errors use.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Reference | Self::Intersection => "'&'",
            Self::Union => "'|'",
            Self::Nullable => "'?'",
            Self::Negated => "'!'",
            Self::OpenParentheses => "'('",
            Self::CloseParentheses => "')'",
            Self::OpenAngleBracket => "'<'",
            Self::CloseAngleBracket => "'>'",
            Self::OpenSquareBracket => "'['",
            Self::CloseSquareBracket => "']'",
            Self::OpenCurlyBracket => "'{'",
            Self::CloseCurlyBracket => "'}'",
            Self::Comma => "','",
            Self::Comment => "'//'",
            Self::Colon => "':'",
            Self::Variadic => "'...'",
            Self::DoubleColon => "'::'",
            Self::DoubleArrow => "'=>'",
            Self::Arrow => "'->'",
            Self::Equal => "'='",
            Self::OpenPhpdoc => "'/**'",
            Self::ClosePhpdoc => "'*/'",
            Self::PhpdocTag => "TOKEN_PHPDOC_TAG",
            Self::DoctrineTag => "TOKEN_DOCTRINE_TAG",
            Self::PhpdocEol => "TOKEN_PHPDOC_EOL",
            Self::Float => "TOKEN_FLOAT",
            Self::Integer => "TOKEN_INTEGER",
            Self::SingleQuotedString => "TOKEN_SINGLE_QUOTED_STRING",
            Self::DoubleQuotedString => "TOKEN_DOUBLE_QUOTED_STRING",
            Self::DoctrineAnnotationString => "TOKEN_DOCTRINE_ANNOTATION_STRING",
            Self::Identifier => "type",
            Self::ThisVariable => "'$this'",
            Self::Variable => "variable",
            Self::HorizontalWs => "TOKEN_HORIZONTAL_WS",
            Self::Other => "TOKEN_OTHER",
            Self::End => "TOKEN_END",
            Self::Wildcard => "*",
        }
    }

    /// The token type with upstream's number, e.g. `24` for
    /// `TOKEN_IDENTIFIER`.
    #[must_use]
    pub const fn from_number(number: u8) -> Option<Self> {
        Some(match number {
            0 => Self::Reference,
            1 => Self::Union,
            2 => Self::Intersection,
            3 => Self::Nullable,
            4 => Self::OpenParentheses,
            5 => Self::CloseParentheses,
            6 => Self::OpenAngleBracket,
            7 => Self::CloseAngleBracket,
            8 => Self::OpenSquareBracket,
            9 => Self::CloseSquareBracket,
            10 => Self::Comma,
            11 => Self::Variadic,
            12 => Self::DoubleColon,
            13 => Self::DoubleArrow,
            14 => Self::Equal,
            15 => Self::OpenPhpdoc,
            16 => Self::ClosePhpdoc,
            17 => Self::PhpdocTag,
            18 => Self::DoctrineTag,
            19 => Self::Float,
            20 => Self::Integer,
            21 => Self::SingleQuotedString,
            22 => Self::DoubleQuotedString,
            23 => Self::DoctrineAnnotationString,
            24 => Self::Identifier,
            25 => Self::ThisVariable,
            26 => Self::Variable,
            27 => Self::HorizontalWs,
            28 => Self::PhpdocEol,
            29 => Self::Other,
            30 => Self::End,
            31 => Self::Colon,
            32 => Self::Wildcard,
            33 => Self::OpenCurlyBracket,
            34 => Self::CloseCurlyBracket,
            35 => Self::Negated,
            36 => Self::Arrow,
            37 => Self::Comment,
            _ => return None,
        })
    }

    /// Upstream's number for the type.
    #[must_use]
    pub const fn number(self) -> u8 {
        self as u8
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// One token, PHP's `array{string, int, int}`: the value
/// (`Lexer::VALUE_OFFSET`), the type (`TYPE_OFFSET`) and the line
/// (`LINE_OFFSET`, counted from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The text of the token.
    pub value: String,
    /// The token type.
    pub kind: TokenKind,
    /// The line the token starts on.
    pub line: usize,
}

impl Token {
    /// A token.
    pub fn new(value: impl Into<String>, kind: TokenKind, line: usize) -> Self {
        Self {
            value: value.into(),
            kind,
            line,
        }
    }
}

/// The token patterns of `generateRegexp()`, in upstream's order. Every
/// group in them is non-capturing (`LexerTest`).
pub const TOKEN_PATTERNS: [(TokenKind, &str); 37] = [
    (TokenKind::HorizontalWs, r"[\x09\x20]++"),
    (
        TokenKind::Identifier,
        r"(?:[\\]?+[a-z_\x80-\xFF][0-9a-z_\x80-\xFF-]*+)++",
    ),
    (TokenKind::ThisVariable, r"\$this(?![0-9a-z_\x80-\xFF])"),
    (
        TokenKind::Variable,
        r"\$[a-z_\x80-\xFF][0-9a-z_\x80-\xFF]*+",
    ),
    // '&' followed by TOKEN_VARIADIC, TOKEN_VARIABLE, TOKEN_EQUAL, TOKEN_EQUAL or TOKEN_CLOSE_PARENTHESES
    (
        TokenKind::Reference,
        r"&(?=\s*+(?:[,=)]|\.\.\.|(?:\$(?!this(?![0-9a-z_\x80-\xFF])))))",
    ),
    (TokenKind::Union, r"\|"),
    (TokenKind::Intersection, r"&"),
    (TokenKind::Nullable, r"\?"),
    (TokenKind::Negated, r"!"),
    (TokenKind::OpenParentheses, r"\("),
    (TokenKind::CloseParentheses, r"\)"),
    (TokenKind::OpenAngleBracket, r"<"),
    (TokenKind::CloseAngleBracket, r">"),
    (TokenKind::OpenSquareBracket, r"\["),
    (TokenKind::CloseSquareBracket, r"\]"),
    (TokenKind::OpenCurlyBracket, r"\{"),
    (TokenKind::CloseCurlyBracket, r"\}"),
    (TokenKind::Comma, r","),
    (TokenKind::Comment, r"\/\/[^\r\n]*(?=\n|\r|\*/)"),
    (TokenKind::Variadic, r"\.\.\."),
    (TokenKind::DoubleColon, r"::"),
    (TokenKind::DoubleArrow, r"=>"),
    (TokenKind::Arrow, r"->"),
    (TokenKind::Equal, r"="),
    (TokenKind::Colon, r":"),
    (TokenKind::OpenPhpdoc, r"/\*\*(?=\s)\x20?+"),
    (TokenKind::ClosePhpdoc, r"\*/"),
    (
        TokenKind::PhpdocTag,
        r"@(?:[a-z][a-z0-9-\\]+:)?[a-z][a-z0-9_\\-]*+",
    ),
    (
        TokenKind::DoctrineTag,
        r"@[a-z_\\][a-z0-9_\:\\]*[a-z_][a-z0-9_]*",
    ),
    (
        TokenKind::PhpdocEol,
        r"\r?+\n[\x09\x20]*+(?:\*(?!/)\x20?+)?",
    ),
    (
        TokenKind::Float,
        r"[+\-]?(?:(?:[0-9]++(?:_[0-9]++)*\.[0-9]*+(?:_[0-9]++)*(?:e[+\-]?[0-9]++(?:_[0-9]++)*)?)|(?:[0-9]*+(?:_[0-9]++)*\.[0-9]++(?:_[0-9]++)*(?:e[+\-]?[0-9]++(?:_[0-9]++)*)?)|(?:[0-9]++(?:_[0-9]++)*e[+\-]?[0-9]++(?:_[0-9]++)*))",
    ),
    (
        TokenKind::Integer,
        r"[+\-]?(?:(?:0b[0-1]++(?:_[0-1]++)*)|(?:0o[0-7]++(?:_[0-7]++)*)|(?:0x[0-9a-f]++(?:_[0-9a-f]++)*)|(?:[0-9]++(?:_[0-9]++)*))",
    ),
    (
        TokenKind::SingleQuotedString,
        r"'(?:\\[^\r\n]|[^'\r\n\\])*+'",
    ),
    (
        TokenKind::DoubleQuotedString,
        r#""(?:\\[^\r\n]|[^"\r\n\\])*+""#,
    ),
    (TokenKind::DoctrineAnnotationString, r#""(?:""|[^"])*+""#),
    (TokenKind::Wildcard, r"\*"),
    // anything but TOKEN_CLOSE_PHPDOC or TOKEN_HORIZONTAL_WS or TOKEN_EOL
    (TokenKind::Other, r"(?:(?!\*/)[^\s])++"),
];

/// The pattern `generateRegexp()` builds, with a group in place of each
/// `(*MARK)`.
#[must_use]
pub fn token_regexp() -> String {
    let alternatives: Vec<String> = TOKEN_PATTERNS
        .iter()
        .map(|(_, pattern)| format!("((?:{pattern}))"))
        .collect();
    format!("~{}~Asi", alternatives.join("|"))
}

/// The compiled [`token_regexp`]. php-pcre reads `/A` as `\A`, so each
/// match runs on the rest of the input from where the last token ended.
static REGEXP: LazyLock<Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(token_regexp().as_bytes()).map_err(|e| e.to_string()));

/// `PHPStan\PhpDocParser\Lexer\Lexer`: splits a PHPDoc comment or a type into
/// tokens.
#[derive(Debug, Clone, Default)]
pub struct Lexer {
    #[expect(dead_code, reason = "upstream keeps the config but does not read it")]
    config: ParserConfig,
}

impl Lexer {
    /// `new Lexer($config)`.
    #[must_use]
    pub const fn new(config: ParserConfig) -> Self {
        Self { config }
    }

    /// `tokenize($s)`: the tokens of `s`, then a `TOKEN_END` token.
    /// The fixed pattern compiles (`LexerTest`); if it did not, only the
    /// `TOKEN_END` token would be returned.
    #[must_use]
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn tokenize(&self, s: &str) -> Vec<Token> {
        let Ok(regexp) = REGEXP.as_ref() else {
            return vec![Token::new("", TokenKind::End, 1)];
        };
        let bytes = s.as_bytes();
        let mut tokens = Vec::new();
        let mut line = 1;
        let mut pos = 0;
        while pos < bytes.len() {
            let Ok(Some(groups)) = regexp.captures_from(&bytes[pos..], 0) else {
                break;
            };
            let Some((0, end)) = groups.first().copied().flatten() else {
                break;
            };
            if end == 0 {
                break;
            }
            let Some(kind) = groups
                .iter()
                .skip(1)
                .position(Option::is_some)
                .and_then(|group| TOKEN_PATTERNS.get(group))
                .map(|(kind, _)| *kind)
            else {
                break;
            };
            // Token ends fall on ASCII bytes, so they are char boundaries.
            let Some(value) = s.get(pos..pos + end) else {
                break;
            };
            tokens.push(Token::new(value, kind, line));
            if kind == TokenKind::PhpdocEol {
                line += 1;
            }
            pos += end;
        }
        tokens.push(Token::new("", TokenKind::End, line));
        tokens
    }
}
