//! Shared test-harness reference: exact rationals, SplitMix64, and the
//! outward-rounding conformance checks.
//!
//! Test-only code: std is allowed here; the library itself stays `no_std`
//! and float-free. `exp` bounds use the wider exact rationals in `exact`.

#![allow(dead_code)]

use core::cmp::Ordering;

mod exact;

pub use exact::{exp_nonneg_bounds, BigRat};

// ---------------------------------------------------------------------------
// SplitMix64 (fixed-seed property-test RNG)
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> SplitMix64 {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `[lo, hi]` (inclusive), `lo <= hi`. Uses i128
    /// arithmetic so negative `lo` cannot wrap through u128.
    pub fn range_i128(&mut self, lo: i128, hi: i128) -> i128 {
        match hi.checked_sub(lo).and_then(|d| d.checked_add(1)) {
            Some(s) if s > 0 => {
                let v = (self.next_u64() as u128 % s as u128) as i128;
                lo + v // <= hi for sane spans; callers use small ranges
            }
            _ => lo, // degenerate span (hi == lo, or span overflow): lo
        }
    }

    /// Roughly 50/50 sign.
    pub fn signed(&mut self, mag: i128) -> i128 {
        let v = self.range_i128(0, mag);
        if self.next_u64() & 1 == 0 {
            -v
        } else {
            v
        }
    }
}

// ---------------------------------------------------------------------------
// Exact rational reference
// ---------------------------------------------------------------------------

/// Exact rational `num/den` with `den > 0` (not necessarily reduced).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Rat {
    pub num: i128,
    pub den: i128,
}

impl Rat {
    pub fn new(num: i128, den: i128) -> Option<Rat> {
        if den == 0 {
            return None;
        }
        if den < 0 {
            Some(Rat {
                num: num.checked_neg()?,
                den: den.checked_neg()?,
            })
        } else {
            Some(Rat { num, den })
        }
    }

    pub fn int(v: i128) -> Rat {
        Rat { num: v, den: 1 }
    }

    pub fn add(&self, o: &Rat) -> Option<Rat> {
        let num = self
            .num
            .checked_mul(o.den)?
            .checked_add(o.num.checked_mul(self.den)?)?;
        let den = self.den.checked_mul(o.den)?;
        Rat::new(num, den)
    }

    pub fn sub(&self, o: &Rat) -> Option<Rat> {
        let num = self
            .num
            .checked_mul(o.den)?
            .checked_sub(o.num.checked_mul(self.den)?)?;
        let den = self.den.checked_mul(o.den)?;
        Rat::new(num, den)
    }

    pub fn mul(&self, o: &Rat) -> Option<Rat> {
        let num = self.num.checked_mul(o.num)?;
        let den = self.den.checked_mul(o.den)?;
        Rat::new(num, den)
    }

    pub fn div(&self, o: &Rat) -> Option<Rat> {
        if o.num == 0 {
            return None;
        }
        let num = self.num.checked_mul(o.den)?;
        let den = self.den.checked_mul(o.num)?;
        Rat::new(num, den)
    }

    pub fn neg(&self) -> Option<Rat> {
        Rat::new(self.num.checked_neg()?, self.den)
    }

    pub fn is_zero(&self) -> bool {
        self.num == 0
    }

    /// floor(self) as i128 (den > 0 => Euclidean quotient is the floor).
    pub fn floor_i128(&self) -> Option<i128> {
        Some(self.num.div_euclid(self.den))
    }

    /// ceil(self) as i128.
    pub fn ceil_i128(&self) -> Option<i128> {
        let f = self.num.div_euclid(self.den);
        if self.num.rem_euclid(self.den) == 0 {
            Some(f)
        } else {
            f.checked_add(1)
        }
    }

    /// Exact comparison via cross multiplication (denominators positive).
    pub fn cmp(&self, o: &Rat) -> Option<Ordering> {
        let lhs = self.num.checked_mul(o.den)?;
        let rhs = o.num.checked_mul(self.den)?;
        Some(lhs.cmp(&rhs))
    }

    /// min/max of two rationals (None if comparison overflows the reference).
    pub fn min(a: Rat, b: Rat) -> Option<Rat> {
        match a.cmp(&b)? {
            Ordering::Less | Ordering::Equal => Some(a),
            Ordering::Greater => Some(b),
        }
    }

