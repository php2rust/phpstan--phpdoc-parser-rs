//! Port of `PHPStan\PhpDocParser\Ast\Attribute`: the attribute names the
//! parsers and the printer use.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/Attribute.php

/// `Attribute`: its constants.
#[derive(Debug)]
pub struct Attribute;

impl Attribute {
    /// `START_LINE`
    pub const START_LINE: &'static str = "startLine";
    /// `END_LINE`
    pub const END_LINE: &'static str = "endLine";
    /// `START_INDEX`
    pub const START_INDEX: &'static str = "startIndex";
    /// `END_INDEX`
    pub const END_INDEX: &'static str = "endIndex";
    /// `ORIGINAL_NODE`
    pub const ORIGINAL_NODE: &'static str = "originalNode";
    /// `COMMENTS`
    pub const COMMENTS: &'static str = "comments";
}
