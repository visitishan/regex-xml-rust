//! Property-based tests: the public API must never panic, and match positions
//! must always be consistent with the input text.

use proptest::prelude::*;
use regex_xml::{check_tags, tagmatches, tagvalues, Options, RegexmlExt};

/// Short strings built from XML-ish characters, so tags, CDATA, and comments appear often.
const XMLISH: &str = r#"[<>/abc ="'!\[\]CDAT:\n-]{0,200}"#;

fn options(
    ignore_case: bool,
    ignore_comments: bool,
    allow_unclosed: bool,
    match_namespace: bool,
) -> Options {
    Options::new()
        .ignore_case(ignore_case)
        .ignore_comments(ignore_comments)
        .allow_unclosed(allow_unclosed)
        .match_namespace(match_namespace)
}

proptest! {
    #[test]
    fn extraction_never_panics(
        text in XMLISH,
        tag in "[abc:]{0,3}",
        ic in any::<bool>(),
        ign in any::<bool>(),
        unclosed in any::<bool>(),
        ns in any::<bool>(),
        include in any::<bool>(),
        strip in any::<bool>(),
    ) {
        let o = options(ic, ign, unclosed, ns).include_tags(include).strip_inner_tags(strip);
        let _ = tagvalues(&text, &tag, &o);
        let _ = text.tagvalue_with(&tag, &o);
    }

    #[test]
    fn match_positions_are_consistent(
        text in XMLISH,
        tag in "[abc]{1,2}",
        ic in any::<bool>(),
        unclosed in any::<bool>(),
        ns in any::<bool>(),
    ) {
        // Positions refer to the original text only when comments are not stripped.
        let o = options(ic, false, unclosed, ns);
        let found = tagmatches(&text, &tag, &o);

        for m in &found {
            prop_assert!(m.start_pos <= m.end_pos);
            prop_assert!(m.end_pos <= text.len());
            prop_assert!(text.is_char_boundary(m.start_pos));
            prop_assert!(text.is_char_boundary(m.end_pos));
            prop_assert_eq!(&text[m.start_pos..m.end_pos], m.raw.as_str());
            prop_assert!(m.raw.contains(m.content.as_str()));
        }
        for pair in found.windows(2) {
            prop_assert!(pair[0].end_pos <= pair[1].start_pos, "matches must not overlap");
        }
        if let Some(last) = found.last() {
            if last.is_truncated {
                prop_assert_eq!(last.end_pos, text.len());
            }
        }
    }

    #[test]
    fn path_lookups_never_panic(text in XMLISH, path in "[abc/ ]{0,8}") {
        let value = text.tagvalue(&path);
        let _ = value.tagvalue("a").tagvalues("b");
        let _ = value.check_tags().tree();
    }

    #[test]
    fn inspector_report_is_consistent(text in XMLISH, ign in any::<bool>()) {
        let report = text.check_tags_with(&Options::new().ignore_comments(ign));
        let _ = report.tree();
        prop_assert_eq!(report.tags.len(), report.tag_counts.len());
        prop_assert_eq!(report.total_tags, report.tag_counts.values().sum::<usize>());
        prop_assert!(report.unclosed_tags.len() <= report.total_tags);
        prop_assert!(report.hierarchy.len() <= report.total_tags);
    }

    #[test]
    fn arbitrary_unicode_never_panics(text in any::<String>(), tag in any::<String>()) {
        let _ = tagvalues(&text, &tag, &Options::default());
        let _ = text.tagvalue(&tag);
        let _ = check_tags(&text).tree();
    }
}

#[test]
fn deeply_nested_input_does_not_overflow() {
    let depth = 100_000;
    let text = "<a>".repeat(depth);

    let value = text.tagvalue("a");
    assert!(value.is_truncated());

    let report = text.check_tags();
    assert_eq!(report.unclosed_tags.len(), depth);
    let _ = report.tree();
}

#[test]
fn empty_input_and_empty_tag() {
    assert!("".tagvalue("a").is_none());
    assert!("".tagvalues("a").is_empty());
    assert!("<a>x</a>".tagvalue("").is_none());
    assert!("<a>x</a>".tagvalues("").is_empty());
    assert_eq!("".check_tags().tree(), "(empty or no tags found)");
}
