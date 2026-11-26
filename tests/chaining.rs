//! Port of Python `tests/test_chaining.py` (5 tests).
//!
//! `test_path_drilldown_dot` is intentionally inverted: Rust only accepts `/`
//! as a path separator (see SPECIFICATION.md, section 7, decision 3).

use regex_xml::{RegexmlExt, XmlText};

#[test]
fn method_chaining_success() {
    let xml = r#"
        <data>
            <account>
                <profile>
                    <first_name>Ishan</first_name>
                    <last_name>Jain</last_name>
                </profile>
            </account>
        </data>
    "#;
    let doc = XmlText::new(xml);
    let first_name = doc
        .tagvalue("data")
        .tagvalue("account")
        .tagvalue("profile")
        .tagvalue("first_name");
    assert_eq!(first_name, "Ishan");
    assert_eq!(first_name.tag(), Some("first_name"));
}

#[test]
fn path_drilldown_slash() {
    let xml = r#"
        <response>
            <payload>
                <user>
                    <username>codewizard</username>
                </user>
            </payload>
        </response>
    "#;
    assert_eq!(
        XmlText::new(xml).tagvalue("payload/user/username"),
        "codewizard"
    );
    assert_eq!(xml.tagvalue("payload/user/username"), "codewizard");
}

#[test]
fn dot_is_not_a_path_separator() {
    let xml = "<root><config><env>production</env></config></root>";
    let doc = XmlText::new(xml);
    assert!(doc.tagvalue("config.env").is_none());
    assert_eq!(doc.tagvalue("config/env"), "production");
}

#[test]
fn safe_chaining_missing_intermediate_tag() {
    let xml = "<root><user><name>Alice</name></user></root>";
    let doc = XmlText::new(xml);
    // <non_existent> is missing; this must not panic.
    let res = doc
        .tagvalue("user")
        .tagvalue("non_existent")
        .tagvalue("target");
    assert_eq!(res.as_str_or("Fallback"), "Fallback");
    assert_eq!(
        xml.tagvalue("user/non_existent/target")
            .as_str_or("Fallback"),
        "Fallback"
    );
}

#[test]
fn safe_chaining_falsy_behavior() {
    let doc = XmlText::new("<root></root>");
    let res = doc.tagvalue("missing");
    assert!(res.is_empty()); // Python: falsy
    assert!(res.is_none());
    assert_eq!(res.as_option(), None);
}
