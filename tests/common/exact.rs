//! Test-only exact integers and rationals, wider than `i128`.
//!
//! Used only by the harness. The library stays `no_std` and allocation-free.

use core::cmp::Ordering;

/// Unsigned integer, little-endian `u64` limbs, no trailing zero limbs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigUint {
    limbs: Vec<u64>,
}

impl BigUint {
    pub fn zero() -> BigUint {
        BigUint { limbs: Vec::new() }
    }

    pub fn one() -> BigUint {
        BigUint { limbs: vec![1] }
    }

    pub fn from_u64(v: u64) -> BigUint {
        if v == 0 {
            BigUint::zero()
        } else {
            BigUint { limbs: vec![v] }
        }
    }

    pub fn from_u128(v: u128) -> BigUint {
        if v == 0 {
            return BigUint::zero();
        }
        let lo = v as u64;
        let hi = (v >> 64) as u64;
        if hi == 0 {
            BigUint { limbs: vec![lo] }
        } else {
            BigUint {
                limbs: vec![lo, hi],
            }
        }
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn cmp_big(&self, other: &BigUint) -> Ordering {
        match self.limbs.len().cmp(&other.limbs.len()) {
            Ordering::Equal => {
                for i in (0..self.limbs.len()).rev() {
                    match self.limbs[i].cmp(&other.limbs[i]) {
                        Ordering::Equal => {}
                        other_ord => return other_ord,
                    }
                }
                Ordering::Equal
            }
            other_ord => other_ord,
        }
    }

    pub fn add(&self, other: &BigUint) -> BigUint {
        let n = self.limbs.len().max(other.limbs.len());
        let mut limbs = Vec::with_capacity(n + 1);
        let mut carry = 0u128;
        for i in 0..n {
            let a = *self.limbs.get(i).unwrap_or(&0) as u128;
            let b = *other.limbs.get(i).unwrap_or(&0) as u128;
            let sum = a + b + carry;
            limbs.push(sum as u64);
            carry = sum >> 64;
        }
        if carry != 0 {
            limbs.push(carry as u64);
        }
        let mut out = BigUint { limbs };
        out.trim();
        out
    }

    /// `self - other`. Caller guarantees `self >= other`.
    pub fn sub(&self, other: &BigUint) -> BigUint {
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0u128;
        for (i, &limb) in self.limbs.iter().enumerate() {
            let a = limb as u128;
            let b = *other.limbs.get(i).unwrap_or(&0) as u128;
            let (diff, next_borrow) = if a >= b + borrow {
                (a - b - borrow, 0)
            } else {
                (a + (1u128 << 64) - b - borrow, 1)
            };
            limbs.push(diff as u64);
            borrow = next_borrow;
        }
        debug_assert_eq!(borrow, 0);
        let mut out = BigUint { limbs };
        out.trim();
        out
    }

    pub fn mul(&self, other: &BigUint) -> BigUint {
        if self.is_zero() || other.is_zero() {
            return BigUint::zero();
        }
        let mut limbs = vec![0u64; self.limbs.len() + other.limbs.len()];
        for (i, &left) in self.limbs.iter().enumerate() {
            let mut carry = 0u128;
            for (j, &right) in other.limbs.iter().enumerate() {
                let idx = i + j;
                let prod = (left as u128) * (right as u128) + (limbs[idx] as u128) + carry;
                limbs[idx] = prod as u64;
                carry = prod >> 64;
            }
            let mut k = i + other.limbs.len();
            while carry != 0 {
                if k == limbs.len() {
                    limbs.push(0);
                }
                let sum = (limbs[k] as u128) + carry;
                limbs[k] = sum as u64;
                carry = sum >> 64;
                k += 1;
            }
        }
        let mut out = BigUint { limbs };
        out.trim();
        out
    }

    pub fn mul_u64(&self, v: u64) -> BigUint {
        self.mul(&BigUint::from_u64(v))
    }

    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&last) => (self.limbs.len() - 1) * 64 + (64 - last.leading_zeros() as usize),
        }
    }

    fn bit(&self, i: usize) -> bool {
        let limb = i / 64;
        let off = i % 64;
        match self.limbs.get(limb) {
            Some(&w) => ((w >> off) & 1) == 1,
            None => false,
        }
    }

    fn shl1(&self) -> BigUint {
        if self.is_zero() {
            return BigUint::zero();
        }
        let mut limbs = Vec::with_capacity(self.limbs.len() + 1);
        let mut carry = 0u64;
        for &limb in &self.limbs {
            limbs.push((limb << 1) | carry);
            carry = limb >> 63;
        }
        if carry != 0 {
            limbs.push(carry);
        }
        BigUint { limbs }
    }

    fn set_bit0(&mut self) {
        if self.limbs.is_empty() {
            self.limbs.push(1);
        } else {
            self.limbs[0] |= 1;
        }
    }

    /// Quotient and remainder. `den` must be non-zero.
    pub fn div_rem(&self, den: &BigUint) -> (BigUint, BigUint) {
        assert!(!den.is_zero(), "division by zero");
        if self.cmp_big(den) == Ordering::Less {
            return (BigUint::zero(), self.clone());
        }
        let mut quot = BigUint::zero();
        let mut rem = BigUint::zero();
        let bits = self.bit_len();
        let mut i = bits;
        while i > 0 {
            i -= 1;
            rem = rem.shl1();
            if self.bit(i) {
                rem.set_bit0();
            }
            quot = quot.shl1();
            if rem.cmp_big(den) != Ordering::Less {
                rem = rem.sub(den);
                quot.set_bit0();
            }
        }
        quot.trim();
        rem.trim();
        (quot, rem)
    }

    pub fn gcd(mut a: BigUint, mut b: BigUint) -> BigUint {
        while !b.is_zero() {
            let (_, r) = a.div_rem(&b);
            a = b;
            b = r;
        }
        a
    }

    /// Convert to `i128` when the value fits.
    pub fn to_i128(&self) -> Option<i128> {
        if self.limbs.len() > 2 {
            return None;
        }
        let lo = *self.limbs.first().unwrap_or(&0) as u128;
        let hi = *self.limbs.get(1).unwrap_or(&0) as u128;
        let v = lo | (hi << 64);
        if v > i128::MAX as u128 {
            None
        } else {
            Some(v as i128)
        }
    }
}

