//! # regex-xml
//!
//! A lightweight, fault-tolerant, text-first XML extraction library.
//!
//! This crate is the native Rust port of the Python library `regexml`. It treats
//! XML as plain text and extracts tag values without validating the document,
//! building a DOM, or returning parse errors.
//!
//! ```
//! use regex_xml::RegexmlExt;
//!
//! let text = "Sure! <answer><code>42</code></answer> Hope that helps.";
//! assert_eq!(text.tagvalue("answer/code"), "42");
//! assert_eq!(text.tagvalue("missing").as_str_or("N/A"), "N/A");
//! ```
//!
//! Inspect broken markup to see where it was cut off:
//!
//! ```
//! use regex_xml::RegexmlExt;
//!
//! let report = "<user><id>123</id><bio>cut off...".check_tags();
//! assert_eq!(report.unclosed_tags, vec!["user", "bio"]);
//! println!("{}", report.tree());
//! ```

// Compile and run the README's Rust examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod attributes;
mod extractor;
mod inspector;
mod models;
mod options;
mod scanner;
mod utils;
mod xml_text;

pub use extractor::{extract_tags, tagmatch, tagmatches, tagvalue, tagvalues};
pub use inspector::{check_tags, check_tags_with};
pub use models::{Attributes, TagMatch, TagNode, TagReport, TagTree, MAX_TREE_DEPTH};
pub use options::Options;
pub use xml_text::XmlText;

/// Extension trait that adds fluent extraction methods to `str` (and therefore `String`).
///
/// None of these methods panic or return errors. Missing data yields an
/// [`XmlText`] with `is_none() == true`, an empty `Vec`, or an empty report.
pub trait RegexmlExt {
    /// Extract the first value for a tag, or a `/`-separated path of tags.
    fn tagvalue(&self, tag_path: &str) -> XmlText;

    /// Same as [`RegexmlExt::tagvalue`] with explicit [`Options`].
    fn tagvalue_with(&self, tag_path: &str, options: &Options) -> XmlText;

    /// Extract every occurrence of a tag.
    fn tagvalues(&self, tag: &str) -> Vec<XmlText>;

    /// Same as [`RegexmlExt::tagvalues`] with explicit [`Options`].
    fn tagvalues_with(&self, tag: &str, options: &Options) -> Vec<XmlText>;

    /// Inspect all tags, nesting, and unclosed tags.
    fn check_tags(&self) -> TagReport;

    /// Same as [`RegexmlExt::check_tags`] with explicit [`Options`] (only `ignore_comments` is used).
    fn check_tags_with(&self, options: &Options) -> TagReport;
}

impl RegexmlExt for str {
    fn tagvalue(&self, tag_path: &str) -> XmlText {
        xml_text::tagvalue_path(self, tag_path, &Options::default())
    }

    fn tagvalue_with(&self, tag_path: &str, options: &Options) -> XmlText {
        xml_text::tagvalue_path(self, tag_path, options)
    }

    fn tagvalues(&self, tag: &str) -> Vec<XmlText> {
        tagvalues(self, tag, &Options::default())
    }

    fn tagvalues_with(&self, tag: &str, options: &Options) -> Vec<XmlText> {
        tagvalues(self, tag, options)
    }

    fn check_tags(&self) -> TagReport {
        check_tags(self)
    }

    fn check_tags_with(&self, options: &Options) -> TagReport {
        check_tags_with(self, options)
    }
}
