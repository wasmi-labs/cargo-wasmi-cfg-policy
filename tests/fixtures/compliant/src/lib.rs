//! Compliant fixture: the opt-level cfgs only ever toggle hint attributes, so
//! the tool must exit `0`.

#[cfg_attr(wasmi_opt_speed, inline(always))]
#[cfg_attr(wasmi_opt_size, inline(never))]
pub fn add(a: u32, b: u32) -> u32 {
    a.wrapping_add(b)
}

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
