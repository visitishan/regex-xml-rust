//! Data structures returned by the extraction and inspection APIs.

use std::collections::HashSet;

use indexmap::IndexMap;

/// Insertion-ordered map of attribute name to value.
pub type Attributes = IndexMap<String, String>;

/// Maximum number of hierarchy levels rendered by [`TagReport::tree`].
/// Deeper levels are summarized in a single line to keep output bounded.
pub const MAX_TREE_DEPTH: usize = 256;

/// A matched tag with its content, attributes, and location.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagMatch {
    /// Tag name as found in the text (including any namespace prefix).
    pub tag: String,
    /// Inner content between the opening and closing tag.
    pub content: String,
    /// Full matched text including the tags.
    pub raw: String,
    pub attributes: Attributes,
    /// Byte offset of the start of the match.
    pub start_pos: usize,
    /// Byte offset of the end of the match.
    pub end_pos: usize,
    /// `true` if the closing tag was missing and content runs to EOF.
    pub is_truncated: bool,
}

/// One node in a [`TagTree`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagNode {
    pub(crate) name: String,
    pub(crate) children: Vec<usize>,
}

impl TagNode {
    /// Tag name of this node.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Ids of child nodes, in first-seen order. Resolve them with [`TagTree::node`].
    pub fn children(&self) -> &[usize] {
        &self.children
    }
}

/// Tag hierarchy discovered by [`crate::check_tags`].
///
/// Same-name siblings are merged into one node, as in the Python library.
/// Nodes are stored in a flat arena, so very deep inputs cannot overflow the
/// stack when the tree is built, rendered, or dropped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagTree {
    pub(crate) nodes: Vec<TagNode>,
    pub(crate) roots: Vec<usize>,
}

impl TagTree {
    /// `true` if no tags were found.
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    /// Total number of nodes in the tree.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Ids of top-level nodes, in first-seen order.
    pub fn roots(&self) -> &[usize] {
        &self.roots
    }

    /// Look up a node by id.
    pub fn node(&self, id: usize) -> Option<&TagNode> {
        self.nodes.get(id)
    }

    /// Follow a path of tag names from the top level, e.g. `&["catalog", "item", "price"]`.
    pub fn find(&self, path: &[&str]) -> Option<&TagNode> {
        let mut level: &[usize] = &self.roots;
        let mut found: Option<&TagNode> = None;
        for name in path {
            let node = level
                .iter()
                .filter_map(|&id| self.nodes.get(id))
                .find(|node| node.name == *name)?;
            level = node.children.as_slice();
            found = Some(node);
        }
        found
    }

    /// Append a new child under `parent` (or at the top level) and return its id.
    pub(crate) fn push_child(&mut self, parent: Option<usize>, name: &str) -> usize {
        let id = self.nodes.len();
        self.nodes.push(TagNode {
            name: name.to_string(),
            children: Vec::new(),
        });
        match parent.and_then(|p| self.nodes.get_mut(p)) {
            Some(parent_node) => parent_node.children.push(id),
            None => self.roots.push(id),
        }
        id
    }
}

/// Diagnostic report produced by [`crate::check_tags`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagReport {
    /// Unique tag names in first-seen order.
    pub tags: Vec<String>,
    /// Occurrences of each tag (opening and self-closing tags).
    pub tag_counts: IndexMap<String, usize>,
    /// Tags still open at EOF, outermost first (a sign of truncated input).
    pub unclosed_tags: Vec<String>,
    pub hierarchy: TagTree,
    /// Total number of opening and self-closing tags.
    pub total_tags: usize,
}

impl TagReport {
    /// Render the hierarchy as an ASCII tree.
    ///
    /// Names listed in `unclosed_tags` get an ` (unclosed)` suffix. As in the Python
    /// library this is by name, so every node with that name is flagged.
    ///
    /// ```text
    /// └── user (unclosed)
    ///     ├── id
    ///     └── bio (unclosed)
    /// ```
    pub fn tree(&self) -> String {
        if self.hierarchy.is_empty() {
            return "(empty or no tags found)".to_string();
        }

        let unclosed: HashSet<&str> = self.unclosed_tags.iter().map(String::as_str).collect();
        let mut lines: Vec<String> = Vec::new();

        // Explicit stack instead of recursion: (node id, prefix, is_last, depth).
        let mut pending: Vec<(usize, String, bool, usize)> = Vec::new();
        push_children(&mut pending, &self.hierarchy.roots, "", 0);

        while let Some((id, prefix, is_last, depth)) = pending.pop() {
            let Some(node) = self.hierarchy.node(id) else {
                continue;
            };
            let connector = if is_last { "└── " } else { "├── " };
            let flag = if unclosed.contains(node.name()) {
                " (unclosed)"
            } else {
                ""
            };
            lines.push(format!("{prefix}{connector}{}{flag}", node.name()));

            if node.children.is_empty() {
                continue;
            }
            let child_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            if depth + 1 >= MAX_TREE_DEPTH {
                lines.push(format!("{child_prefix}└── ... (deeper levels omitted)"));
                continue;
            }
            push_children(&mut pending, &node.children, &child_prefix, depth + 1);
        }

        lines.join("\n")
    }
}

/// Push children in reverse so they pop in first-seen order.
fn push_children(
    pending: &mut Vec<(usize, String, bool, usize)>,
    ids: &[usize],
    prefix: &str,
    depth: usize,
) {
    let last = ids.len().saturating_sub(1);
    for (i, &id) in ids.iter().enumerate().rev() {
        pending.push((id, prefix.to_string(), i == last, depth));
    }
}
