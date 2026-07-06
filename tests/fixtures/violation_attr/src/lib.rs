//! Violation fixture: a cfg attaches a *behavior-changing* attribute
//! (`#[track_caller]`) rather than an optimizer hint, so the tool must exit `1`.

#[cfg_attr(wasmi_opt_speed, inline(always))]
#[cfg_attr(wasmi_opt_speed, track_caller)]
pub fn boom() -> &'static core::panic::Location<'static> {
    core::panic::Location::caller()
}
