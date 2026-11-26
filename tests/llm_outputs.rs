//! Realistic LLM output scenarios.
//! (`test_llm_outputs.py` is listed in the Python spec but missing from that repo.)

use regex_xml::{tagvalues, Options, RegexmlExt};

const RESPONSE: &str = r#"I'll analyze this step by step.

<thought>
The user wants a function that compares two values.
Edge case: what if a < b && b > c?
</thought>

<answer>
Here is the code:

```rust
fn max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
```

Use `Vec<String>` when you need owned strings.
</answer>

Let me know if that helps!"#;

#[test]
fn thought_with_comparison_operators() {
    let thought = RESPONSE.tagvalue("thought");
    assert!(thought.starts_with("The user wants"));
    assert!(thought.contains("a < b && b > c"));
}

#[test]
fn answer_with_markdown_code_and_generics() {
    let answer = RESPONSE.tagvalue("answer");
    assert!(answer.starts_with("Here is the code:"));
    assert!(answer.contains("```rust"));
    assert!(answer.contains("fn max<T: PartialOrd>(a: T, b: T) -> T {"));
    assert!(answer.contains("Use `Vec<String>` when"));
    assert!(answer.ends_with("owned strings."));
    assert!(!answer.is_truncated());
}

#[test]
fn output_cut_off_by_token_limit() {
    let text = "<thought>Planning</thought><answer>The first step is to";
    assert!(!text.tagvalue("thought").is_truncated());

    let answer = text.tagvalue("answer");
    assert_eq!(answer, "The first step is to");
    assert!(answer.is_truncated());
}

#[test]
fn multiple_tool_calls_with_json_payloads() {
    let text = r#"
I will search first.
<tool_call>{"name": "search", "args": {"q": "rust xml"}}</tool_call>
Then fetch the page.
<tool_call>{"name": "fetch", "args": {"url": "https://example.com/a?b=1&c=2"}}</tool_call>
"#;
    let calls = tagvalues(text, "tool_call", &Options::default());
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0], r#"{"name": "search", "args": {"q": "rust xml"}}"#);
    assert!(calls[1].contains("&c=2"));
}

#[test]
fn inconsistent_tag_casing() {
    let text = "<Answer>42</ANSWER>";
    assert!(text.tagvalue("answer").is_none());
    assert_eq!(
        text.tagvalue_with("answer", &Options::new().ignore_case(true)),
        "42"
    );
}

#[test]
fn nested_steps_with_same_tag_name() {
    let text = "<step>1<step>1.1</step></step><step>2</step>";
    let steps = text.tagvalues("step");
    assert_eq!(steps, vec!["1<step>1.1</step>", "2"]);
}

#[test]
fn commented_out_draft_is_ignored() {
    let text = "<!-- <answer>draft</answer> --><answer>final</answer>";
    assert_eq!(text.tagvalues("answer"), vec!["final"]);
}

#[test]
fn path_into_structured_response() {
    let text = "Result:\n<response><answer><code>print(1)</code></answer></response>";
    assert_eq!(text.tagvalue("response/answer/code"), "print(1)");
}

#[test]
fn code_wrapped_in_cdata() {
    let text = "<code><![CDATA[if (a < b && c > d) { run(); }]]></code>";
    assert_eq!(text.tagvalue("code"), "if (a < b && c > d) { run(); }");
}
