//! Command-line interface for `cargo wasmi-cfg-policy`.
//!
//! The binary is named `cargo-wasmi-cfg-policy` so Cargo exposes it as the
//! subcommand `cargo wasmi-cfg-policy`. When invoked that way Cargo passes the
//! subcommand name (`wasmi-cfg-policy`) as the first argument, which the
//! [`CargoCli`] enum consumes.

use clap::{Args as ClapArgs, Parser};
use std::path::PathBuf;

/// The default opt-level dependent cfg names emitted by wasmi's `build.rs`.
pub const DEFAULT_CFG_NAMES: &[&str] = &["wasmi_opt_size", "wasmi_opt_speed"];

/// The default optimizer-hint attribute paths the cfgs are permitted to toggle.
///
/// Matching is by attribute *path* ident, so `inline` also covers
/// `inline(always)` and `inline(never)`.
pub const DEFAULT_HINT_ATTRS: &[&str] = &["inline", "cold"];

/// Entry point parsed from `argv`.
///
/// Cargo invokes external subcommands as `cargo-<name> <name> <args...>`, so
/// the first positional argument is always the subcommand name and is consumed
/// by this enum.
#[derive(Debug, Parser)]
#[command(bin_name = "cargo")]
pub enum CargoCli {
    /// Verify that opt-level dependent cfgs only steer optimizer hints.
    WasmiCfgPolicy(Args),
}

impl CargoCli {
    /// Returns the [`Args`] regardless of how the binary was invoked.
    pub fn into_args(self) -> Args {
        match self {
            CargoCli::WasmiCfgPolicy(args) => args,
        }
    }
}

/// Arguments for the `wasmi-cfg-policy` subcommand.
#[derive(Debug, ClapArgs)]
#[command(
    author,
    version,
    about = "Verify that wasmi's opt-level dependent cfgs (wasmi_opt_size / \
             wasmi_opt_speed) only add or remove optimizer-hint attributes \
             (#[inline*], #[cold]) and never change compiled code.",
    long_about = "Macro-expands the target crate three times at a fixed profile \
                  (opt-level 0), toggling only `--cfg wasmi_opt_speed` / \
                  `--cfg wasmi_opt_size` via RUSTFLAGS, strips all permitted hint \
                  attributes, and asserts the normalized expansions are identical.\n\n\
                  Requires a nightly toolchain (uses `-Zunpretty=expanded`).\n\n\
                  Note: the diff on violation is over *expanded* code, so mapping \
                  it back to a source line is manual. wasmi's fast source-level \
                  test at crates/wasmi/tests/cfg_policy/ usually pinpoints it."
)]
pub struct Args {
    /// Package to check (forwarded to `cargo rustc -p`).
    #[arg(short = 'p', long = "package", value_name = "SPEC")]
    pub package: Option<String>,

    /// Do not activate the `default` feature.
    #[arg(long)]
    pub no_default_features: bool,

    /// Activate all available features.
    #[arg(long)]
    pub all_features: bool,

    /// Space or comma separated list of features to activate.
    #[arg(long, value_name = "FEATURES", value_delimiter = ',', num_args = 1..)]
    pub features: Vec<String>,

    /// Path to the `Cargo.toml` of the workspace/package to check.
    #[arg(long, value_name = "PATH")]
    pub manifest_path: Option<PathBuf>,

    /// Target triple to check for.
    #[arg(long, value_name = "TRIPLE")]
    pub target: Option<String>,

    /// Check the library target (the default and currently only supported target).
    #[arg(long, default_value_t = true)]
    pub lib: bool,

    /// Toolchain used for expansion; must support `-Zunpretty=expanded`.
    ///
    /// Defaults to the rolling `nightly`. Pin a dated nightly here (e.g.
    /// `nightly-2026-06-27`) for reproducible CI runs.
    #[arg(long, value_name = "NAME", default_value = "nightly")]
    pub toolchain: String,

    /// Echo the underlying cargo commands and print the full diff on violation.
    #[arg(short, long)]
    pub verbose: bool,

    /// Override the cfg names to check (defaults to wasmi's values).
    #[arg(long = "cfg-name", value_name = "NAME")]
    pub cfg_names: Vec<String>,

    /// Override the allowed hint attribute paths (defaults to `inline`, `cold`).
    #[arg(long = "hint-attr", value_name = "PATH")]
    pub hint_attrs: Vec<String>,
}

impl Args {
    /// Resolves the [`Policy`] from the CLI overrides, falling back to defaults.
    pub fn policy(&self) -> Policy {
        let cfg_names = if self.cfg_names.is_empty() {
            DEFAULT_CFG_NAMES.iter().map(|s| s.to_string()).collect()
        } else {
            self.cfg_names.clone()
        };
        let hint_attrs = if self.hint_attrs.is_empty() {
            DEFAULT_HINT_ATTRS.iter().map(|s| s.to_string()).collect()
        } else {
            self.hint_attrs.clone()
        };
        Policy {
            cfg_names,
            hint_attrs,
        }
    }

    /// Builds the cargo arguments shared by all three regimes.
    ///
    /// These sit between `cargo +nightly rustc` and the `-- -Zunpretty=expanded`
    /// trailer, and are constructed identically for every regime so that the
    /// only difference between runs is the injected `--cfg` in `RUSTFLAGS`.
    pub fn forwarded_cargo_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(package) = &self.package {
            args.push("-p".to_string());
            args.push(package.clone());
        }
        if self.no_default_features {
            args.push("--no-default-features".to_string());
        }
        if self.all_features {
            args.push("--all-features".to_string());
        }
        if !self.features.is_empty() {
            args.push("--features".to_string());
            args.push(self.features.join(","));
        }
        if let Some(manifest_path) = &self.manifest_path {
            args.push("--manifest-path".to_string());
            args.push(manifest_path.display().to_string());
        }
        if let Some(target) = &self.target {
            args.push("--target".to_string());
            args.push(target.clone());
        }
        // The library target is the shipped-code invariant we care about; it is
        // the only supported target for now.
        args.push("--lib".to_string());
        args
    }
}

/// The configurable policy: which cfgs to check and which hint attributes they
/// may toggle.
#[derive(Debug, Clone)]
pub struct Policy {
    /// cfg names whose effect must be limited to hint attributes.
    pub cfg_names: Vec<String>,
    /// Attribute paths the cfgs are permitted to add/remove (matched by the
    /// last path segment's ident).
    pub hint_attrs: Vec<String>,
}
