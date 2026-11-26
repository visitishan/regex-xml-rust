//! Balanced depth-counter scanner for nested tags.
//!
//! A single token regex finds closing, self-closing, and opening tags for one tag
//! name. A depth counter then pairs each outermost opening tag with its true
//! closing tag, so `<div>a<div>b</div>c</div>` yields one match, not two.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use regex::{Captures, Regex};

use crate::attributes::{matches_attributes, parse_attributes};
use crate::models::TagMatch;
use crate::options::Options;

/// Upper bound on cached token regexes before the cache is reset.
const MAX_CACHED_REGEXES: usize = 256;

type CacheKey = (String, bool, bool);

fn regex_cache() -> &'static Mutex<HashMap<CacheKey, Arc<Regex>>> {
    static CACHE: OnceLock<Mutex<HashMap<CacheKey, Arc<Regex>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Build (or fetch from cache) the token regex for a tag name.
///
/// The cache hands out `Arc<Regex>` rather than cloned `Regex` values: a cloned
/// `Regex` gets its own fresh internal search-cache pool, which would be
/// re-allocated on every call. Sharing one instance keeps that pool warm.
///
/// Returns `None` if the regex cannot be built (for example, an absurdly long tag name).
fn token_regex(tag_name: &str, ignore_case: bool, match_namespace: bool) -> Option<Arc<Regex>> {
    let key = (tag_name.to_string(), ignore_case, match_namespace);

    let mut cache = regex_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(re) = cache.get(&key) {
        return Some(Arc::clone(re));
    }

    let escaped = regex::escape(tag_name);
    let tag_pattern = if match_namespace {
        escaped
    } else {
        format!("(?:[a-zA-Z0-9_.-]+:)?{escaped}")
    };
    let flags = if ignore_case { "(?si)" } else { "(?s)" };
    let pattern = format!(
        r"{flags}(?:</(?P<c_tag>{tag_pattern})\s*>)|(?:<(?P<s_tag>{tag_pattern})(?P<s_attrs>(?:\s+[^>]*?)?)\s*/>)|(?:<(?P<o_tag>{tag_pattern})(?P<o_attrs>(?:\s+[^>]*?)?)>)"
    );

    let re = Arc::new(Regex::new(&pattern).ok()?);
    if cache.len() >= MAX_CACHED_REGEXES {
        cache.clear();
    }
    cache.insert(key, Arc::clone(&re));
    Some(re)
}

enum Token<'t> {
    Closing,
    SelfClosing { tag: &'t str, attrs: &'t str },
    Opening { tag: &'t str, attrs: &'t str },
}

fn classify<'t>(caps: &Captures<'t>) -> Option<Token<'t>> {
    if caps.name("c_tag").is_some() {
        Some(Token::Closing)
    } else if let Some(tag) = caps.name("s_tag") {
        Some(Token::SelfClosing {
            tag: tag.as_str(),
            attrs: caps.name("s_attrs").map_or("", |m| m.as_str()),
        })
    } else {
        caps.name("o_tag").map(|tag| Token::Opening {
            tag: tag.as_str(),
            attrs: caps.name("o_attrs").map_or("", |m| m.as_str()),
        })
    }
}

/// Find balanced matches for a tag name using a depth counter.
///
/// - Self-closing tags complete immediately with empty content.
/// - Opening tags that fail the attribute filter are skipped (their children are still scanned).
/// - If the closing tag is missing, the match runs to EOF and `is_truncated` is set,
///   provided `options.allow_unclosed` is true. Scanning stops afterwards.
/// - Stray closing tags are ignored.
///
/// Never panics. An empty tag name yields no matches.
#[cfg(test)]
pub(crate) fn find_balanced_tags(text: &str, tag_name: &str, options: &Options) -> Vec<TagMatch> {
    find_balanced_tags_limit(text, tag_name, options, usize::MAX)
}

