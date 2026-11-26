"""Python baseline for the Rust benchmarks in benches/extract.rs.

Runs the same scenarios against the original Python library `regexml`
(https://github.com/visitishan/regexml), installed from PyPI:

    pip install regexml==0.1.0
    python benches/python_baseline.py
"""

from __future__ import annotations

import sys
import timeit

from regexml import XMLText, check_tags, tagvalues

SMALL = "<user><name>Alice</name><age>30</age></user>"

LLM = """I'll analyze this step by step.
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
Let me know if that helps!"""


def catalog(n: int) -> str:
    """<catalog> with n <item> entries, identical to catalog() in extract.rs."""
    parts = ["<catalog>\n"]
    for i in range(n):
        parts.append(
            f'  <item id="{i}"><name>Item {i}</name><price>{i % 100}.99</price></item>\n'
        )
    parts.append("  <summary>end of catalog</summary>\n</catalog>\n")
    return "".join(parts)


def main() -> None:
    small = XMLText(SMALL)
    llm = XMLText(LLM)
    catalog_1k = catalog(1_000)
    catalog_doc = XMLText(catalog_1k)
    truncated = catalog_1k[: len(catalog_1k) // 2]

    cases = {
        "small_path_user_name": lambda: small.tagvalue("user/name"),
        "llm_answer": lambda: llm.tagvalue("answer"),
        "catalog_1k_tagvalues_item": lambda: tagvalues(catalog_1k, "item"),
        "catalog_1k_last_summary": lambda: catalog_doc.tagvalue("summary"),
        "catalog_1k_attribute_filter": lambda: tagvalues(
            catalog_1k, "item", match_attributes={"id": "999"}
        ),
        "truncated_catalog_check_tags": lambda: check_tags(truncated),
    }

    print(f"Python {sys.version.split()[0]}, catalog_1k = {len(catalog_1k)} bytes")
    print(f"{'benchmark':<32} {'time per call':>15}")
    for name, fn in cases.items():
        timer = timeit.Timer(fn)
        number, _ = timer.autorange()
        best = min(timer.repeat(repeat=5, number=number)) / number
        print(f"{name:<32} {format_time(best):>15}")


def format_time(seconds: float) -> str:
    if seconds >= 1e-3:
        return f"{seconds * 1e3:.2f} ms"
    return f"{seconds * 1e6:.2f} us"


if __name__ == "__main__":
    main()
