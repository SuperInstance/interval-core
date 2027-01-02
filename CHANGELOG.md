## 0.1.5 — 2027-01-01

Prose hygiene patch. No code change. Present-tense unpublished claims
are corrected to publication truth: `interval-core` 0.1.4 is live on crates.io.
Historical build-session measurements and dated HTTP 404 records stay.
`src/` and `tests/` are unchanged.

## 0.1.4

- Exact `exp` enclosure. The 0.1.3 test reference `ref_exp_bounds` returned `None` for every integer in `[-46, 46]` because unreduced `i128` rational addition overflowed (`sum.add(term)` at `k = 11` or `12` for `|x| <= 7`; `|x| > 7` hit the domain guard). The replacement uses integer arithmetic wider than `i128` and the remainder bound `R_N <= t_{N+1} / (1 - x/(N+2))`.
- Library `exp` series scale raised from `1e12` to `1e17`. At `1e12` the integer enclosure was wider than one unit for several endpoints through `x = 46` (width 6200 at `x = 46`). Public signatures are unchanged.
- RESULTS §0 and the README validation counts now use the containment-checked denominators. `exp` containment is no longer an f64-margin check.

## 0.1.3

- README honesty fix (metric-scaffolding): the containment phenomenon denominator is the ops actually compared against an exact-rational reference image — conformance 0/1,949 (2,634 recorded, 21 skipped), property 0/14,277 containment-checked (99,277 recorded, 5,352 not containment-checked). The 370 typed-error matches are the suite confirming its own error paths, not containment. No code or test changed.

# Changelog

All notable changes to this project are documented here. Format follows
Keep a Changelog; the project follows semantic versioning.

## [0.1.1] - 2026-12-30

### Changed
- README: replaced internal-process sections (demand statements, naming notes) with user-facing scope and landscape text. No code changes.

## [0.1.0] - 2026-12-30

### Added
- `Interval`: checked `i128`-endpoint interval type; `#![no_std]`, zero
  dependencies, `#![forbid(unsafe_code)]`.
- Outward (directed) rounding for `add`, `sub`, `mul`, `div`, `sqrt`,
  `pow_int` (signed integer exponent), `exp` (endpoints up to 46).
- Typed errors `IntervalError::{Overflow, Underflow, DivByZero, Inconsistent}`;
  no operation wraps silently.
- First-class empty (`Interval::empty`) and entire (`Interval::entire`) with
  propagation laws; `hull`, `narrow`, `intersect`, `neg`, `is_subset_of`.
- Test harness: exact-rational reference (i128 rationals, rigorous tail-bounded
  series for `exp`), 2634-op conformance suite (0 containment violations),
  fixed-seed SplitMix64 property suite (5000 rounds, 0 violations).

### Notes
- `div` by an interval containing zero is a `DivByZero` error, not `entire()`.
- `neg` of an interval containing `i128::MIN` is `Overflow` (no two's-complement
  wrap).
- `exp` beyond x = 46 is `Overflow` (true value leaves `i128`).
- Not published; not an IEEE 1788 implementation (see README Landscape).
