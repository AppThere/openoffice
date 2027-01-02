//! Foundations shared by every crate in the workspace.
//!
//! Only what nothing on crates.io already provides lives here: the floating point comparison
//! rules that Apache OpenOffice uses everywhere, so that ported code compares numbers exactly
//! the way the C++ did.

pub mod math;
pub mod numeric;
