/*!
`llm-prefix-match`: gate LLM outputs based on expected prefix patterns.

When you need a model to start its response a certain way (e.g. JSON, a
keyword, or a specific token), this crate lets you check, assert, or strip
that prefix before passing the response downstream. This is useful for
accept/reject gating in agent loops, classifier-style prompts ("answer YES
or NO"), and structured-output guards.

# Quick start

```rust
use llm_prefix_match::{PrefixMatcher, MatchResult};

// Accept only responses that begin with YES or NO.
let m = PrefixMatcher::new().require_any(&["YES", "NO"]);

assert_eq!(m.check("YES, I agree"), MatchResult::Matched("YES".into()));
assert_eq!(m.check("Maybe"), MatchResult::NoMatch);
```

# Stripping a prefix

```rust
use llm_prefix_match::PrefixMatcher;

let m = PrefixMatcher::new().require("ANSWER:");
assert_eq!(m.strip("ANSWER: 42").as_deref(), Some("42"));
assert_eq!(m.strip("nope"), None);
```

# Case-insensitive and whitespace-tolerant matching

```rust
use llm_prefix_match::PrefixMatcher;

// Models often add leading whitespace or vary capitalization.
let m = PrefixMatcher::new()
    .require("ok")
    .case_insensitive()
    .trim();

assert!(m.is_valid("   OK, done"));
assert_eq!(m.strip("   OK, done").as_deref(), Some(", done"));
```
*/

#![forbid(unsafe_code)]
#![warn(missing_debug_implementations)]

/// Result of a prefix match check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchResult {
    /// The text started with this configured prefix (the value is the
    /// configured prefix that matched, not the slice of the input text).
    Matched(String),
    /// No configured prefix matched.
    NoMatch,
}

impl MatchResult {
    /// Returns `true` if a prefix matched.
    pub fn is_match(&self) -> bool {
        matches!(self, MatchResult::Matched(_))
    }

    /// Returns the configured prefix that matched, if any.
    pub fn matched_prefix(&self) -> Option<&str> {
        if let MatchResult::Matched(s) = self {
            Some(s)
        } else {
            None
        }
    }
}

/// How prefixes are compared against the input text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchMode {
    /// Bytes must match exactly. This is the default.
    #[default]
    CaseSensitive,
    /// Compare using Unicode-aware case folding.
    CaseInsensitive,
}

/// Checks whether LLM outputs start with any of a set of expected prefixes.
///
/// `PrefixMatcher` is built with a fluent (builder) API and is cheap to clone.
/// Construct it once and reuse it across many calls to [`check`](Self::check),
/// [`strip`](Self::strip), or [`is_valid`](Self::is_valid).
///
/// ```
/// use llm_prefix_match::PrefixMatcher;
///
/// let m = PrefixMatcher::new().require_any(&["YES", "NO"]).case_insensitive();
/// assert!(m.is_valid("yes please"));
/// ```
#[derive(Debug, Clone, Default)]
pub struct PrefixMatcher {
    prefixes: Vec<String>,
    mode: MatchMode,
    trim_before_check: bool,
}

impl PrefixMatcher {
    /// Create an empty matcher with no configured prefixes.
    ///
    /// A matcher with no prefixes never matches anything; see
    /// [`is_empty`](Self::is_empty).
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a single required prefix.
    ///
    /// Prefixes are checked in the order they were added; the first one that
    /// matches wins.
    pub fn require(mut self, prefix: impl Into<String>) -> Self {
        self.prefixes.push(prefix.into());
        self
    }

    /// Add several required prefixes at once.
    pub fn require_any(mut self, prefixes: &[&str]) -> Self {
        self.prefixes.extend(prefixes.iter().map(|s| s.to_string()));
        self
    }

    /// Compare prefixes using Unicode-aware case folding.
    pub fn case_insensitive(mut self) -> Self {
        self.mode = MatchMode::CaseInsensitive;
        self
    }

