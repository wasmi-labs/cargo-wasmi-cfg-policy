//! Integration tests driving the built binary against the fixture crates, plus
//! the determinism self-check.
//!
//! These tests require a nightly toolchain (the tool shells out to
//! `cargo +nightly rustc -- -Zunpretty=expanded`). CI installs nightly.

use std::{
    path::PathBuf,
    process::{Command, Output},
};

use cargo_wasmi_cfg_policy::{TempTargetDir, cli::CargoCli, compare, expand, expand::Regime};
use clap::Parser;

/// Absolute path to a fixture's `Cargo.toml`.
fn fixture_manifest(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
        .join("Cargo.toml")
}

/// Runs the built binary against the named fixture, as Cargo would invoke it
/// (subcommand token first).
fn run_tool(name: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-wasmi-cfg-policy"))
        .arg("wasmi-cfg-policy")
        .arg("-p")
        .arg(name)
        .arg("--manifest-path")
        .arg(fixture_manifest(name))
        .output()
        .expect("failed to spawn cargo-wasmi-cfg-policy")
}

/// Parses `Args` for a fixture the same way the CLI would.
fn fixture_args(name: &str) -> cargo_wasmi_cfg_policy::cli::Args {
    CargoCli::parse_from([
        "cargo".as_ref(),
        "wasmi-cfg-policy".as_ref(),
        "-p".as_ref(),
        name.as_ref(),
        "--manifest-path".as_ref(),
        fixture_manifest(name).as_os_str(),
    ])
    .into_args()
}

#[test]
fn compliant_fixture_exits_zero() {
    let output = run_tool("compliant");
    assert_eq!(
        output.status.code(),
        Some(0),
        "expected exit 0 for compliant fixture.\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
fn violation_attr_fixture_exits_one() {
    let output = run_tool("violation_attr");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("track_caller"),
        "diff should mention the stray attribute.\nstdout:\n{stdout}"
    );
}

#[test]
fn violation_cfg_fixture_exits_one() {
    let output = run_tool("violation_cfg");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("only_when_small"),
        "diff should mention the cfg-gated item.\nstdout:\n{stdout}"
    );
}

#[test]
fn violation_macro_fixture_exits_one() {
    let output = run_tool("violation_macro");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("generated_extra"),
        "diff should mention the macro-generated item.\nstdout:\n{stdout}"
    );
}

/// Expanding the compliant baseline twice must produce byte-identical
/// normalized output; otherwise gensym/hygiene naming drifts and the comparison
/// strategy would need revisiting (spec §3.5 / §7.3).
#[test]
fn baseline_expansion_is_deterministic() {
    let args = fixture_args("compliant");
    let policy = args.policy();
    let target_dir = TempTargetDir::new().expect("failed to create temp target dir");

    let first = expand::expand(&args, &Regime::Baseline, target_dir.path())
        .expect("first baseline expansion failed");
    let second = expand::expand(&args, &Regime::Baseline, target_dir.path())
        .expect("second baseline expansion failed");

    let first = compare::canonicalize(&first, &policy).expect("canonicalize first");
    let second = compare::canonicalize(&second, &policy).expect("canonicalize second");

    assert_eq!(
        first, second,
        "normalized baseline expansion is not deterministic"
    );
}
