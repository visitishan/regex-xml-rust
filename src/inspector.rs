//! Tag inspection, hierarchy discovery, and unclosed-tag diagnostics.
//!
//! Uses one token regex for closing, self-closing, and opening tags plus a stack.
//! No well-formedness validation is done. `<?...?>`, `<!DOCTYPE ...>`, and
//! `<![CDATA[` markers are not tokens, but tags written inside CDATA are counted,
//! matching the Python library.

use std::collections::HashMap;
use std::sync::OnceLock;

use indexmap::IndexMap;
use regex::Regex;

use crate::models::{TagReport, TagTree};
use crate::options::Options;
use crate::utils::remove_comments;

fn token_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(concat!(
            r"(?s)(?:</(?P<c_tag>[a-zA-Z0-9_.:-]+)\s*>)",
            r"|(?:<(?P<s_tag>[a-zA-Z0-9_.:-]+)(?:\s+[^>]*?)?\s*/>)",
            r"|(?:<(?P<o_tag>[a-zA-Z0-9_.:-]+)(?:\s+[^>]*?)?>)",
        ))
        .expect("valid inspector token regex")
    })
}

/// Inspect all tags in the text and report counts, hierarchy, and unclosed tags.
/// Comments are removed first.
///
/// ```
/// use regex_xml::check_tags;
///
/// let report = check_tags("<user><id>123</id><bio>cut off...");
/// assert_eq!(report.tags, vec!["user", "id", "bio"]);
/// assert_eq!(report.unclosed_tags, vec!["user", "bio"]);
/// ```
pub fn check_tags(text: &str) -> TagReport {
    check_tags_with(text, &Options::default())
}

/// Same as [`check_tags`] with explicit options.
///
/// Only `ignore_comments` is used. Inspection is always case-sensitive.
pub fn check_tags_with(text: &str, options: &Options) -> TagReport {
    if options.ignore_comments {
        inspect(&remove_comments(text))
    } else {
        inspect(text)
    }
}

