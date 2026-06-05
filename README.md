# llm-prefix-match

A small, dependency-free Rust crate for gating LLM outputs based on expected
prefix patterns.

When you need a model to start its response a certain way — a keyword like
`YES`/`NO`, a leading token, or a structured marker — `llm-prefix-match` lets
you **check**, **validate**, or **strip** that prefix before passing the
response downstream. This is useful for accept/reject gating in agent pipelines,
guardrails, and deterministic routing on model output.

## Features

- Match against one or many expected prefixes (first match wins).
- Case-sensitive (default) or case-insensitive matching.
- Optional trimming of leading whitespace before checking.
- Strip the matched prefix and return the remainder.
- Zero runtime dependencies.

## Installation

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
llm-prefix-match = "0.1"
```

## Usage

```rust
use llm_prefix_match::{PrefixMatcher, MatchResult};

// Accept only responses beginning with YES or NO.
let matcher = PrefixMatcher::new().require_any(&["YES", "NO"]);

assert_eq!(matcher.check("YES, I agree"), MatchResult::Matched("YES".into()));
assert_eq!(matcher.check("Maybe"), MatchResult::NoMatch);
```

### Case-insensitive matching and whitespace trimming

```rust
use llm_prefix_match::PrefixMatcher;

let matcher = PrefixMatcher::new()
    .require("ok")
    .case_insensitive()
    .trim();

assert!(matcher.is_valid("   OK, proceeding"));
```

### Stripping the matched prefix

```rust
use llm_prefix_match::PrefixMatcher;

let matcher = PrefixMatcher::new().require("YES:");
let remainder = matcher.strip("YES: I agree");

assert_eq!(remainder.as_deref(), Some("I agree"));
```

## API overview

`PrefixMatcher` is built with a fluent, chainable API:

| Method | Description |
| --- | --- |
| `new()` | Create an empty matcher. |
| `require(prefix)` | Add a single expected prefix. |
| `require_any(&[..])` | Add multiple expected prefixes. |
| `case_insensitive()` | Match ignoring case. |
| `trim()` | Trim leading whitespace before matching. |
| `check(text)` | Return a `MatchResult` (first matching prefix wins). |
| `is_valid(text)` | `true` if any prefix matches. |
| `strip(text)` | Return the remainder after the matched prefix, or `None`. |
| `prefix_count()` | Number of configured prefixes. |

`MatchResult` is either `Matched(String)` or `NoMatch`, with helpers
`is_match()` and `matched_prefix()`.

## Building and testing

```bash
cargo build
cargo test
```

## Tech stack

- Language: Rust (edition 2021)
- Dependencies: none

## License

Licensed under the [MIT License](LICENSE).
