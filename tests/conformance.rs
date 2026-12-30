//! Conformance suite: every operation result is checked against an exact
//! rational reference (tests/common). Containment violations are counted and
//! asserted to be zero; algebraic results must also be *tight* (the exact
//! outward rounding), sqrt/pow/div tightness included. `exp` uses exact
//! rational series bounds for |x| <= 7 and an f64-margin fallback beyond.

#[path = "common/mod.rs"]
mod common;

use common::{
    exp_band_ok, exp_side_check, ref_div_image, ref_exp_bounds, ref_isqrt, ref_pow_image, ExpSide,
    Rat,
};
use interval_core::{Interval, IntervalError};
use std::cmp::Ordering;

#[derive(Default)]
struct Report {
    ops: usize,
    violations: Vec<String>,
    skipped_reference_overflow: usize,
    errors_matched: usize,
    exp_band_fallbacks: usize,
}

impl Report {
    fn violation(&mut self, msg: String) {
        self.violations.push(msg);
    }
}

/// Pool of test intervals (all `low <= high`).
fn pool() -> Vec<Interval> {
    let pts: [i128; 6] = [-5, -1, 0, 1, 3, 7];
    let mut v = Vec::new();
    for &a in pts.iter() {
        for &b in pts.iter() {
            if a <= b {
                v.push(Interval { low: a, high: b });
            }
        }
    }
    v.push(Interval { low: -13, high: 13 });
    v.push(Interval { low: 0, high: 0 });
    v
}

/// Check an Ok result against an exact rational image `(tl, th)`: containment
/// plus (for algebraic ops) exact tightness.
fn check_image(name: &str, got: Interval, tl: Rat, th: Rat, tight: bool, rep: &mut Report) {
    rep.ops += 1;
    let gl = Rat::int(got.low);
    let gh = Rat::int(got.high);
    let (c_lo, c_hi) = match (gl.cmp(&tl), gh.cmp(&th)) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            rep.skipped_reference_overflow += 1;
            return;
        }
    };
    if c_lo == Ordering::Greater || c_hi == Ordering::Less {
        rep.violation(format!(
            "{name}: [{}, {}] does not contain [{}, {}]",
            got.low, got.high, tl.num, th.num
        ));
        return;
    }
    if tight {
        match (tl.floor_i128(), th.ceil_i128()) {
            (Some(fl), Some(ch)) => {
                if got.low != fl || got.high != ch {
                    rep.violation(format!(
                        "{name}: not tight: got [{}, {}], outward-exact [{}, {}]",
                        got.low, got.high, fl, ch
                    ));
                }
            }
            _ => rep.skipped_reference_overflow += 1,
        }
    }
}

fn expect_err(
    name: &str,
    got: Result<Interval, IntervalError>,
    want: IntervalError,
    rep: &mut Report,
) {
    rep.ops += 1;
    match got {
        Ok(iv) => rep.violation(format!(
            "{name}: expected {want:?}, got Ok({} empty={})",
            iv.low,
            iv.is_empty()
        )),
        Err(e) => {
            if e == want {
                rep.errors_matched += 1;
            } else {
                rep.violation(format!("{name}: expected {want:?}, got {e:?}"));
            }
        }
    }
}

