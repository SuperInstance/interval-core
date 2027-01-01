# PRE-REGISTRATION — interval-core 0.1.4 exp-bounds enclosure

Frozen before any 0.1.4 implementation and before any post-fix re-test.
Worktree branch: `grok/grok2-interval-refine-20270101`.
This file is not edited after the hash below is recorded. Kill text is never retuned.

## Defect already reproduced on published 0.1.3 (before this freeze)

[measured] `ref_exp_bounds` in `tests/common/mod.rs` returned `None` for 93/93 integers in `[-46, 46]` and `Some` for 0/93.

[measured] For `|x| <= 7` the first failure is `sum.add(term)` overflowing `i128`, at `k = 11` when `|x| = 7` and at `k = 12` for the other `|x| <= 6`. The later `sum.add(tail)` is never reached. The queued PUBLICATIONS sentence that names `sum.add(tail)` is the claim under repair; the measured overflow site is `sum.add(term)`.

[measured] For `|x| > 7`, `None` is the domain guard `ax > 7`, not an overflow.

[measured] 0.1.3 conformance printed `ops=2634 violations=0 skipped_ref_overflow=21 errors_matched=370 exp_band_fallbacks=0`. The 16 skipped exp reference bounds are the singleton checks `x in -7..=7` plus `x = 46`. Interval exp cases whose reference returned `None` fell through to the f64 margin. Property printed `containment_checked=14277 skipped_reference=5352 violations=0`; negative exp endpoints were skipped by the quantization-law comment, and nonnegative exp used `ref_exp_bounds` (always `None`) then the f64 margin.

## Supported domain (frozen)

- Library `Interval::exp`: empty input yields empty; `high > 46` yields `Overflow`; an endpoint `< 0` quantizes to floor `0` and ceil `1`; an endpoint in `[0, 46]` uses the scaled Taylor series.
- Exact rational reference after the fix: every integer `x` in `0..=46`. `ref_exp_bounds(x)` MUST return `Some((lo, hi))` with `lo <= e^x <= hi`.
- `x < 0`: `0 < e^x < 1`, so the integer image is `[0, 1]`. That law is the containment check. `x = i128::MIN` cannot be negated in `i128`; it stays in this negative class and is not a series input.
- `x > 46`: out of the enclosure domain. The library returns `Overflow`. The case is not silently passed.
- An integer comparison that the rational band cannot decide is a FAIL. It is not an f64 pass and not a skip.

## Proven remainder (frozen statement)

For integer `x >= 0`, let `S_N = sum_{k=0}^{N} x^k / k!` and `t_{N+1} = x^{N+1} / (N+1)!`.
If `N + 2 > x`, the remainder `R_N = e^x - S_N` satisfies

```
0 <= R_N <= t_{N+1} / (1 - x/(N+2)).
```

Proof: `t_{N+1+j} = t_{N+1} * x^j / ((N+2) ... (N+1+j)) <= t_{N+1} * (x/(N+2))^j`, hence
`R_N = sum_{j>=0} t_{N+1+j} <= t_{N+1} * sum_{j>=0} r^j = t_{N+1} / (1 - r)` with `r = x/(N+2) < 1`.
Therefore `S_N <= e^x <= S_N + t_{N+1} / (1 - x/(N+2))`.

The harness computes these rationals in integer arithmetic wider than `i128`. No `f64` enters the bound.

For `x < 0`, `e^x = 1 / e^{-x}`. If `[L, U]` encloses `e^{-x}` and `L > 0`, then `1/U <= e^x <= 1/L`. The integer check for a negative endpoint still uses the quantization law above.

Library tail, rechecked rather than assumed: after the outward series stops at counter `k`, with `term_up` bounding `term_{k-1}` and `k > x`, the library adds `ceil(term_up * x / (k - x))`. The 0.1.4 gate compares the library integer result with the exact rational reference. A library enclosure that misses `e^x` fails.

For integer `x != 0`, `e^x` is irrational, hence not an integer. The reference tightens `N` until the rational interval contains no integer, which decides `floor(e^x)` and `ceil(e^x)`. For `x = 0` the value is exactly `1`.

## Kills (frozen; never retuned)

**K1. Planted wrong enclosure MUST FAIL.** A result interval that does not contain `e^x` is a Violation. The frozen planted cases are: singleton `x = 1` reported as `[0, 0]`; singleton `x = 1` reported as `[2, 2]`; singleton `x = 0` reported as `[0, 0]`. The checker must return Violation on each. A pass on any planted case is a kill failure.

**K2. Previously-None cases MUST enclose or be honestly scoped.** For every integer `x` in `-46..=46`:
- if `0 <= x <= 46`, `ref_exp_bounds(x)` returns `Some`, and the library singleton contains `e^x` under the exact check (Proven, not Band, not f64);
- if `x < 0`, the singleton result is exactly `[0, 1]`, checked without f64;
- `None` from `ref_exp_bounds` on `0..=46` is a kill failure;
- a silent skip or an f64-margin pass on a previously-None case is a kill failure.

**K3. Existing suite kills stay.** Conformance `violations == 0` and property `violations == 0`. Those assertions are not weakened, not given a new tolerance, and not retuned after measurement.

**K4. f64 is not a containment proof.** After the fix, exp containment in the conformance and property suites does not use the f64 margin as the deciding check. A Band that the exact bounds cannot decide fails the suite.

**K5. Two-number law.** Reported containment rates use the containment-checked denominator, not the harness total. RESULTS §0 must not repeat "No containment violations" or "2634-op suite 0 violations" without the measured exp denominator.

## Non-goals (frozen)

- Public API signatures stay unchanged.
- The library stays `no_std`, zero dependencies, float-free, `forbid(unsafe_code)`.
- Nothing is published. crates.io 0.1.3 is not replaced by this branch.
- Existing algebraic tightness checks stay.

## Re-test order

1. Record the sha256 of this file.
2. Implement the exact enclosure.
3. Run the gates.
4. Record measured numbers. Do not edit this kill text after seeing results.
