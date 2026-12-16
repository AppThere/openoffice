//! `KeyStopLerp`, ported from `main/basegfx/source/tools/keystoplerp.cxx`.

/// Finds which pair of gradient key stops a position falls between, and how far along it is.
#[derive(Clone, Debug)]
pub struct KeyStopLerp {
    stops: Vec<f64>,
}

impl KeyStopLerp {
    /// `stops` must hold two or more values in ascending order.
    pub fn new(stops: Vec<f64>) -> Self {
        todo!("port KeyStopLerp::KeyStopLerp")
    }
    /// The index of the stop at or before `alpha` and the position between it and the next stop,
    /// clamped to `0.0..=1.0`.
    pub fn lerp(&self, alpha: f64) -> (usize, f64) {
        todo!("port KeyStopLerp::lerp")
    }
}