    /// Trim leading whitespace from the input before checking.
    ///
    /// This is handy because models frequently emit a leading space or
    /// newline before the intended token.
    pub fn trim(mut self) -> Self {
        self.trim_before_check = true;
        self
    }

    /// Number of configured prefixes.
    pub fn prefix_count(&self) -> usize {
        self.prefixes.len()
    }

    /// Returns `true` if no prefixes have been configured.
    ///
    /// An empty matcher never matches any input.
    pub fn is_empty(&self) -> bool {
        self.prefixes.is_empty()
    }

    /// Compute how many bytes of `candidate` are consumed by `prefix`, or
    /// `None` if `prefix` does not match the start of `candidate`.
    ///
    /// For case-sensitive matching this is simply `prefix.len()`, but for
    /// case-insensitive matching the number of consumed bytes may differ from
    /// `prefix.len()` because Unicode case folding is not length-preserving
    /// (for example the Kelvin sign `K`, U+212A, is 3 bytes but folds to the
    /// 1-byte `k`). Walking the characters in lock-step is what makes
    /// [`strip`](Self::strip) correct — and panic-free — for such inputs.
    fn matched_len(&self, candidate: &str, prefix: &str) -> Option<usize> {
        match self.mode {
            MatchMode::CaseSensitive => {
                if candidate.starts_with(prefix) {
                    Some(prefix.len())
                } else {
                    None
                }
            }
            MatchMode::CaseInsensitive => {
                // Compare the lowercased character streams in lock-step while
                // tracking how many *original* candidate bytes are consumed.
                let mut cand_chars = candidate.char_indices();
                let mut pref_lower = prefix.chars().flat_map(char::to_lowercase);
                let mut consumed = 0usize;

                'outer: loop {
                    // Pull the next expected lowercase char from the prefix.
                    let Some(expected) = pref_lower.next() else {
                        // Prefix exhausted: everything matched.
                        return Some(consumed);
                    };

                    // Pull the next candidate char and lowercase it.
                    let Some((idx, c)) = cand_chars.next() else {
                        // Candidate ran out before the prefix did.
                        return None;
                    };
                    let mut c_lower = c.to_lowercase();
                    let first = c_lower.next()?;
                    if first != expected {
                        return None;
                    }
                    // A single source char may lowercase to multiple chars
                    // (e.g. 'İ' -> "i\u{307}"); each must line up with the
                    // prefix's lowercased stream.
                    for extra in c_lower {
                        match pref_lower.next() {
                            Some(e) if e == extra => {}
                            _ => return None,
                        }
                    }
                    // This whole candidate char was consumed.
                    consumed = idx + c.len_utf8();
                    continue 'outer;
                }
            }
        }
    }

    /// Check if `text` starts with any configured prefix.
    ///
    /// Returns [`MatchResult::Matched`] with the first configured prefix that
    /// matches, or [`MatchResult::NoMatch`].
    ///
    /// ```
    /// use llm_prefix_match::{PrefixMatcher, MatchResult};
    /// let m = PrefixMatcher::new().require("YES");
    /// assert_eq!(m.check("YES!"), MatchResult::Matched("YES".into()));
    /// ```
    pub fn check(&self, text: &str) -> MatchResult {
        let candidate = self.candidate(text);
        for prefix in &self.prefixes {
            if self.matched_len(candidate, prefix).is_some() {
                return MatchResult::Matched(prefix.clone());
            }
        }
        MatchResult::NoMatch
    }

    /// Strip the matched prefix from `text` and return the remainder.
    ///
    /// Returns `None` if no configured prefix matches. Leading whitespace in
    /// the remainder is trimmed so the caller gets the payload directly.
    ///
    /// This is Unicode-correct and never panics, even when case-insensitive
    /// matching consumes a different number of bytes than the configured
    /// prefix occupies.
    ///
    /// ```
    /// use llm_prefix_match::PrefixMatcher;
    /// let m = PrefixMatcher::new().require("YES:");
    /// assert_eq!(m.strip("YES: ok").as_deref(), Some("ok"));
    /// ```
    pub fn strip(&self, text: &str) -> Option<String> {
        let candidate = self.candidate(text);
        for prefix in &self.prefixes {
            if let Some(len) = self.matched_len(candidate, prefix) {
                return Some(candidate[len..].trim_start().to_string());
            }
        }
        None
    }

    /// True if `text` matches any configured prefix.
    ///
    /// Convenience wrapper around [`check`](Self::check) for accept/reject
    /// gating.
    pub fn is_valid(&self, text: &str) -> bool {
        self.check(text).is_match()
    }

    /// Apply the configured trimming policy to the raw input.
    fn candidate<'a>(&self, text: &'a str) -> &'a str {
        if self.trim_before_check {
            text.trim_start()
        } else {
            text
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_prefix_match() {
        let m = PrefixMatcher::new().require("YES");
        assert_eq!(m.check("YES I agree"), MatchResult::Matched("YES".into()));
    }

    #[test]
    fn single_prefix_no_match() {
        let m = PrefixMatcher::new().require("YES");
        assert_eq!(m.check("NO"), MatchResult::NoMatch);
    }

    #[test]
    fn multiple_prefixes_first_match_wins() {
        let m = PrefixMatcher::new().require("YES").require("NO");
        assert_eq!(m.check("YES: sure"), MatchResult::Matched("YES".into()));
    }

    #[test]
    fn require_any() {
        let m = PrefixMatcher::new().require_any(&["YES", "NO", "MAYBE"]);
        assert!(m.check("MAYBE later").is_match());
    }

    #[test]
    fn case_insensitive_match() {
        let m = PrefixMatcher::new().require("yes").case_insensitive();
        assert!(m.check("YES I agree").is_match());
    }

    #[test]
    fn case_sensitive_no_match() {
        let m = PrefixMatcher::new().require("yes");
        assert!(!m.check("YES").is_match());
    }

    #[test]
    fn trim_leading_whitespace() {
        let m = PrefixMatcher::new().require("OK").trim();
        assert!(m.check("   OK great").is_match());
    }

    #[test]
    fn strip_prefix_returns_remainder() {
        let m = PrefixMatcher::new().require("YES:");
        let rest = m.strip("YES: I agree");
        assert_eq!(rest.as_deref(), Some("I agree"));
    }

    #[test]
    fn strip_no_match_returns_none() {
        let m = PrefixMatcher::new().require("YES");
        assert!(m.strip("NO").is_none());
    }

    #[test]
    fn is_valid() {
        let m = PrefixMatcher::new().require("OK");
        assert!(m.is_valid("OK then"));
        assert!(!m.is_valid("bad"));
    }

    #[test]
    fn prefix_count() {
        let m = PrefixMatcher::new().require("A").require("B").require("C");
        assert_eq!(m.prefix_count(), 3);
    }

    #[test]
    fn empty_prefix_always_matches() {
        let m = PrefixMatcher::new().require("");
        assert!(m.check("anything").is_match());
    }

    #[test]
    fn matched_prefix_accessor() {
        let m = PrefixMatcher::new().require("YES");
        let res = m.check("YES!");
        assert_eq!(res.matched_prefix(), Some("YES"));
    }

    // --- Additional coverage and regression tests ---

    #[test]
    fn new_matcher_is_empty_and_never_matches() {
        let m = PrefixMatcher::new();
        assert!(m.is_empty());
        assert_eq!(m.prefix_count(), 0);
        assert_eq!(m.check("anything"), MatchResult::NoMatch);
        assert!(!m.is_valid("anything"));
        assert!(m.strip("anything").is_none());
    }

    #[test]
    fn require_after_prefixes_is_not_empty() {
        let m = PrefixMatcher::new().require("X");
        assert!(!m.is_empty());
    }

    #[test]
    fn no_match_on_empty_input() {
        let m = PrefixMatcher::new().require("YES");
        assert_eq!(m.check(""), MatchResult::NoMatch);
        assert!(m.strip("").is_none());
    }

    #[test]
    fn empty_input_with_empty_prefix_matches() {
        let m = PrefixMatcher::new().require("");
        assert!(m.check("").is_match());
        assert_eq!(m.strip("").as_deref(), Some(""));
    }

    #[test]
    fn strip_trims_remainder_leading_whitespace() {
        let m = PrefixMatcher::new().require("ANSWER:");
        assert_eq!(m.strip("ANSWER:    42").as_deref(), Some("42"));
    }

    #[test]
    fn strip_preserves_trailing_content_exactly() {
        let m = PrefixMatcher::new().require("> ");
        assert_eq!(m.strip("> hello world ").as_deref(), Some("hello world "));
    }

    #[test]
    fn case_insensitive_strip_returns_correct_remainder() {
        let m = PrefixMatcher::new().require("yes:").case_insensitive();
        assert_eq!(m.strip("YES: done").as_deref(), Some("done"));
    }

    #[test]
    fn trim_and_strip_combined() {
        let m = PrefixMatcher::new().require("OK").trim();
        assert_eq!(m.strip("   OK then").as_deref(), Some("then"));
    }

    #[test]
    fn longer_prefix_than_input_does_not_match() {
        let m = PrefixMatcher::new().require("HELLO");
        assert!(!m.check("HEL").is_match());
        assert!(m.strip("HEL").is_none());
    }

    #[test]
    fn first_configured_prefix_wins_even_if_shorter() {
        let m = PrefixMatcher::new().require("YE").require("YES");
        assert_eq!(m.check("YES"), MatchResult::Matched("YE".into()));
    }

    // Regression: in case-insensitive mode, Unicode case folding is not
    // length-preserving. The Kelvin sign 'K' (U+212A, 3 bytes) lowercases to
    // 'k' (1 byte). The previous implementation sliced the candidate by
    // `prefix.len()`, which produced a wrong remainder here and could panic
    // when the byte offset landed inside a multi-byte char.

    #[test]
    fn case_insensitive_unicode_strip_wrong_remainder_regression() {
        // Candidate starts with the Kelvin sign then "elvin and more".
        let candidate = "\u{212A}elvin and more";
        let m = PrefixMatcher::new().require("kelvin").case_insensitive();
        assert!(m.is_valid(candidate));
        assert_eq!(m.strip(candidate).as_deref(), Some("and more"));
    }

    #[test]
    fn case_insensitive_unicode_strip_does_not_panic_regression() {
        // Two Kelvin signs (3 bytes each) match the prefix "kk"; the naive
        // `&candidate[prefix.len()..]` would slice at byte 2, inside the first
        // multi-byte char, and panic.
        let candidate = "\u{212A}\u{212A}x rest";
        let m = PrefixMatcher::new().require("kk").case_insensitive();
        assert!(m.is_valid(candidate));
        assert_eq!(m.strip(candidate).as_deref(), Some("x rest"));
    }

    #[test]
    fn case_insensitive_one_to_many_fold() {
        // 'İ' (U+0130) lowercases to "i\u{307}" (two chars). A lowercase
        // prefix written with those two code points should match.
        let candidate = "\u{0130}stanbul";
        let m = PrefixMatcher::new()
            .require("i\u{307}stanbul")
            .case_insensitive();
        assert!(m.is_valid(candidate));
    }

    #[test]
    fn case_sensitive_unicode_strip_is_correct() {
        let m = PrefixMatcher::new().require("café:");
        assert_eq!(m.strip("café: latte").as_deref(), Some("latte"));
    }

    #[test]
    fn match_result_no_match_accessors() {
        let r = MatchResult::NoMatch;
        assert!(!r.is_match());
        assert_eq!(r.matched_prefix(), None);
    }

    #[test]
    fn default_mode_is_case_sensitive() {
        assert_eq!(MatchMode::default(), MatchMode::CaseSensitive);
    }
}
