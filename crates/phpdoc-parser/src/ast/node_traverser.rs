//! Port of `PHPStan\PhpDocParser\Ast\NodeTraverser`: walks nodes depth
//! first, in the order of their properties, and lets visitors replace or
//! remove them.
//!
//! PHP's `LogicException`s are [`LogicException`] errors. Those for return
//! values of a wrong type (a string, a bool, nested arrays) have no
//! counterpart: [`Visit`] and `Vec<AnyNode>` cannot hold such values. A
//! property typed narrower than the interface its node implements (say
//! `ExtendsTagValueNode::$type`, a `GenericTypeNode`) refuses another node
//! class with the same message as a node of the wrong interface; PHP throws
//! a `TypeError` there, or for an array item takes the node.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/NodeTraverser.php

use std::{error, fmt};

use super::{AnyNode, AnyNodeRef, NodeVisitor, PropMut, Visit};
use crate::stack::with_room;

/// PHP's `LogicException`, with its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicException(pub String);

impl fmt::Display for LogicException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl error::Error for LogicException {}

/// `NodeTraverser`: goes through a syntax tree and calls its visitors before
/// and after the children of each node.
pub struct NodeTraverser<'a> {
    visitors: Vec<&'a mut dyn NodeVisitor>,
    stop_traversal: bool,
}

impl fmt::Debug for NodeTraverser<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeTraverser")
            .field("visitors", &self.visitors.len())
            .finish_non_exhaustive()
    }
}

/// What the enter step decided for one node.
enum Entered {
    /// Go on with the children (or not) and the leave step.
    Continue {
        traverse_children: bool,
        break_visitor_index: Option<usize>,
    },
    /// Replace the node in its list with these nodes.
    Splice(Vec<AnyNode>),
    /// Stop the traversal.
    Stop,
}

/// What the leave step decided for one node.
enum Left {
    Done,
    Splice(Vec<AnyNode>),
    Stop,
}

impl<'a> NodeTraverser<'a> {
    /// `new NodeTraverser($visitors)`.
    pub fn new(visitors: Vec<&'a mut dyn NodeVisitor>) -> Self {
        Self {
            visitors,
            stop_traversal: false,
        }
    }

    /// `traverse(array $nodes): array`.
    pub fn traverse(&mut self, mut nodes: Vec<AnyNode>) -> Result<Vec<AnyNode>, LogicException> {
        self.stop_traversal = false;
        for visitor in &mut self.visitors {
            if let Some(replacement) = visitor.before_traverse(&nodes) {
                nodes = replacement;
            }
        }
        nodes = self.traverse_array(nodes)?;
        for visitor in &mut self.visitors {
            if let Some(replacement) = visitor.after_traverse(&nodes) {
                nodes = replacement;
            }
        }
        Ok(nodes)
    }

    fn traverse_node(&mut self, node: &mut AnyNode) -> Result<(), LogicException> {
        with_room(|| self.traverse_properties(node))
    }

