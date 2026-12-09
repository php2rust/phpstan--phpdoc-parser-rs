//! Port of `PHPStan\PhpDocParser\ParserConfig`: which attributes the
//! parsers put on the nodes they build.
//!
//! Upstream: phpstan/phpdoc-parser src/ParserConfig.php

/// `ParserConfig`. PHP's constructor takes
/// `array{lines?: bool, indexes?: bool, comments?: bool}`; each key that is
/// left out is `false`, as with [`ParserConfig::default`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's three public flags"
)]
pub struct ParserConfig {
    /// `useLinesAttributes`: set `startLine` and `endLine`.
    pub use_lines_attributes: bool,
    /// `useIndexAttributes`: set `startIndex` and `endIndex`.
    pub use_index_attributes: bool,
    /// `useCommentsAttributes`: set `comments`.
    pub use_comments_attributes: bool,
}

impl ParserConfig {
    /// `new ParserConfig(['lines' => $lines, 'indexes' => $indexes,
    /// 'comments' => $comments])`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's three options")]
    pub const fn new(lines: bool, indexes: bool, comments: bool) -> Self {
        Self {
            use_lines_attributes: lines,
            use_index_attributes: indexes,
            use_comments_attributes: comments,
        }
    }
}
