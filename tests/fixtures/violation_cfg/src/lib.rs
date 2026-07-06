//! Violation fixture: a cfg gates an *item* in/out of the crate rather than
//! toggling a hint, so the size regime contains a function the baseline lacks
//! and the tool must exit `1`.

pub fn always_here() -> u32 {
    1
}

#[cfg(wasmi_opt_size)]
pub fn only_when_small() -> u32 {
    2
}
