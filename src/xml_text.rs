//! `XmlText`: a string wrapper carrying extraction metadata and supporting safe chaining.

use std::borrow::Cow;
use std::fmt;
use std::ops::Deref;

use crate::extractor;
use crate::models::{Attributes, TagReport};
use crate::options::Options;

/// Separator for path shorthand, e.g. `"div/name/first_name"`.
const PATH_SEPARATOR: char = '/';

/// Result of an extraction. Behaves like a `&str` through `Deref`, and carries
/// metadata plus an `is_none` flag that keeps chained calls safe.
///
/// ```
/// use regex_xml::XmlText;
///
/// let doc = XmlText::new("<user><name>Alice</name></user>");
/// assert_eq!(doc.tagvalue("user").tagvalue("name"), "Alice");
/// assert_eq!(doc.tagvalue("user/name"), "Alice");
///
/// // A missing step never panics; the chain just stays "none".
/// let missing = doc.tagvalue("user").tagvalue("nope").tagvalue("deeper");
/// assert!(missing.is_none());
/// assert_eq!(missing.as_str_or("N/A"), "N/A");
/// ```
#[derive(Debug, Clone, Default)]
pub struct XmlText {
    text: String,
    is_none: bool,
    is_truncated: bool,
    attributes: Attributes,
    tag: Option<String>,
}

impl XmlText {
    /// Wrap plain text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Build a value extracted from a tag match, carrying its metadata.
    pub(crate) fn from_parts(
        text: String,
        is_truncated: bool,
        attributes: Attributes,
        tag: String,
    ) -> Self {
        Self {
            text,
            is_none: false,
            is_truncated,
            attributes,
            tag: Some(tag),
        }
    }

    /// A "missing" node. Further chained calls on it also return missing nodes.
    pub fn none() -> Self {
        Self {
            is_none: true,
            ..Self::default()
        }
    }

    /// `true` if this represents a missing tag in a chain.
    pub fn is_none(&self) -> bool {
        self.is_none
    }

    /// `true` if the closing tag was missing and the content runs to EOF.
    pub fn is_truncated(&self) -> bool {
        self.is_truncated
    }

    /// Attributes of the tag this value was extracted from.
    pub fn attributes(&self) -> &Attributes {
        &self.attributes
    }

    /// Name of the tag this value was extracted from.
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    /// The text as `&str` (empty for a missing node).
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// `None` if this is a missing node, otherwise the text.
    pub fn as_option(&self) -> Option<&str> {
        if self.is_none {
            None
        } else {
            Some(&self.text)
        }
    }

    /// The text, or `default` if this is a missing node.
    pub fn as_str_or<'a>(&'a self, default: &'a str) -> &'a str {
        self.as_option().unwrap_or(default)
    }

    /// Consume and return the owned text (empty for a missing node).
    pub fn into_string(self) -> String {
        self.text
    }

    /// Extract a tag or a `/`-separated path of tags with default options.
    pub fn tagvalue(&self, tag_path: &str) -> XmlText {
        self.tagvalue_with(tag_path, &Options::default())
    }

    /// Extract a tag or a `/`-separated path of tags with explicit options.
    ///
    /// Returns a missing node if this node is missing or any path step is not found.
    pub fn tagvalue_with(&self, tag_path: &str, options: &Options) -> XmlText {
        if self.is_none {
            return XmlText::none();
        }
        tagvalue_path(&self.text, tag_path, options)
    }

    /// Extract every occurrence of a tag with default options.
    pub fn tagvalues(&self, tag: &str) -> Vec<XmlText> {
        self.tagvalues_with(tag, &Options::default())
    }

    /// Extract every occurrence of a tag with explicit options.
    /// A missing node yields an empty list.
    pub fn tagvalues_with(&self, tag: &str, options: &Options) -> Vec<XmlText> {
        if self.is_none {
            return Vec::new();
        }
        extractor::tagvalues(&self.text, tag, options)
    }

    /// Inspect tags, nesting, and unclosed tags. A missing node yields an empty report.
    pub fn check_tags(&self) -> TagReport {
        self.check_tags_with(&Options::default())
    }

    /// Same as [`XmlText::check_tags`] with explicit options (only `ignore_comments` is used).
    pub fn check_tags_with(&self, options: &Options) -> TagReport {
        if self.is_none {
            return TagReport::default();
        }
        crate::inspector::check_tags_with(&self.text, options)
    }
}

/// Walk a `/`-separated tag path through `text`.
///
/// Empty segments are ignored and segments are trimmed, so `" a // b "` equals `"a/b"`.
/// Matching rules (`ignore_case`, `ignore_comments`, `allow_unclosed`, `match_namespace`)
/// apply to every step. Output shaping (`include_tags`, `strip_inner_tags`,
/// `strip_whitespace`, `unwrap_cdata`) and `match_attributes` apply only to the final
/// step, so intermediate steps keep the markup the next step needs.
pub(crate) fn tagvalue_path(text: &str, tag_path: &str, options: &Options) -> XmlText {
    let parts: Vec<&str> = tag_path
        .split(PATH_SEPARATOR)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();

    let Some((last, intermediate)) = parts.split_last() else {
        return XmlText::none();
    };

    if intermediate.is_empty() {
        return extractor::tagvalue(text, last, options).unwrap_or_else(XmlText::none);
    }

    let step_options = Options {
        include_tags: false,
        strip_inner_tags: false,
        strip_whitespace: false,
        unwrap_cdata: false,
        match_attributes: Vec::new(),
        ..options.clone()
    };

    // Borrow the input for the first step; only intermediate results are owned.
    let mut current: Cow<'_, str> = Cow::Borrowed(text);
    for part in intermediate {
        match extractor::tagvalue(&current, part, &step_options) {
            Some(value) => current = Cow::Owned(value.into_string()),
            None => return XmlText::none(),
        }
    }

    extractor::tagvalue(&current, last, options).unwrap_or_else(XmlText::none)
}

