//! Extraction benchmarks. The same scenarios exist in `benches/python_baseline.py`
//! so the Rust port can be compared against the Python library.
//!
//! Run with: `cargo bench`

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};
use regex_xml::{check_tags, tagvalues, Options, RegexmlExt};

const SMALL: &str = "<user><name>Alice</name><age>30</age></user>";

const LLM: &str = r#"I'll analyze this step by step.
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

/// `<catalog>` with `n` `<item>` entries (about 90 bytes each).
fn catalog(n: usize) -> String {
    let mut out = String::from("<catalog>\n");
    for i in 0..n {
        out.push_str(&format!(
            "  <item id=\"{i}\"><name>Item {i}</name><price>{}.99</price></item>\n",
            i % 100
        ));
    }
    out.push_str("  <summary>end of catalog</summary>\n</catalog>\n");
    out
}

fn bench_extraction(c: &mut Criterion) {
    let options = Options::default();
    let catalog_1k = catalog(1_000);
    let truncated = {
        let mut t = catalog(1_000);
        t.truncate(t.len() / 2);
        t
    };

    c.bench_function("small_path_user_name", |b| {
        b.iter(|| black_box(SMALL).tagvalue(black_box("user/name")))
    });

    c.bench_function("llm_answer", |b| {
        b.iter(|| black_box(LLM).tagvalue(black_box("answer")))
    });

    c.bench_function("catalog_1k_tagvalues_item", |b| {
        b.iter(|| tagvalues(black_box(&catalog_1k), black_box("item"), &options))
    });

    c.bench_function("catalog_1k_last_summary", |b| {
        b.iter(|| black_box(catalog_1k.as_str()).tagvalue(black_box("summary")))
    });

    c.bench_function("catalog_1k_attribute_filter", |b| {
        let filtered = Options::new().match_attribute("id", "999");
        b.iter(|| tagvalues(black_box(&catalog_1k), black_box("item"), &filtered))
    });

    c.bench_function("truncated_catalog_check_tags", |b| {
        b.iter(|| check_tags(black_box(&truncated)))
    });
}

criterion_group!(benches, bench_extraction);
criterion_main!(benches);
