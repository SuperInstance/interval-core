# RESULTS.md — interval-core (RND Round-2, task ic-02)

- **Worker:** builder subagent (ic-02, resume of ic-01 which died on an output
  limit; ic-01 left no surviving source — directory was empty except `src/` and
  `tests/` dirs) · **Date:** 2026-12-30 (AKST)
- **Location:** `.research-cache/breakthroughs/rnd/interval-core/`
- **Toolchain:** rustc/cargo 1.99.1 (`58cf8f9c3` / `5f94df478`), Linux x86_64;
  MSRV verified on installed 1.70.0 (`90c541806`).
- **Constraints honored:** all writes inside this directory; no git
  commit/push; no publish; `rm` blocked (not needed); 0 external dependencies;
  `#![no_std]`; `#![forbid(unsafe_code)]`; no floats in the library.
- **Labels:** [proved] definitional/exhaustive · [measured] logged output ·
  [design] chosen construction · [inferred] reasoned from facts ·
  [unverified] not confirmed here.

## 0. Bottom line

**0.1.4 repairs the exp enclosure. At that session crates.io still had 0.1.3; this tree was
unpublished.** [measured] 0.1.4 was subsequently published on crates.io (max 0.1.4 at this prose correction).

The 0.1.3 harness claim outran the measurement. `ref_exp_bounds` returned
`None` for 93/93 integers in `[-46, 46]`. For `|x| <= 7` the first failure was
`sum.add(term)` overflowing `i128` (`k = 11` at `|x| = 7`, `k = 12` otherwise).
`sum.add(tail)` was never reached. For `|x| > 7`, `None` was the domain guard.
Exp containment in that suite therefore did not rest on the rational reference.

0.1.4 replaces that reference with a wider exact Taylor enclosure and raises
the library series scale from `1e12` to `1e17`. Pre-registration sha256
`f8612955756a836b222b9d30d9097f0da98c3bd6d07b5a7aab8ecfcba1dbd62a` was frozen
before the re-test. Kill text was not retuned.

[measured] Conformance, debug and release, stable and MSRV 1.70: **0
violations**. Denominators, not the harness total:
- 1,949/2,713 recorded ops compared against an exact-rational image
- 99/99 exp checks decided by the exact enclosure (93 singletons in
  `[-46, 46]` plus 6 intervals)
- 22 sqrt checks by exact integer squares
- 5/2,713 skipped because the exact reference itself overflowed
- 370 typed-error expectations matched (error-path checks, not containment)

[measured] Property suite, seed `0x123456789abcdef`: 5,000 rounds, 99,277
recorded ops, **0 violations over 16,161 containment-checked ops**. Beside
that: 5,352/99,277 were not containment-checked, and 1,884 of the 16,161
were exact exp checks.

[measured] K1 planted wrong enclosures failed as required (3/3). K2:
`ref_exp_bounds` is `Some` for every integer in `0..=46`, and every singleton
in `[-46, 46]` matches the exact outward integer enclosure (93/93).
`i128::MIN` is scoped to the quantization law `[0, 1]`. `x = 47` is refused
with `Overflow`.

[measured] Gate: `cargo test` 6/6 on stable 1.99.1 and on MSRV 1.70.0
(conformance, property, 3 kill tests, 1 doctest); `cargo +1.101.0 clippy
--all-targets -D warnings` clean; `cargo fmt --check` clean.

The 0.1.2/0.1.3 sentence "No containment violations" over the 2,634-op total
is withdrawn. The containment denominator is the count actually compared.

## 1. Design decisions

| # | Decision | Label |
|---|---|---|
| D1 | **Wide-int `i128` endpoints, not exact rationals.** `add/sub/mul/pow_int` exact (no rounding); `div/sqrt` give the tightest *integer* enclosure of the true image (checked floor/ceil division; Newton `isqrt` with a proved invariant). Cost: up to ~1 unit width per irrational endpoint. [design] |
| D2 | Empty = `low > high` sentinel `(1, 0)`; entire = `[MIN, MAX]`; empty propagates through all ops (checked first). [design] |
| D3 | `div` by an interval containing zero → `DivByZero` error, never silent `entire()`. Empty dividend short-circuits to empty first. [design] |
| D4 | `neg` of an interval containing `i128::MIN` → `Overflow` (−2^127 leaves `i128`); two's-complement wrap forbidden. [design] |
| D5 | `pow_int`: `x^0 = [1,1]` incl. at 0 (convention, documented); odd `n` monotone; even `n` inserts 0 when `0 ∈ [a,b]`; `n < 0` with `0 ∈ [a,b]` → `DivByZero`; exponent magnitude via `unsigned_abs` (handles `i32::MIN`). [design] |
| D6 | `exp`: Taylor series at scale 1e17, every term outward-rounded, stop at term ≤ 1024 scale units + rigorous geometric tail guard `term·x/(k−x)`; domain `high ≤ 46` (`e^46·1e17 ≈ 9.50e36` fits `i128`); negative endpoints quantize exactly (`floor=0`, `ceil=1`). The 0.1.3 scale `1e12` left a width-6200 enclosure at `x = 46`. [design] |
| D7 | Overflow direction: mul/pow errors follow the *true* result's sign (proved: intermediate overflow ⇒ final overflow for `|a| ≥ 2`); add/sub errors directional (low → Underflow, high → Overflow). [proved-by-analysis] |

## 2. Measured numbers