impl Deref for XmlText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl AsRef<str> for XmlText {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for XmlText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl From<&str> for XmlText {
    fn from(text: &str) -> Self {
        XmlText::new(text)
    }
}

impl From<String> for XmlText {
    fn from(text: String) -> Self {
        XmlText::new(text)
    }
}

impl PartialEq<str> for XmlText {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for XmlText {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<String> for XmlText {
    fn eq(&self, other: &String) -> bool {
        &self.text == other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = r#"
        <data>
            <account>
                <profile>
                    <first_name>Ishan</first_name>
                    <last_name>Jain</last_name>
                </profile>
            </account>
        </data>
    "#;

    #[test]
    fn method_chaining_drills_down() {
        let doc = XmlText::new(PROFILE);
        let first = doc
            .tagvalue("data")
            .tagvalue("account")
            .tagvalue("profile")
            .tagvalue("first_name");
        assert_eq!(first, "Ishan");
        assert_eq!(first.tag(), Some("first_name"));
    }

    #[test]
    fn slash_path_matches_method_chaining() {
        let doc = XmlText::new(PROFILE);
        assert_eq!(doc.tagvalue("account/profile/last_name"), "Jain");
        assert_eq!(doc.tagvalue(" account / profile // last_name "), "Jain");
    }

    #[test]
    fn dot_is_not_a_path_separator() {
        let doc = XmlText::new("<root><config><env>production</env></config></root>");
        assert!(doc.tagvalue("config.env").is_none());
        assert_eq!(doc.tagvalue("config/env"), "production");
    }

    #[test]
    fn dotted_tag_names_work_as_single_steps() {
        let doc = XmlText::new("<a.b><c>x</c></a.b>");
        assert_eq!(doc.tagvalue("a.b/c"), "x");
    }

    #[test]
    fn safe_chaining_on_missing_intermediate_tag() {
        let doc = XmlText::new("<root><user><name>Alice</name></user></root>");
        let result = doc
            .tagvalue("user")
            .tagvalue("non_existent")
            .tagvalue("target");
        assert!(result.is_none());
        assert_eq!(result.as_str_or("Fallback"), "Fallback");
        assert!(doc.tagvalue("user/non_existent/target").is_none());
    }

    #[test]
    fn missing_tag_is_none_and_empty() {
        let doc = XmlText::new("<root></root>");
        let missing = doc.tagvalue("missing");
        assert!(missing.is_none());
        assert!(missing.is_empty());
        assert_eq!(missing.as_option(), None);
    }

    #[test]
    fn empty_tag_is_present_but_empty() {
        let value = XmlText::new("<a></a>").tagvalue("a");
        assert!(!value.is_none());
        assert!(value.is_empty());
        assert_eq!(value.as_option(), Some(""));
    }

    #[test]
    fn empty_path_returns_none() {
        let doc = XmlText::new("<a>x</a>");
        assert!(doc.tagvalue("").is_none());
        assert!(doc.tagvalue(" / / ").is_none());
    }

    #[test]
    fn missing_node_propagates_through_all_methods() {
        let none = XmlText::none();
        assert!(none.tagvalue("a").is_none());
        assert!(none.tagvalues("a").is_empty());
        assert!(none.check_tags().tags.is_empty());
    }

    #[test]
    fn string_methods_work_through_deref() {
        let title = XmlText::new("<post><title>Hello World</title></post>").tagvalue("title");
        assert_eq!(title.to_uppercase(), "HELLO WORLD");
        assert_eq!(title.len(), 11);
        assert_eq!(format!("[{title}]"), "[Hello World]");
    }

    #[test]
    fn output_options_apply_only_to_final_step() {
        let doc = XmlText::new("<a><b><i>x</i> y</b></a>");
        let stripped = doc.tagvalue_with("a/b", &Options::new().strip_inner_tags(true));
        assert_eq!(stripped, "x y");

        let raw = doc.tagvalue_with("a/b", &Options::new().include_tags(true));
        assert_eq!(raw, "<b><i>x</i> y</b>");
    }

    #[test]
    fn attribute_filter_applies_only_to_final_step() {
        let doc = XmlText::new(r#"<list><item type="a">1</item><item type="b">2</item></list>"#);
        let options = Options::new().match_attribute("type", "b");
        assert_eq!(doc.tagvalue_with("list/item", &options), "2");
    }

    #[test]
    fn truncation_flag_comes_from_final_step() {
        let doc = XmlText::new("<user><id>1</id><bio>cut off");
        let bio = doc.tagvalue("user/bio");
        assert_eq!(bio, "cut off");
        assert!(bio.is_truncated());
        assert!(!doc.tagvalue("user/id").is_truncated());
    }

    #[test]
    fn tagvalues_on_wrapper() {
        let doc = XmlText::new("<user><name>Alice</name><name>Bob</name></user>");
        let names = doc.tagvalue("user").tagvalues("name");
        assert_eq!(names.len(), 2);
        assert_eq!(names[1], "Bob");
    }
}
