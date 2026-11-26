//! Port of Python `tests/test_malformed.py` (4 tests).

use regex_xml::{tagvalue, Options, RegexmlExt, XmlText};

#[test]
fn truncated_xml_graceful_recovery() {
    // XML cut off mid-stream (e.g. line 1000 of 1200).
    let truncated = r#"
        <response>
            <status>200</status>
            <data>
                <item>Valid Item 1</item>
                <item>Valid Item 2</item>
                <summary>This is a long summary that was abruptly cut off... [EOF reached]
    "#;
    let doc = XmlText::new(truncated);

    // Fully closed earlier tags work normally.
    assert_eq!(doc.tagvalue("status"), "200");
    assert_eq!(doc.tagvalues("item"), vec!["Valid Item 1", "Valid Item 2"]);

    // <summary> without </summary> extracts up to EOF (allow_unclosed is on by default).
    let summary = doc.tagvalue_with("summary", &Options::new().allow_unclosed(true));
    assert!(!summary.is_none());
    assert!(summary.contains("abruptly cut off"));
    assert!(summary.is_truncated());
}

#[test]
fn unescaped_special_characters() {
    // Strict parsers fail on raw & and < inside content.
    let xml = "<message>Comparison: x < y & a > b are common symbols.</message>";
    assert_eq!(
        tagvalue(xml, "message", &Options::default()).unwrap(),
        "Comparison: x < y & a > b are common symbols."
    );
}

#[test]
fn unquoted_and_messy_attributes() {
    let xml =
        r#"<input id=username class='input-box' disabled data-value="secret">user input</input>"#;
    assert_eq!(xml.tagvalue("input"), "user input");
}

#[test]
fn no_root_element_multiple_fragments() {
    // Mixed plain text and XML tags (common in LLM outputs).
    let llm_output = r#"
        Sure! Here is the plan you asked for:
        <thought>
            The user wants a Python script to parse logs.
        </thought>
        And here is the answer:
        <answer>
            Run `python script.py` to get started.
        </answer>
        Let me know if you need more help!
    "#;
    let doc = XmlText::new(llm_output);
    assert_eq!(
        doc.tagvalue("thought"),
        "The user wants a Python script to parse logs."
    );
    assert_eq!(
        doc.tagvalue("answer"),
        "Run `python script.py` to get started."
    );
}
