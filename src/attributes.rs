//! Resilient attribute parsing and filtering.
//!
//! Supports double-quoted, single-quoted, unquoted, and boolean attributes.

use std::sync::OnceLock;

use regex::Regex;

use crate::models::Attributes;

fn attr_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"([a-zA-Z0-9_:-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?"#)
            .expect("valid attribute regex")
    })
}

/// Parse attributes from a tag's attribute string.
///
/// Boolean attributes (e.g. `disabled`) get an empty string value.
/// For duplicate names the last value wins, as in the Python library.
pub(crate) fn parse_attributes(attr_string: &str) -> Attributes {
    let mut attributes = Attributes::new();
    if attr_string.trim().is_empty() {
        return attributes;
    }

    for caps in attr_re().captures_iter(attr_string) {
        let name = &caps[1];
        let value = caps
            .get(2)
            .or_else(|| caps.get(3))
            .or_else(|| caps.get(4))
            .map_or("", |m| m.as_str());
        attributes.insert(name.to_string(), value.to_string());
    }

    attributes
}

/// Check that every filter key/value pair equals the parsed attributes.
/// An empty filter always matches.
pub(crate) fn matches_attributes(parsed: &Attributes, filter: &[(String, String)]) -> bool {
    filter
        .iter()
        .all(|(key, value)| parsed.get(key).map(String::as_str) == Some(value.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn parses_double_single_and_unquoted_values() {
        let attrs = parse_attributes(r#" id=username class='input-box' data-value="secret""#);
        assert_eq!(attrs.get("id").map(String::as_str), Some("username"));
        assert_eq!(attrs.get("class").map(String::as_str), Some("input-box"));
        assert_eq!(attrs.get("data-value").map(String::as_str), Some("secret"));
    }

    #[test]
    fn parses_boolean_attribute_as_empty_string() {
        let attrs = parse_attributes(" disabled");
        assert_eq!(attrs.get("disabled").map(String::as_str), Some(""));
    }

    #[test]
    fn parses_messy_mixed_attributes() {
        let attrs =
            parse_attributes(r#" id=username class='input-box' disabled data-value="secret""#);
        assert_eq!(attrs.len(), 4);
        assert_eq!(attrs.get("disabled").map(String::as_str), Some(""));
    }

    #[test]
    fn allows_spaces_around_equals_and_namespaced_names() {
        let attrs = parse_attributes(r#" xml:lang = "en""#);
        assert_eq!(attrs.get("xml:lang").map(String::as_str), Some("en"));
    }

    #[test]
    fn keeps_empty_quoted_value() {
        let attrs = parse_attributes(r#" title="""#);
        assert_eq!(attrs.get("title").map(String::as_str), Some(""));
    }

    #[test]
    fn last_duplicate_wins_and_order_is_preserved() {
        let attrs = parse_attributes(r#" a="1" b="2" a="3""#);
        assert_eq!(attrs.get("a").map(String::as_str), Some("3"));
        let keys: Vec<&str> = attrs.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["a", "b"]);
    }

    #[test]
    fn empty_and_whitespace_input_gives_empty_map() {
        assert!(parse_attributes("").is_empty());
        assert!(parse_attributes("   \n ").is_empty());
    }

    #[test]
    fn multibyte_values_are_preserved() {
        let attrs = parse_attributes(r#" name="नमस्ते""#);
        assert_eq!(attrs.get("name").map(String::as_str), Some("नमस्ते"));
    }

    #[test]
    fn empty_filter_always_matches() {
        assert!(matches_attributes(&parse_attributes(" a=1"), &[]));
        assert!(matches_attributes(&Attributes::new(), &[]));
    }

    #[test]
    fn filter_requires_all_pairs_to_be_equal() {
        let attrs = parse_attributes(r#" type="summary" id="1""#);
        assert!(matches_attributes(&attrs, &filter(&[("type", "summary")])));
        assert!(matches_attributes(
            &attrs,
            &filter(&[("type", "summary"), ("id", "1")])
        ));
        assert!(!matches_attributes(&attrs, &filter(&[("type", "details")])));
        assert!(!matches_attributes(&attrs, &filter(&[("missing", "x")])));
        assert!(!matches_attributes(
            &attrs,
            &filter(&[("type", "summary"), ("id", "2")])
        ));
    }
}
