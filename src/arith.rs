// Arithmetic operations with outward (directed) rounding and typed errors.

use crate::Interval;

/// Typed failure status. Every operation reports failures through this type;
/// nothing wraps or saturates silently.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IntervalError {
    /// A computed endpoint exceeded `i128::MAX`.
    Overflow,
    /// A computed endpoint fell below `i128::MIN`.
    Underflow,
    /// Division by an interval containing zero (with a non-empty dividend).
    DivByZero,
    /// Inconsistent input or construction (e.g. `low > high` passed to
    /// [`Interval::new`]).
    Inconsistent,
}

impl core::fmt::Display for IntervalError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let s = match self {
            IntervalError::Overflow => "interval endpoint overflow (exceeds i128::MAX)",
            IntervalError::Underflow => "interval endpoint underflow (below i128::MIN)",
            IntervalError::DivByZero => "division by an interval containing zero",
            IntervalError::Inconsistent => "inconsistent interval endpoints (low > high)",
        };
        f.write_str(s)
    }
}

/// Exact `(floor(a/b), ceil(a/b))` for the rational `a/b` with `b != 0`.
///
/// Uses truncated division plus remainder-sign correction, so the result is the
/// tightest integer enclosure of the true rational. The only `checked_div`
/// failure (`i128::MIN / -1`, true value `+2^127`) is reported as `Overflow`.
pub(crate) fn ratio_floor_ceil(a: i128, b: i128) -> Result<(i128, i128), IntervalError> {
    let t = match a.checked_div(b) {
        Some(v) => v,
        None => return Err(IntervalError::Overflow),
    };
    let rem = match t.checked_mul(b) {
        Some(p) => match a.checked_sub(p) {
            Some(r) => r,
            None => return Err(IntervalError::Overflow),
        },
        None => return Err(IntervalError::Overflow),
    };
    if rem == 0 {
        // exact quotient
        return Ok((t, t));
    }
    if (a < 0) == (b < 0) {
        // rem/b in (0, 1): floor = t, ceil = t + 1
        let c = match t.checked_add(1) {
            Some(v) => v,
            None => return Err(IntervalError::Overflow),
        };
        Ok((t, c))
    } else {
        // rem/b in (-1, 0): floor = t - 1, ceil = t
        let f = match t.checked_sub(1) {
            Some(v) => v,
            None => return Err(IntervalError::Underflow),
        };
        Ok((f, t))
    }
}

impl Interval {
    /// Outward interval addition: `[a.low + b.low, a.high + b.high]`.
    ///
    /// Exact on integers (no rounding). An empty operand yields the empty
    /// interval. Endpoint arithmetic beyond `i128` yields
    /// [`IntervalError::Overflow`] (above `i128::MAX`) or
    /// [`IntervalError::Underflow`] (below `i128::MIN`).
    #[allow(clippy::should_implement_trait)] // Result-returning inherent method; std operators would need a different Output type
    pub fn add(self, other: Interval) -> Result<Interval, IntervalError> {
        if self.is_empty() || other.is_empty() {
            return Ok(Interval::empty());
        }
        let low = match self.low.checked_add(other.low) {
            Some(v) => v,
            None => return Err(IntervalError::Underflow),
        };
        let high = match self.high.checked_add(other.high) {
            Some(v) => v,
            None => return Err(IntervalError::Overflow),
        };
        Ok(Interval { low, high })
    }

    /// Outward interval subtraction: `[a.low - b.high, a.high - b.low]`.
    ///
    /// Exact on integers. An empty operand yields the empty interval.
    #[allow(clippy::should_implement_trait)] // Result-returning inherent method; std operators would need a different Output type
    pub fn sub(self, other: Interval) -> Result<Interval, IntervalError> {
        if self.is_empty() || other.is_empty() {
            return Ok(Interval::empty());
        }
        let low = match self.low.checked_sub(other.high) {
            Some(v) => v,
            None => return Err(IntervalError::Underflow),
        };
        let high = match self.high.checked_sub(other.low) {
            Some(v) => v,
            None => return Err(IntervalError::Overflow),
        };
        Ok(Interval { low, high })
    }

    /// Outward interval multiplication: the hull of the four endpoint products.
    ///
    /// Exact on integers when all four products fit in `i128`; otherwise
    /// [`IntervalError::Overflow`] (positive-side product) or
    /// [`IntervalError::Underflow`] (negative-side product). An empty operand
    /// yields the empty interval.
    #[allow(clippy::should_implement_trait)] // Result-returning inherent method; std operators would need a different Output type
    pub fn mul(self, other: Interval) -> Result<Interval, IntervalError> {
        if self.is_empty() || other.is_empty() {
            return Ok(Interval::empty());
        }
        let pairs = [
            (self.low, other.low),
            (self.low, other.high),
            (self.high, other.low),
            (self.high, other.high),
        ];
        let mut low = i128::MAX;
        let mut high = i128::MIN;
        for (a, b) in pairs {
            match a.checked_mul(b) {
                Some(v) => {
                    if v < low {
                        low = v;
                    }
                    if v > high {
                        high = v;
                    }
                }
                None => {
                    // Magnitude overflow: negative true product -> underflow,
                    // positive true product -> overflow.
                    return Err(if (a < 0) != (b < 0) {
                        IntervalError::Underflow
                    } else {
                        IntervalError::Overflow
                    });
                }
            }
        }
        Ok(Interval { low, high })
    }

    /// Outward interval division `self / other`.
    ///
    /// - Empty dividend or empty divisor -> empty interval (checked first).
    /// - Divisor containing zero (non-empty dividend) ->
    ///   [`IntervalError::DivByZero`].
    /// - Otherwise the exact rational image is enclosed by the tightest integer
    ///   interval: `low` = floor of the minimum endpoint ratio, `high` = ceil of
    ///   the maximum endpoint ratio (floor/ceil are monotone, so min-of-floors
    ///   and max-of-ceils over the four ratios are exactly those).
    #[allow(clippy::should_implement_trait)] // Result-returning inherent method; std operators would need a different Output type
    pub fn div(self, other: Interval) -> Result<Interval, IntervalError> {
        if self.is_empty() || other.is_empty() {
            return Ok(Interval::empty());
        }
        if other.low <= 0 && other.high >= 0 {
            return Err(IntervalError::DivByZero);
        }
        let pairs = [
            (self.low, other.low),
            (self.low, other.high),
            (self.high, other.low),
            (self.high, other.high),
        ];
        let mut low = i128::MAX;
        let mut high = i128::MIN;
        for (a, b) in pairs {
            let (f, c) = ratio_floor_ceil(a, b)?;
            if f < low {
                low = f;
            }
            if c > high {
                high = c;
            }
        }
        Ok(Interval { low, high })
    }
}
