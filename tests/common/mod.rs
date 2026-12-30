//! Shared test-harness reference: exact rationals, SplitMix64, and the
//! outward-rounding conformance checks.
//!
//! Test-only code: std (and f64 for the documented `exp` tolerance fallback)
//! is allowed here; the library itself stays `no_std` and float-free.

#![allow(dead_code)]

use core::cmp::Ordering;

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

/// Exact rational bounds `[lo, hi]` on `e^x` for `|x| <= 7` via Taylor partial
/// sums with a rigorous geometric tail bound (N = 30 terms; tail <= t_31/(1-r),
/// r = x/32 < 1). For `x < 0` the bounds are inverted reciprocals.
pub fn ref_exp_bounds(x: i128) -> Option<(Rat, Rat)> {
    const N: i128 = 30;
    let ax = if x < 0 { -x } else { x };
    if ax > 7 {
        return None;
    }
    let mut term = Rat::int(1);
    let mut sum = Rat::int(1);
    let mut k: i128 = 1;
    while k <= N {
        term = term.mul(&Rat::new(ax, k)?)?;
        sum = sum.add(&term)?;
        k += 1;
    }
    // tail <= term_{N+1} * 1/(1 - x/(N+2)), term_{N+1} = term_N * x/(N+1)
    let t_next = term.mul(&Rat::new(ax, N + 1)?)?;
    let r = Rat::new(ax, N + 2)?;
    let one = Rat::int(1);
    let one_minus_r = one.sub(&r)?;
    if one_minus_r.is_zero() || one_minus_r.cmp(&Rat::int(0))? != Ordering::Greater {
        return None;
    }
    let tail = t_next.div(&one_minus_r)?;
    let hi_pos = sum.add(&tail)?;
    if x >= 0 {
        Some((sum, hi_pos))
    } else {
        let lo = one.div(&hi_pos)?;
        let hi = one.div(&sum)?;
        Some((lo, hi))
    }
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
    /// Inconclusive middle band: the endpoint lies inside the rational band
    /// `(lo, hi]` (width ~2.4e-8), so only when the true value sits within
    /// that width of an integer boundary. Callers fall back to the f64
    /// margin check here.
    Band,
}

/// One-sided containment check for `exp` against exact rational bounds
/// `(lo, hi)` on the true value `t`.
///
/// - `want_le = true`: the result endpoint must satisfy `endpoint <= t`
///   (result lower endpoint).
/// - `want_le = false`: the result endpoint must satisfy `endpoint >= t`
///   (result upper endpoint).
pub fn exp_side_check(res_endpoint: i128, lo: &Rat, hi: &Rat, want_le: bool) -> Option<ExpSide> {
    let r = Rat::int(res_endpoint);
    let c_lo = r.cmp(lo)?;
    let c_hi = r.cmp(hi)?;
    if want_le {
        if c_lo != Ordering::Greater {
            // endpoint <= lo <= t
            return Some(ExpSide::Proven);
        }
        if c_hi == Ordering::Greater {
            // endpoint > hi >= t: true value below the lower endpoint
            return Some(ExpSide::Violation);
        }
        Some(ExpSide::Band)
    } else if c_hi != Ordering::Less {
        // endpoint >= hi >= t
        Some(ExpSide::Proven)
    } else if c_lo == Ordering::Less {
        // endpoint < lo <= t: true value above the upper endpoint
        Some(ExpSide::Violation)
    } else {
        Some(ExpSide::Band)
    }
}

/// f64 margin fallback for `ExpSide::Band` cases. `v = exp(x)` in f64 has
/// relative error ~1e-15; the margin below is ~1000x that and still orders
/// of magnitude below the 1.0 integer granularity, so a real under-approximation
/// (>= 1 unit) cannot hide. This check is [measured], not [proved].
pub fn exp_band_ok(res_endpoint: i128, x: i128, want_le: bool) -> bool {
    let v = (x as f64).exp();
    let margin = if v.abs() * 1e-12 > 1e-9 {
        v.abs() * 1e-12
    } else {
        1e-9
    };
    let e = res_endpoint as f64;
    if want_le {
        e <= v + margin
    } else {
        e >= v - margin
    }
}
