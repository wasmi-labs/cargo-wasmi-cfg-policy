//! `cargo-wasmi-cfg-policy` — verify that wasmi's opt-level dependent cfgs only
//! steer optimizer hints and never change compiled code.
//!
//! The library exposes the pieces of the algorithm (`expand`, `normalize`,
//! `compare`, `cli`) so they can be driven directly from integration tests (e.g.
//! the determinism self-check); the binary in `main.rs` is a thin wrapper that
//! maps [`Outcome`]/errors to process exit codes.
//!
//! Exit-code contract:
//!
//! - `0` — policy holds (all normalized expansions equal).
//! - `1` — policy violation (a cfg changed something other than a hint).
//! - `2` — tool/operational error (bad args, expansion failed, nightly missing).

pub mod cli;
pub mod compare;
pub mod expand;
pub mod normalize;

use crate::{
    cli::{Args, Policy},
    expand::Regime,
};
use anyhow::Result;
use std::{
    fs,
    path::{Path, PathBuf},
    process,
};

/// The result of a policy check, kept distinct from operational errors so the
/// caller can map it to exit code `1` (violation) vs `2` (error).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every cfg regime matched the baseline once hints were stripped.
    Compliant,
    /// At least one cfg regime changed something other than a hint.
    Violation,
}

/// Runs the policy check for `args`, allocating a shared temporary target dir.
pub fn run(args: Args) -> Result<Outcome> {
    let policy = args.policy();
    // One shared target dir for all regimes (removed on drop). Switching
    // RUSTFLAGS between regimes invalidates the target crate's fingerprint and
    // rebuilds just that crate; dependencies stay cached.
    let target_dir = TempTargetDir::new()?;
    check(&args, &policy, target_dir.path())
}

/// Expands the baseline and every cfg regime, comparing each against baseline.
///
/// Prints a unified diff for each diverging regime and a summary line. `stdout`
/// carries the machine-relevant output (diffs); `stderr` carries guidance.
pub fn check(args: &Args, policy: &Policy, target_dir: &Path) -> Result<Outcome> {
    let baseline_expanded = expand::expand(args, &Regime::Baseline, target_dir)?;
    let baseline = compare::canonicalize(&baseline_expanded, policy)?;

    let mut outcome = Outcome::Compliant;
    for cfg in &policy.cfg_names {
        let regime = Regime::Cfg(cfg.clone());
        let expanded = expand::expand(args, &regime, target_dir)?;
        let canonical = compare::canonicalize(&expanded, policy)?;

        if canonical == baseline {
            if args.verbose {
                println!("ok: `{}` matches baseline", regime.name());
            }
        } else {
            outcome = Outcome::Violation;
            let diff = compare::unified_diff(&baseline, &canonical, regime.name());
            println!(
                "violation: enabling `{}` changed the expanded code beyond \
                 optimizer hints:\n\n{}",
                regime.name(),
                diff,
            );
        }
    }

    match outcome {
        Outcome::Compliant => {
            println!(
                "cfg policy holds: {} only steer optimizer hints ({}).",
                policy.cfg_names.join(", "),
                policy.hint_attrs.join(", "),
            );
        }
        Outcome::Violation => {
            eprintln!(
                "\nThese cfgs must only add or remove optimizer-hint attributes \
                 ({}) and never change compiled code.\nThe diff above is over \
                 *expanded* code; wasmi's source-level test at \
                 crates/wasmi/tests/cfg_policy/ usually pinpoints the source line.",
                policy.hint_attrs.join(", "),
            );
        }
    }

    Ok(outcome)
}

/// A shared `CARGO_TARGET_DIR` that is removed when dropped.
pub struct TempTargetDir {
    path: PathBuf,
}

impl TempTargetDir {
    /// Creates a fresh, uniquely named target directory under the system temp dir.
    pub fn new() -> Result<Self> {
        let unique = format!(
            "cargo-wasmi-cfg-policy-{}-{}",
            process::id(),
            // A monotonic-ish suffix so concurrent instances don't collide.
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        let path = std::env::temp_dir().join(unique);
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    /// The path to the target directory.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempTargetDir {
    fn drop(&mut self) {
        // Best-effort cleanup; a leftover temp dir is not worth failing over.
        let _ = fs::remove_dir_all(&self.path);
    }
}
