# interval-core

**Checked `i128` interval arithmetic with outward rounding — enclosure and
determinism, not exactness.** 0-dependency, `#![no_std]`,
`#![forbid(unsafe_code)]`. Endpoints are plain `i128` integers; every operation
(rounding included) is pure checked integer arithmetic — no floating point
anywhere in the crate. Results are bit-identical on any architecture with
two's-complement `i128`.

This is a Round-2 R&D crate (v0.1.0) in the SuperInstance research workspace,
alongside `deterministic-transcendental` (pinned-rounding fixed-point
transcendentals). It exists for environments where an FPU is absent,
untrustworthy, or nondeterministic across architectures: MCUs (Cortex-M),
verified-build pipelines, and anywhere a *typed* "I could not represent this"
matter more than a silent NaN.

```toml
[dependencies]
interval-core = "0.1"
```

Docs: <https://docs.rs/interval-core>.

## The one sentence you must not misread

**Endpoints are integers.** `div`/`sqrt`/`exp` results are rounded *outward* to
the nearest integers, so results finer than 1.0 (e.g. `sqrt(2)`, `exp(-40)`) are
quantized — the enclosure is always a superset of the true image, but it can be
up to ~1 unit wide per irrational endpoint. Nothing here proves or reproduces any
theorem; if you need exact reals or sub-unit resolution, this crate is the wrong
tool (see Landscape).

## Design (documented choices)

- **Wide-int endpoints, not exact rationals.** `add`/`sub`/`mul`/`pow_int` are
  exact on integers (zero rounding). `div`/`sqrt` produce the tightest integer
  enclosure of the true rational/real image via checked floor/ceil division and
  Newton integer roots. The rationale (and its cost) is in the crate docs.
- **Typed status, never silent wrap.** Every operation returns
  `Result<Interval, IntervalError>` with `Overflow` / `Underflow` /
  `DivByZero` / `Inconsistent`. Two's-complement wraparound is forbidden by
  design: `neg` of an interval containing `i128::MIN` is an `Overflow` error,
  not `i128::MIN` again.
- **Empty and entire are first-class.** `Interval::entire()` =
  `[i128::MIN, i128::MAX]`; the empty interval (`low > high`, via
  `Interval::empty()`) propagates through operations and participates in
  `hull`/`narrow`/`intersect` laws.
- **Division by an interval containing zero** is a `DivByZero` error, not a
  silent `entire()`; ask for `entire()` explicitly if you mean it.

## Public API

| Area | Items |
|---|---|
| Type | `Interval { low, high }`, `new`, `empty`, `entire`, `is_empty`, `is_entire`, `contains`, `width` |
| Arithmetic | `add`, `sub`, `mul`, `div` (outward, checked) |
| Functions | `sqrt` (real image), `pow_int` (signed integer exponent), `exp` (|x| <= 46) |
| Sets | `hull`, `narrow` (conservative refinement), `intersect`, `neg`, `is_subset_of` |
| Errors | `IntervalError::{Overflow, Underflow, DivByZero, Inconsistent}` (`#[non_exhaustive]`) |

## Documented domains and limits

| Item | Limit | Beyond it |
|---|---|---|
| `exp` | endpoints in `[-inf, 46]` (e^46 ~ 1.06e20 fits `i128`) | `Overflow` error |
| `exp` of negative endpoints | quantizes exactly: `floor = 0`, `ceil = 1` | format limit (integer endpoints) |
| `sqrt` | real image; negative-high input -> empty | — |
| `pow_int` | `x^0 = [1,1]` incl. at 0 (convention); `n < 0` needs `0 not in [a,b]` | `DivByZero` |
| `neg` | intervals containing `i128::MIN` | `Overflow` error |
| `div` | divisor containing zero (non-empty dividend) | `DivByZero` error |

## Landscape and honest demand

- **`inari` v2.0.2** (crates.io README, fetched 2026-12-30) [measured]: "A Rust
  implementation of interval arithmetic. It conforms to IEEE Std 1788.1-2017..."
  with a default `gmp` feature (GMP/MPFR-backed) and a note that consumers must
  specify the target CPU — i.e. **desktop-class**, standards-tracking, heavy.
  `interval-core` is the opposite bet: no dependencies, no IEEE-1788 compliance
  claim, MCU-sized, and honest about integer quantization.
- **A different bet than `inari`.** `inari` v2.0.2 targets desktops: IEEE 1788.1 conformance,
  a default `gmp` feature, and target-CPU selection. `interval-core` is the opposite trade:
  no dependencies, no compliance claim, MCU-sized, and explicit about integer quantization.
  If you need IEEE 1788 semantics or sub-unit resolution on desktop hardware, use `inari`.
- Publication and version history are tracked on crates.io rather than in this README.

## Validation (see RESULTS.md for the full ledger)

- Conformance suite: **0 containment violations over the 1,949 ops where the
  result was compared against an exact-rational reference image** (2,634 ops
  recorded in all; the rest are `sqrt` checks by exact integer squares, `exp`
  checks on an f64 margin, typed-error expectations and structural-law slots).
  Beside it: **21/2,634 ops were skipped** because the exact reference itself
  overflowed (16 `exp` reference bounds, 5 typed `Overflow`/`Underflow`
  returns). The **370 typed-error expectations matched** are the suite
  confirming its own error paths — the crate returning the typed error it
  promises — not containment evidence; algebraic results were also checked
  *tight*. [measured]
- Property tests: fixed-seed SplitMix64 (`0x0123456789abcdef`), **5000 rounds /
  99,277 recorded ops, 0 containment violations over the 14,277 ops where
  containment was checked** — 14,277 is the number of results actually
  compared against an exact-rational reference image, not the 99,277 the
  harness records, which also counts the suite's own monotonicity,
  `narrow <= id <= hull`, empty/entire-law and no-panic checks. Beside it:
  **5,352/99,277 recorded ops were not containment-checked** — 4,417 of them
  because the operation returned a typed `Overflow`/`Underflow`, 935 because
  the exact reference image itself overflowed. `exp` is not among the 14,277:
  negative endpoints are settled by the documented quantization law, the rest
  on a separate f64-margin path. [measured]
- Host debug + release pass; `thumbv7em-none-eabihf` build passes; clippy
  `-D warnings`, `fmt --check`, `cargo doc` (`-D warnings`), `cargo package`
  clean; MSRV verified on an installed toolchain. [measured]

## Quickstart

```rust
use interval_core::{Interval, IntervalError};
let a = Interval::new(1, 3).unwrap();
let b = Interval::new(4, 6).unwrap();
assert_eq!(a.add(b).unwrap(), Interval { low: 5, high: 9 }); // exact
let d = a.div(b).unwrap(); // [0, 1]: outward of [1/6, 3/4]
assert!(matches!(a.div(Interval::new(-1, 1).unwrap()), Err(IntervalError::DivByZero)));
```

## Labels

[proved] definitional/exhaustive · [measured] logged output · [design] chosen
construction · [inferred] reasoned from facts · [unverified] not confirmed here.
See `RESULTS.md` for the evidence ledger and every discrepancy.
