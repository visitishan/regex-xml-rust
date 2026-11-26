//! Core extraction functions.

use std::borrow::Cow;

use indexmap::IndexMap;

use crate::models::TagMatch;
use crate::options::Options;
use crate::scanner::find_balanced_tags_limit;
use crate::utils::{remove_comments, strip_all_tags, unwrap_cdata};
use crate::xml_text::XmlText;

/// Run the scanner (after optional comment removal), stopping after `limit` matches.
fn matches_limit(text: &str, tag: &str, options: &Options, limit: usize) -> Vec<TagMatch> {
    if options.ignore_comments {
        let cleaned = remove_comments(text);
        find_balanced_tags_limit(&cleaned, tag, options, limit)
    } else {
        find_balanced_tags_limit(text, tag, options, limit)
    }
}

/// Apply the output options to a match. Order: `include_tags`, CDATA unwrap,
/// `strip_inner_tags`, whitespace trim.
fn to_value(m: TagMatch, options: &Options) -> XmlText {
    let mut content = if options.include_tags {
        m.raw
    } else {
        m.content
    };

    // The helpers return `Cow::Borrowed` when nothing changed, so only replace on change.
    if options.unwrap_cdata {
        if let Cow::Owned(unwrapped) = unwrap_cdata(&content) {
            content = unwrapped;
        }
    }
    if options.strip_inner_tags {
        if let Cow::Owned(stripped) = strip_all_tags(&content) {
            content = stripped;
        }
    }
    if options.strip_whitespace {
        let trimmed = content.trim();
        if trimmed.len() != content.len() {
            content = trimmed.to_string();
        }
    }

    XmlText::from_parts(content, m.is_truncated, m.attributes, m.tag)
}

/// Extract all matches of a tag as [`TagMatch`] objects.
///
/// If `options.ignore_comments` is set, comments are removed first, so
/// `start_pos` / `end_pos` refer to the comment-stripped text.
pub fn tagmatches(text: &str, tag: &str, options: &Options) -> Vec<TagMatch> {
    matches_limit(text, tag, options, usize::MAX)
}

/// Extract the first match of a tag. Scanning stops at the first match.
pub fn tagmatch(text: &str, tag: &str, options: &Options) -> Option<TagMatch> {
    matches_limit(text, tag, options, 1).into_iter().next()
}

/// Extract all values of a tag.
///
/// Post-processing order: `include_tags`, CDATA unwrap, `strip_inner_tags`, whitespace trim.
pub fn tagvalues(text: &str, tag: &str, options: &Options) -> Vec<XmlText> {
    tagmatches(text, tag, options)
        .into_iter()
        .map(|m| to_value(m, options))
        .collect()
}

/// Extract the first value of a tag. Scanning stops at the first match.
pub fn tagvalue(text: &str, tag: &str, options: &Options) -> Option<XmlText> {
    tagmatch(text, tag, options).map(|m| to_value(m, options))
}

