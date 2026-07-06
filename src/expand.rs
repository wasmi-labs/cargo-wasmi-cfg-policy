//! Runs the nightly macro expander for each cfg regime.
//!
//! Each regime is expanded with
//! `cargo +nightly rustc <forwarded flags> -- -Zunpretty=expanded`, which prints
//! the fully macro-expanded source of the *target crate* (not its dependencies)
//! to stdout. The three regimes differ **only** by the `--cfg` injected through
//! `RUSTFLAGS`, so the profile — and therefore `debug_assertions`,
//! `overflow-checks`, and every other real-code-affecting knob — is held fixed.

use crate::cli::Args;
use anyhow::{Context, Result, bail};
use std::{path::Path, process::Command};

/// A single expansion regime.
///
/// [`Regime::Baseline`] injects no cfg; [`Regime::Cfg`] injects exactly one
/// `--cfg <name>`. The policy is checked by comparing every [`Regime::Cfg`]
/// against the baseline.
#[derive(Debug, Clone)]
pub enum Regime {
    /// No opt-level cfg set.
    Baseline,
    /// Exactly one opt-level cfg set (e.g. `wasmi_opt_speed`).
    Cfg(String),
}

impl Regime {
    /// Human-readable name used in diagnostics.
    pub fn name(&self) -> &str {
        match self {
            Regime::Baseline => "baseline",
            Regime::Cfg(cfg) => cfg,
        }
    }

    /// The `RUSTFLAGS` value for this regime.
    ///
    /// Baseline uses an explicit empty string so that it overrides any
    /// `.cargo/config.toml` rustflags identically to the cfg regimes — the only
    /// difference between runs is the single `--cfg`.
    fn rustflags(&self) -> String {
        match self {
            Regime::Baseline => String::new(),
            Regime::Cfg(cfg) => format!("--cfg {cfg}"),
        }
    }
}

/// Expands the target crate for `regime`, returning its expanded source.
///
/// `target_dir` is the shared `CARGO_TARGET_DIR` used by every regime; changing
/// `RUSTFLAGS` between runs invalidates the target crate's fingerprint and
/// rebuilds it (dependencies stay cached).
///
/// Fails with a tool error (exit code 2) if the command cannot be spawned or the
/// expansion does not compile — e.g. nightly is missing.
pub fn expand(args: &Args, regime: &Regime, target_dir: &Path) -> Result<String> {
    let forwarded = args.forwarded_cargo_args();
    let rustflags = regime.rustflags();
    let toolchain_arg = format!("+{}", args.toolchain);

    let mut command = Command::new("cargo");
    command
        .arg(&toolchain_arg)
        .arg("rustc")
        .args(&forwarded)
        .arg("--")
        .arg("-Zunpretty=expanded")
        .env("RUSTFLAGS", &rustflags)
        .env("CARGO_TARGET_DIR", target_dir);

    if args.verbose {
        eprintln!(
            "[{regime}] RUSTFLAGS=\"{rustflags}\" cargo {toolchain_arg} rustc {forwarded} -- -Zunpretty=expanded",
            regime = regime.name(),
            forwarded = forwarded.join(" "),
        );
    }

    let output = command.output().with_context(|| {
        format!(
            "failed to run `cargo {toolchain_arg} rustc` for the `{}` regime \
             (is the `{}` toolchain installed? `rustup toolchain install {}`)",
            regime.name(),
            args.toolchain,
            args.toolchain,
        )
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "macro expansion failed for the `{}` regime (exit status {}):\n{}",
            regime.name(),
            output.status,
            stderr.trim_end(),
        );
    }

    String::from_utf8(output.stdout).context("macro-expanded output was not valid UTF-8")
}