/// Non-negative rational `num/den` in lowest terms, `den > 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigRat {
    num: BigUint,
    den: BigUint,
}

impl BigRat {
    pub fn new(num: BigUint, den: BigUint) -> Option<BigRat> {
        if den.is_zero() {
            return None;
        }
        if num.is_zero() {
            return Some(BigRat {
                num: BigUint::zero(),
                den: BigUint::one(),
            });
        }
        let g = BigUint::gcd(num.clone(), den.clone());
        let (num, _) = num.div_rem(&g);
        let (den, _) = den.div_rem(&g);
        Some(BigRat { num, den })
    }

    pub fn from_u64(v: u64) -> BigRat {
        BigRat {
            num: BigUint::from_u64(v),
            den: BigUint::one(),
        }
    }

    pub fn zero() -> BigRat {
        BigRat::from_u64(0)
    }

    pub fn one() -> BigRat {
        BigRat::from_u64(1)
    }

    pub fn add(&self, other: &BigRat) -> BigRat {
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        BigRat::new(num, den).expect("denominators stay positive")
    }

    pub fn mul(&self, other: &BigRat) -> BigRat {
        BigRat::new(self.num.mul(&other.num), self.den.mul(&other.den))
            .expect("denominators stay positive")
    }

    pub fn mul_u64_ratio(&self, num: u64, den: u64) -> BigRat {
        BigRat::new(self.num.mul_u64(num), self.den.mul_u64(den))
            .expect("denominators stay positive")
    }