/// Same as [`find_balanced_tags`], but stops after `limit` matches.
pub(crate) fn find_balanced_tags_limit(
    text: &str,
    tag_name: &str,
    options: &Options,
    limit: usize,
) -> Vec<TagMatch> {
    let mut matches = Vec::new();
    if tag_name.is_empty() || limit == 0 {
        return matches;
    }
    let Some(re) = token_regex(tag_name, options.ignore_case, options.match_namespace) else {
        return matches;
    };

    let text_len = text.len();
    let mut idx = 0;

    while idx < text_len && matches.len() < limit {
        let Some(caps) = re.captures_at(text, idx) else {
            break;
        };
        let Some(whole) = caps.get(0) else {
            break;
        };

        match classify(&caps) {
            Some(Token::SelfClosing { tag, attrs }) => {
                let parsed = parse_attributes(attrs);
                if matches_attributes(&parsed, &options.match_attributes) {
                    matches.push(TagMatch {
                        tag: tag.to_string(),
                        content: String::new(),
                        raw: whole.as_str().to_string(),
                        attributes: parsed,
                        start_pos: whole.start(),
                        end_pos: whole.end(),
                        is_truncated: false,
                    });
                }
                idx = whole.end();
            }
            Some(Token::Opening { tag, attrs }) => {
                let parsed = parse_attributes(attrs);
                if !matches_attributes(&parsed, &options.match_attributes) {
                    idx = whole.end();
                    continue;
                }

                let outer_start = whole.start();
                let content_start = whole.end();
                let mut depth = 1usize;
                let mut inner_idx = content_start;
                let mut closed = false;

                while inner_idx < text_len {
                    let Some(inner_caps) = re.captures_at(text, inner_idx) else {
                        break;
                    };
                    let Some(inner_whole) = inner_caps.get(0) else {
                        break;
                    };

                    match classify(&inner_caps) {
                        Some(Token::Opening { .. }) => depth += 1,
                        Some(Token::Closing) => {
                            depth -= 1;
                            if depth == 0 {
                                matches.push(TagMatch {
                                    tag: tag.to_string(),
                                    content: text[content_start..inner_whole.start()].to_string(),
                                    raw: text[outer_start..inner_whole.end()].to_string(),
                                    attributes: parsed.clone(),
                                    start_pos: outer_start,
                                    end_pos: inner_whole.end(),
                                    is_truncated: false,
                                });
                                idx = inner_whole.end();
                                closed = true;
                                break;
                            }
                        }
                        // Self-closing tags do not change depth.
                        Some(Token::SelfClosing { .. }) | None => {}
                    }
                    inner_idx = inner_whole.end();
                }

                if !closed {
                    if options.allow_unclosed {
                        matches.push(TagMatch {
                            tag: tag.to_string(),
                            content: text[content_start..].to_string(),
                            raw: text[outer_start..].to_string(),
                            attributes: parsed,
                            start_pos: outer_start,
                            end_pos: text_len,
                            is_truncated: true,
                        });
                    }
                    break;
                }
            }
            // Stray closing tag without an opening tag: skip it.
            Some(Token::Closing) | None => idx = whole.end(),
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str, tag: &str) -> Vec<TagMatch> {
        find_balanced_tags(text, tag, &Options::default())
    }

    #[test]
    fn simple_tag_returns_content_raw_and_positions() {
        let found = find("ab<a>x</a>", "a");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].tag, "a");
        assert_eq!(found[0].content, "x");
        assert_eq!(found[0].raw, "<a>x</a>");
        assert_eq!(found[0].start_pos, 2);
        assert_eq!(found[0].end_pos, 10);
        assert!(!found[0].is_truncated);
    }

    #[test]
    fn multiple_siblings_are_all_found() {
        let found = find("<i>Apple</i><i>Banana</i><i>Cherry</i>", "i");
        let contents: Vec<&str> = found.iter().map(|m| m.content.as_str()).collect();
        assert_eq!(contents, vec!["Apple", "Banana", "Cherry"]);
    }

    #[test]
    fn nested_same_name_returns_outermost_balanced_block() {
        let found = find(r#"<div id="outer">A<div id="inner">B</div>C</div>"#, "div");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, r#"A<div id="inner">B</div>C"#);
        assert_eq!(
            found[0].attributes.get("id").map(String::as_str),
            Some("outer")
        );
    }

    #[test]
    fn sibling_blocks_with_nested_children() {
        let found = find(
            "<s><div>1<div>a</div></div><div>2<div>b</div></div></s>",
            "div",
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].content, "1<div>a</div>");
        assert_eq!(found[1].content, "2<div>b</div>");
    }

    #[test]
    fn self_closing_tags_have_empty_content() {
        let found = find("<br/><br />", "br");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].content, "");
        assert_eq!(found[0].raw, "<br/>");
        assert_eq!(found[1].raw, "<br />");
    }

    #[test]
    fn self_closing_inside_block_does_not_change_depth() {
        let found = find("<a>x<a/>y</a>", "a");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "x<a/>y");
    }

    #[test]
    fn missing_closing_tag_is_truncated_to_eof() {
        let found = find("<a>1</a><b>2</b><a>cut off", "a");
        assert_eq!(found.len(), 2);
        assert!(!found[0].is_truncated);
        assert!(found[1].is_truncated);
        assert_eq!(found[1].content, "cut off");
        assert_eq!(found[1].end_pos, "<a>1</a><b>2</b><a>cut off".len());
    }

    #[test]
    fn missing_closing_tag_is_dropped_when_allow_unclosed_is_false() {
        let options = Options::default().allow_unclosed(false);
        let found = find_balanced_tags("<a>1</a><a>cut off", "a", &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "1");
    }

    #[test]
    fn stray_closing_tag_is_skipped() {
        let found = find("</a><a>x</a>", "a");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "x");
    }

    #[test]
    fn longer_tag_names_with_same_prefix_do_not_match() {
        let found = find("<divider>x</divider><div>y</div>", "div");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "y");
    }

    #[test]
    fn namespace_prefix_is_optional_by_default() {
        let found = find("<ns:Item>x</ns:Item>", "Item");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].tag, "ns:Item");
        assert_eq!(found[0].content, "x");
    }

    #[test]
    fn namespace_prefix_can_be_required_exactly() {
        let options = Options::default().match_namespace(true);
        assert!(find_balanced_tags("<ns:Item>x</ns:Item>", "Item", &options).is_empty());
        assert_eq!(
            find_balanced_tags("<ns:Item>x</ns:Item>", "ns:Item", &options).len(),
            1
        );
    }

    #[test]
    fn full_prefixed_name_matches_by_default() {
        assert_eq!(find("<ns:Item>x</ns:Item>", "ns:Item").len(), 1);
    }

    #[test]
    fn ignore_case_controls_matching() {
        assert!(find("<DIV>x</DIV>", "div").is_empty());
        let options = Options::default().ignore_case(true);
        let found = find_balanced_tags("<DIV>x</DIV>", "div", &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "x");
    }

    #[test]
    fn attribute_filter_selects_matching_tags() {
        let text = r#"<r><data type="summary">S</data><data type="details">D</data></r>"#;
        let summary = Options::default().match_attribute("type", "summary");
        let details = Options::default().match_attribute("type", "details");
        assert_eq!(find_balanced_tags(text, "data", &summary)[0].content, "S");
        assert_eq!(find_balanced_tags(text, "data", &details)[0].content, "D");
    }

    #[test]
    fn nested_match_is_found_inside_non_matching_outer_tag() {
        let text = r#"<d t="a"><d t="b">in</d></d>"#;
        let options = Options::default().match_attribute("t", "b");
        let found = find_balanced_tags(text, "d", &options);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "in");
    }

    #[test]
    fn messy_attributes_do_not_break_matching() {
        let text = r#"<input id=username class='input-box' disabled data-value="secret">user input</input>"#;
        let found = find(text, "input");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, "user input");
        assert_eq!(found[0].attributes.len(), 4);
    }

    #[test]
    fn unescaped_special_characters_in_content_are_preserved() {
        let found = find("<m>x < y & a > b</m>", "m");
        assert_eq!(found[0].content, "x < y & a > b");
    }

    #[test]
    fn tag_names_with_regex_special_characters_are_escaped() {
        assert_eq!(find("<a.b>x</a.b>", "a.b").len(), 1);
        assert!(find("<aXb>x</aXb>", "a.b").is_empty());
    }

    #[test]
    fn multibyte_content_has_valid_offsets() {
        let text = "<a>नमस्ते 🚀</a>";
        let found = find(text, "a");
        assert_eq!(found[0].content, "नमस्ते 🚀");
        assert_eq!(found[0].start_pos, 0);
        assert_eq!(found[0].end_pos, text.len());
    }

    #[test]
    fn empty_inputs_return_no_matches() {
        assert!(find("", "a").is_empty());
        assert!(find("<a>x</a>", "").is_empty());
        assert!(find("no tags here", "a").is_empty());
    }
}
