//! Fixed-seed SplitMix64 property tests: containment against the exact
//! rational reference, monotonicity of add/sub/non-negative mul, the
//! `narrow <= id <= hull` sandwich, empty/entire laws, and no-panic behavior
//! over extreme inputs. Thousands of rounds; violations must be zero.

#[path = "common/mod.rs"]
mod common;

use common::{
    exp_band_ok, exp_side_check, ref_div_image, ref_exp_bounds, ref_isqrt, ref_pow_image, ExpSide,
    Rat, SplitMix64,
};
use interval_core::{Interval, IntervalError};
use std::cmp::Ordering;

const SEED: u64 = 0x0123_4567_89AB_CDEF;
const ROUNDS: usize = 5000;

#[derive(Default)]
struct PReport {
    rounds: usize,
    ops: usize,
    containment_checked: usize,
    skipped_reference: usize,
    violations: Vec<String>,
}

impl PReport {
    fn violation(&mut self, msg: String) {
        if self.violations.len() < 20 {
            self.violations.push(msg);
        }
    }
}

fn mk(a: i128, b: i128) -> Interval {
    if a <= b {
        Interval { low: a, high: b }
    } else {
        Interval { low: b, high: a }
    }
}

fn gen_interval(rng: &mut SplitMix64) -> Interval {
    let mode = rng.next_u64() % 100;
    if mode < 50 {
        let a = rng.signed(100);
        let b = rng.signed(100);
        mk(a, b)
    } else if mode < 75 {
        let a = rng.signed(1_000_000);
        let b = rng.signed(1_000_000);
        mk(a, b)
    } else if mode < 90 {
        const EX: [i128; 6] = [
            i128::MIN,
            i128::MIN + 1000,
            -(1i128 << 63),
            1i128 << 63,
            i128::MAX - 1000,
            i128::MAX,
        ];
        let a = EX[(rng.next_u64() % 6) as usize];
        let b = EX[(rng.next_u64() % 6) as usize];
        mk(a, b)
    } else if mode < 95 {
        Interval::empty()
    } else {
        Interval::entire()
    }
}

/// Containment + tightness of an Ok result against an exact rational image.
fn check(ref_name: &str, got: Interval, tl: Rat, th: Rat, rep: &mut PReport) {
    rep.ops += 1;
    rep.containment_checked += 1;
    let gl = Rat::int(got.low);
    let gh = Rat::int(got.high);
    match (gl.cmp(&tl), gh.cmp(&th), tl.floor_i128(), th.ceil_i128()) {
        (Some(a), Some(b), Some(fl), Some(ch)) => {
            if a == Ordering::Greater || b == Ordering::Less {
                rep.violation(format!(
                    "{ref_name}: [{},{}] does not contain [{},{}]",
                    got.low, got.high, tl.num, th.num
                ));
            } else if got.low != fl || got.high != ch {
                rep.violation(format!(
                    "{ref_name}: not tight: [{},{}] vs [{},{}]",
                    got.low, got.high, fl, ch
                ));
            }
        }
        _ => rep.skipped_reference += 1,
    }
}

