//! Attribute parsing and filtering through the public API.
//! (`test_attributes.py` is listed in the Python spec but missing from that repo.)

use regex_xml::{tagmatch, tagmatches, tagvalues, Options, RegexmlExt};

fn attr<'a>(attrs: &'a regex_xml::Attributes, key: &str) -> Option<&'a str> {
    attrs.get(key).map(String::as_str)
}

#[test]
fn attributes_are_exposed_on_values_in_order() {
    let xml =
        r#"<input id=username class='input-box' disabled data-value="secret">user input</input>"#;
    let value = xml.tagvalue("input");
    let attrs = value.attributes();

    assert_eq!(attr(attrs, "id"), Some("username"));
    assert_eq!(attr(attrs, "class"), Some("input-box"));
    assert_eq!(attr(attrs, "disabled"), Some(""));
    assert_eq!(attr(attrs, "data-value"), Some("secret"));

    let keys: Vec<&str> = attrs.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["id", "class", "disabled", "data-value"]);
}

#[test]
fn self_closing_tag_has_attributes_and_empty_content() {
    let xml = r#"<p>See <img src="a.png" alt='A' /> here</p>"#;
    let m = tagmatch(xml, "img", &Options::default()).unwrap();
    assert_eq!(m.content, "");
    assert_eq!(m.raw, r#"<img src="a.png" alt='A' />"#);
    assert_eq!(attr(&m.attributes, "src"), Some("a.png"));
    assert_eq!(attr(&m.attributes, "alt"), Some("A"));
    assert!(!m.is_truncated);

    let value = xml.tagvalue("img");
    assert!(!value.is_none());
    assert!(value.is_empty());
}

#[test]
fn multiple_attribute_filters_must_all_match() {
    let xml = r#"<item type="a" lang="en">1</item><item type="a" lang="fr">2</item><item type="b" lang="en">3</item>"#;

    let both = Options::new()
        .match_attribute("type", "a")
        .match_attribute("lang", "fr");
    assert_eq!(tagvalues(xml, "item", &both), vec!["2"]);

    let only_type = Options::new().match_attribute("type", "a");
    assert_eq!(tagvalues(xml, "item", &only_type), vec!["1", "2"]);

    let none = Options::new().match_attribute("type", "c");
    assert!(tagvalues(xml, "item", &none).is_empty());
}

#[test]
fn filter_on_boolean_attribute() {
    let xml = "<opt>x</opt><opt selected>y</opt>";
    let options = Options::new().match_attribute("selected", "");
    assert_eq!(xml.tagvalue_with("opt", &options), "y");
}

#[test]
fn filter_applies_to_self_closing_tags() {
    let xml = r#"<img id="1"/><img id="2"/>"#;
    let options = Options::new().match_attribute("id", "2");
    let found = tagmatches(xml, "img", &options);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].raw, r#"<img id="2"/>"#);
}

#[test]
fn namespaced_attribute_names() {
    let xml = r##"<a xml:lang="hi" xlink:href='#x'>t</a>"##;
    let value = xml.tagvalue("a");
    assert_eq!(attr(value.attributes(), "xml:lang"), Some("hi"));
    assert_eq!(attr(value.attributes(), "xlink:href"), Some("#x"));
}

#[test]
fn duplicate_attribute_last_value_wins() {
    let value = r#"<a k="1" k="2">t</a>"#.tagvalue("a");
    assert_eq!(attr(value.attributes(), "k"), Some("2"));
    assert_eq!(value.attributes().len(), 1);
}

#[test]
fn attributes_spread_over_multiple_lines() {
    let xml = "<a\n  id = \"1\"\n  class='x y'\n>t</a>";
    let value = xml.tagvalue("a");
    assert_eq!(value, "t");
    assert_eq!(attr(value.attributes(), "id"), Some("1"));
    assert_eq!(attr(value.attributes(), "class"), Some("x y"));
}

#[test]
fn tag_without_attributes_has_empty_map() {
    assert!("<a>t</a>".tagvalue("a").attributes().is_empty());
}
