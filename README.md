# llm-prefix-match

[![CI](https://github.com/MukundaKatta/llm-prefix-match-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/MukundaKatta/llm-prefix-match-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A tiny, dependency-free Rust crate for gating LLM outputs based on expected
**prefix** patterns.

When you ask a model to start its response a certain way — `YES`/`NO`, an
`ANSWER:` label, a specific token, or the opening of a JSON object — you often
want to verify that contract before passing the response downstream. This crate
lets you **check**, **gate**, or **strip** that prefix with a small fluent API.

- Zero dependencies.
- Case-sensitive or Unicode-aware case-insensitive matching.
- Optional leading-whitespace trimming (models love to emit a stray newline).
- Unicode-correct `strip` that never panics, even when case folding changes the
  byte length of the matched text.

## Installation

Add it to your `Cargo.toml`:

```toml
[dependencies]
llm-prefix-match = "0.1"
```

Or with cargo:

```sh
cargo add llm-prefix-match
```

## Usage

### Accept/reject gating

```rust
use llm_prefix_match::{PrefixMatcher, MatchResult};

let gate = PrefixMatcher::new().require_any(&["YES", "NO"]);

assert_eq!(gate.check("YES, I agree"), MatchResult::Matched("YES".into()));
assert_eq!(gate.check("Maybe"), MatchResult::NoMatch);

// Convenience boolean:
assert!(gate.is_valid("NO."));
```

### Stripping a label off the payload

```rust
use llm_prefix_match::PrefixMatcher;

let gate = PrefixMatcher::new().require("ANSWER:").trim();

// Leading whitespace on the input and after the label is handled for you.
assert_eq!(
    gate.strip("  ANSWER:   The capital is Paris.").as_deref(),
    Some("The capital is Paris."),
);
assert_eq!(gate.strip("not a labelled answer"), None);
```

### Case-insensitive and whitespace-tolerant matching

```rust
use llm_prefix_match::PrefixMatcher;

let gate = PrefixMatcher::new()
    .require_any(&["yes", "no"])
    .case_insensitive()
    .trim();

assert!(gate.is_valid("   YES, done"));
assert!(gate.is_valid("No thanks"));
```

## API overview

### `PrefixMatcher`

Built with a fluent builder API; cheap to clone and reuse across many calls.

| Method | Description |
| --- | --- |
| `PrefixMatcher::new()` | Create an empty matcher (matches nothing). |
| `.require(prefix)` | Add a single required prefix. |
| `.require_any(&[..])` | Add several prefixes at once. |
| `.case_insensitive()` | Compare using Unicode-aware case folding. |
| `.trim()` | Trim leading whitespace from the input before checking. |
| `.check(text) -> MatchResult` | Return the first configured prefix that matches. |
| `.is_valid(text) -> bool` | `true` if any prefix matches. |
| `.strip(text) -> Option<String>` | Remainder after the matched prefix, trimmed. |
| `.prefix_count() -> usize` | Number of configured prefixes. |
| `.is_empty() -> bool` | `true` if no prefixes are configured. |

Prefixes are checked in the order they were added; the **first** one that
matches wins (even if a later, longer prefix would also match).

### `MatchResult`

```rust
pub enum MatchResult {
    Matched(String), // the configured prefix that matched
    NoMatch,
}
```

Helpers: `is_match() -> bool` and `matched_prefix() -> Option<&str>`.

### `MatchMode`

`CaseSensitive` (the default) or `CaseInsensitive`.

## Notes on correctness

Case-insensitive matching uses Unicode case folding, which is **not**
length-preserving. For example the Kelvin sign `K` (U+212A) is three bytes but
folds to the one-byte `k`. `strip` accounts for this by walking the input and
the prefix in lock-step, so it always returns the correct remainder and never
panics on a byte index that lands inside a multi-byte character.

## Development

```sh
cargo build
cargo test            # unit + integration + doc tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## License

MIT
