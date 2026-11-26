//! UTF-8 and multibyte text handling.

use regex_xml::{check_tags, tagmatch, Options, RegexmlExt};

#[test]
fn hindi_and_emoji_content() {
    assert_eq!("<msg>नमस्ते दुनिया 🚀</msg>".tagvalue("msg"), "नमस्ते दुनिया 🚀");
}

#[test]
fn unicode_attribute_values() {
    let value = r#"<p title="शीर्षक">x</p>"#.tagvalue("p");
    assert_eq!(
        value.attributes().get("title").map(String::as_str),
        Some("शीर्षक")
    );
}

#[test]
fn unicode_tag_names_in_extraction() {
    assert_eq!("<नाम>ईशान</नाम>".tagvalue("नाम"), "ईशान");
}

#[test]
fn positions_are_byte_offsets_on_char_boundaries() {
    let text = "शुरू <a>मध्य</a> अंत";
    let m = tagmatch(text, "a", &Options::default()).unwrap();
    assert!(text.is_char_boundary(m.start_pos));
    assert!(text.is_char_boundary(m.end_pos));
    assert_eq!(&text[m.start_pos..m.end_pos], m.raw);
    assert_eq!(m.content, "मध्य");
}

#[test]
fn truncated_multibyte_content() {
    let value = "<a>अधूरा 🚧".tagvalue("a");
    assert_eq!(value, "अधूरा 🚧");
    assert!(value.is_truncated());
}

#[test]
fn unicode_whitespace_is_trimmed() {
    // U+3000 is ideographic space; Python's str.strip() removes it too.
    assert_eq!("<a>\u{3000}x\u{3000}</a>".tagvalue("a"), "x");
}

#[test]
fn inspector_with_unicode_content() {
    let report = check_tags("<r><a>😀</a><b>ü</b></r>");
    assert_eq!(report.tags, vec!["r", "a", "b"]);
    assert!(report.unclosed_tags.is_empty());
}