    fn traverse_properties(&mut self, node: &mut AnyNode) -> Result<(), LogicException> {
        for (_, prop) in node.props_mut() {
            match prop {
                PropMut::Scalar => {}
                PropMut::List(list) => {
                    let items = self.traverse_array(list.take_all())?;
                    list.put_all(items)?;
                    if self.stop_traversal {
                        break;
                    }
                }
                PropMut::Node(slot) => {
                    let Some(mut sub_node) = slot.take() else {
                        continue;
                    };
                    let result = self.traverse_sub_node(&mut sub_node);
                    let placed = slot.put(sub_node);
                    result?;
                    placed?;
                    if self.stop_traversal {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// The part of `traverseNode()` for a property that holds one node.
    fn traverse_sub_node(&mut self, sub_node: &mut AnyNode) -> Result<(), LogicException> {
        match self.enter(sub_node, false)? {
            // enter() only splices inside a list.
            Entered::Splice(_) => Ok(()),
            Entered::Stop => {
                self.stop_traversal = true;
                Ok(())
            }
            Entered::Continue {
                traverse_children,
                break_visitor_index,
            } => {
                if traverse_children {
                    self.traverse_node(sub_node)?;
                    if self.stop_traversal {
                        return Ok(());
                    }
                }
                match self.leave(sub_node, break_visitor_index, false)? {
                    Left::Done | Left::Splice(_) => Ok(()),
                    Left::Stop => {
                        self.stop_traversal = true;
                        Ok(())
                    }
                }
            }
        }
    }

    fn traverse_array(&mut self, mut nodes: Vec<AnyNode>) -> Result<Vec<AnyNode>, LogicException> {
        let mut do_nodes: Vec<(usize, Vec<AnyNode>)> = Vec::new();
        for (i, node) in nodes.iter_mut().enumerate() {
            match self.enter(node, true)? {
                Entered::Splice(replace) => do_nodes.push((i, replace)),
                Entered::Stop => {
                    self.stop_traversal = true;
                    break;
                }
                Entered::Continue {
                    traverse_children,
                    break_visitor_index,
                } => {
                    if traverse_children {
                        self.traverse_node(node)?;
                        if self.stop_traversal {
                            break;
                        }
                    }
                    match self.leave(node, break_visitor_index, true)? {
                        Left::Done => {}
                        Left::Splice(replace) => do_nodes.push((i, replace)),
                        Left::Stop => {
                            self.stop_traversal = true;
                            break;
                        }
                    }
                }
            }
        }
        while let Some((i, replace)) = do_nodes.pop() {
            nodes.splice(i..=i, replace);
        }
        Ok(nodes)
    }

    /// Calls `enterNode()` of each visitor.
    fn enter(&mut self, node: &mut AnyNode, in_array: bool) -> Result<Entered, LogicException> {
        let mut traverse_children = true;
        let mut break_visitor_index = None;
        for (visitor_index, visitor) in self.visitors.iter_mut().enumerate() {
            match visitor.enter_node(node) {
                Visit::Keep => {}
                Visit::Replace(new) => {
                    ensure_replacement_reasonable(node.view(), new.view())?;
                    *node = new;
                }
                Visit::Nodes(nodes) if in_array => return Ok(Entered::Splice(nodes)),
                Visit::RemoveNode if in_array => return Ok(Entered::Splice(Vec::new())),
                Visit::Nodes(_) => {
                    return Err(LogicException(
                        "enterNode() returned invalid value of type array".to_owned(),
                    ));
                }
                Visit::RemoveNode => {
                    return Err(LogicException(
                        "enterNode() returned invalid value of type int".to_owned(),
                    ));
                }
                Visit::DontTraverseChildren => traverse_children = false,
                Visit::DontTraverseCurrentAndChildren => {
                    traverse_children = false;
                    break_visitor_index = Some(visitor_index);
                    break;
                }
                Visit::StopTraversal => return Ok(Entered::Stop),
            }
        }
        Ok(Entered::Continue {
            traverse_children,
            break_visitor_index,
        })
    }

    /// Calls `leaveNode()` of each visitor.
    fn leave(
        &mut self,
        node: &mut AnyNode,
        break_visitor_index: Option<usize>,
        in_array: bool,
    ) -> Result<Left, LogicException> {
        for (visitor_index, visitor) in self.visitors.iter_mut().enumerate() {
            match visitor.leave_node(node) {
                Visit::Keep => {}
                Visit::Replace(new) => {
                    ensure_replacement_reasonable(node.view(), new.view())?;
                    *node = new;
                }
                Visit::Nodes(nodes) if in_array => return Ok(Left::Splice(nodes)),
                Visit::RemoveNode if in_array => return Ok(Left::Splice(Vec::new())),
                Visit::StopTraversal => return Ok(Left::Stop),
                Visit::Nodes(_) => {
                    return Err(LogicException(
                        "leaveNode() may only return an array if the parent structure is an array"
                            .to_owned(),
                    ));
                }
                Visit::RemoveNode
                | Visit::DontTraverseChildren
                | Visit::DontTraverseCurrentAndChildren => {
                    return Err(LogicException(
                        "leaveNode() returned invalid value of type int".to_owned(),
                    ));
                }
            }
            if break_visitor_index == Some(visitor_index) {
                break;
            }
        }
        Ok(Left::Done)
    }
}

/// `ensureReplacementReasonable()`.
fn ensure_replacement_reasonable(
    old: AnyNodeRef<'_>,
    new: AnyNodeRef<'_>,
) -> Result<(), LogicException> {
    let checks = [
        ("TypeNode", old.is_type_node(), new.is_type_node()),
        (
            "ConstExprNode",
            old.is_const_expr_node(),
            new.is_const_expr_node(),
        ),
        (
            "PhpDocChildNode",
            old.is_php_doc_child_node(),
            new.is_php_doc_child_node(),
        ),
        (
            "PhpDocTagValueNode",
            old.is_php_doc_tag_value_node(),
            new.is_php_doc_tag_value_node(),
        ),
    ];
    for (interface, old_is, new_is) in checks {
        if old_is && !new_is {
            return Err(LogicException(format!(
                "Trying to replace {interface} with {}",
                new.class_name()
            )));
        }
    }
    Ok(())
}
