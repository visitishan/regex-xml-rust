//! Port of Python `tests/test_nested.py` (3 tests).

use regex_xml::{tagvalues, Options, RegexmlExt, XmlText};

#[test]
fn balanced_nested_tags_outermost() {
    let xml = r#"
        <div class="outer">
            Outer content before
            <div class="inner">
                Inner content
            </div>
            Outer content after
        </div>
    "#;
    let extracted = XmlText::new(xml).tagvalue("div");

    // The extracted content must contain BOTH inner and outer parts.
    assert!(extracted.contains("Outer content before"));
    assert!(extracted.contains(r#"<div class="inner">"#));
    assert!(extracted.contains("Inner content"));
    assert!(extracted.contains("Outer content after"));
    assert_eq!(
        extracted.attributes().get("class").map(String::as_str),
        Some("outer")
    );
}

#[test]
fn multiple_sibling_nested_tags() {
    let xml = r#"
        <section>
            <div>
                Block 1
                <div>Nested in 1</div>
            </div>
            <div>
                Block 2
                <div>Nested in 2</div>
            </div>
        </section>
    "#;
    let blocks = tagvalues(xml, "div", &Options::default());
    assert_eq!(blocks.len(), 2);
    assert!(blocks[0].contains("Block 1"));
    assert!(blocks[0].contains("Nested in 1"));
    assert!(blocks[1].contains("Block 2"));
    assert!(blocks[1].contains("Nested in 2"));
}

#[test]
fn nested_with_inner_stripped() {
    let xml = "<div>Outer <div>Inner</div> Finish</div>";
    let clean = xml.tagvalue_with("div", &Options::new().strip_inner_tags(true));
    assert_eq!(clean, "Outer Inner Finish");
}
