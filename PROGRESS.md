# Project Progress: `regex-xml` (Rust port of `regexml`)

See [`SPECIFICATION.md`](SPECIFICATION.md) for the full design.

## Summary

| Metric | Status |
|---|---|
| Current phase | Released: v0.1.0 is live on crates.io |
| Crate name | `regex-xml` (`regex_xml` in code) |
| Edition / MSRV | 2021 / 1.85 (declared; only verified on Rust 1.100.0) |
| Dependencies | `regex`, `indexmap` (dev: `proptest`, `criterion`) |
| Verification | `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (83 unit + 55 integration + 10 doctests) all pass |

## Phases

### Phase 1: Project setup
- [x] Specification written and decisions finalized
- [x] `Cargo.toml`, `LICENSE`, `README.md`, `.gitignore`
- [x] Module skeleton in `src/`
- [x] CI workflow (fmt, clippy, test)
- [x] Rust toolchain installed; build, test, clippy, and fmt verified

### Phase 2: Foundations
- [x] `utils` (strip tags, remove comments, unwrap CDATA), with unit tests
- [x] `attributes` (parser and filter), with unit tests
- [x] `models` and `options`

### Phase 3: Scanner and extractor
- [x] Balanced depth scanner (self-closing, truncation, namespaces), with unit tests
- [x] `tagmatches`, `tagmatch`, `tagvalues`, `tagvalue`, `extract_tags`, with unit tests

### Phase 4: Fluent API
- [x] `XmlText` wrapper, safe chaining, `/` path shorthand, with unit tests and doctest
- [x] `RegexmlExt` trait for `str` (no input copy for path lookups)

### Phase 5: Inspector
- [x] `check_tags` / `check_tags_with`, hierarchy (flat arena), unclosed tags, iterative `tree()`, with unit tests and doctests

### Phase 6: Tests
- [x] Port the 23 Python test scenarios (`basic`, `malformed`, `inspector`, `nested`, `chaining`); dot-path test inverted per decision 3
- [x] New tests: `attributes` (9), `llm_outputs` (9), `unicode` (7), `no_panic` (5 proptest properties + 2 stress tests)
- [x] Full suite passes: 83 unit + 55 integration + 10 doctests (4 API + 6 README)
- [x] `cargo fmt` applied

### Phase 7: Performance and release
- [x] Criterion benchmarks (`benches/extract.rs`) with matching Python baseline (`benches/python_baseline.py`)
- [x] Python baseline and Rust benchmarks measured (see table below)
- [x] Performance fixes: shared `Arc<Regex>` cache, early exit for first-match lookups, no copies when nothing changes
- [ ] Decide on a hand-written scanner (optional; Rust is already faster in every scenario)
- [x] Full README with API reference; README Rust examples run as doctests
- [x] Packaging metadata (`documentation`, `exclude`) and tag-triggered publish workflow (`.github/workflows/publish.yml`)
- [x] Prepared for the standalone repository [visitishan/regex-xml-rust](https://github.com/visitishan/regex-xml-rust): this `rust/` folder is the repository root, workflows live in `.github/workflows/`, `repository` URL updated, Python baseline uses `regexml` from PyPI
- [x] README: badges, LLM and `TagMatch` examples, performance comparison table, limitations, MSRV
- [x] Pushed this folder to `visitishan/regex-xml-rust` as an SSH-signed commit (`c25619d`, GitHub shows Verified); CI (fmt, clippy, test, MSRV) is green
- [x] MSRV CI job passes on GitHub (`cargo build --lib` on Rust 1.85)
- [x] Add the `CARGO_REGISTRY_TOKEN` secret to the GitHub repository (scoped token, `regex-xml` only)
- [x] `cargo publish --dry-run` (27 files, 40.9 KiB compressed; package builds cleanly)
- [x] CI job that builds the library on Rust 1.85 (MSRV check)
- [x] Re-check `regex-xml` availability, publish to crates.io: signed tag `v0.1.0` pushed, publish workflow green, crate live at https://crates.io/crates/regex-xml (v0.1.0, MIT, rust-version 1.85)

### Benchmarks

Same scenarios in both languages, same machine. `catalog_1k` is a 65.7 KB document with 1,000 `<item>` entries. Rust numbers are criterion medians in release mode (Rust 1.100.0, `x86_64-pc-windows-gnu`).

| Benchmark | Python 3.13.3 (`regexml` 0.1.0) | Rust (`regex-xml`) | Speedup |
|---|---|---|---|
| `small_path_user_name` | 11.59 us | 2.12 us | 5.5x |
| `llm_answer` | 14.79 us | 1.33 us | 11x |
| `catalog_1k_tagvalues_item` | 5.41 ms | 1.94 ms | 2.8x |
| `catalog_1k_last_summary` | 2.39 ms | 68.8 us | 35x |
| `catalog_1k_attribute_filter` | 3.91 ms | 1.53 ms | 2.6x |
| `truncated_catalog_check_tags` | 2.13 ms | 1.41 ms | 1.5x |

The scenarios that scan many tags (`tagvalues`, attribute filter, `check_tags`) gain the least, because each token goes through a capture-group regex search. A hand-written scanner would mainly help those.

### Local build notes (Windows)

This machine has no Visual Studio C++ Build Tools, so the MSVC toolchain cannot link. Local builds use the GNU toolchain:

```powershell
$env:CARGO_TARGET_DIR = "$env:USERPROFILE\.cargo-target\regex-xml"
cargo +stable-x86_64-pc-windows-gnu test
```

The GNU toolchain's bundled `dlltool` cannot build the import libraries that newer `windows-sys` (0.61) and `getrandom` (0.4) need (no assembler available). These come only from the dev-dependencies `criterion` and `proptest`. `Cargo.lock` pins `windows-sys` 0.59, `proptest` 1.6.0, and `tempfile` 3.14.0 to avoid them. The library's own dependencies (`regex`, `indexmap`) are not affected, and `Cargo.toml` is unchanged. With Visual Studio Build Tools installed, the default MSVC toolchain works and these pins can be dropped with `cargo update`.

## Activity Log

| Date | Activity | Status |
|---|---|---|
| 2026-11-26 | Wrote `SPECIFICATION.md` from analysis of the Python library. | Done |
| 2026-11-26 | Finalized decisions (crate name, owned `String`, `/` only paths, regex-first scanner, pure Rust, MIT). | Done |
| 2026-11-26 | Created Phase 1 project skeleton. | Done |
| 2026-11-26 | Implemented `utils` and `attributes` with unit tests (Phase 2). | Done |
| 2026-11-26 | Implemented `scanner` (cached token regex + depth counter) and `extractor` with unit tests (Phase 3). | Done |
| 2026-11-26 | Implemented `XmlText` chaining, `/` paths, and `RegexmlExt` (Phase 4). Output options and `match_attributes` apply only to the final path step (spec 2.3 #11). | Done |
| 2026-11-26 | Implemented inspector (Phase 5). `TagTree` is a flat arena and `tree()` is iterative so deep input cannot overflow the stack (spec 2.3 #12). | Done |
| 2026-11-26 | Wrote integration tests (Phase 6): 23 Python parity tests plus attributes, LLM outputs, Unicode, and proptest no-panic suites. | Done |
| 2026-11-26 | First toolchain install attempt failed (static.rust-lang.org refused on the original network). | Blocked |
| 2026-11-26 | Phase 7 prep: benchmarks, Python baseline, full README (doctested), packaging metadata, publish workflow. | Done |
| 2026-11-26 | Installed Rust 1.100.0 on a different network. MSVC linker missing, so switched local builds to the GNU toolchain and pinned three dev-dependency transitive crates in `Cargo.lock`. | Done |
| 2026-11-26 | First compile: everything built and all 148 tests passed on the first run. Applied `cargo fmt`; clippy clean with `-D warnings`. | Done |
| 2026-11-26 | Benchmarked. A cloned `Regex` per call was costing ~25 us (fresh search cache each time); switched the cache to `Arc<Regex>`, added early exit for first-match lookups and copy avoidance. Rust is now faster than Python in all 6 scenarios. | Done |
| 2026-11-26 | Raised MSRV from 1.74 to 1.85: `indexmap` 2.14 / `hashbrown` 0.17 declare `rust-version = 1.85`. | Done |
| 2026-11-26 | Released `regex-xml` 0.1.0: pushed signed tag `v0.1.0`, the Publish workflow succeeded, and the crate is live on crates.io and docs.rs. | Done |
| 2026-11-26 | Set up SSH commit signing, pushed the first commit `c25619d` to `visitishan/regex-xml-rust`. GitHub verifies the signature; the first CI run passed (check + MSRV 1.85). | Done |
| 2026-11-26 | Restructured for the new standalone repo `visitishan/regex-xml-rust` (workflows moved into this folder, repository URL, PyPI-based baseline script). Added the performance table and a verified Limitations section to the README. 150 tests pass (12 doctests). | Done |