/// Extract values for several tag names at once.
pub fn extract_tags(
    text: &str,
    tags: &[&str],
    options: &Options,
) -> IndexMap<String, Vec<XmlText>> {
    tags.iter()
        .map(|tag| ((*tag).to_string(), tagvalues(text, tag, options)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Options {
        Options::default()
    }

    #[test]
    fn tagvalue_returns_first_value_or_none() {
        let xml = "<user><name>John Doe</name><age>30</age></user>";
        assert_eq!(tagvalue(xml, "name", &opts()).unwrap(), "John Doe");
        assert_eq!(tagvalue(xml, "age", &opts()).unwrap(), "30");
        assert!(tagvalue(xml, "missing", &opts()).is_none());
    }

    #[test]
    fn tagvalues_returns_all_values() {
        let xml = "<items><item>Apple</item><item>Banana</item><item>Cherry</item></items>";
        let values = tagvalues(xml, "item", &opts());
        assert_eq!(values.len(), 3);
        assert_eq!(values[0], "Apple");
        assert_eq!(values[2], "Cherry");
    }

    #[test]
    fn include_tags_returns_raw_block() {
        let xml = "<msg><b>Important</b> text</msg>";
        let options = opts().include_tags(true);
        assert_eq!(
            tagvalue(xml, "msg", &options).unwrap(),
            "<msg><b>Important</b> text</msg>"
        );
    }

    #[test]
    fn strip_inner_tags_removes_child_markup() {
        let xml = "<msg><b>Important</b> <i>text</i></msg>";
        let options = opts().strip_inner_tags(true);
        assert_eq!(tagvalue(xml, "msg", &options).unwrap(), "Important text");
    }

    #[test]
    fn nested_same_name_with_inner_stripped() {
        let options = opts().strip_inner_tags(true);
        assert_eq!(
            tagvalue("<div>Outer <div>Inner</div> Finish</div>", "div", &options).unwrap(),
            "Outer Inner Finish"
        );
    }

    #[test]
    fn whitespace_is_stripped_by_default_and_can_be_kept() {
        let xml = "<a>  x  </a>";
        assert_eq!(tagvalue(xml, "a", &opts()).unwrap(), "x");
        let keep = opts().strip_whitespace(false);
        assert_eq!(tagvalue(xml, "a", &keep).unwrap(), "  x  ");
    }

    #[test]
    fn cdata_is_unwrapped_by_default_and_can_be_kept() {
        let xml = "<description><![CDATA[Some <raw> characters & code]]></description>";
        assert_eq!(
            tagvalue(xml, "description", &opts()).unwrap(),
            "Some <raw> characters & code"
        );
        let keep = opts().unwrap_cdata(false);
        assert_eq!(
            tagvalue(xml, "description", &keep).unwrap(),
            "<![CDATA[Some <raw> characters & code]]>"
        );
    }

    #[test]
    fn attribute_filter_picks_the_right_tag() {
        let xml = r#"<response>
            <data type="summary">Summary Info</data>
            <data type="details">Detailed Info</data>
        </response>"#;
        let summary = opts().match_attribute("type", "summary");
        let details = opts().match_attribute("type", "details");
        assert_eq!(tagvalue(xml, "data", &summary).unwrap(), "Summary Info");
        assert_eq!(tagvalue(xml, "data", &details).unwrap(), "Detailed Info");
    }

    #[test]
    fn extracted_value_carries_metadata() {
        let xml = r#"<a id="7">x</a>"#;
        let value = tagvalue(xml, "a", &opts()).unwrap();
        assert_eq!(value.tag(), Some("a"));
        assert_eq!(value.attributes().get("id").map(String::as_str), Some("7"));
        assert!(!value.is_truncated());
        assert!(!value.is_none());
    }

    #[test]
    fn truncated_value_is_flagged() {
        let xml = "<user><id>123</id><bio>Software engineer... [CUT OFF]";
        let bio = tagvalue(xml, "bio", &opts()).unwrap();
        assert!(bio.is_truncated());
        assert_eq!(bio, "Software engineer... [CUT OFF]");
        assert!(!tagvalue(xml, "id", &opts()).unwrap().is_truncated());
    }

    #[test]
    fn comments_are_ignored_by_default() {
        let xml = "<r><!-- <a>hidden</a> --><a>shown</a></r>";
        let values = tagvalues(xml, "a", &opts());
        assert_eq!(values.len(), 1);
        assert_eq!(values[0], "shown");

        let keep = opts().ignore_comments(false);
        assert_eq!(tagvalues(xml, "a", &keep).len(), 2);
    }

    #[test]
    fn llm_style_output_with_surrounding_text() {
        let text = "Sure! Here is the plan:\n<thought>\n  Parse the logs.\n</thought>\nAnd the answer:\n<answer>\n  Run `python script.py`.\n</answer>\nDone!";
        assert_eq!(
            tagvalue(text, "thought", &opts()).unwrap(),
            "Parse the logs."
        );
        assert_eq!(
            tagvalue(text, "answer", &opts()).unwrap(),
            "Run `python script.py`."
        );
    }

    #[test]
    fn extract_tags_batches_several_names() {
        let xml = "<order><id>101</id><status>Shipped</status><item>Item 1</item><item>Item 2</item></order>";
        let result = extract_tags(xml, &["id", "status", "item", "none"], &opts());
        assert_eq!(result["id"].len(), 1);
        assert_eq!(result["status"][0], "Shipped");
        assert_eq!(result["item"].len(), 2);
        assert!(result["none"].is_empty());
    }

    #[test]
    fn tagmatch_returns_first_match_with_positions() {
        let found = tagmatch("<a>1</a><a>2</a>", "a", &opts()).unwrap();
        assert_eq!(found.content, "1");
        assert_eq!(found.start_pos, 0);
    }
}