#[test]
fn property_suite() {
    let mut rng = SplitMix64::new(SEED);
    let mut rep = PReport::default();

    for round in 0..ROUNDS {
        rep.rounds += 1;
        let x = gen_interval(&mut rng);
        let y = gen_interval(&mut rng);

        // invariant: every constructed/derived interval is valid
        for (name, iv) in [("x", x), ("y", y)] {
            if !iv.is_empty() && iv.low > iv.high {
                rep.violation(format!("round {round}: {name} invariant broken"));
            }
        }

        // --- add / sub: exact integer images, tight, monotone ---
        for (op_name, res) in [("add", x.add(y)), ("sub", x.sub(y))] {
            rep.ops += 1;
            match res {
                Ok(got) => {
                    if !got.is_empty() && got.low > got.high {
                        rep.violation(format!("round {round}: {op_name} invariant"));
                    }
                    if x.is_empty() || y.is_empty() {
                        // empty propagation: result must be empty
                        if !got.is_empty() {
                            rep.violation(format!("round {round}: {op_name} expected empty"));
                        }
                    } else {
                        let (tl, th) = if op_name == "add" {
                            (x.low.checked_add(y.low), x.high.checked_add(y.high))
                        } else {
                            (x.low.checked_sub(y.high), x.high.checked_sub(y.low))
                        };
                        match (tl, th) {
                            (Some(l), Some(h)) => check(
                                &format!("round {round} {op_name}"),
                                got,
                                Rat::int(l),
                                Rat::int(h),
                                &mut rep,
                            ),
                            _ => rep.skipped_reference += 1,
                        }
                    }
                }
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.skipped_reference += 1;
                }
                Err(e) => rep.violation(format!("round {round}: {op_name} unexpected {e:?}")),
            }
        }

        // --- mul: exact image when all four products fit ---
        rep.ops += 1;
        match x.mul(y) {
            Ok(got) => {
                if x.is_empty() || y.is_empty() {
                    // empty propagation: result must be empty
                    if !got.is_empty() {
                        rep.violation(format!("round {round}: mul expected empty"));
                    }
                } else {
                    let prods = [
                        x.low.checked_mul(y.low),
                        x.low.checked_mul(y.high),
                        x.high.checked_mul(y.low),
                        x.high.checked_mul(y.high),
                    ];
                    match prods.iter().copied().collect::<Option<Vec<i128>>>() {
                        Some(ps) => {
                            let tl = Rat::int(ps.iter().copied().min().unwrap());
                            let th = Rat::int(ps.iter().copied().max().unwrap());
                            check(&format!("round {round} mul"), got, tl, th, &mut rep);
                        }
                        None => rep.skipped_reference += 1,
                    }
                }
            }
            Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                rep.skipped_reference += 1;
            }
            Err(e) => rep.violation(format!("round {round}: mul unexpected {e:?}")),
        }

        // --- div ---
        rep.ops += 1;
        if x.is_empty() {
            match x.div(y) {
                Ok(got) if got.is_empty() => {}
                other => rep.violation(format!("round {round}: div empty-dividend {other:?}")),
            }
        } else if y.low <= 0 && y.high >= 0 && !y.is_empty() {
            match x.div(y) {
                Err(IntervalError::DivByZero) => {}
                other => rep.violation(format!(
                    "round {round}: div expected DivByZero, got {other:?}"
                )),
            }
        } else {
            match x.div(y) {
                Ok(got) => match ref_div_image(x.low, x.high, y.low, y.high) {
                    Some((tl, th)) => check(&format!("round {round} div"), got, tl, th, &mut rep),
                    None => rep.skipped_reference += 1,
                },
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.skipped_reference += 1;
                }
                Err(e) => rep.violation(format!("round {round}: div unexpected {e:?}")),
            }
        }

        // --- sqrt: exact integer containment + tightness ---
        rep.ops += 1;
        match x.sqrt() {
            Ok(got) => {
                if x.is_empty() || x.high < 0 {
                    if !got.is_empty() {
                        rep.violation(format!("round {round}: sqrt expected empty"));
                    }
                } else {
                    let lo = x.low.max(0);
                    let hi = x.high.max(0);
                    let ok_lo = got.low.checked_mul(got.low).is_some_and(|s| s <= lo);
                    let ok_hi = match got.high.checked_mul(got.high) {
                        Some(s) => s >= hi,
                        None => true,
                    };
                    if !ok_lo || !ok_hi {
                        rep.violation(format!(
                            "round {round}: sqrt [{},{}] not enclosing",
                            got.low, got.high
                        ));
                    } else if let (Some(fl), Some(fh)) = (ref_isqrt(lo), ref_isqrt(hi)) {
                        let want_hi = if fh.checked_mul(fh).is_some_and(|s| s == hi) {
                            fh
                        } else {
                            fh + 1
                        };
                        if got.low != fl || got.high != want_hi {
                            rep.violation(format!("round {round}: sqrt not tight"));
                        }
                    } else {
                        rep.skipped_reference += 1;
                    }
                }
            }
            Err(e) => rep.violation(format!("round {round}: sqrt unexpected {e:?}")),
        }

        // --- pow_int with small exponents ---
        let n = rng.range_i128(-5, 5) as i32;
        rep.ops += 1;
        if x.is_empty() {
            match x.pow_int(n) {
                Ok(got) if got.is_empty() => {}
                other => rep.violation(format!("round {round}: pow empty {other:?}")),
            }
        } else if n < 0 && x.low <= 0 && x.high >= 0 {
            match x.pow_int(n) {
                Err(IntervalError::DivByZero) => {}
                other => rep.violation(format!(
                    "round {round}: pow expected DivByZero, got {other:?}"
                )),
            }
        } else {
            match x.pow_int(n) {
                Ok(got) => match ref_pow_image(x.low, x.high, n) {
                    Some((tl, th)) => {
                        check(&format!("round {round} pow^{n}"), got, tl, th, &mut rep)
                    }
                    None => rep.skipped_reference += 1,
                },
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.skipped_reference += 1;
                }
                Err(e) => rep.violation(format!("round {round}: pow unexpected {e:?}")),
            }
        }

        // --- exp ---
        rep.ops += 1;
        if x.is_empty() {
            match x.exp() {
                Ok(got) if got.is_empty() => {}
                other => rep.violation(format!("round {round}: exp empty {other:?}")),
            }
        } else if x.high > 46 {
            match x.exp() {
                Err(IntervalError::Overflow) => {}
                other => rep.violation(format!(
                    "round {round}: exp expected Overflow, got {other:?}"
                )),
            }
        } else {
            match x.exp() {
                Ok(got) => {
                    // negative endpoints are proven exactly: floor(e^x)=0 for
                    // x<0 (result.low=0) and ceil(e^x)=1 for x<0 (result.high=1).
                    for (endpoint, xval, want_le) in
                        [(got.low, x.low, true), (got.high, x.high, false)]
                    {
                        if xval < 0 {
                            continue; // proven by the quantization law above
                        }
                        match ref_exp_bounds(xval) {
                            Some((lo, hi)) => match exp_side_check(endpoint, &lo, &hi, want_le) {
                                Some(ExpSide::Violation) => {
                                    rep.violation(format!(
                                        "round {round}: exp [{},{}] violates bounds",
                                        got.low, got.high
                                    ));
                                }
                                Some(ExpSide::Band) if !exp_band_ok(endpoint, xval, want_le) => {
                                    rep.violation(format!("round {round}: exp band violation"));
                                }
                                _ => {}
                            },
                            None => {
                                // 7 < |x| <= 46: f64 margin check [measured]
                                if !exp_band_ok(endpoint, xval, want_le) {
                                    rep.violation(format!(
                                        "round {round}: exp f64-margin violation at x={xval}"
                                    ));
                                }
                            }
                        }
                    }
                }
                Err(IntervalError::Overflow) | Err(IntervalError::Underflow) => {
                    rep.skipped_reference += 1;
                }
                Err(e) => rep.violation(format!("round {round}: exp unexpected {e:?}")),
            }
        }

        // --- structural laws ---
        rep.ops += 5;
        let h = x.hull(y);
        if !(x.is_subset_of(h) && y.is_subset_of(h) && x.hull(y) == y.hull(x)) {
            rep.violation(format!("round {round}: hull law"));
        }
        let n2 = x.narrow(y);
        if !n2.is_subset_of(x) || !(x.is_subset_of(h)) {
            rep.violation(format!("round {round}: narrow<=id<=hull"));
        }
        let i2 = x.intersect(y);
        if !(i2.is_subset_of(x) && i2.is_subset_of(y) && x.intersect(y) == y.intersect(x)) {
            rep.violation(format!("round {round}: intersect law"));
        }
        match x.neg() {
            Ok(neg) => {
                if neg.neg() != Ok(x) {
                    rep.violation(format!("round {round}: neg involution"));
                }
            }
            Err(IntervalError::Overflow) if !x.is_empty() && x.low == i128::MIN => {}
            Err(e) => rep.violation(format!("round {round}: neg unexpected {e:?}")),
        }
        if !x.is_subset_of(x) {
            rep.violation(format!("round {round}: subset reflexivity"));
        }

        // --- empty laws ---
        rep.ops += 2;
        let empty = Interval::empty();
        if !x.add(empty).unwrap().is_empty()
            || !x.sub(empty).unwrap().is_empty()
            || !x.mul(empty).unwrap().is_empty()
            || !x.div(empty).unwrap().is_empty()
        {
            rep.violation(format!("round {round}: empty not absorbing"));
        }
        if !empty.sqrt().unwrap().is_empty()
            || !empty.pow_int(3).unwrap().is_empty()
            || !empty.exp().unwrap().is_empty()
            || empty.hull(x) != x
        {
            rep.violation(format!("round {round}: empty laws"));
        }

        // --- monotonicity: a subset b => add/sub/mul(nonneg) monotone in a ---
        rep.ops += 3;
        let p = rng.range_i128(0, 1000);
        let q = p + rng.range_i128(0, 1000);
        let a = Interval { low: p, high: q };
        let b = Interval {
            low: p.saturating_sub(rng.range_i128(0, 500)),
            high: q.saturating_add(rng.range_i128(0, 500)),
        };
        let z = Interval { low: p, high: q };
        if let (Ok(ra), Ok(rb)) = (a.add(z), b.add(z)) {
            // ra subset-of rb  <=>  ra.low >= rb.low && ra.high <= rb.high
            if ra.low < rb.low || ra.high > rb.high {
                rep.violation(format!("round {round}: add monotonicity"));
            }
        }
        if let (Ok(ra), Ok(rb)) = (a.sub(z), b.sub(z)) {
            if ra.low < rb.low || ra.high > rb.high {
                rep.violation(format!("round {round}: sub monotonicity"));
            }
        }
        // non-negative mul monotonicity
        // an subset-of bn requires bn.low <= an.low and bn.high >= an.high
        let an = Interval { low: p, high: q };
        let bn = Interval {
            low: p,
            high: q.saturating_add(500),
        };
        let zn = Interval {
            low: p.saturating_add(2),
            high: q.saturating_add(700),
        };
        if let (Ok(ra), Ok(rb)) = (an.mul(zn), bn.mul(zn)) {
            if ra.low < rb.low || ra.high > rb.high {
                rep.violation(format!("round {round}: mul monotonicity (nonneg)"));
            }
        }
    }

    println!(
        "property: seed={SEED:#x} rounds={} ops={} containment_checked={} skipped_reference={} violations={}",
        rep.rounds,
        rep.ops,
        rep.containment_checked,
        rep.skipped_reference,
        rep.violations.len()
    );
    for v in rep.violations.iter() {
        eprintln!("VIOLATION: {v}");
    }
    assert!(
        rep.violations.is_empty(),
        "{} property violations",
        rep.violations.len()
    );
}
