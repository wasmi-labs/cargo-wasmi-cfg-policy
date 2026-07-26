//! Canonicalizes expanded sources and renders a diff on mismatch.
//!
//! Two normalized `syn::File`s are equal iff their `prettyplease` renderings are
//! byte-identical: `prettyplease` is deterministic, so structurally equal ASTs
//! produce identical strings. Comparing the strings (rather than the ASTs) also
//! gives us a ready-made input for a human-readable unified diff.

use crate::{cli::Policy, normalize};
use anyhow::{Context, Result};
use similar::TextDiff;

/// Parses `expanded`, strips the permitted hint attributes, and re-renders it to
/// a canonical string.
///
/// Fails with a tool error if the expanded output does not parse as valid Rust
/// (it should always parse, since it is fully macro-expanded).
///
/// # Note
///
/// `syn` parks compiler-internal syntax such as `builtin # offset_of(T, f)` (the expansion of
/// `offset_of!`) or `become` in `Expr::Verbatim`. Printing those requires `prettyplease`'s
/// `verbatim` feature; without it `unparse` panics.
pub fn canonicalize(expanded: &str, policy: &Policy) -> Result<String> {
    let mut file = syn::parse_file(expanded)
        .context("failed to parse macro-expanded output as Rust (this is a tool bug)")?;
    normalize::normalize(&mut file, policy);
    Ok(prettyplease::unparse(&file))
}

/// Renders a unified diff between the `baseline` and `regime` canonical forms.
///
/// The header labels the two sides so the reader can see which cfg regime
/// introduced the change.
pub fn unified_diff(baseline: &str, regime_source: &str, regime_name: &str) -> String {
    TextDiff::from_lines(baseline, regime_source)
        .unified_diff()
        .context_radius(3)
        .header("baseline", regime_name)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_policy() -> Policy {
        Policy {
            cfg_names: vec!["wasmi_opt_size".into(), "wasmi_opt_speed".into()],
            hint_attrs: vec!["inline".into(), "cold".into()],
        }
    }

    #[test]
    fn canonical_forms_match_when_only_hints_differ() {
        let policy = default_policy();
        let baseline = canonicalize("fn a() {}", &policy).unwrap();
        let with_hint = canonicalize("#[inline(always)]\nfn a() {}", &policy).unwrap();
        assert_eq!(baseline, with_hint);
    }

    #[test]
    fn canonical_forms_differ_on_behavior_change() {
        let policy = default_policy();
        let baseline = canonicalize("fn a() {}", &policy).unwrap();
        let with_attr = canonicalize("#[track_caller]\nfn a() {}", &policy).unwrap();
        assert_ne!(baseline, with_attr);
        let diff = unified_diff(&baseline, &with_attr, "wasmi_opt_speed");
        assert!(diff.contains("track_caller"));
    }
}