    pub fn max(a: Rat, b: Rat) -> Option<Rat> {
        match a.cmp(&b)? {
            Ordering::Greater | Ordering::Equal => Some(a),
            Ordering::Less => Some(b),
        }
    }
}

/// Exact rational image of `x / y` over integer endpoint boxes
/// `(al, ah) / (bl, bh)` with `0 not in [bl, bh]`.
pub fn ref_div_image(al: i128, ah: i128, bl: i128, bh: i128) -> Option<(Rat, Rat)> {
    let ratios = [
        Rat::new(al, bl)?,
        Rat::new(al, bh)?,
        Rat::new(ah, bl)?,
        Rat::new(ah, bh)?,
    ];
    let mut lo = ratios[0];
    let mut hi = ratios[0];
    for r in ratios.iter().skip(1) {
        lo = Rat::min(lo, *r)?;
        hi = Rat::max(hi, *r)?;
    }
    Some((lo, hi))
}

/// Exact rational image of `x^n` (n: i32, n != 0) over `[al, ah]`; returns
/// None if the reference itself overflows or n < 0 hits zero.
pub fn ref_pow_image(al: i128, ah: i128, n: i32) -> Option<(Rat, Rat)> {
    if n == 0 {
        return Some((Rat::int(1), Rat::int(1)));
    }
    let pow = |v: i128| -> Option<Rat> {
        let mut acc = Rat::int(1);
        let mut e = n.unsigned_abs();
        let mut base = v;
        while e > 0 {
            if e & 1 == 1 {
                acc = acc.mul(&Rat::int(base))?;
            }
            e >>= 1;
            if e > 0 {
                base = base.checked_mul(base)?;
            }
        }
        Some(acc)
    };
    if n > 0 {
        let pa = pow(al)?;
        let pb = pow(ah)?;
        if n % 2 == 0 {
            let hi = Rat::max(pa, pb)?;
            let lo = if al <= 0 && ah >= 0 {
                Rat::int(0)
            } else {
                Rat::min(pa, pb)?
            };
            Some((lo, hi))
        } else {
            Some((pa, pb))
        }
    } else {
        if al <= 0 && ah >= 0 {
            return None; // 0 in base interval: undefined
        }
        let p = ref_pow_image(al, ah, -n)?;
        let one = Rat::int(1);
        let lo = one.div(&p.1)?;
        let hi = one.div(&p.0)?;
        Some((lo, hi))
    }
}

/// Exact rational bounds `[lo, hi]` on `e^x` for integer `x` in the library
/// series domain, using Taylor partial sums and the remainder
/// `R_N <= t_{N+1} / (1 - x/(N+2))` with `N+2 > x`.
///
/// - `0 <= x <= 46`: series bounds, tightened until the interval contains no
///   integer (`e^x` is irrational for integer `x != 0`; `e^0 = 1` exactly).
/// - `x < 0` and `x != i128::MIN`: reciprocal of the bounds on `e^{-x}`.
///   The integer image is still the quantization law `[0, 1]`.
/// - `x == i128::MIN`: `None`. Negation leaves `i128`; callers use the
///   quantization law and do not treat this as a silent pass.
/// - `x > 46`: `None`. Outside the library enclosure domain.
pub fn ref_exp_bounds(x: i128) -> Option<(BigRat, BigRat)> {
    if x == i128::MIN || x > 46 {
        return None;
    }
    if x >= 0 {
        return exp_nonneg_bounds(x as u64);
    }
    let ax = -x; // safe: x != i128::MIN and x < 0
    let (lo_pos, hi_pos) = exp_nonneg_bounds(ax as u64)?;
    let lo = BigRat::one().div(&hi_pos)?;
    let hi = BigRat::one().div(&lo_pos)?;
    Some((lo, hi))
}

/// Outward integer enclosure of `e^x` decided by [`ref_exp_bounds`].
/// Returns `None` when the rational interval does not decide the integers.
pub fn ref_exp_integer_enclosure(x: i128) -> Option<(i128, i128)> {
    if x < 0 {
        // 0 < e^x < 1 for every finite negative endpoint, including i128::MIN.
        return Some((0, 1));
    }
    let (lo, hi) = ref_exp_bounds(x)?;
    if x == 0 {
        return Some((1, 1));
    }
    if BigRat::interval_contains_integer(&lo, &hi) {
        return None;
    }
    let fl = lo.floor_i128()?;
    let ch = hi.ceil_i128()?;
    Some((fl, ch))
}