    pub fn div(&self, other: &BigRat) -> Option<BigRat> {
        if other.num.is_zero() {
            return None;
        }
        BigRat::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }

    pub fn recip(&self) -> Option<BigRat> {
        if self.num.is_zero() {
            return None;
        }
        BigRat::new(self.den.clone(), self.num.clone())
    }

    pub fn cmp_rat(&self, other: &BigRat) -> Ordering {
        let lhs = self.num.mul(&other.den);
        let rhs = other.num.mul(&self.den);
        lhs.cmp_big(&rhs)
    }

    /// Compare this rational with an integer endpoint.
    pub fn cmp_i128(&self, v: i128) -> Option<Ordering> {
        if v < 0 {
            // Every non-negative rational is greater than a negative integer.
            return Some(Ordering::Less);
        }
        let vv = BigUint::from_u128(v as u128);
        let lhs = vv.mul(&self.den);
        Some(lhs.cmp_big(&self.num))
    }

    pub fn floor_i128(&self) -> Option<i128> {
        let (q, _) = self.num.div_rem(&self.den);
        q.to_i128()
    }

    pub fn ceil_i128(&self) -> Option<i128> {
        let (q, r) = self.num.div_rem(&self.den);
        let f = q.to_i128()?;
        if r.is_zero() {
            Some(f)
        } else {
            f.checked_add(1)
        }
    }

    /// True when some integer `m` satisfies `lo <= m <= hi`.
    pub fn interval_contains_integer(lo: &BigRat, hi: &BigRat) -> bool {
        match (lo.ceil_i128(), hi.floor_i128()) {
            (Some(c), Some(f)) => c <= f,
            // Endpoints of e^x for x in 0..=46 fit in i128; a miss here is a harness bug.
            _ => true,
        }
    }
}

/// Taylor bounds on `e^x` for integer `x >= 0`.
///
/// Returns `(S_N, S_N + tail)` where
/// `tail = t_{N+1} / (1 - x/(N+2))` and `N+2 > x`, so
/// `S_N <= e^x <= S_N + tail`. `N` is increased until the interval
/// contains no integer, which decides the outward integer enclosure
/// because `e^x` is irrational for integer `x != 0`.
pub fn exp_nonneg_bounds(x: u64) -> Option<(BigRat, BigRat)> {
    if x == 0 {
        return Some((BigRat::one(), BigRat::one()));
    }
    let mut n: u64 = x + 16;
    while n <= 400 {
        let (lo, hi) = taylor_bounds(x, n)?;
        if !BigRat::interval_contains_integer(&lo, &hi) && lo.cmp_rat(&hi) != Ordering::Greater {
            return Some((lo, hi));
        }
        n += 8;
    }
    None
}

fn taylor_bounds(x: u64, n: u64) -> Option<(BigRat, BigRat)> {
    if n + 2 <= x {
        return None;
    }
    // Accumulate P_n = S_n * n! as an integer:
    // P_0 = 1, P_k = P_{k-1} * k + x^k. Then S_n = P_n / n!.
    let xb = BigUint::from_u64(x);
    let mut fact = BigUint::one();
    let mut pow = BigUint::one();
    let mut p = BigUint::one();
    let mut k = 1u64;
    while k <= n {
        pow = pow.mul(&xb);
        fact = fact.mul_u64(k);
        p = p.mul_u64(k).add(&pow);
        k += 1;
    }
    let lo = BigRat::new(p, fact.clone())?;
    // tail = t_{n+1} * (n+2) / (n+2 - x)
    // t_{n+1} = x^{n+1} / (n+1)!
    let tail_num = pow.mul(&xb).mul_u64(n + 2);
    let tail_den = fact.mul_u64(n + 1).mul_u64(n + 2 - x);
    let tail = BigRat::new(tail_num, tail_den)?;
    let hi = lo.add(&tail);
    Some((lo, hi))
}
