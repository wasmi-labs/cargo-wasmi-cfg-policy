//! Mirrors wasmi's `build.rs`: declares the opt-level dependent cfgs as expected
//! (so injecting them via `RUSTFLAGS` raises no `unexpected_cfgs` warning) and
//! emits them based on `OPT_LEVEL`. At the tool's fixed opt-level 0 it emits
//! neither, so `RUSTFLAGS` is the sole source of the cfg.
use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(wasmi_opt_size)");
    println!("cargo::rustc-check-cfg=cfg(wasmi_opt_speed)");
    let opt_level = env::var("OPT_LEVEL").unwrap_or_default();
    match opt_level.as_str() {
        "s" | "z" => println!("cargo::rustc-cfg=wasmi_opt_size"),
        "2" | "3" => println!("cargo::rustc-cfg=wasmi_opt_speed"),
        _ => (),
    }
}
