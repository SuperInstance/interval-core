// Set operations on intervals: hull, narrow, intersection, negation.

use crate::arith::IntervalError;
use crate::Interval;

impl Interval {
    /// Smallest interval containing both `self` and `other`:
    /// `[min(low), max(high)]`. Entire-ness is preserved automatically
    /// (`hull(x, entire) == entire`).
    #[inline]
    pub fn hull(self, other: Interval) -> Interval {
        // Empty operands contribute nothing to the hull.
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let low = if self.low < other.low {
            self.low
        } else {
            other.low
        };
        let high = if self.high > other.high {
            self.high
        } else {
            other.high
        };
        Interval { low, high }
    }

    /// Conservative refinement of `self` by `other`: returns `self ∩ other`
    /// when that intersection is non-empty, otherwise `self` unchanged.
    ///
    /// This is a *narrowing* operator: it never empties `self` and never moves
    /// an endpoint outward, so `narrow(x, y) ⊆ x` always holds. Pairing it
    /// with [`Interval::hull`] gives the `narrow <= id <= hull` sandwich.
    pub fn narrow(self, other: Interval) -> Interval {
        let inter = self.intersect(other);
        if inter.is_empty() {
            self
        } else {
            inter
        }
    }

    /// Set intersection `[max(low), min(high)]`; empty when the boxes are
    /// disjoint. Infallible (the empty interval is first-class).
    #[inline]
    pub fn intersect(self, other: Interval) -> Interval {
        let low = if self.low > other.low {
            self.low
        } else {
            other.low
        };
        let high = if self.high < other.high {
            self.high
        } else {
            other.high
        };
        Interval { low, high }
    }

    /// Pointwise negation: `[-high, -low]`, exact (`neg(neg(x)) == x`).
    ///
    /// `IntervalError::Overflow` when the (non-empty) interval contains
    /// `i128::MIN`: its negation `+2^127` leaves the endpoint type, and
    /// wrapping it to `i128::MIN` would violate the never-silent-wrap rule.
    #[allow(clippy::should_implement_trait)] // Result-returning inherent method; std operators would need a different Output type
    pub fn neg(self) -> Result<Interval, IntervalError> {
        if !self.is_empty() && (self.low == i128::MIN || self.high == i128::MIN) {
            return Err(IntervalError::Overflow);
        }
        Ok(Interval {
            low: -self.high,
            high: -self.low,
        })
    }

    /// True when every value of `self` also belongs to `other`
    /// (`self ⊆ other`). An empty interval is a subset of everything.
    #[inline]
    pub fn is_subset_of(self, other: Interval) -> bool {
        self.is_empty() || (self.low >= other.low && self.high <= other.high)
    }
}
