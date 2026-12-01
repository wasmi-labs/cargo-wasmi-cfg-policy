//! Compliant fixture: the opt-level cfgs only ever toggle hint attributes, so
//! the tool must exit `0`.

#[cfg_attr(wasmi_opt_speed, inline(always))]
#[cfg_attr(wasmi_opt_size, inline(never))]
pub fn add(a: u32, b: u32) -> u32 {
    a.wrapping_add(b)
}

/// Regression guard: `offset_of!` expands to the compiler-internal
/// `builtin # offset_of(Fields, b)` (or `k#offset_of(Fields, b)` on newer nightlies),
/// which the parser and printer must be able to handle.
#[repr(C)]
pub struct Fields {
    pub a: u32,
    pub b: u64,
}

pub const OFFSET_OF_B: usize = core::mem::offset_of!(Fields, b);

pub struct Calc;

impl Calc {
    #[cfg_attr(wasmi_opt_speed, inline(always))]
    pub fn mul(&self, a: u32, b: u32) -> u32 {
        a.wrapping_mul(b)
    }

    #[cfg_attr(wasmi_opt_size, cold)]
    pub fn rare(&self) -> u32 {
        0
    }
}
