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

**Built and validated: a real, tested, 0-dependency `no_std` interval crate.
No containment violations; not release-blocked.** 2634-op conformance suite
against an exact-rational reference: **0 violations** (370 typed-error
expectations matched; algebraic results also verified *tight*). Fixed-seed
SplitMix64 property suite: 5000 rounds / 99,277 ops, **0 violations**. Host
debug+release, `thumbv7em-none-eabihf` build, clippy `-D warnings`, `fmt
--check`, `cargo doc -D warnings`, `cargo package`, and MSRV 1.70.0 all pass.
Three real library bugs were found and fixed during validation (§3).

## 1. Design decisions

| # | Decision | Label |
|---|---|---|
| D1 | **Wide-int `i128` endpoints, not exact rationals.** `add/sub/mul/pow_int` exact (no rounding); `div/sqrt` give the tightest *integer* enclosure of the true image (checked floor/ceil division; Newton `isqrt` with a proved invariant). Cost: up to ~1 unit width per irrational endpoint. [design] |
| D2 | Empty = `low > high` sentinel `(1, 0)`; entire = `[MIN, MAX]`; empty propagates through all ops (checked first). [design] |
| D3 | `div` by an interval containing zero → `DivByZero` error, never silent `entire()`. Empty dividend short-circuits to empty first. [design] |
| D4 | `neg` of an interval containing `i128::MIN` → `Overflow` (−2^127 leaves `i128`); two's-complement wrap forbidden. [design] |
| D5 | `pow_int`: `x^0 = [1,1]` incl. at 0 (convention, documented); odd `n` monotone; even `n` inserts 0 when `0 ∈ [a,b]`; `n < 0` with `0 ∈ [a,b]` → `DivByZero`; exponent magnitude via `unsigned_abs` (handles `i32::MIN`). [design] |
| D6 | `exp`: Taylor series at scale 1e12, every term outward-rounded, stop at term ≤ 1024 scale units + rigorous geometric tail guard `term·x/(k−x)`; domain `high ≤ 46` (e^46·1e12 ≈ 1.06e32 fits; e^47 would not); negative endpoints quantize exactly (`floor=0`, `ceil=1`). [design] |
| D7 | Overflow direction: mul/pow errors follow the *true* result's sign (proved: intermediate overflow ⇒ final overflow for `|a| ≥ 2`); add/sub errors directional (low → Underflow, high → Overflow). [proved-by-analysis] |

## 2. Measured numbers

| Check | Result | Label |
|---|---|---|
| Conformance suite (debug) | ops=2634, **violations=0**, skipped_ref_overflow=21, errors_matched=370, exp_band_fallbacks=0 | [measured] |
| Conformance suite (release) | identical numbers, pass | [measured] |
| Property suite (debug+release) | seed=0x123456789abcdef, rounds=5000, ops=99,277, containment_checked=14,277, skipped_reference=5,352, **violations=0** | [measured] |
| `cargo test` debug / release | 2 integration + 1 doctest, all pass | [measured] |
| MSRV `cargo +1.70.0 test` | all pass | [measured] |
| `cargo build --target thumbv7em-none-eabihf` | clean (target was already installed; no rustup wait needed) | [measured] |
| clippy `--all-targets -D warnings` | clean | [measured] |
| `cargo fmt --check` | clean | [measured] |
| `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` | clean | [measured] |
| `cargo package` | clean (no `Cargo.toml.orig` present) | [measured] |
| crates.io `interval-core` | HTTP 404 (name free at build time); not published | [measured] |
| inari landscape | inari v2.0.2: "conforms to IEEE Std 1788.1-2017", default `gmp` (GMP/MPFR) feature, target-CPU requirement → desktop-class (crates.io README, fetched 2026-12-30) | [measured] |

Conformance coverage: add/sub/mul 21×21 pools + extremes; div incl. zero-divisor
error cases; sqrt incl. `i128::MAX`, negative, perfect-square, empty; pow_int
exponents −3..5 + `[MAX,MAX]^2`, `[MIN,MIN]^3`, `[3,3]^100`, `i32::MIN`
exponents; exp singletons −7..7, 46, interval cases, 47..50 overflow; structural
hull/narrow/intersect/neg laws; empty/entire laws. Exact-rational reference:
i128 num/den rationals with checked ops; `exp` bounds via 30-term series +
geometric tail (width ~2.4e-8) for |x| ≤ 7; property tests beyond |x| ≤ 7 use
an f64-margin check (margin ≥ 1000× f64 error, still ≪ 1.0 granularity) —
labelled [measured], not [proved].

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
- Conformance is a finite suite (2634 ops); property tests are 5000 random
  rounds, not exhaustive over i128. [inferred]
- `thumbv7em-none-eabihf` is compile-verified only — no qemu/runner here, so
  cross-arch *runtime* bit-identity is [unverified] (the arithmetic is pure
  i128 integer ops, so cross-arch identity is [inferred] by construction).
- No containment violations were observed ⇒ **not release-blocked**. Had any
  appeared, policy per task: document + mark release-blocked.

## 5. Files

`Cargo.toml`, `LICENSE-MIT`, `LICENSE-APACHE` (copied from
`../deterministic-transcendental`), `README.md`, `CHANGELOG.md`, `RESULTS.md`,
`src/lib.rs`, `src/arith.rs`, `src/funcs.rs`, `src/sets.rs`,
`tests/common/mod.rs`, `tests/conformance.rs`, `tests/property.rs`.
