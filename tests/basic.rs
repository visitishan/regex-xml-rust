//! Port of Python `tests/test_basic.py` (8 tests).

use regex_xml::{extract_tags, tagvalue, tagvalues, Options, RegexmlExt, XmlText};

fn opts() -> Options {
    Options::default()
}

#[test]
fn basic_tagvalue_function() {
    let xml = "<user><name>John Doe</name><age>30</age></user>";
    assert_eq!(tagvalue(xml, "name", &opts()).unwrap(), "John Doe");
    assert_eq!(tagvalue(xml, "age", &opts()).unwrap(), "30");
    // Python: tagvalue(xml, "missing", default="N/A")
    assert!(tagvalue(xml, "missing", &opts()).is_none());
    assert_eq!(xml.tagvalue("missing").as_str_or("N/A"), "N/A");
}

#[test]
fn basic_tagvalues_function() {
    let xml = "<items><item>Apple</item><item>Banana</item><item>Cherry</item></items>";
    let items = tagvalues(xml, "item", &opts());
    assert_eq!(items, vec!["Apple", "Banana", "Cherry"]);
    assert_eq!(items.len(), 3);
}

#[test]
fn xml_text_wrapper_dot_syntax() {
    let xml = "<post><title>Hello World</title><content>This is a test post.</content></post>";
    let doc = XmlText::new(xml);
    assert_eq!(doc.tagvalue("title"), "Hello World");
    assert_eq!(doc.tagvalue("content"), "This is a test post.");
    assert_eq!(doc.tagvalue("title").to_uppercase(), "HELLO WORLD");
    assert_eq!(doc.tagvalue("title").len(), 11);

    // The extension trait gives the same dot-syntax on a plain &str.
    assert_eq!(xml.tagvalue("title"), "Hello World");
}

#[test]
fn include_tags_option() {
    let xml = "<msg><b>Important</b> text</msg>";
    let res = xml.tagvalue_with("msg", &opts().include_tags(true));
    assert_eq!(res, "<msg><b>Important</b> text</msg>");
}

#[test]
fn strip_inner_tags() {
    let xml = "<msg><b>Important</b> <i>text</i></msg>";
    let res = xml.tagvalue_with("msg", &opts().strip_inner_tags(true));
    assert_eq!(res, "Important text");
}

#[test]
fn attribute_filtering() {
    let xml = r#"
        <response>
            <data type="summary">Summary Info</data>
            <data type="details">Detailed Info</data>
        </response>
    "#;
    let summary = xml.tagvalue_with("data", &opts().match_attribute("type", "summary"));
    let details = xml.tagvalue_with("data", &opts().match_attribute("type", "details"));
    assert_eq!(summary, "Summary Info");
    assert_eq!(details, "Detailed Info");
}

#[test]
fn cdata_handling() {
    let xml = "<description><![CDATA[Some <raw> characters & code]]></description>";
    assert_eq!(xml.tagvalue("description"), "Some <raw> characters & code");
}

#[test]
fn batch_extract_tags() {
    let xml =
        "<order><id>101</id><status>Shipped</status><item>Item 1</item><item>Item 2</item></order>";
    let extracted = extract_tags(xml, &["id", "status", "item"], &opts());
    assert_eq!(extracted["id"], vec!["101"]);
    assert_eq!(extracted["status"], vec!["Shipped"]);
    assert_eq!(extracted["item"], vec!["Item 1", "Item 2"]);
}
