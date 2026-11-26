# regex-xml 🚀

[![crates.io](https://img.shields.io/crates/v/regex-xml.svg)](https://crates.io/crates/regex-xml)
[![docs.rs](https://img.shields.io/docsrs/regex-xml)](https://docs.rs/regex-xml)
[![CI](https://github.com/visitishan/regex-xml-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/visitishan/regex-xml-rust/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

A lightweight, fault-tolerant, text-first XML extraction library for Rust. Available on crates.io: **[crates.io/crates/regex-xml](https://crates.io/crates/regex-xml)**.

`regex-xml` is the native Rust port of the Python library [regexml](https://github.com/visitishan/regexml) ([PyPI](https://pypi.org/project/regexml/)). It is pure Rust and needs no Python at build time or at runtime. In the benchmarks below it is 1.5x to 35x faster than the Python version.

Strict XML parsers reject incomplete or malformed markup. `regex-xml` treats XML as plain text and extracts tag values directly. It does not validate, build a DOM, or return parse errors.

## Features

- **Fault tolerant:** unescaped `&`, `<`, `>`, missing closing tags, messy attributes, and text around the markup do not cause failures.
- **LLM friendly:** pull `<thought>`, `<answer>`, or `<tool_call>` blocks out of free-form model output.
- **Balanced nesting:** nested tags with the same name return the full outermost block.
- **Truncation recovery:** a tag cut off before its closing tag is returned up to EOF and flagged with `is_truncated()`.
- **Safe chaining and paths:** `text.tagvalue("div/name/first_name")` never panics when a step is missing.
- **Tag inspector:** lists tags, counts, and unclosed tags, and renders an ASCII tree.
- **No panics:** the public API never panics on any input (property-tested with `proptest`).
- **Small dependency set:** only `regex` and `indexmap`.

## Installation

Published on [crates.io](https://crates.io/crates/regex-xml). Add it to your project with:

```sh
cargo add regex-xml
```

or in `Cargo.toml`:

```toml
[dependencies]
regex-xml = "0.1"
```

The minimum supported Rust version (MSRV) is 1.85.

## Quick start

```rust
use regex_xml::RegexmlExt;

let raw = r#"
<article id="101">
    <title>Resilient XML Extraction</title>
    <author>
        <first_name>Ishan</first_name>
        <last_name>Jain</last_name>
    </author>
</article>
"#;

assert_eq!(raw.tagvalue("title"), "Resilient XML Extraction");

// Method chaining
assert_eq!(raw.tagvalue("author").tagvalue("first_name"), "Ishan");

// Path shorthand ('/' is the only separator)
assert_eq!(raw.tagvalue("author/last_name"), "Jain");

// Missing tags never panic
let missing = raw.tagvalue("author/middle_name");
assert!(missing.is_none());
assert_eq!(missing.as_str_or("N/A"), "N/A");
```

### LLM output

```rust
use regex_xml::RegexmlExt;

let response = r#"Sure! Let me think.
<thought>The user wants the max of a < b.</thought>
<answer>Use `a.max(b)` for `Vec<i32>` items.</answer>
Hope that helps!"#;

assert_eq!(response.tagvalue("thought"), "The user wants the max of a < b.");
assert_eq!(response.tagvalue("answer"), "Use `a.max(b)` for `Vec<i32>` items.");
```

### Functional API

```rust
use regex_xml::{extract_tags, tagvalue, tagvalues, Options};

let data = "<user><name>Alice</name><name>Bob</name><age>30</age></user>";
let opts = Options::default();

assert_eq!(tagvalue(data, "name", &opts).unwrap(), "Alice");
assert_eq!(tagvalues(data, "name", &opts), vec!["Alice", "Bob"]);

let batch = extract_tags(data, &["name", "age"], &opts);
assert_eq!(batch["age"], vec!["30"]);
```

## Working with values

Extraction returns `XmlText`. It derefs to `&str`, so every string method works on it, and it also carries metadata.

| Method | Returns |
|---|---|
| `as_str()` / `&*value` | the text |
| `as_option()` | `None` for a missing tag, else `Some(&str)` |
| `as_str_or(default)` | the text, or `default` for a missing tag |
| `into_string()` | owned `String` |
| `is_none()` | `true` if the tag (or a path step) was not found |
| `is_truncated()` | `true` if the closing tag was missing |
| `attributes()` | ordered map of attribute name to value |
| `tag()` | the tag name as found in the text, e.g. `ns:Item` |

### Match details

`tagmatch` and `tagmatches` return `TagMatch` values with the raw markup and byte offsets, before any output options are applied.

```rust
use regex_xml::{tagmatch, Options};

let text = r#"log: <event id="7">disk full</event> (retrying)"#;
let m = tagmatch(text, "event", &Options::default()).unwrap();

assert_eq!(m.content, "disk full");
assert_eq!(m.raw, r#"<event id="7">disk full</event>"#);
assert_eq!(m.attributes["id"], "7");
assert_eq!(&text[m.start_pos..m.end_pos], m.raw);
```

## Options

All extraction functions take `&Options`. The `*_with` methods on `XmlText` and `RegexmlExt` accept options too.

```rust
use regex_xml::{Options, RegexmlExt};

let xml = r#"<data type="summary"><b>Summary</b> info</data><data type="details">Details</data>"#;
let opts = Options::new()
    .match_attribute("type", "summary")
    .strip_inner_tags(true);

assert_eq!(xml.tagvalue_with("data", &opts), "Summary info");
```

| Option | Default | Effect |
|---|---|---|
| `include_tags` | `false` | Return `<tag>content</tag>` instead of only the content |
| `strip_inner_tags` | `false` | Remove all markup inside the value |
| `strip_whitespace` | `true` | Trim leading and trailing whitespace |
| `unwrap_cdata` | `true` | Replace `<![CDATA[x]]>` with `x` |
| `ignore_case` | `false` | Match tag names case-insensitively |
| `ignore_comments` | `true` | Remove `<!-- ... -->` before searching |
| `allow_unclosed` | `true` | Return content up to EOF when the closing tag is missing |
| `match_namespace` | `false` | `false` lets `Item` match `<ns:Item>`; `true` requires the exact name |
| `match_attribute(k, v)` | none | Only match tags where attribute `k` equals `v` (repeatable) |

In a path such as `"a/b/c"`, the matching options (`ignore_case`, `ignore_comments`, `allow_unclosed`, `match_namespace`) apply to every step. The output options and attribute filters apply only to the last step.

## Advanced features

### Nested tags with the same name

```rust
use regex_xml::RegexmlExt;

let xml = r#"<div id="outer">Hello <div id="inner">World</div> Welcome!</div>"#;
assert_eq!(xml.tagvalue("div"), r#"Hello <div id="inner">World</div> Welcome!"#);
```

### Truncated XML

```rust
use regex_xml::RegexmlExt;

let truncated = "<user><id>123</id><bio>Software engineer who loves Rust... [CUT OFF]";
let bio = truncated.tagvalue("bio");
assert_eq!(bio, "Software engineer who loves Rust... [CUT OFF]");
assert!(bio.is_truncated());
```

### Tag inspection

```rust
use regex_xml::RegexmlExt;

let report = "<user><id>123</id><bio>cut off...".check_tags();
assert_eq!(report.tags, vec!["user", "id", "bio"]);
assert_eq!(report.unclosed_tags, vec!["user", "bio"]);
println!("{}", report.tree());
```

```text
└── user (unclosed)
    ├── id
    └── bio (unclosed)
```

`tree()` renders at most `MAX_TREE_DEPTH` (256) levels. The hierarchy is also available as `report.hierarchy`, for example `report.hierarchy.find(&["user", "bio"])`.

## Performance

Rust (`regex-xml` 0.1.0) compared with the original Python library (`regexml` 0.1.0) on the same scenarios. Lower time is better.

| Operation | Input size | Python | Rust | Rust is faster by |
|---|---|---|---|---|
| Path lookup `tagvalue("user/name")` | 44 B | 11.59 µs | 2.12 µs | 5.5x |
| Extract `<answer>` from an LLM response | 335 B | 14.79 µs | 1.33 µs | 11x |
| All 1,000 `<item>` values (`tagvalues`) | 65.7 KB | 5.41 ms | 1.94 ms | 2.8x |
| One tag at the end of a document (`tagvalue("summary")`) | 65.7 KB | 2.39 ms | 68.8 µs | 35x |
| Attribute filter `id="999"` over 1,000 items | 65.7 KB | 3.91 ms | 1.53 ms | 2.6x |
| `check_tags` on a truncated document | 32.9 KB | 2.13 ms | 1.41 ms | 1.5x |

Measured on one laptop (Intel Core i7-1355U, Windows) with Python 3.13.3 and Rust 1.100.0 in release mode. Rust times are criterion medians; Python times are the best of 5 `timeit` runs. Your numbers will differ, but the ratios should be similar.

The gap is largest for single lookups, where Rust's compiled regex and lack of interpreter overhead dominate. Operations that visit every tag in a large document gain less, because each tag still goes through a regex search.

To reproduce:

```sh
cargo bench --bench extract

pip install regexml==0.1.0
python benches/python_baseline.py
```

## Differences from the Python library

- Only `/` is a path separator. `.` is valid inside XML tag names, so `"config.env"` is treated as one tag name.
- Output options and attribute filters apply only to the last step of a path.
- `TagMatch.start_pos` / `end_pos` are byte offsets. With `ignore_comments` enabled they refer to the comment-stripped text.
- Very deep nesting is handled without recursion, so it cannot overflow the stack.

## Limitations

These come from the text-first design and match the Python library's behaviour:

- A `>` inside a quoted attribute value ends the tag early: `<a title="x>y">t</a>` returns `y">t`.
- Text that looks like a tag is treated as one. `check_tags` reports `String` as a tag in `Vec<String>`, and `strip_inner_tags` removes it.
- A tag name mentioned in prose before the real tag (`"Use an <answer> tag. <answer>42</answer>"`) opens an unclosed outer match, so the value becomes `tag. <answer>42</answer>` and is flagged truncated.
- `check_tags` also counts tags written inside CDATA blocks.

## Documentation

- Crate on crates.io: [crates.io/crates/regex-xml](https://crates.io/crates/regex-xml)
- API reference: [docs.rs/regex-xml](https://docs.rs/regex-xml)
- Source code: [github.com/visitishan/regex-xml-rust](https://github.com/visitishan/regex-xml-rust)
- Design and behaviour details: [`SPECIFICATION.md`](SPECIFICATION.md)
- Development progress: [`PROGRESS.md`](PROGRESS.md)

## License

MIT. Ishan.