/// Integer square root (floor) by binary search, checked — harness-side exact
/// reference independent of the library's Newton implementation.
pub fn ref_isqrt(n: i128) -> Option<i128> {
    if n < 0 {
        return None;
    }
    let mut lo: i128 = 0;
    // 2^64 > floor(sqrt(i128::MAX)) ~ 1.30e19 (sqrt(2^127) = 2^63.5)
    let mut hi: i128 = 1i128 << 64;
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        // mid*mid <= n ?
        let ok = mid.checked_mul(mid).is_some_and(|sq| sq <= n);
        if ok {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(lo)
}

/// Outcome of one side of an `exp` containment check.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExpSide {
    /// Containment proven exactly from the rational bounds.
    Proven,
    /// A proven containment violation (the true value lies outside the
    /// result endpoint on the wrong side).
    Violation,
    /// The rational band does not decide this endpoint. Callers treat this
    /// as a failed check. There is no floating-point fallback.
    Undecided,
}

/// One-sided containment check for `exp` against exact rational bounds
/// `(lo, hi)` on the true value `t`.
///
/// - `want_le = true`: the result endpoint must satisfy `endpoint <= t`
///   (result lower endpoint).
/// - `want_le = false`: the result endpoint must satisfy `endpoint >= t`
///   (result upper endpoint).
pub fn exp_side_check(
    res_endpoint: i128,
    lo: &BigRat,
    hi: &BigRat,
    want_le: bool,
) -> Option<ExpSide> {
    // cmp_i128(v) returns v.cmp(self).
    let end_vs_lo = lo.cmp_i128(res_endpoint)?;
    let end_vs_hi = hi.cmp_i128(res_endpoint)?;
    if want_le {
        if end_vs_lo != Ordering::Greater {
            // endpoint <= lo <= t
            return Some(ExpSide::Proven);
        }
        if end_vs_hi == Ordering::Greater {
            // endpoint > hi >= t
            return Some(ExpSide::Violation);
        }
        Some(ExpSide::Undecided)
    } else if end_vs_hi != Ordering::Less {
        // endpoint >= hi >= t
        Some(ExpSide::Proven)
    } else if end_vs_lo == Ordering::Less {
        // endpoint < lo <= t
        Some(ExpSide::Violation)
    } else {
        Some(ExpSide::Undecided)
    }
}

/// Check one library `exp` result interval against the exact enclosure of
/// the endpoint values. Returns `Err` message on violation or undecided.
pub fn check_exp_containment(
    got_low: i128,
    got_high: i128,
    x_low: i128,
    x_high: i128,
) -> Result<(), String> {
    // Low side: got_low <= e^{x_low}
    if x_low < 0 {
        if got_low != 0 {
            return Err(format!(
                "exp low endpoint {got_low} != 0 for negative x={x_low}"
            ));
        }
    } else {
        let (lo, hi) = ref_exp_bounds(x_low).ok_or_else(|| {
            format!("ref_exp_bounds({x_low}) returned None on the supported domain")
        })?;
        match exp_side_check(got_low, &lo, &hi, true) {
            Some(ExpSide::Proven) => {}
            Some(ExpSide::Violation) => {
                return Err(format!("exp low {got_low} lies above e^{x_low}"));
            }
            _ => {
                return Err(format!(
                    "exp low {got_low} undecided against exact bounds at x={x_low}"
                ));
            }
        }
    }
    // High side: got_high >= e^{x_high}
    if x_high < 0 {
        if got_high != 1 {
            return Err(format!(
                "exp high endpoint {got_high} != 1 for negative x={x_high}"
            ));
        }
    } else {
        let (lo, hi) = ref_exp_bounds(x_high).ok_or_else(|| {
            format!("ref_exp_bounds({x_high}) returned None on the supported domain")
        })?;
        match exp_side_check(got_high, &lo, &hi, false) {
            Some(ExpSide::Proven) => {}
            Some(ExpSide::Violation) => {
                return Err(format!("exp high {got_high} lies below e^{x_high}"));
            }
            _ => {
                return Err(format!(
                    "exp high {got_high} undecided against exact bounds at x={x_high}"
                ));
            }
        }
    }
    Ok(())
}
