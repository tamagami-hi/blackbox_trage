# Implementation handoff — Watcher and box evaluator

Read this before the plan. The plan is
[depth-aware-watcher-executioner-and-live-console.md](depth-aware-watcher-executioner-and-live-console.md)
and it is the authority on architecture and arithmetic. This file is the authority on
scope, conventions and what already exists, and it overrides the plan where they differ.

## 1. Scope for this handoff

Build **Phase 1 only** — §18's money/depth/math row. Nothing else.

Deliverables:

- typed fixed-point money and quantity helpers with checked arithmetic
- per-contract, fixed-Q depth side summaries walking all five levels
- a deliberately slow four-leg reference oracle
- the expected-net-only entry predicate and the exact exit predicates of §7.3
- a versioned fee rate card, structured so per-leg heads can fold into side summaries

Do **not** build in this pass: the snapshot boundary, the scheduler, Selector, Watcher
wiring, Margin Sense, Executioner, Collector, profiles, console, or any module that
touches HTTP, Postgres, the filesystem or Telegram. Phase 1 is pure arithmetic over
borrowed inputs and must compile with no new dependencies.

Phase 1 is chosen because it is self-contained, fully testable against the fixtures
already in §7.2 and §7.3, and touches nothing the running engine depends on. Stop at the
phase gate and report; do not roll into Phase 2.

## 2. Repository state

HEAD is `3525d82` on `main`. The plan's stated baseline of `72887ba` is stale.

**Read §0 of the plan first.** It lists what has already landed against the plan, and
re-implementing any of it is the most likely way to waste this pass. In particular, these
exist and are done:

| Already built | Where |
| --- | --- |
| `ContractTerms` — lot size, tick size (price units), freeze quantity — on every `ContractState` | `src/market_data.rs` |
| Tick size parsed from `TICK_SIZE` as paise, range-validated; freeze from `SM_FREEZE_QTY` as units | `src/dhan_api/instruments/master.rs` |
| Ladders refused when contracts disagree on lot or tick; contracts dropped when either is unusable | `src/dhan_api/instruments/band.rs` |
| Depth ordering validated at the decoder; unordered books refused and counted | `src/dhan_api/feed_packets.rs` |
| Price validation through `to_price_units` on both the feed and the REST poll | `master.rs`, `dhan_rest_polls.rs` |
| The day's `Catalog` retained rather than dropped after the band | `src/server/engine.rs` |
| Minimum days-to-expiry filter, `MIN_DAYS_TO_EXPIRY = 1` | `src/dhan_api/instruments/subscription.rs` |

Because depth ordering is enforced at the decoder, the §7.1 walk **may assume** bids
descend and asks ascend. Do not add a second ordering check inside the hot loop.

`to_price_units` is the validated converter (finite, `> 0`, `<= 1e8`). `to_strike_units`
is the raw scaler and must not be used on wire input.

## 3. Conventions — these are not suggestions

From `README.md`, which you must read in full:

1. **No comments anywhere in `src/`.** No `//`, no `///`, no section banners. The commit
   message carries the reasoning. This is the convention most often violated first.
2. **Tests live in `tests/`**, mirroring `src/`, attached at the foot of the source file
   with `#[cfg(test)] #[path = "../tests/…"] mod tests;`. Never beside the code. Test
   modules use `use super::*`, so an import added to a source file can break its test
   module and vice versa.
3. **Test only what matters** — money, quantity and strike arithmetic, order construction,
   and whether the interface can tell live data from stale. Phase 1 is almost entirely in
   that category, so it is well covered by design, but do not write a test per function.
4. **Commit to `main`. Do not create branches.**
5. **Commit body is the log**, 150–200 words: the constraint that forced the change, what
   was verified with real numbers, tradeoffs, and corrections to earlier beliefs.
6. Files 200–400 lines normally, 800 maximum.

## 4. Verification

Baseline at `3525d82` — anything below these numbers means something regressed:

```
cargo fmt --check
cargo test --offline                                  # 237 passing
cargo clippy --all-targets --offline -- -D warnings   # clean
cd ui && npm run typecheck && npm test                # 96 passing
```

`clippy -D warnings` fails on unused struct fields. Adding a field with no production
reader breaks the build, and the repo has no `#[allow]` anywhere in `src/` — so either
wire a field to a real reader in the same change or do not add it yet.

## 5. Hard prohibitions

Violating any of these is a failed pass regardless of test results.

- **No gross-edge gate.** Entry is authorized only by `N_detected >= EntryGate`. Gross
  edge is an intermediate value. The legacy ₹1,200 gross prefilter must not reappear.
- **No age-based rejection.** Staleness and cross-leg dispersion are diagnostics to
  record, never rejection conditions. This is a deliberate operator decision.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the
  evaluator**, and no `await` inside it.
- **Do not weaken a failing test to make it pass.** If a test disagrees with your change,
  decide which is wrong and say so explicitly in the commit. This repo has caught real
  regressions that way, and this session caught one: changing 32-bit wire quantities to
  unsigned made a corrupt depth level read as 4.29 billion, which would have looked
  infinitely liquid to the depth walk. The pre-existing test was right.
- **Do not invent defaults for unresolved values.** See §6.

## 6. Unresolved — surface, do not guess

- **Tariff rates are unverified.** §7.4's fee heads are structurally correct; the rates
  are not confirmed against Dhan or NSE. Build the rate card versioned and pin the version
  on each decision, but do not present any rate as authoritative.
- **Tick size is read as paise** (`5.0` → ₹0.05), a unit Dhan does not document. A range
  guard protects the assumption. Do not price an order from it without confirmation.
- **Contract multiplier is not carried.** §7.1 requires compatible lot/multiplier metadata.
  Confirm whether Dhan states a multiplier separately from lot size before assuming `1`.
- **The §3 assumption table is entirely unresolved.** Every row is marked "Proposed".
  Phase 1 does not need most of them, but Entry Gate units in particular must be treated
  as a visible profile choice, not a hidden constant.
- **No broker round trip has been timed.** Until it is, no performance target in §16 is
  known to matter; a box needs eight orders minimum and the published limits are 10/s and
  1,000/hour, so establishment latency may dominate the scan by an order of magnitude.

## 7. Known traps in this codebase

- The source carries no comments, so `git log` is the only place reasoning lives. Read the
  commit body before changing anything that looks arbitrary.
- `Frame`, `Coverage`, `MarketDataView` and `ui/src/types/api.ts` are a chain; a counter
  added to the first must be threaded through all four plus `ui/tests/support/factories.ts`
  or typecheck fails.
- Prices are fixed-point `i64` at 100,000 units per rupee. There are no floats in retained
  state, and decisions must not introduce any.
- `Option<i64>` means absent. There are no sentinel zeros in depth. Preserve that.
- The wire decoder reads prices as `f32` before widening, so exactness begins at roughly
  single-paise precision at index magnitudes. State the floor; do not claim exactness the
  input cannot support.

## 8. What to report back

- The phase gate from §18 row 1, assessed honestly: golden and property tests passing, and
  no API capability reachable from evaluator dependencies.
- Actual test counts and coverage measured with real tooling, not asserted.
- Every §6 item you touched and what you assumed.
- Anything in the plan you found wrong. The plan has been corrected twice already from
  implementation findings, and that is the expected direction of travel.
