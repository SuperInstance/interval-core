//! Pre-registered exp enclosure kills (PRE-REGISTRATION.md).
//! Kill text is frozen; these tests only observe it.

#[path = "common/mod.rs"]
mod common;

use common::{
    check_exp_containment, exp_side_check, ref_exp_bounds, ref_exp_integer_enclosure, ExpSide,
};
use interval_core::Interval;

#[test]
fn k1_planted_wrong_enclosure_fails() {
    // Frozen planted cases: each must be rejected.
    let planted = [(1i128, 0i128, 0i128), (1, 2, 2), (0, 0, 0)];
    for (x, lo, hi) in planted {
        let err = check_exp_containment(lo, hi, x, x);
        assert!(
            err.is_err(),
            "K1 failed: planted enclosure [{lo},{hi}] for exp({x}) was accepted"
        );
        let (blo, bhi) = ref_exp_bounds(x).expect("reference bounds");
        let low_side = exp_side_check(lo, &blo, &bhi, true);
        let high_side = exp_side_check(hi, &blo, &bhi, false);
        assert!(
            low_side == Some(ExpSide::Violation) || high_side == Some(ExpSide::Violation),
            "K1 failed: checker did not mark [{lo},{hi}] at x={x} as Violation ({low_side:?}, {high_side:?})"
        );
    }
}

#[test]
fn k2_previously_none_cases_enclose_or_are_scoped() {
    let mut none = 0usize;
    let mut enclosed = 0usize;
    for x in -46..=46 {
        let got = Interval { low: x, high: x }.exp().expect("library exp");
        if x >= 0 {
            assert!(
                ref_exp_bounds(x).is_some(),
                "K2 failed: ref_exp_bounds({x}) is None"
            );
        } else {
            // Negative singletons are scoped to the quantization law.
            assert_eq!((got.low, got.high), (0, 1), "K2 failed: exp({x})");
        }
        check_exp_containment(got.low, got.high, x, x)
            .unwrap_or_else(|msg| panic!("K2 failed at x={x}: {msg}"));
        let (fl, ch) = ref_exp_integer_enclosure(x)
            .unwrap_or_else(|| panic!("K2 failed: integer enclosure undecided at x={x}"));
        assert_eq!(
            (got.low, got.high),
            (fl, ch),
            "K2 failed: enclosure at x={x}"
        );
        enclosed += 1;
        if x >= 0 && ref_exp_bounds(x).is_none() {
            none += 1;
        }
    }
    assert_eq!(none, 0, "K2 failed: {none} supported values still None");
    assert_eq!(enclosed, 93, "K2 failed: enclosed {enclosed}/93");

    // i128::MIN is scoped: series reference returns None, integer law decides.
    assert!(ref_exp_bounds(i128::MIN).is_none());
    assert_eq!(ref_exp_integer_enclosure(i128::MIN), Some((0, 1)));
    let got = Interval {
        low: i128::MIN,
        high: i128::MIN,
    }
    .exp()
    .expect("negative endpoint");
    assert_eq!((got.low, got.high), (0, 1));

    // Above the library domain the enclosure is refused, not passed.
    assert!(ref_exp_bounds(47).is_none());
    assert!(Interval { low: 47, high: 47 }.exp().is_err());
}

#[test]
fn k4_library_singleton_matches_exact_integer_enclosure() {
    for x in 0..=46 {
        let got = Interval { low: x, high: x }.exp().expect("exp");
        let (fl, ch) = ref_exp_integer_enclosure(x).expect("decided enclosure");
        assert_eq!(
            (got.low, got.high),
            (fl, ch),
            "library exp({x}) = [{},{}], exact outward [{fl},{ch}]",
            got.low,
            got.high
        );
    }
}