| Check | Result | Label |
|---|---|---|
| Conformance suite (debug, stable) | ops=2713, **violations=0**, rational_compared=1949, sqrt_checked=22, exp_exact_checked=99, skipped_ref_overflow=5, errors_matched=370 | [measured] |
| Conformance suite (release, stable) | identical numbers, pass | [measured] |
| Conformance suite (MSRV 1.70.0) | identical numbers, pass | [measured] |
| Property suite (stable debug+release, and MSRV) | seed=0x123456789abcdef, rounds=5000, ops=99,277, containment_checked=16,161, skipped_reference=5,352, exp_exact_checked=1,884, **violations=0** | [measured] |
| Exp kills K1/K2/K4 | 3/3 pass | [measured] |
| `cargo test` stable | conformance + property + 3 kill tests + 1 doctest, 6/6 pass | [measured] |
| MSRV `cargo +1.70.0 test` | same 6/6 pass | [measured] |
| `ref_exp_bounds` on 0.1.3 | None for 93/93 integers in `[-46, 46]` | [measured] |
| Library exp at scale 1e12, before the 0.1.4 scale change | width > 1 at x = 37, 38, 40, 41, 43, 44, 45, 46; width 6200 at x = 46; each of those intervals still contained the exact enclosure | [measured] |
| Library exp at scale 1e17 | exact outward integer enclosure on 47/47 integers in `0..=46` | [measured] |
| `cargo build --target thumbv7em-none-eabihf` | clean (target was already installed; no rustup wait needed) | [measured] |
| clippy `--all-targets -D warnings` | clean | [measured] |
| `cargo fmt --check` | clean | [measured] |
| `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` | clean | [measured] |
| `cargo package` | clean (no `Cargo.toml.orig` present) | [measured] |
| crates.io `interval-core` | HTTP 404 (name free at build time); not published at build time; subsequently published on crates.io (max 0.1.4 at this prose correction) | [measured] |
| inari landscape | inari v2.0.2: "conforms to IEEE Std 1788.1-2017", default `gmp` (GMP/MPFR) feature, target-CPU requirement → desktop-class (crates.io README, fetched 2026-12-30) | [measured] |

Conformance coverage: add/sub/mul 21×21 pools + extremes; div incl. zero-divisor
error cases; sqrt incl. `i128::MAX`, negative, perfect-square, empty; pow_int
exponents −3..5 + `[MAX,MAX]^2`, `[MIN,MIN]^3`, `[3,3]^100`, `i32::MIN`
exponents; exp singletons −46..46, interval cases, 47..50 overflow; structural
hull/narrow/intersect/neg laws; empty/entire laws. Exact-rational reference:
i128 num/den rationals with checked ops for the algebraic images. `exp` bounds
use a test-only integer wider than `i128`. For integer `x >= 0`, with
`N + 2 > x`, the remainder satisfies `0 <= R_N <= t_{N+1} / (1 - x/(N+2))`,
so the partial sum and that sum plus the tail enclose `e^x`. `N` is increased
until the rational interval contains no integer. For `x < 0` the integer image
is the quantization law `[0, 1]`. No f64 check decides exp containment.
[proved] remainder bound; [measured] enclosure on the tested domain.

## 3. Bugs found and fixed during validation (honest log)

1. **`exp_series_scaled` never terminated for x ≥ 1** (ic-02 first run: `exp [1]`
   returned `Overflow`). Root cause: `ceil(term·x/k) ≥ 1` forever once terms are
   positive, so the term-bound-0 exit was unreachable; the 4096-term defensive
   branch fired. Fix: stop at term ≤ 1024 scale units + rigorous geometric tail
   guard (D6). Regression-covered by conformance + property. [measured]
2. **`neg()` wrapped on `i128::MIN`** (property run panicked: "attempt to negate
   with overflow", `src/sets.rs:51`). Two's-complement −MIN = MIN is exactly the
   silent wrap the crate forbids. Fix: `neg() -> Result`, `Overflow` for
   MIN-containing intervals (D4). [measured]
3. **`hull` with an empty operand** produced sentinel-derived garbage
   (`hull(empty, [5,9])` = `[1,9]`). Fix: empty operands short-circuit (D2).
   [measured — found by review before tests, fixed same session]
4. Harness-side bugs (library was correct): `ref_isqrt` upper bound 2^63 <
   floor(sqrt(MAX)) ≈ 1.3e19; inverted monotonicity comparisons; missing empty-
   propagation handling in property checks; `range_i128` negative-lo u128 wrap.
   All fixed in the test harness. [measured]

## 4. Limits (documented, not hidden)

- Integer endpoints quantize sub-unit results (`sqrt(2)` → `[1,2]`,
  `exp(-40)` → `[0,1]`). [design]
- `exp` domain ends at 46; beyond that `Overflow` is honest, not a wrap. [design]
- Conformance is a finite suite (2,713 recorded ops); property tests are 5,000
  random rounds, not exhaustive over i128. The `exp` singleton check is
  exhaustive over the integer endpoints `-46..=46`. [measured]
- `thumbv7em-none-eabihf` is compile-verified only — no qemu/runner here, so
  cross-arch *runtime* bit-identity is [unverified] (the arithmetic is pure
  i128 integer ops, so cross-arch identity is [inferred] by construction).
- 0.1.4 containment counts are the denominators in §0. A zero violation count
  on those denominators is the measured result of this tree. This tree was not
  published at that session. Subsequently published on crates.io (max 0.1.4 at this prose correction).
- The 0.1.3 exp path was not a rational containment check. That limit is
  closed in 0.1.4 for the supported integer domain.

## 5. Files

`Cargo.toml`, `LICENSE-MIT`, `LICENSE-APACHE` (copied from
`../deterministic-transcendental`), `README.md`, `CHANGELOG.md`, `RESULTS.md`,
`src/lib.rs`, `src/arith.rs`, `src/funcs.rs`, `src/sets.rs`,
`tests/common/mod.rs`, `tests/common/exact.rs`, `tests/conformance.rs`,
`tests/property.rs`, `tests/exp_kills.rs`, `PRE-REGISTRATION.md`.
