# Technical Specification: `regex-xml` (Rust Port of `regexml`)

- **Document Version:** 0.2.0 (Draft)
- **Status:** Draft, decisions finalized, ready for implementation
- **Source Project:** [visitishan/regexml](https://github.com/visitishan/regexml) (Python, v0.1.0)
- **Crate Name:** `regex-xml` (library name in code: `regex_xml`)
- **Target Language:** Rust (edition 2021, MSRV 1.85, set by the `indexmap` 2.x requirement)
- **License:** MIT
- **Author:** Ishan (visitishan@gmail.com)
- **Created Date:** 2026-11-26

---

## 1. Goal

Port the Python library `regexml` to Rust as a **native, pure-Rust crate**. A Rust developer must be able to use it directly, with no Python runtime or Python tooling involved at any level.

The library does the same job as the Python original:

- Text-first, fault-tolerant XML extraction (malformed XML, truncated XML, LLM output, logs).
- No DOM, no schema validation, no fatal parse errors.
- Same behaviour: balanced nested tags, attributes, self-closing tags, CDATA, comments, namespaces, truncation recovery, and tag inspection.

This is a behavioural port, not a line-by-line translation. Behaviour stays the same, but the API follows Rust idioms (ownership, `Option`, traits, builder-style options).

### Non-goals (v0.1)

- Strict XML validation, XPath, or XSLT.
- DOM tree building.
- Python bindings (PyO3). The crate is Rust-only by design.
- Streaming parser for multi-GB inputs (possible future phase).

---

## 2. Analysis of the Python Library (Source of Truth)

### 2.1 Module mapping

| Python file | Responsibility | Rust module |
|---|---|---|
| `models.py` | `TagMatch`, `TagReport`, `XMLText` (str subclass) | `models.rs`, `xml_text.rs` |
| `extractor.py` | `tagmatches`, `tagmatch`, `tagvalues`, `tagvalue`, `extract_tags` | `extractor.rs` |
| `nested.py` | `find_balanced_tags`, depth-counter scanner | `scanner.rs` |
| `attributes.py` | `parse_attributes`, `matches_attributes` | `attributes.rs` |
| `inspector.py` | `check_tags`, hierarchy, unclosed tags | `inspector.rs` |
| `utils.py` | `strip_all_tags`, `remove_comments`, `unwrap_cdata` | `utils.rs` |
| `__init__.py` | public exports | `lib.rs` |

### 2.2 Exact Python behaviour to preserve

**Extraction pipeline** (`tagmatches` then `tagvalues`):

1. `None` input returns an empty list.
2. If `ignore_comments` (default `true`), remove `<!-- ... -->` (DOTALL, non-greedy).
3. Run `find_balanced_tags` to get `TagMatch` objects.
4. `tagvalues` applies these steps to each match, in this order:
   1. `include_tags` ? use `raw` : use `content`
   2. `unwrap_cdata_content` (default `true`): `<![CDATA[x]]>` becomes `x`
   3. `strip_inner_tags` (default `false`): remove everything matching `<[^>]+>`
   4. `strip_whitespace` (default `true`): trim

**Balanced scanner** (`find_balanced_tags`):

- One token regex matches three kinds of tokens: closing `</tag\s*>`, self-closing `<tag attrs />`, and opening `<tag attrs>`.
- The tag name is regex-escaped. By default an optional namespace prefix is allowed: `(?:[a-zA-Z0-9_.-]+:)?tag`. So `tag="Item"` also matches `<ns:Item>`. With `match_namespace=True` only the exact name matches.
- Self-closing tag: match completes immediately, `content=""`, `raw` is the tag text.
- Opening tag: first check the attribute filter, and skip the tag if it fails. Otherwise scan with `depth=1`. A same-name opening tag does `depth += 1`, a closing tag does `depth -= 1`, and a self-closing tag does not change depth. When `depth == 0` the match is complete.
- No closing tag found and `allow_unclosed=true`: `content = text[content_start..]`, `is_truncated=true`, and the scan **stops** afterwards.
- No closing tag found and `allow_unclosed=false`: nothing is added and the scan stops.
- A stray closing tag with no opening tag is skipped.

**Attribute parser:**

- Regex: `([a-zA-Z0-9_:-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?`
- Supports double-quoted, single-quoted, unquoted, and boolean attributes (boolean value is `""`).
- For duplicate attribute names the last value wins.
- Filter: every key/value in `match_attributes` must be exactly equal.

**Inspector** (`check_tags`):

- Token regex with closing, self-closing, and opening alternatives (tag characters `[a-zA-Z0-9_.:-]`).
- Opening tag: increment count, create or reuse the child in the current hierarchy node (same-name siblings merge), push on the stack.
- Self-closing tag: increment count, add a leaf to the hierarchy, do not push on the stack.
- Closing tag: if the name is on the stack, pop until the matching tag is popped (unclosed tags in between are popped as well). If the name is not on the stack, ignore it.
- Whatever remains on the stack at EOF is `unclosed_tags`.
- `tags` is the list of unique names in first-seen order.
- `tree()` uses `├── `, `└── `, and `│   ` prefixes, and appends ` (unclosed)` to names found in `unclosed_tags`. An empty hierarchy returns `(empty or no tags found)`.
- CDATA content is not special-cased: tags inside CDATA are tokenized like any other tag. **Rust keeps this behaviour (decision 5).**

**`XMLText` (fluent API):**

- It is a `str` subclass, so it behaves like a normal string.
- Metadata: `is_truncated`, `is_none`, `attributes`, `tag`.
- It is falsy when `is_none` is set or the content is empty.
- `tagvalue(path, default, **kw)` splits the path on `/` (or on `.` if there is no `/`), then runs `tagvalue` on the previous result at each step. A missing step produces an `is_none` node and the chain stays safe. `default` is returned at the end.
- It also exposes `tagvalues(tag)` and `check_tags()`.

### 2.3 Quirks and gaps found in the Python code, and Rust decisions

| # | Observation | Rust decision |
|---|---|---|
| 1 | The spec lists `handle_nested` and `multiline`, but the code ignores them (swallowed by `**kwargs`). | Not part of `Options`. Nested handling and DOTALL are always on. |
| 2 | The spec says a truncated tag extends to "EOF or next peer tag". The code extends to EOF only. | Follow the code (EOF). A peer-tag mode is a possible future option. |
| 3 | After a truncated match the scan stops, so later tags are not found. | Keep it. It is consistent because the match already consumed everything to EOF. |
| 4 | With comment stripping, `start_pos`/`end_pos` refer to the stripped text, not the original. | Keep and document it. Original-offset mapping is a possible later improvement. |
| 5 | `.` is also a path separator, so tag names containing `.` become ambiguous paths. | See decision 3 in section 7: only `/` is a path separator in Rust. |
| 6 | Searching `div` must not match `<divider>`. The regex requires `>`, whitespace, or `/` after the name. | Keep. The scanner checks the delimiter after the tag name. |
| 7 | `check_tags` also tokenizes `<!DOCTYPE`, `<?xml ?>` style markup loosely, and tags inside CDATA. | Skip `<?` and `<!` constructs. Keep CDATA behaviour identical to Python. |
| 8 | Same-name siblings merge in the hierarchy, and `unclosed_tags` can hold duplicate names. | Same behaviour, using insertion-ordered maps. |
| 9 | `ignore_case` only applies to the scanner. The inspector is case-sensitive. | Keep. |
| 10 | `test_attributes.py` and `test_llm_outputs.py` appear in the spec but not in the repo. | Add equivalent Rust tests (Phase 6). |
| 11 | Path lookups pass every option to every step. `tagvalue("a/b", strip_inner_tags=True)` strips `<b>` out of `a` before step 2, so the path fails. `match_attributes` is also required on every step, not only the target tag. | Matching rules (`ignore_case`, `ignore_comments`, `allow_unclosed`, `match_namespace`) apply to every step. Output shaping (`include_tags`, `strip_inner_tags`, `strip_whitespace`, `unwrap_cdata`) and `match_attributes` apply only to the final step. |
| 12 | The hierarchy is a nested dict and `tree()` is recursive. Very deep input (thousands of nested tags) hits Python's recursion limit. In Rust the same design would overflow the stack and abort the process. `c_tag in stack` is also a linear scan per closing tag. | `TagTree` is a flat arena (`Vec<TagNode>` with child ids). Building, rendering, and dropping never recurse. `tree()` renders at most `MAX_TREE_DEPTH` (256) levels and summarizes deeper levels in one line. Open-tag lookups use a name counter, so stray closing tags cost O(1). |

---

## 3. Rust Design

### 3.1 Key difference: Rust cannot subclass `str`

Rust has no inheritance and `str` cannot be patched, so two mechanisms replace `XMLText`:

1. **Extension trait** `RegexmlExt`, implemented for `str`. This enables `"<a>x</a>".tagvalue("a")` directly.
2. **Wrapper type** `XmlText` that implements `Deref<Target = str>`, carries the metadata (`is_truncated`, `attributes`, `tag`, `is_none`), and supports chaining.

### 3.2 Proposed public API

```rust
use regex_xml::{
    check_tags, extract_tags, tagmatch, tagmatches, tagvalue, tagvalues,
    Options, RegexmlExt, XmlText,
};

// 1. Functional API
let v: Option<XmlText> = tagvalue(text, "name", &Options::default());
let all: Vec<XmlText> = tagvalues(text, "item", &Options::default());

// 2. Extension trait (dot-syntax)
let title = text.tagvalue("title");        // XmlText, never panics
let items = text.tagvalues("item");        // Vec<XmlText>

// 3. Safe chaining (same idea as Python)
let first = text.tagvalue("div").tagvalue("name").tagvalue("first_name");
let first = text.tagvalue("div/name/first_name");   // path shorthand ('/' only)

// 4. Getting values out
let s: &str = first.as_str_or("N/A");
let opt: Option<&str> = first.as_option();          // None if is_none

// 5. Options builder
let opts = Options::new()
    .include_tags(true)
    .strip_inner_tags(true)
    .ignore_case(true)
    .match_attribute("type", "summary");
let v = text.tagvalue_with("data", &opts);

// 6. Inspector
let report = check_tags(text);
println!("{}", report.tree());
```

**Safe chaining in Rust:** `XmlText` has an `is_none` flag. When the flag is set, every further `.tagvalue()` call returns another `is_none` node without failing. At the end of the chain, `.as_option()` or `.as_str_or(default)` extracts the value. This keeps the Python guarantee of never crashing in the middle of a chain.

### 3.3 Core types (owned `String`, no lifetimes)

All result types own their data (decision 2). This keeps the public API free of lifetime parameters. Zero-copy `Cow`-based variants can be added later without breaking the owned API.

```rust
pub struct TagMatch {
    pub tag: String,            // tag name as found in the text (including any prefix)
    pub content: String,
    pub raw: String,
    pub attributes: Attributes, // insertion-ordered map<String, String>
    pub start_pos: usize,       // byte offsets (on UTF-8 char boundaries)
    pub end_pos: usize,
    pub is_truncated: bool,
}

pub struct XmlText {
    text: String,
    is_none: bool,
    is_truncated: bool,
    attributes: Attributes,
    tag: Option<String>,
}
// impl Deref<Target = str>, Display, Debug, Clone, PartialEq<str>, PartialEq<&str>

pub struct TagReport {
    pub tags: Vec<String>,
    pub tag_counts: IndexMap<String, usize>,
    pub unclosed_tags: Vec<String>,
    pub hierarchy: TagTree,     // flat arena of TagNode { name, children: Vec<usize> }
    pub total_tags: usize,
}
impl TagReport { pub fn tree(&self) -> String; }
impl TagTree {
    pub fn is_empty(&self) -> bool;
    pub fn len(&self) -> usize;
    pub fn roots(&self) -> &[usize];
    pub fn node(&self, id: usize) -> Option<&TagNode>;
    pub fn find(&self, path: &[&str]) -> Option<&TagNode>;
}

pub struct Options {
    pub include_tags: bool,      // default false
    pub strip_inner_tags: bool,  // default false
    pub strip_whitespace: bool,  // default true
    pub unwrap_cdata: bool,      // default true
    pub ignore_case: bool,       // default false
    pub ignore_comments: bool,   // default true
    pub allow_unclosed: bool,    // default true
    pub match_namespace: bool,   // default false (false = optional prefix allowed, same as Python)
    pub match_attributes: Vec<(String, String)>,
}
```

### 3.4 Scanner implementation

Rust's `regex` crate does not support backreferences or lookaround. This is not a problem, because the Python implementation relies on one token regex plus a depth counter, not on backreferences.

| Option | Pros | Cons |
|---|---|---|
| **A. `regex` crate** (direct port) | Easy to match Python behaviour, less code | Needs a per-tag compiled-regex cache, somewhat slower |
| **B. Hand-written byte scanner** (with `memchr`) | Very fast, no regex compile cost, exact delimiter control | More code, edge cases handled manually |

**Decision (4):** start with **Option A** to reach Python parity quickly. After parity tests pass, benchmark and optionally replace the hot path with **Option B**, running the same test suite against both.

Planned dependencies (minimal):

- `regex` for the scanner, attributes, and utils
- `indexmap` for ordered maps (attributes, hierarchy, counts)
- dev-dependencies: `criterion` (benchmarks), `proptest` (no-panic fuzzing)

### 3.5 Error handling

- The public extraction API **never panics and never returns `Err`** for bad input. Missing or malformed data gives an empty `Vec`, `None`, or an `is_none` `XmlText`.
- Invalid arguments such as an empty tag name also give an empty result, not a panic.
- Byte offsets always fall on UTF-8 char boundaries so slicing cannot panic.

### 3.6 Project layout

All Rust files live inside the `rust/` folder, which is the root of the standalone repository [visitishan/regex-xml-rust](https://github.com/visitishan/regex-xml-rust).

```text
rust/
├── .github/workflows/     # ci.yml (fmt, clippy, test, MSRV), publish.yml (tag v*)
├── SPECIFICATION.md
├── PROGRESS.md
├── Cargo.toml
├── README.md
├── LICENSE                # MIT
├── src/
│   ├── lib.rs             # public exports, RegexmlExt trait
│   ├── options.rs         # Options + builder
│   ├── models.rs          # TagMatch, TagReport, TagTree
│   ├── xml_text.rs        # XmlText wrapper + chaining
│   ├── extractor.rs       # tagmatches / tagvalues / extract_tags
│   ├── scanner.rs         # balanced depth scanner
│   ├── attributes.rs      # attribute parser and filter
│   ├── inspector.rs       # check_tags + tree()
│   └── utils.rs           # strip tags, comments, CDATA
├── tests/
│   ├── basic.rs
│   ├── chaining.rs
│   ├── inspector.rs
│   ├── malformed.rs
│   ├── nested.rs
│   ├── attributes.rs      # new (missing in Python)
│   └── llm_outputs.rs     # new (missing in Python)
├── benches/
│   ├── extract.rs         # criterion benchmarks
│   └── python_baseline.py # same scenarios against the Python library
└── examples/
    └── quickstart.rs
```

---

## 4. Test Parity with the Python Suite

The 23 existing Python test cases are ported to Rust integration tests with the same expected values.

| Python test | Expected behaviour |
|---|---|
| `test_basic_tagvalue_function` | `name` = `John Doe`, `age` = `30`, missing tag with default = `N/A` |
| `test_basic_tagvalues_function` | `["Apple", "Banana", "Cherry"]` |
| `test_xml_text_wrapper_dot_syntax` | dot-syntax plus string methods (`to_uppercase`, `len`) |
| `test_include_tags_option` | `<msg><b>Important</b> text</msg>` returned in full |
| `test_strip_inner_tags` | `Important text` |
| `test_attribute_filtering` | `type=summary` and `type=details` each return their own value |
| `test_cdata_handling` | `Some <raw> characters & code` |
| `test_batch_extract_tags` | lists for `id`, `status`, `item` |
| chaining (5 tests) | method chain, `a/b/c` path, safe chaining with default `Fallback`, falsy + `is_none` (the `a.b` dot-path test is dropped, see section 7) |
| inspector (3 tests) | counts, unclosed detection (`catalog`, `item`), tree rendering |
| malformed (4 tests) | truncation recovery + `is_truncated`, unescaped `< & >`, messy attributes, no-root LLM fragments |
| nested (3 tests) | outermost balanced, sibling nested, `strip_inner_tags` gives `Outer Inner Finish` |

Rust-only extra tests: UTF-8 and multibyte text, empty input, tag names with regex special characters, large inputs with no panics (`proptest`), and `<div>` search not matching `<divider>`.

---

## 5. Acceptance Criteria

1. All 23 Python test scenarios pass in Rust with the same expected values.
2. The public API never panics on any `&str` input (verified with `proptest`).
3. `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, and `cargo fmt --check` are clean.
4. Typical inputs (< 100 KB) extract clearly faster than the Python version (measured by benchmark).
5. Documentation: `README.md` plus rustdoc examples (doctests pass).
6. `cargo publish --dry-run` succeeds.

---

## 6. Development Phases (high level)

| Phase | Work |
|---|---|
| 1 | Cargo project setup, `Cargo.toml`, module skeleton, `PROGRESS.md`, CI (fmt, clippy, test) |
| 2 | `utils`, `attributes`, `models`, `options` |
| 3 | `scanner` (balanced depth, self-closing, truncation, namespace) and `extractor` |
| 4 | `XmlText`, chaining, `RegexmlExt` trait, path shorthand |
| 5 | `inspector` and `tree()` |
| 6 | Port parity tests and add new tests (attributes, LLM outputs, UTF-8, proptest) |
| 7 | Benchmarks, optional hand-written scanner, docs, crates.io release |

---

## 7. Finalized Decisions

| # | Topic | Decision |
|---|---|---|
| 1 | Crate name | `regex-xml` (code name `regex_xml`). A crates.io API lookup returned 404, so the name appears to be free. Re-verify right before publishing. |
| 2 | Ownership model | Owned `String` everywhere in v0.1. No lifetimes in the public API. Zero-copy variants are a possible later addition. |
| 3 | Path separator | **Only `/`.** The Python library accepts both `/` and `.`, but `.` is a valid character in XML tag names (the inspector regex itself allows it), so `a.b` would be ambiguous between a tag named `a.b` and a path `a` then `b`. Because of this issue, `.` is dropped and `/` is the only separator. The `tagvalue("config.env")` dot-path test from Python is not ported. |
| 4 | Scanner | Start with the `regex` crate for parity, benchmark later, optionally replace the hot path with a hand-written scanner. |
| 5 | Tags inside CDATA | Same as Python: `check_tags` does not special-case CDATA. |
| 6 | Python bindings | None. The crate is pure Rust so Rust developers never need any Python tooling. |
| 7 | License and author | MIT license, author Ishan `<visitishan@gmail.com>` (used in `Cargo.toml`). |

## 8. Open Items

- Re-check that `regex-xml` is still available on crates.io before the first publish.
