//! # interval-core
//!
//! Checked `i128` interval arithmetic with **outward (directed) rounding**, typed
//! status errors, and first-class empty / entire intervals.
//!
//! - `#![no_std]` by default, **zero external dependencies**, `#![forbid(unsafe_code)]`.
//! - Endpoints are plain `i128` integers (the "wide-int" choice, see below). Every
//!   operation rounds **outward** using checked integer arithmetic only; the
//!   library contains no floating point (the test suite uses an `f64` `exp`
//!   margin fallback for its `exp` band cases).
//! - Failures are typed ([`IntervalError`]): `Overflow`, `Underflow`,
//!   `DivByZero`, `Inconsistent`. Nothing wraps silently: operations return
//!   `Result<Interval, IntervalError>`.
//!
//! ## Endpoint representation (documented choice)
//!
//! An endpoint is an exact `i128` integer. We deliberately chose *wide integers*
//! over exact rationals (num/den pairs):
//!
//! - `add` / `sub` / `mul` / integer `pow` are exact on integers — no rounding at all.
//! - `div` and `sqrt` of integers are generally irrational; result endpoints are the
//!   outward integer rounding (floor of the true lower bound, ceil of the true upper
//!   bound) computed with checked integer arithmetic (`div`: truncated division with
//!   remainder correction; `sqrt`: Newton integer root). The enclosure is therefore
//!   always a superset of the true image, at the cost of up to 1 unit of width per
//!   division/sqrt endpoint.
//!
//! Consequence: results finer than 1.0 (e.g. `sqrt(2)` endpoints, tiny `exp`
//! values) are quantized to integers; this is a documented format limit, not a bug.
//!
//! ## Empty and entire
//!
//! - `Interval::entire()` = `[i128::MIN, i128::MAX]` — every representable value.
//! - The empty interval is represented by `low > high` (constructed only via
//!   `Interval::empty()`); `is_empty()` reports it. Operations on an empty operand
//!   yield the empty interval, except where a typed error applies first (see each
//!   method).
//!
//! ## Division by an interval containing zero
//!
//! `[a,b] / [c,d]` with `0 ∈ [c,d]` is rejected with `IntervalError::DivByZero`
//! rather than silently returning `entire()`; call `Interval::entire()` explicitly
//! if unboundedness is what you mean. An empty dividend short-circuits to empty
//! before the zero check.
//!
//! `sqrt` follows real-image semantics: if the input's high endpoint is negative
//! the image is empty (result: empty); otherwise the low endpoint is clamped to 0
//! before rooting.
//!
//! ## Example
//!
//! ```
//! use interval_core::Interval;
//! let a = Interval::new(1, 3).unwrap();
//! let b = Interval::new(4, 6).unwrap();
//! let s = a.add(b).unwrap(); // [5, 9] exact
//! let d = a.div(b).unwrap(); // [0, 1]: outward of [1/6, 3/4]
//! let e = Interval::empty();
//! assert!(a.intersect(e).is_empty());
//! ```

#![no_std]
#![forbid(unsafe_code)]

mod arith;
mod funcs;
mod sets;

pub use crate::arith::IntervalError;

/// A closed real interval `[low, high]` with `i128` endpoints.
///
/// Invariant: `low <= high`, except for the empty interval (constructed only via
/// [`Interval::empty`]), which satisfies `low > high`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    /// Lower endpoint.
    pub low: i128,
    /// Upper endpoint.
    pub high: i128,
}

impl Interval {
    /// Construct `[low, high]`. Returns [`IntervalError::Inconsistent`] when
    /// `low > high` (use [`Interval::empty`] for the empty interval).
    #[inline]
    pub fn new(low: i128, high: i128) -> Result<Interval, IntervalError> {
        if low > high {
            Err(IntervalError::Inconsistent)
        } else {
            Ok(Interval { low, high })
        }
    }

    /// The empty interval (no real value). Represented by `low > high`.
    #[inline]
    pub const fn empty() -> Interval {
        Interval { low: 1, high: 0 }
    }

    /// The entire interval `[i128::MIN, i128::MAX]`.
    #[inline]
    pub const fn entire() -> Interval {
        Interval {
            low: i128::MIN,
            high: i128::MAX,
        }
    }

    /// True when this interval contains no value.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.low > self.high
    }

    /// True when this interval is `[i128::MIN, i128::MAX]`.
    #[inline]
    pub const fn is_entire(&self) -> bool {
        self.low == i128::MIN && self.high == i128::MAX
    }

    /// True when `v` lies within `[low, high]`.
    #[inline]
    pub const fn contains(&self, v: i128) -> bool {
        !self.is_empty() && v >= self.low && v <= self.high
    }

    /// Width `high - low` (0 for a degenerate interval). Saturates at `i128::MAX`
    /// for intervals whose endpoints span beyond the subtractable range; never
    /// wraps.
    pub fn width(&self) -> i128 {
        if self.is_empty() {
            0
        } else if self.low < 0 && self.high > 0 && self.high - self.low < 0 {
            i128::MAX
        } else {
            self.high - self.low
        }
    }
}
