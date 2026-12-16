//! `KeyStopLerp`, ported from `main/basegfx/source/tools/keystoplerp.cxx`.

/// Finds which pair of gradient key stops a position falls between, and how far along it is.
#[derive(Clone, Debug)]
pub struct KeyStopLerp {
    stops: Vec<f64>,
}

impl KeyStopLerp {
    /// `stops` must hold two or more values in ascending order.
    ///
    /// # Panics
    /// If there are fewer than two stops or they are not sorted. AOO only asserts in debug builds;
    /// unsorted stops give meaningless results there, so this refuses them outright.
    pub fn new(stops: Vec<f64>) -> Self {
        assert!(stops.len() >= 2, "KeyStopLerp needs two stops or more");
        assert!(
            stops.windows(2).all(|w| w[0] <= w[1]),
            "KeyStopLerp stops must be in ascending order"
        );
        Self { stops }
    }

    /// The index of the stop at or before `alpha` and the position between it and the next stop,
    /// clamped to `0.0..=1.0`.
    ///
    /// AOO caches the last index, but its "cache still valid" test is true for every sorted input,
    /// so it searches every time; this does the same without the cache.
    pub fn lerp(&self, alpha: f64) -> (usize, f64) {
        let lower_bound = self.stops.partition_point(|&s| s < alpha);
        let index = lower_bound.saturating_sub(1).min(self.stops.len() - 2);
        let (from, to) = (self.stops[index], self.stops[index + 1]);
        (index, ((alpha - from) / (to - from)).clamp(0.0, 1.0))
    }
}
