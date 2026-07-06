//! Thin binary wrapper: parse the CLI, run the check, map the result to an exit
//! code. All logic lives in the library crate so it can be tested directly.

use cargo_wasmi_cfg_policy::{Outcome, cli::CargoCli, run};
use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = CargoCli::parse().into_args();
    match run(args) {
        Ok(Outcome::Compliant) => ExitCode::from(0),
        Ok(Outcome::Violation) => ExitCode::from(1),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}
