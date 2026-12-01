//! Canonicalizes expanded sources and renders a diff on mismatch.
//!
//! Two normalized `syn::File`s are equal iff their `prettyplease` renderings are
//! byte-identical: `prettyplease` is deterministic, so structurally equal ASTs
//! produce identical strings. Comparing the strings (rather than the ASTs) also
//! gives us a ready-made input for a human-readable unified diff.

use crate::{cli::Policy, normalize};
use anyhow::{Context, Result};
use proc_macro2::{Group, Ident, Punct, Spacing, TokenStream, TokenTree};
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
///
/// Newer nightlies print `builtin # offset_of(T, f)` as `k#offset_of(T, f)` instead, which
/// `syn` cannot parse. See `respell_keyword_prefix`.
pub fn canonicalize(expanded: &str, policy: &Policy) -> Result<String> {
    let tokens: TokenStream = expanded
        .parse()
        .map_err(|error| anyhow::anyhow!("{error}"))
        .context("failed to tokenize macro-expanded output (this is a tool bug)")?;
    let mut file = syn::parse2::<syn::File>(respell_keyword_prefix(tokens))
        .context("failed to parse macro-expanded output as Rust (this is a tool bug)")?;
    normalize::normalize(&mut file, policy);
    Ok(prettyplease::unparse(&file))
}

/// Rewrites every `k#name` in `tokens` to `builtin # name`, recursing into groups.
///
/// Newer nightlies print compiler-internal keywords with the `k#` prefix, e.g. `offset_of!`
/// expands to `k#offset_of(T, f)`. `syn` rejects that but parses the older `builtin # name`
/// spelling into `Expr::Verbatim`.
///
/// # Note
///
/// The rewrite is applied identically to every regime, so it can never introduce or hide a
/// difference between them. Within `macro_rules!` bodies `syn` keeps tokens opaque, so a
/// coincidental `k # name` there is harmless.
///
/// # TODO
///
/// Remove this workaround (and the direct `proc-macro2` dependency) once a released `syn`
/// parses `k#` itself:
///
/// - `k#` was introduced by <https://github.com/rust-lang/rust/pull/162232>.
/// - `syn` support is pending in <https://github.com/dtolnay/syn/pull/2092>.
fn respell_keyword_prefix(tokens: TokenStream) -> TokenStream {
    let mut output = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Ident(ident) if ident == "k" => {
                let is_prefix = matches!(tokens.peek(), Some(TokenTree::Punct(punct)) if punct.as_char() == '#');
                if !is_prefix {
                    output.push(TokenTree::Ident(ident));
                    continue;
                }
                let hash = tokens.next().expect("peeked `#` token");
                if !matches!(tokens.peek(), Some(TokenTree::Ident(_))) {
                    output.extend([TokenTree::Ident(ident), hash]);
                    continue;
                }
                output.push(TokenTree::Ident(Ident::new("builtin", ident.span())));
                output.push(TokenTree::Punct(Punct::new('#', Spacing::Alone)));
            }
            TokenTree::Group(group) => {
                let mut respelled =
                    Group::new(group.delimiter(), respell_keyword_prefix(group.stream()));
                respelled.set_span(group.span());
                output.push(TokenTree::Group(respelled));
            }
            token => output.push(token),
        }
    }
    output.into_iter().collect()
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
    fn keyword_prefix_matches_builtin_spelling() {
        let policy = default_policy();
        let builtin = canonicalize("const X: usize = builtin # offset_of(A, b);", &policy).unwrap();
        let prefixed =
            canonicalize("const X: usize = const { k#offset_of(A, b) };", &policy).unwrap();
        assert!(prefixed.contains("builtin # offset_of(A, b)"), "{prefixed}");
        assert!(builtin.contains("builtin # offset_of(A, b)"), "{builtin}");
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
