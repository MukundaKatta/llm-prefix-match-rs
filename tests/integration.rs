//! Integration tests exercising the public API the way a downstream crate
//! would use it (gating LLM-style outputs).

use llm_prefix_match::{MatchMode, MatchResult, PrefixMatcher};

#[test]
fn yes_no_gate_accepts_and_rejects() {
    let gate = PrefixMatcher::new()
        .require_any(&["YES", "NO"])
        .case_insensitive()
        .trim();

    assert!(gate.is_valid("  yes, definitely"));
    assert!(gate.is_valid("NO."));
    assert!(!gate.is_valid("I'm not sure"));
}

#[test]
fn structured_answer_extraction() {
    let gate = PrefixMatcher::new().require("ANSWER:").trim();

    let out = "  ANSWER:    The capital is Paris.";
    assert_eq!(gate.check(out).matched_prefix(), Some("ANSWER:"));
    assert_eq!(gate.strip(out).as_deref(), Some("The capital is Paris."));
}

#[test]
fn first_matching_label_is_reported() {
    let gate = PrefixMatcher::new().require_any(&["ACCEPT", "REJECT", "REVISE"]);
    assert_eq!(
        gate.check("REVISE the second paragraph"),
        MatchResult::Matched("REVISE".into())
    );
}

#[test]
fn unicode_case_insensitive_strip_is_safe() {
    // The Kelvin sign (U+212A) folds to a shorter byte sequence; stripping
    // must not panic and must return the correct remainder.
    let gate = PrefixMatcher::new().require("kelvin").case_insensitive();
    let input = "\u{212A}elvin scale starts at absolute zero";
    assert!(gate.is_valid(input));
    assert_eq!(
        gate.strip(input).as_deref(),
        Some("scale starts at absolute zero")
    );
}

#[test]
fn empty_matcher_rejects_everything() {
    let gate = PrefixMatcher::new();
    assert!(gate.is_empty());
    assert!(!gate.is_valid("anything at all"));
    assert!(gate.strip("anything at all").is_none());
}

#[test]
fn matcher_is_reusable_and_cloneable() {
    let gate = PrefixMatcher::new().require("OK");
    let clone = gate.clone();
    assert!(gate.is_valid("OK one"));
    assert!(clone.is_valid("OK two"));
}

#[test]
fn match_mode_default_is_case_sensitive() {
    assert_eq!(MatchMode::default(), MatchMode::CaseSensitive);
    let gate = PrefixMatcher::new().require("ok");
    assert!(!gate.is_valid("OK")); // case-sensitive by default
}
