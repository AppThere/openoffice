//! Ported from `main/basegfx/test/basegfxtools.cxx` (AOO gtest suite `basegfxtools`).

use rso_base::numeric::equal;
use rso_geom::KeyStopLerp;

/// `KeyStopLerpTest.test` (basegfxtools.cxx:44-95)
#[test]
fn key_stop_lerp_test() {
    let stops = KeyStopLerp::new(vec![0.1, 0.5, 0.9]);

    let (i, a) = stops.lerp(-1.0);
    assert!(i == 0 && a == 0.0, "-1.0");
    let (i, a) = stops.lerp(0.1);
    assert!(i == 0 && a == 0.0, "0.1");
    let (i, a) = stops.lerp(0.3);
    assert!(i == 0 && equal(a, 0.5), "0.3");
    let (i, a) = stops.lerp(0.5);
    assert!(i == 0 && equal(a, 1.0), "0.5");
    let (i, a) = stops.lerp(0.51);
    assert!(i == 1 && equal(a, 0.025), "0.51");
    let (i, a) = stops.lerp(0.9);
    assert!(i == 1 && equal(a, 1.0), "0.9");
    let (i, a) = stops.lerp(1.0);
    assert!(i == 1 && a == 1.0, "1.0");
}
