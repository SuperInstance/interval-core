// Function operations on intervals: sqrt, integer power, exp.
//
// All computed with checked integer arithmetic and outward rounding; no floats.

use crate::arith::{ratio_floor_ceil, IntervalError};
use crate::Interval;

/// Scale factor for the `exp` series: values are carried as `e^x * EXP_SCALE`
/// integers. `1e17` keeps the outward enclosure inside one integer unit on
/// every endpoint in `0..=46` (the `1e12` scale did not: at `x = 46` the
/// integer width reached 6200). The largest intermediate measured on that
/// domain is below `i128::MAX`.
const EXP_SCALE: i128 = 100_000_000_000_000_000; // 1e17

/// Largest integer endpoint accepted by `exp`.
/// `e^46 ~= 9.50e19` and the scaled value `e^46 * 1e17 ~= 9.50e36` both fit
/// in `i128`. The domain ends at 46 so the scaled upper bound stays well
/// below `i128::MAX`.
const EXP_MAX_X: i128 = 46;

/// Exact integer square root: `floor(sqrt(n))` for `n >= 0`, via Newton
/// iteration started at `2^64 - 1`, which is `>= floor(sqrt(i128::MAX))`.
///
/// Invariant: every iterate stays `>= isqrt(n)` (AM-GM; truncation of `n/x`
/// can lower the bound by at most half a unit, and `x + floor(n/x) >= 2s`
/// whenever `x >= s = isqrt(n)`), so at the stopping point `y >= x` we have
/// `x^2 <= n` and `x >= isqrt(n)`, i.e. `x == isqrt(n)` exactly.
fn isqrt(n: i128) -> i128 {
    if n <= 1 {
        return n.max(0);
    }
    let mut x: i128 = (1i128 << 64) - 1;
    loop {
        // x <= 2^64-1 throughout and n/x <= i128::MAX/(2^64-1) ~ 9.6e18,
        // so x + n/x never approaches i128::MAX.
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Outward `(down, up)` bounds of `e^x * EXP_SCALE` for `0 <= x <= EXP_MAX_X`,
/// from the Taylor series with every term rounded outward.
///
/// Terms are positive: `down` accumulates floors, `up` accumulates ceils, so
/// `down <= e^x * EXP_SCALE <= up` exactly. The loop stops once the upper term
/// bound is at most `STOP` scale units and adds a rigorous geometric tail:
/// with counter `k` (so `term_up` bounds `term_{k-1}`) and ratios `x/j < 1`
/// for `j >= k`, the remaining tail is at most `term_up * x / (k - x)` scale
/// units (ceil'd). Exit implies `k > x`: while `k <= x` the terms are
/// non-decreasing, so `term_up >= EXP_SCALE > STOP` keeps the loop running.
/// For `x <= 46` the terms fall below `STOP` by `k ~ 105 << MAX_TERMS`.
fn exp_series_scaled(x: i128) -> Result<(i128, i128), IntervalError> {
    const STOP: i128 = 1024; // scale units; tail guard stays ~2.5e3 here
    const MAX_TERMS: i128 = 4096;
    let mut sum_down: i128 = EXP_SCALE;
    let mut sum_up: i128 = EXP_SCALE;
    let mut term_down: i128 = EXP_SCALE;
    let mut term_up: i128 = EXP_SCALE;
    let mut k: i128 = 1;
    while term_up > STOP {
        if k > MAX_TERMS {
            // Unreachable for x <= 46 (terms vanish by k ~ 105); defensive.
            return Err(IntervalError::Overflow);
        }
        // next term = prev term * x / k, rounded outward per side.
        let prod_d = term_down.checked_mul(x).ok_or(IntervalError::Overflow)?;
        let next_down = prod_d / k; // truncated == floor (positive)
        let prod_u = term_up.checked_mul(x).ok_or(IntervalError::Overflow)?;
        let next_up = (prod_u + (k - 1)) / k; // ceil division (positive)
        sum_down = sum_down
            .checked_add(next_down)
            .ok_or(IntervalError::Overflow)?;
        sum_up = sum_up.checked_add(next_up).ok_or(IntervalError::Overflow)?;
        term_down = next_down;
        term_up = next_up;
        k += 1;
    }
    // Rigorous tail: tail <= term_up * x / (k - x), ceil'd to integer units.
    let tail_den = match k.checked_sub(x) {
        Some(d) if d > 0 => d,
        _ => return Err(IntervalError::Overflow), // unreachable: k > x at exit
    };
    let tail_num = term_up.checked_mul(x).ok_or(IntervalError::Overflow)?;
    let tail_guard = (tail_num + (tail_den - 1)) / tail_den; // ceil division
    sum_up = sum_up
        .checked_add(tail_guard)
        .ok_or(IntervalError::Overflow)?;
    Ok((sum_down, sum_up))
}

/// `a^e` for `e >= 1` by binary exponentiation, checked at every step.
///
/// An intermediate overflow implies the true `a^e` itself leaves `i128`: for
/// `|a| >= 2` any overflowing intermediate `a^(2^j)` is a factor of (or at
/// least magnitude-dominated by) a remaining higher power that must still be
/// multiplied in, and for `|a| <= 1` nothing overflows. The error direction
/// therefore follows the true result's sign: even exponent -> positive ->
/// `Overflow`; odd -> sign of `a`.
fn pow_endpoint(a: i128, e: u32) -> Result<i128, IntervalError> {
    let mut result: i128 = 1;
    let mut base = a;
    let mut exp = e;
    loop {
        if exp & 1 == 1 {
            result = result
                .checked_mul(base)
                .ok_or_else(|| pow_overflow_dir(a, e))?;
        }
        exp >>= 1;
        if exp == 0 {
            return Ok(result);
        }
        base = base
            .checked_mul(base)
            .ok_or_else(|| pow_overflow_dir(a, e))?;
    }
}

#[inline]
fn pow_overflow_dir(a: i128, e: u32) -> IntervalError {
    if e % 2 == 0 {
        IntervalError::Overflow
    } else if a < 0 {
        IntervalError::Underflow
    } else {
        IntervalError::Overflow
    }
}

/// Exact image hull of `x^e` (`e >= 1`) over the interval: odd `e` is
/// monotone (`[a^e, b^e]`); even `e` takes the endpoint-power hull and
/// inserts 0 when `0` lies inside.
fn pow_interval_pos(x: Interval, e: u32) -> Result<Interval, IntervalError> {
    let (a, b) = (x.low, x.high);
    let pow_a = pow_endpoint(a, e)?;
    let pow_b = pow_endpoint(b, e)?;
    if e % 2 == 0 {
        let hi = if pow_a > pow_b { pow_a } else { pow_b };
        let lo = if a <= 0 && b >= 0 {
            0
        } else if pow_a < pow_b {
            pow_a
        } else {
            pow_b
        };
        Ok(Interval { low: lo, high: hi })
    } else {
        Ok(Interval {
            low: pow_a,
            high: pow_b,
        })
    }
}

impl Interval {
    /// Outward square root of the real image `{sqrt(x) : x in self}`.
    ///
    /// - Empty input -> empty.
    /// - `high < 0` -> empty (no real square roots).
    /// - Otherwise the low endpoint is clamped to 0; the result is
    ///   `[floor(sqrt(low)), ceil(sqrt(high))]` with exact integer roots
    ///   (`isqrt` is the floor; a perfect square needs no `+1`).
    pub fn sqrt(self) -> Result<Interval, IntervalError> {
        if self.is_empty() {
            return Ok(Interval::empty());
        }
        if self.high < 0 {
            return Ok(Interval::empty());
        }
        let lo = if self.low < 0 { 0 } else { self.low };
        let root_lo = isqrt(lo);
        let root_hi_floor = isqrt(self.high);
        let root_hi = if root_hi_floor * root_hi_floor == self.high {
            root_hi_floor
        } else {
            root_hi_floor + 1 // safe: floor(sqrt(i128::MAX)) << i128::MAX
        };
        Ok(Interval {
            low: root_lo,
            high: root_hi,
        })
    }

    /// Outward integer power `self^n` for a signed integer exponent.
    ///
    /// - Empty input -> empty.
    /// - `n == 0` -> `[1, 1]` (convention `x^0 = 1`, including at 0; documented).
    /// - `n > 0`: exact image hull (odd `n` monotone, even `n` inserts 0); exact on
    ///   integers, no rounding.
    /// - `n < 0`: requires `0 not in [a, b]` (else `DivByZero`); computed as
    ///   `[1, 1] / self^|n|` with outward division.
    pub fn pow_int(self, n: i32) -> Result<Interval, IntervalError> {
        if self.is_empty() {
            return Ok(Interval::empty());
        }
        if n == 0 {
            return Ok(Interval { low: 1, high: 1 });
        }
        if n < 0 {
            if self.low <= 0 && self.high >= 0 {
                return Err(IntervalError::DivByZero);
            }
            let m = n.unsigned_abs(); // u32: handles i32::MIN without wrapping
            let p = pow_interval_pos(self, m)?;
            Interval { low: 1, high: 1 }.div(p)
        } else {
            pow_interval_pos(self, n as u32)
        }
    }

    /// Outward `exp` of the interval (exp is monotone, so the image is
    /// `[e^low, e^high]`, rounded outward to integers).
    ///
    /// - Empty input -> empty.
    /// - `high > EXP_MAX_X (46)` -> `Overflow` (the true value leaves `i128`).
    /// - Endpoints `< 0` quantize exactly: `floor(e^x) = 0` and `ceil(e^x) = 1`
    ///   for `x < 0` (documented format limit: results finer than 1.0).
    /// - Endpoints in `[0, 46]` use the outward Taylor series at scale 1e17;
    ///   final endpoints are floor/ceil of the scaled bounds, so the result
    ///   always contains the true image regardless of series error.
    pub fn exp(self) -> Result<Interval, IntervalError> {
        if self.is_empty() {
            return Ok(Interval::empty());
        }
        if self.high > EXP_MAX_X {
            return Err(IntervalError::Overflow);
        }
        let low = if self.low < 0 {
            0
        } else {
            let (down, _up) = exp_series_scaled(self.low)?;
            ratio_floor_ceil(down, EXP_SCALE)?.0
        };
        let high = if self.high < 0 {
            1
        } else {
            let (_down, up) = exp_series_scaled(self.high)?;
            ratio_floor_ceil(up, EXP_SCALE)?.1
        };
        Ok(Interval { low, high })
    }
}
