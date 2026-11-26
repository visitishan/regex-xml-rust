//! String cleanup helpers: strip tags, remove comments, unwrap CDATA.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::Regex;

fn tag_strip_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<[^>]+>").expect("valid tag-strip regex"))
}

fn comment_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<!--.*?-->").expect("valid comment regex"))
}

fn cdata_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<!\[CDATA\[(.*?)\]\]>").expect("valid CDATA regex"))
}

/// Strip all markup tags, leaving only the inner text. Borrows the input when there is nothing to strip.
pub(crate) fn strip_all_tags(text: &str) -> Cow<'_, str> {
    tag_strip_re().replace_all(text, "")
}

/// Remove `<!-- ... -->` comments. Borrows the input when there is nothing to remove.
pub(crate) fn remove_comments(text: &str) -> Cow<'_, str> {
    comment_re().replace_all(text, "")
}

/// Replace `<![CDATA[x]]>` blocks with `x`. Borrows the input when there is no CDATA.
pub(crate) fn unwrap_cdata(text: &str) -> Cow<'_, str> {
    cdata_re().replace_all(text, "$1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_all_tags_removes_markup() {
        assert_eq!(
            strip_all_tags("<b>Important</b> <i>text</i>"),
            "Important text"
        );
    }

    #[test]
    fn strip_all_tags_handles_multiline_tags() {
        assert_eq!(strip_all_tags("a<div\n class=\"x\">b</div>c"), "abc");
    }

    #[test]
    fn strip_all_tags_leaves_plain_text_and_empty_input() {
        assert_eq!(strip_all_tags("no markup"), "no markup");
        assert_eq!(strip_all_tags(""), "");
    }

    #[test]
    fn remove_comments_removes_single_and_multiline() {
        assert_eq!(remove_comments("a<!-- x -->b"), "ab");
        assert_eq!(remove_comments("a<!--\nx\ny\n-->b"), "ab");
    }

    #[test]
    fn remove_comments_is_non_greedy() {
        assert_eq!(remove_comments("<!--a-->keep<!--b-->"), "keep");
    }

    #[test]
    fn remove_comments_keeps_unterminated_comment() {
        assert_eq!(remove_comments("a<!-- never closed"), "a<!-- never closed");
    }

    #[test]
    fn unwrap_cdata_returns_inner_content() {
        assert_eq!(
            unwrap_cdata("<![CDATA[Some <raw> characters & code]]>"),
            "Some <raw> characters & code"
        );
    }

    #[test]
    fn unwrap_cdata_handles_multiple_blocks_and_surrounding_text() {
        assert_eq!(unwrap_cdata("x<![CDATA[a]]>y<![CDATA[b]]>z"), "xaybz");
    }

    #[test]
    fn unwrap_cdata_handles_multibyte_text() {
        assert_eq!(unwrap_cdata("<![CDATA[नमस्ते 🚀]]>"), "नमस्ते 🚀");
    }
}
