# cargo-wasmi-cfg-policy

A Cargo subcommand that verifies [wasmi]'s optimization-level–dependent `cfg`s
only steer **optimizer hints** and never change compiled code.

[wasmi]: https://github.com/wasmi-labs/wasmi

## The invariant

wasmi's [`build.rs`] emits two `cfg`s based on the optimization level:

- `wasmi_opt_size` — when `OPT_LEVEL` is `"s"` or `"z"`
- `wasmi_opt_speed` — when `OPT_LEVEL` is `2` or `3`
- (neither is set at opt-level `0`/`1`)

[`build.rs`]: https://github.com/wasmi-labs/wasmi/blob/main/crates/wasmi/build.rs

These `cfg`s exist **only** to steer inlining/coldness, e.g.
`#[cfg_attr(wasmi_opt_speed, inline(always))]` /
`#[cfg_attr(wasmi_opt_size, inline(never))]`. The hard invariant the project
guarantees is:

> These `cfg`s must never change the compiled code, only optimizer hints.
> Toggling a `cfg` may add/remove/alter an `#[inline*]` or `#[cold]` attribute and
> nothing else. Gating an item with `#[cfg(...)]`, attaching a behavior-changing
> attribute such as `#[track_caller]`, etc. is a **policy violation**.

## How it works

For the selected package + feature set, at a **single fixed profile** (`dev`,
opt-level 0), the tool produces three macro-expanded forms of the target crate's
library by toggling **only** the `cfg` via `RUSTFLAGS`:

1. **baseline** — `RUSTFLAGS` without either `cfg`
2. **speed** — `RUSTFLAGS="--cfg wasmi_opt_speed"`
3. **size** — `RUSTFLAGS="--cfg wasmi_opt_size"`

Each expansion is obtained with nightly `-Zunpretty=expanded` (what `cargo expand`
does under the hood). Each expanded file is parsed with [`syn`], **normalized** by
recursively removing every `inline`/`cold` attribute (the only attributes the
`cfg`s may toggle), re-rendered deterministically with [`prettyplease`], and
compared. If every `cfg` regime is byte-identical to the baseline, the policy
holds; any residual difference is a forbidden effect and is reported as a unified
diff.

[`syn`]: https://docs.rs/syn
[`prettyplease`]: https://docs.rs/prettyplease

### Why toggle the `cfg` via `RUSTFLAGS` and not `opt-level`?

Changing `opt-level` also flips `debug_assertions` (on at 0, off at ≥2) and
`overflow-checks`, which change **real code** (wasmi uses `debug_assert!`).
Diffing across opt-levels would therefore report differences unrelated to
`wasmi_opt_*`. Holding the profile fixed and injecting the single `--cfg` makes it
the *only* difference between runs.

At the fixed opt-level 0 the build script emits *neither* `cfg`, so `RUSTFLAGS` is
the sole source of the `cfg`. Because the build script also emits
`cargo::rustc-check-cfg=cfg(wasmi_opt_size)` / `...speed`, injecting the `cfg` via
`RUSTFLAGS` raises no `unexpected_cfgs` warning for the target crate.

### Relationship to wasmi's source-level test

wasmi also ships a fast **source-level** check at
[`crates/wasmi/tests/cfg_policy/`][srclint] that lexes each source file and asserts
the `cfg` names only ever appear as the `cfg` of an allowed
`#[cfg_attr(<cfg>, <hint>)]`. That check is fast, stable-Rust, and gives precise
source line numbers, but it is a *syntactic* proxy: it cannot see through macro
expansion.

This tool is the **semantic ground truth** and the authoritative CI gate. It
complements — and does **not** replace — the source-level test. The diff on
violation is over *expanded* code, so mapping it back to a source line is manual;
the source-level test usually pinpoints it.

[srclint]: https://github.com/wasmi-labs/wasmi/tree/main/crates/wasmi/tests/cfg_policy

## Requirements

- A **nightly** toolchain (for `-Zunpretty=expanded`), reachable as `cargo +nightly`.
  Install with `rustup toolchain install nightly`.

## Installation

```sh
cargo install cargo-wasmi-cfg-policy
```

## Usage

```sh
cargo wasmi-cfg-policy -p wasmi
cargo wasmi-cfg-policy -p wasmi --no-default-features
cargo wasmi-cfg-policy -p wasmi --all-features
cargo wasmi-cfg-policy -p wasmi --features simd,extra-checks
```

Useful flags:

- `-p, --package <SPEC>` — package to check.
- `--no-default-features`, `--all-features`, `--features <LIST>` — feature selection.
- `--manifest-path <PATH>`, `--target <TRIPLE>` — forwarded to `cargo rustc`.
- `--toolchain <NAME>` — toolchain used for expansion (default `nightly`; pin a
  dated nightly such as `nightly-2026-06-27` for reproducible CI).
- `-v, --verbose` — echo the underlying commands.
- `--cfg-name <NAME>` / `--hint-attr <PATH>` — override the policy (defaults to
  wasmi's `wasmi_opt_size`/`wasmi_opt_speed` and `inline`/`cold`) so other crates
  can adopt the same pattern.

### Exit codes

| Code | Meaning |
| ---- | ------- |
| `0`  | Policy holds — all normalized expansions equal. |
| `1`  | Policy violation — prints which regime diverged and a unified diff. |
| `2`  | Tool/operational error — bad args, expansion failed to compile, nightly missing, etc. |

The distinct `1` vs `2` lets CI tell a real violation from a broken run.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