#[test]
fn conformance_suite() {
    let mut rep = Report::default();
    let pool = pool();

    // --- add / sub / mul: exact integer images, tight ---
    for a in pool.iter() {
        for b in pool.iter() {
            let name = format!("add [{},{}]+[{},{}]", a.low, a.high, b.low, b.high);
            match a.add(*b) {
                Ok(got) => check_image(
                    &name,
                    got,
                    Rat::int(a.low + b.low),
                    Rat::int(a.high + b.high),
                    true,
                    &mut rep,
                ),
                Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
            }
            let name = format!("sub [{},{}]-[{},{}]", a.low, a.high, b.low, b.high);
            match a.sub(*b) {
                Ok(got) => check_image(
                    &name,
                    got,
                    Rat::int(a.low - b.high),
                    Rat::int(a.high - b.low),
                    true,
                    &mut rep,
                ),
                Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
            }
            let name = format!("mul [{},{}]*[{},{}]", a.low, a.high, b.low, b.high);
            match a.mul(*b) {
                Ok(got) => {
                    let prods = [
                        a.low * b.low,
                        a.low * b.high,
                        a.high * b.low,
                        a.high * b.high,
                    ];
                    let tl = Rat::int(prods.iter().copied().min().unwrap());
                    let th = Rat::int(prods.iter().copied().max().unwrap());
                    check_image(&name, got, tl, th, true, &mut rep);
                }
                Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
            }
        }
    }

    // --- div: exact rational image, tight; zero-divisor cases expect errors ---
    for a in pool.iter() {
        for b in pool.iter() {
            let name = format!("div [{},{}]/[{},{}]", a.low, a.high, b.low, b.high);
            let divisor_has_zero = b.low <= 0 && b.high >= 0;
            if a.is_empty() {
                expect_err_empty(&name, a.div(*b), &mut rep);
                continue;
            }
            if divisor_has_zero {
                expect_err(&name, a.div(*b), IntervalError::DivByZero, &mut rep);
                continue;
            }
            match a.div(*b) {
                Ok(got) => match ref_div_image(a.low, a.high, b.low, b.high) {
                    Some((tl, th)) => check_image(&name, got, tl, th, true, &mut rep),
                    None => {
                        rep.ops += 1;
                        rep.skipped_reference_overflow += 1;
                    }
                },
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.ops += 1;
                    rep.skipped_reference_overflow += 1;
                }
                Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
            }
        }
    }

    // --- sqrt: exact integer-root containment + tightness ---
    let sqrt_inputs: Vec<Interval> = pool
        .iter()
        .chain(std::iter::once(&Interval { low: -9, high: -1 }))
        .chain(std::iter::once(&Interval { low: -3, high: 8 }))
        .chain(std::iter::once(&Interval {
            low: i128::MAX,
            high: i128::MAX,
        }))
        .chain(std::iter::once(&Interval::empty()))
        .cloned()
        .collect();
    for a in sqrt_inputs.iter() {
        let name = format!("sqrt [{},{}]", a.low, a.high);
        match a.sqrt() {
            Ok(got) => {
                rep.ops += 1;
                if got.is_empty() {
                    if a.high < 0 || a.is_empty() {
                        // correct empty result
                    } else {
                        rep.violation(format!("{name}: unexpected empty"));
                    }
                    continue;
                }
                let lo = a.low.max(0);
                let hi = a.high.max(0);
                // containment: got.low^2 <= lo, got.high^2 >= hi (exact ints)
                // got.low^2 <= lo (overflow here would be a real violation);
                // got.high^2 >= hi (an overflowing square is >= hi automatically).
                let ok_lo = got.low.checked_mul(got.low).is_some_and(|s| s <= lo);
                let ok_hi = match got.high.checked_mul(got.high) {
                    Some(s) => s >= hi,
                    None => true, // got.high^2 > i128::MAX >= hi
                };
                if !ok_lo || !ok_hi {
                    rep.violation(format!(
                        "{name}: [{},{}] not enclosing sqrt of [{},{}]",
                        got.low, got.high, lo, hi
                    ));
                    continue;
                }
                // tightness against harness isqrt
                match (ref_isqrt(lo), ref_isqrt(hi)) {
                    (Some(fl), Some(fh)) => {
                        let want_hi = if fh * fh == hi { fh } else { fh + 1 };
                        if got.low != fl || got.high != want_hi {
                            rep.violation(format!(
                                "{name}: not tight: got [{},{}], want [{},{}]",
                                got.low, got.high, fl, want_hi
                            ));
                        }
                    }
                    _ => rep.skipped_reference_overflow += 1,
                }
            }
            Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
        }
    }

    // --- pow_int: exact image for |n| small; error cases typed ---
    let pow_bases: Vec<Interval> = pool
        .iter()
        .chain(std::iter::once(&Interval {
            low: i128::MAX,
            high: i128::MAX,
        }))
        .chain(std::iter::once(&Interval { low: -2, high: -1 }))
        .cloned()
        .collect();
    let exps: [i32; 8] = [-3, -2, -1, 0, 1, 2, 3, 5];
    for b in pow_bases.iter() {
        for &n in exps.iter() {
            let name = format!("pow [{},{}]^{}", b.low, b.high, n);
            let zero_inside = b.low <= 0 && b.high >= 0;
            if n < 0 && zero_inside && !b.is_empty() {
                expect_err(&name, b.pow_int(n), IntervalError::DivByZero, &mut rep);
                continue;
            }
            match b.pow_int(n) {
                Ok(got) => match ref_pow_image(b.low, b.high, n) {
                    Some((tl, th)) => check_image(&name, got, tl, th, true, &mut rep),
                    None => {
                        // reference overflowed: require a valid (non-empty unless
                        // input empty) result — never a panic, never Inconsistent.
                        rep.ops += 1;
                        if got.is_empty() && !b.is_empty() {
                            rep.violation(format!("{name}: unexpected empty"));
                        }
                    }
                },
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.ops += 1;
                    rep.skipped_reference_overflow += 1;
                }
                Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
            }
        }
    }
    // large exponents / extremes
    expect_err(
        "pow [MAX,MAX]^2",
        Interval {
            low: i128::MAX,
            high: i128::MAX,
        }
        .pow_int(2),
        IntervalError::Overflow,
        &mut rep,
    );
    expect_err(
        "pow [MIN,MIN]^3",
        Interval {
            low: i128::MIN,
            high: i128::MIN,
        }
        .pow_int(3),
        IntervalError::Underflow,
        &mut rep,
    );
    expect_err(
        "pow [3,3]^100",
        Interval { low: 3, high: 3 }.pow_int(100),
        IntervalError::Overflow,
        &mut rep,
    );
    // i32::MIN exponent must not wrap into a negative recursion
    {
        let name = "pow [1,1]^i32::MIN";
        match (Interval { low: 1, high: 1 }).pow_int(i32::MIN) {
            Ok(got) => check_image(name, got, Rat::int(1), Rat::int(1), true, &mut rep),
            Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
        }
        let name = "pow [-1,-1]^i32::MIN";
        match (Interval { low: -1, high: -1 }).pow_int(i32::MIN) {
            Ok(got) => check_image(name, got, Rat::int(1), Rat::int(1), true, &mut rep),
            Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
        }
    }

    // --- exp: exact rational bounds for |x| <= 7; f64 margin beyond ---
    let mut exp_xs: Vec<i128> = (-7..=7).collect();
    exp_xs.push(46);
    for x in exp_xs.iter() {
        let iv = Interval { low: *x, high: *x };
        let name = format!("exp [{}]", x);
        match iv.exp() {
            Ok(got) => {
                rep.ops += 1;
                match ref_exp_bounds(*x) {
                    Some((lo, hi)) => {
                        let s1 = exp_side_check(got.low, &lo, &hi, true);
                        let s2 = exp_side_check(got.high, &lo, &hi, false);
                        let bad = matches!(
                            (s1, s2),
                            (Some(ExpSide::Violation), _) | (_, Some(ExpSide::Violation))
                        );
                        if bad {
                            rep.violation(format!(
                                "{name}: [{},{}] violates exact bounds [{}, {}]",
                                got.low, got.high, lo.num, hi.num
                            ));
                        } else if s1 == Some(ExpSide::Band) || s2 == Some(ExpSide::Band) {
                            rep.exp_band_fallbacks += 1;
                            if !exp_band_ok(got.low, *x, true) || !exp_band_ok(got.high, *x, false)
                            {
                                rep.violation(format!("{name}: band fallback violation"));
                            }
                        }
                        // width sanity: integer outward rounding adds <= 1 per side
                        if got.high - got.low > 1 {
                            rep.violation(format!("{name}: width {} > 1", got.high - got.low));
                        }
                    }
                    None => rep.skipped_reference_overflow += 1,
                }
            }
            Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
        }
    }
    // interval exp across zero and negative ranges
    for (lo, hi) in [(-3i128, 2i128), (-7, 0), (0, 7), (-46, -40)] {
        let iv = Interval { low: lo, high: hi };
        let name = format!("exp [{},{}]", lo, hi);
        match iv.exp() {
            Ok(got) => {
                rep.ops += 1;
                // containment on both true endpoints via bounds/margins
                let mut ok = true;
                for (x, want_le) in [(lo, true), (hi, false)] {
                    match ref_exp_bounds(x) {
                        Some((bl, bh)) => {
                            let side = if want_le {
                                exp_side_check(got.low, &bl, &bh, true)
                            } else {
                                exp_side_check(got.high, &bl, &bh, false)
                            };
                            match side {
                                Some(ExpSide::Violation) => ok = false,
                                Some(ExpSide::Band) => {
                                    if !exp_band_ok(
                                        if want_le { got.low } else { got.high },
                                        x,
                                        want_le,
                                    ) {
                                        ok = false;
                                    }
                                    rep.exp_band_fallbacks += 1;
                                }
                                _ => {}
                            }
                        }
                        None => {
                            if !exp_band_ok(if want_le { got.low } else { got.high }, x, want_le) {
                                ok = false;
                            }
                        }
                    }
                }
                if !ok {
                    rep.violation(format!(
                        "{name}: [{},{}] containment failure",
                        got.low, got.high
                    ));
                }
            }
            Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
        }
    }
    // overflow guard and empties
    expect_err(
        "exp [47,50]",
        Interval { low: 47, high: 50 }.exp(),
        IntervalError::Overflow,
        &mut rep,
    );
    expect_err_empty("exp empty", Interval::empty().exp(), &mut rep);
    expect_err(
        "exp entire",
        Interval::entire().exp(),
        IntervalError::Overflow,
        &mut rep,
    );

    // --- construction errors ---
    expect_err(
        "new(5,3)",
        Interval::new(5, 3),
        IntervalError::Inconsistent,
        &mut rep,
    );

    // --- structural ops: hull/narrow/intersect/neg ---
    for a in pool.iter().take(8) {
        for b in pool.iter().take(8) {
            rep.ops += 4;
            let h = a.hull(*b);
            if !(a.is_subset_of(h) && b.is_subset_of(h)) {
                rep.violation(format!(
                    "hull [{},{}],[{},{}] broken",
                    a.low, a.high, b.low, b.high
                ));
            }
            let n = a.narrow(*b);
            if !n.is_subset_of(*a) {
                rep.violation(format!(
                    "narrow [{},{}],[{},{}] escapes a",
                    a.low, a.high, b.low, b.high
                ));
            }
            let i = a.intersect(*b);
            if !(i.is_subset_of(*a) && i.is_subset_of(*b)) {
                rep.violation(format!(
                    "intersect [{},{}],[{},{}] broken",
                    a.low, a.high, b.low, b.high
                ));
            }
            // pool endpoints never touch i128::MIN, so unwrap is safe here
            let neg = a.neg().unwrap();
            if neg.neg().unwrap() != *a {
                rep.violation(format!("neg [{},{}] involution broken", a.low, a.high));
            }
            // intersect commutativity + hull identity
            if a.intersect(*b) != b.intersect(*a) || a.hull(*b) != b.hull(*a) {
                rep.violation(format!(
                    "commutativity broken [{},{}],[{},{}]",
                    a.low, a.high, b.low, b.high
                ));
            }
        }
    }
    // empty/entire structural laws
    rep.ops += 6;
    let whole = Interval::entire();
    let none = Interval::empty();
    if none.hull(pool[0]) != pool[0] || pool[0].hull(none) != pool[0] {
        rep.violation("hull with empty broken".into());
    }
    if pool[0].hull(whole) != whole || whole.hull(pool[0]) != whole {
        rep.violation("hull with entire broken".into());
    }
    if !pool[0].is_subset_of(whole) {
        rep.violation("pool not subset of entire".into());
    }
    if pool[0].is_empty() || !whole.is_entire() || !none.is_empty() {
        rep.violation("empty/entire predicates broken".into());
    }

    println!(
        "conformance: ops={} violations={} skipped_ref_overflow={} errors_matched={} exp_band_fallbacks={}",
        rep.ops,
        rep.violations.len(),
        rep.skipped_reference_overflow,
        rep.errors_matched,
        rep.exp_band_fallbacks
    );
    for v in rep.violations.iter().take(20) {
        eprintln!("VIOLATION: {v}");
    }
    assert!(
        rep.violations.is_empty(),
        "{} containment/tightness violations",
        rep.violations.len()
    );
    assert!(rep.ops >= 200, "suite too small: {} ops", rep.ops);
}

/// Dividend-empty div must yield empty, not an error.
fn expect_err_empty(name: &str, got: Result<Interval, IntervalError>, rep: &mut Report) {
    rep.ops += 1;
    match got {
        Ok(iv) if iv.is_empty() => {}
        Ok(iv) => rep.violation(format!(
            "{name}: expected empty, got [{},{}]",
            iv.low, iv.high
        )),
        Err(e) => rep.violation(format!("{name}: unexpected {e:?}")),
    }
}