fn inspect(text: &str) -> TagReport {
    let mut tree = TagTree::default();
    let mut tag_counts: IndexMap<String, usize> = IndexMap::new();
    let mut total_tags = 0usize;

    // Ids of currently open nodes, outermost first.
    let mut stack: Vec<usize> = Vec::new();
    // How many times each name is currently on the stack (O(1) "is it open?" check).
    let mut open_counts: HashMap<String, usize> = HashMap::new();
    // (parent id, name) -> child id, so same-name siblings merge into one node.
    let mut child_index: HashMap<(Option<usize>, String), usize> = HashMap::new();

    for caps in token_re().captures_iter(text) {
        if let Some(closing) = caps.name("c_tag") {
            let name = closing.as_str();
            if open_counts.get(name).copied().unwrap_or(0) == 0 {
                continue; // Stray closing tag: ignore.
            }
            // Pop until the matching tag; unclosed tags in between are popped too.
            while let Some(id) = stack.pop() {
                let popped = tree.nodes[id].name.as_str();
                if let Some(count) = open_counts.get_mut(popped) {
                    *count = count.saturating_sub(1);
                }
                if popped == name {
                    break;
                }
            }
            continue;
        }

        let (found, is_opening) = match (caps.name("s_tag"), caps.name("o_tag")) {
            (Some(m), _) => (m, false),
            (None, Some(m)) => (m, true),
            (None, None) => continue,
        };
        let name = found.as_str();

        total_tags += 1;
        *tag_counts.entry(name.to_string()).or_insert(0) += 1;

        let parent = stack.last().copied();
        let key = (parent, name.to_string());
        let id = match child_index.get(&key) {
            Some(&id) => id,
            None => {
                let id = tree.push_child(parent, name);
                child_index.insert(key, id);
                id
            }
        };

        if is_opening {
            stack.push(id);
            *open_counts.entry(name.to_string()).or_insert(0) += 1;
        }
    }

    let unclosed_tags = stack
        .iter()
        .map(|&id| tree.nodes[id].name.clone())
        .collect();
    let tags = tag_counts.keys().cloned().collect();

    TagReport {
        tags,
        tag_counts,
        unclosed_tags,
        hierarchy: tree,
        total_tags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MAX_TREE_DEPTH;

    #[test]
    fn discovers_tags_and_counts() {
        let report = check_tags(
            "<catalog><item><id>1</id><price>10</price></item><item><id>2</id><price>20</price></item></catalog>",
        );
        assert_eq!(report.tags, vec!["catalog", "item", "id", "price"]);
        assert_eq!(report.tag_counts["item"], 2);
        assert_eq!(report.tag_counts["id"], 2);
        assert_eq!(report.tag_counts["price"], 2);
        assert_eq!(report.total_tags, 7);
        assert!(report.unclosed_tags.is_empty());
    }

    #[test]
    fn detects_unclosed_tags() {
        let report = check_tags("<catalog>\n<item>\n<id>101</id>\n<price>99.99</price>\n");
        assert_eq!(report.unclosed_tags, vec!["catalog", "item"]);
    }

    #[test]
    fn same_name_siblings_merge_in_hierarchy() {
        let report = check_tags("<r><item><a/></item><item><b/></item></r>");
        let item = report.hierarchy.find(&["r", "item"]).unwrap();
        assert_eq!(item.children().len(), 2);
        assert!(report.hierarchy.find(&["r", "item", "a"]).is_some());
        assert!(report.hierarchy.find(&["r", "item", "b"]).is_some());
        assert_eq!(report.hierarchy.len(), 4);
    }

    #[test]
    fn self_closing_tags_are_leaves_and_not_pushed() {
        let report = check_tags("<r><br/><p>x</p></r>");
        assert!(report.unclosed_tags.is_empty());
        assert!(report.hierarchy.find(&["r", "br"]).is_some());
        assert!(report.hierarchy.find(&["r", "p"]).is_some());
        assert!(report.hierarchy.find(&["r", "br", "p"]).is_none());
        assert_eq!(report.tag_counts["br"], 1);
    }

    #[test]
    fn closing_tag_pops_unclosed_intermediate_tags() {
        let report = check_tags("<a><b><c></a><d></d>");
        assert!(report.unclosed_tags.is_empty());
        // <d> is a new top-level tag because </a> closed everything.
        assert!(report.hierarchy.find(&["d"]).is_some());
    }

    #[test]
    fn stray_closing_tags_are_ignored() {
        let report = check_tags("</x><a></a></y>");
        assert_eq!(report.tags, vec!["a"]);
        assert!(report.unclosed_tags.is_empty());
    }

    #[test]
    fn comments_are_ignored_by_default() {
        let text = "<r><!-- <hidden></hidden> --></r>";
        assert_eq!(check_tags(text).tags, vec!["r"]);
        let keep = Options::new().ignore_comments(false);
        assert_eq!(check_tags_with(text, &keep).tags, vec!["r", "hidden"]);
    }

    #[test]
    fn declarations_are_not_tokens_but_cdata_tags_are_counted() {
        let report =
            check_tags("<?xml version=\"1.0\"?><!DOCTYPE r><r><![CDATA[<inner>x</inner>]]></r>");
        assert_eq!(report.tags, vec!["r", "inner"]);
    }

    #[test]
    fn inspection_is_case_sensitive() {
        let report = check_tags("<A></a>");
        assert_eq!(report.unclosed_tags, vec!["A"]);
    }

    #[test]
    fn namespaced_and_dotted_names_are_supported() {
        let report = check_tags("<ns:root><a.b/></ns:root>");
        assert_eq!(report.tags, vec!["ns:root", "a.b"]);
        assert!(report.unclosed_tags.is_empty());
    }

    #[test]
    fn tree_matches_python_readme_output() {
        let report = check_tags("<user><id>123</id><bio>Software engineer... [CUT OFF]");
        assert_eq!(
            report.tree(),
            "└── user (unclosed)\n    ├── id\n    └── bio (unclosed)"
        );
    }

    #[test]
    fn tree_renders_multiple_roots_and_branches() {
        let report = check_tags("<a><b><c/></b><d/></a><e/>");
        assert_eq!(
            report.tree(),
            "├── a\n│   ├── b\n│   │   └── c\n│   └── d\n└── e"
        );
    }

    #[test]
    fn empty_input_gives_empty_report_and_placeholder_tree() {
        let report = check_tags("");
        assert!(report.tags.is_empty());
        assert!(report.hierarchy.is_empty());
        assert_eq!(report.total_tags, 0);
        assert_eq!(report.tree(), "(empty or no tags found)");
        assert_eq!(
            check_tags("plain text only").tree(),
            "(empty or no tags found)"
        );
    }

    #[test]
    fn very_deep_nesting_does_not_overflow_the_stack() {
        let depth = 100_000;
        let text = "<a>".repeat(depth);
        let report = check_tags(&text);
        assert_eq!(report.unclosed_tags.len(), depth);
        assert_eq!(report.hierarchy.len(), depth);

        let tree = report.tree();
        assert_eq!(tree.lines().count(), MAX_TREE_DEPTH + 1);
        assert!(tree.ends_with("└── ... (deeper levels omitted)"));
    }

    #[test]
    fn many_stray_closing_tags_are_cheap() {
        let text = format!("{}{}", "<a>".repeat(10_000), "</b>".repeat(10_000));
        let report = check_tags(&text);
        assert_eq!(report.unclosed_tags.len(), 10_000);
    }
}
