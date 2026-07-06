//! Violation fixture: a `macro_rules!` *generates* a forbidden cfg-gated item.
//!
//! This is the case the fast source-level lint is weakest at and the reason this
//! tool works on macro-expanded output: after expansion the size regime gains a
//! `generated_extra` item the baseline lacks, so the tool must exit `1`.

macro_rules! define_items {
    () => {
        pub fn always_here() -> u32 {
            1
        }

        #[cfg(wasmi_opt_size)]
        pub fn generated_extra() -> u32 {
            2
        }
    };
}

define_items!();
