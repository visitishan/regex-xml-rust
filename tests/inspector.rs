//! Port of Python `tests/test_inspector.py` (3 tests).

use std::collections::HashSet;

use regex_xml::{check_tags, XmlText};

#[test]
fn tag_discovery_and_counts() {
    let xml = r#"
        <catalog>
            <item><id>1</id><price>10</price></item>
            <item><id>2</id><price>20</price></item>
        </catalog>
    "#;
    let report = check_tags(xml);
    let tags: HashSet<&str> = report.tags.iter().map(String::as_str).collect();
    assert_eq!(tags, HashSet::from(["catalog", "item", "id", "price"]));
    assert_eq!(report.tag_counts["item"], 2);
    assert_eq!(report.tag_counts["id"], 2);
    assert_eq!(report.tag_counts["price"], 2);
    assert!(report.unclosed_tags.is_empty());
}

#[test]
fn unclosed_tags_detection() {
    // Truncated markup where catalog and item were never closed.
    let broken_xml = r#"
        <catalog>
            <item>
                <id>101</id>
                <price>99.99</price>
    "#;
    let report = XmlText::new(broken_xml).check_tags();

    let unclosed = &report.unclosed_tags;
    assert!(unclosed.iter().any(|t| t == "catalog"));
    assert!(unclosed.iter().any(|t| t == "item"));
    assert!(!unclosed.iter().any(|t| t == "id"));
    assert!(!unclosed.iter().any(|t| t == "price"));
}

#[test]
fn tree_rendering() {
    let xml = r#"
        <root>
            <branch>
                <leaf>Content</leaf>
            </branch>
        </root>
    "#;
    let tree = check_tags(xml).tree();
    assert!(tree.contains("root"));
    assert!(tree.contains("branch"));
    assert!(tree.contains("leaf"));
    assert!(tree.contains("└──") || tree.contains("├──"));

    // Rust-only: exact layout.
    assert_eq!(tree, "└── root\n    └── branch\n        └── leaf");
}
