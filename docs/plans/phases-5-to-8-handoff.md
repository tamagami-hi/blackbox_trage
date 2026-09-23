# Handoff — Phases 5 to 8

Authorised scope: Phases 5 through 8 of
[the watcher plan](depth-aware-watcher-executioner-and-live-console.md). Phase 9 and live
enablement remain a separate explicit decision by the operator. Phases 1 to 4 are done and
committed; §2 below is what they left you.

Where this file and the plan disagree, this file wins. Where the plan and the operator's
drawing disagree, the plan wins.

## 1. What to read, and what to disbelieve

**Authoritative and live, in this order:**

1. **`git log`.** This repo carries no comments in `src/` or `ui/src/`, so the commit body
   is the only place reasoning lives. It is not a changelog — it is the design record, and
   it is current. Read the unpushed range before writing anything:

   ```sh
   git log origin/main..HEAD --stat
   git log origin/main..HEAD          # the bodies are the point, not the subjects
   ```

   Eighteen commits are unpushed. When a line looks arbitrary, `git blame` it and read the
   commit; that is the contract the convention buys you.
2. **`docs/plans/`** — the live design pointers. This file, then
   [phases-2-to-8-handoff.md](phases-2-to-8-handoff.md) for the console specification in
   its §4 and the decisions in its §2, then
   [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md), then
   the plan itself. §0 of the plan lists what had landed as of Phase 1 and is *not*
   maintained past that; this file supersedes it.
   [dhan-order-execution-api.md](dhan-order-execution-api.md) is the order API reference
   Phase 6 needs.

   **`margin-sense-rotation-and-admission.md` supersedes §9 of the plan** and §9 now carries
   a banner saying so. Read the new document before touching anything under `src/margin/`;
   §6 of this file explains what that means for the code as it stands.
3. **`README.md`** in full. It is the authority on conventions: no comments, where tests
   live, commit discipline, file size.

**Stale — do not build from these.** `docs/ARCHITECTURE_BUILT.md`,
`docs/ARCHITECTURE_PLAN.md`, `docs/PROGRESS.md`, `docs/SESSION_HANDOFF.md` and
`docs/LATENCY_METRICS_AUDIT_HANDOFF.md` describe the engine before the strategy half
existed. The operator has confirmed they are stale. They still hold useful history on the
feed, auth and deployment, but any statement they make about what exists is unreliable.

**Reference only.** `docs/arbitrage-engine/` documents an earlier TypeScript system. Its
entry and exit formulas, charge heads and exit-reason priority are the reference the
arithmetic was verified against, and
[market-data-calculations-and-margin.md](../arbitrage-engine/market-data-calculations-and-margin.md)
is where the rate card came from. Its MongoDB, Kite endpoints, one-lot touch gate, age
cutoffs and gross prefilter are **not** migration targets.
`docs/arbitrage-engine/ARBITRAGE_ALGO.md` is excluded unless the operator asks for it.

**The fastest way to orient in the code** is `cargo run -- --box-math`, which prints the
charge card, the plan's entry and exit fixtures and one depth-walked box priced both
directions, and `cargo run --release -- --box-scan`, which benchmarks a full band scan.
Neither needs credentials or a network.

## 2. Where you are starting

HEAD is `ba4eeda` on `main`, 21 commits ahead of `origin/main`, working tree clean.
**421 Rust tests, 96 console tests, `cargo fmt --check` clean,
`cargo clippy --all-targets --offline -- -D warnings` clean, console typecheck and build
clean.** Those are the numbers to beat, not regress.

### Built, and the invariant each carries

| Module | What it is | Invariant you must not break |
| --- | --- | --- |
| `src/strategy/money.rs` | `Price`/`Quantity`/`Money`/`Rate`, checked throughout | `i64` price units at 100,000 per rupee; `i128` totals; no floats in a decision; rounding is half away from zero and explicit per head |
| `src/strategy/depth.rs` | the fixed-Q five-level walk and the touch-only walk | absent levels are skipped, not trusted; nothing extrapolates past L5; the limit is the worst consumed price on tick, never the VWAP |
| `src/strategy/fees.rs` | the versioned charge card | `Rate::plus` combines exchange and IPFT **before** rounding; splitting that changes every fee. Version reads `-unverified` and must keep saying so until a contract note confirms it |
| `src/strategy/box_math.rs` | roles, entry predicate, §7.3 exits, `realised_net` | entry is `N_detected >= EntryGate` and nothing else; `realised_net` cannot see a buffer or allowance because they are not parameters |
| `src/strategy/oracle.rs` | the deliberately slow reference | it is the equivalence authority for every optimisation. Do not delete it, do not speed it up |
| `src/strategy/selector.rs` | ATM, window, pairs, recentre | ATM from the ladder's own strikes with the lower tie; clip at chain edges; recentre past 65% of a step |
| `src/market_data/snapshot.rs` | the projection, pool and publisher | reclamation is `Arc::into_inner`, so a buffer a reader holds is never reused; capture is incremental against a dirty set |
| `src/watcher/summaries.rs` | the A/B side bundles with folded charges | A and B are strike-local and direction-free; that is why `A[i]+B[j]` and `B[i]+A[j]` work |
| `src/watcher/evaluator.rs` | the pair loop, both arms, admission | no `await`, no client, no clock. A test greps the file for `reqwest`, `tokio`, `Instant` and friends |
| `src/watcher/scheduler.rs` | the evaluation task | one evaluation at a time; `watch` means coalescing, never a backlog |
| `src/watcher/monitor.rs` | exit signalling over held positions | an unpriceable leg is `unpriced`, never a closed box |
| `src/margin/` | budget, cache, admission, provider, Margin Sense | unknown is never zero; margin blocks rather than ranks; nothing reserves at scan time. **Read §6 — this module is known not to work end to end** |
| `src/control/` | switches, profile schema, revisions | Save never activates; Apply is a compare-and-swap on the expected revision; validation refuses, never clamps |

### Three facts about the running engine

- **With no profile revision applied, the engine evaluates nothing.** It connects,
  subscribes, captures snapshots and reports capture telemetry, and the console says
  `unconfigured`. This is deliberate — every threshold is an operator decision and none has
  a default. Configure with `POST /api/profiles/{name}` then
  `POST /api/profiles/{name}/apply` carrying `expected_active_revision`.
- **Nothing reserves margin at scan time, and nothing can release it.** `Reservations` is
  the durable ledger and is read-only until Phase 5 supplies the confirmed close that
  writes and releases it. Scan-local contention lives on `Headroom`, resets every pass, and
  is charged only for the proposal actually emitted. See §6.
- **Margin Sense issues real `POST /margincalculator/multi` calls** to Dhan once a profile
  is active and candidates qualify. It is a read-only estimate endpoint and places no
  order, but it is the first outbound broker call beyond auth and the instrument master.
  The operator was offered a switch to keep it dark and has not answered; ask before
  assuming. **Every one of those calls currently fails to parse** — see §6.

## 3. The constraint that will shape your work

`clippy -D warnings` fails on an unread field, an unused method and an unconstructed enum
variant, and there is **no `#[allow]` anywhere in `src/`**. Combined with building a phase
whose consumer is the *next* phase, this is the dominant design pressure in this repo, and
it caught four real design gaps across Phases 1 to 4 rather than being mere friction:

- it forced `--box-math` into existence, which is now the surface where unverified tariffs
  can be held against a contract note;
- it found `product` missing from the profile, because `Product::Intraday` had no
  constructor;
- it found `UnderlyingQuote` carrying four fields nothing read;
- it made the absence of a margin release path explicit rather than accidental.

The rule to work by: **wire a field to a real reader in the same change that adds it, or do
not add it yet.** When the only honest reader is telemetry, that is a legitimate reader —
§8 step 9 of the plan asks for bounded candidate summaries on the console, and that is how
proposals and exit signals earn their place. When there is no honest reader, cut the field
and add it with its consumer.

A counter added to `Frame` must be threaded through `Coverage`, the state view,
`ui/src/types/api.ts` and `ui/tests/support/factories.ts` or typecheck fails. Same for any
new view field.

## 4. Phases and gates

Build in order. Meet each gate before starting the next. Commit at each boundary; do not
deliver four phases as one commit.

| Phase | Deliverable | Gate |
| --- | --- | --- |
| 5 | Durable paper execution | Crash and partial-fill scenarios replay from the journal; paper cannot reach live placement; margin releases on a confirmed close and on nothing else |
| 6 | Dhan adapter and recovery | Mocked full lifecycle including races passes; **per-leg dispatch, ACK and fill timings instrumented before the adapter can place anything** |
| 7 | Runtime console | Save→Apply and reconnect verified end to end; no fabricated live values; reduced-motion and narrow-width checks pass |
| 8 | Collector and session integration | Outages lose no outcome; nothing unfinished is deleted at feed close or reset; recovery runs at boot |

**Phase 5 notes.** §11 of the plan is the authority for durability; §8 of
[margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md) is the
authority for where the reservation is taken, which is at dispatch against an exact figure. The journal is the single execution
truth — an append-only versioned local file with torn-tail detection, written before
dispatch, not the activity queue. `src/execution/` today holds only the raw postback
journal (68 lines); everything else is yours. `migrations/0001_init.sql` already declares
`box_candidate`, `box_order`, `box_fill` and `pnl_day`, which Phase 8 projects into — read
them before designing records. Phase 5 also owns the piece Phase 4 deliberately left out:
`Reservations` needs a release path, reachable only from a confirmed close.

**Phase 5 is built and its three gate criteria are accepted.** What it left behind is in §5a.

**Phase 6 caveat, repeated because it cannot be recovered.** Instrument the per-leg timings
*before* the adapter can place anything. The operator will place one to five live boxes
ever, eight to forty order calls in total. That is the only broker round-trip measurement
this system will ever get. `src/metrics/latency.rs` has `order_placement` and `backend`
still reading `not_built`; those are the rows to fill, and `Measurement` already carries
p50/p95/p99/max.

**Phase 7 notes.** §4 of [phases-2-to-8-handoff.md](phases-2-to-8-handoff.md) is the
console specification and it is detailed — read it rather than the drawing. The wire
already carries `WatcherView`, `EvaluationView`, `ProfilesView`, `ProposalView` and
`ExitSignalView`, including both arms' counts side by side, the admission block reasons and
the budget figures. Money crosses as decimal strings. `EngineMasterControl` is page one and
must survive unchanged; the trade console is page two.

## 5. Decisions that override the plan text

Carried forward from `b71b9b7`, `aa0bc88`, `e09ff50` and this session. Read those four
commit bodies; the summary is here because getting them wrong is expensive.

- **Buy-first means dispatch order, not confirmed fills.** Four legs dispatch concurrently
  with the buys written first. Nothing waits on an ACK. The naked-short window this accepts
  is covered by recovery, not prevented.
- **Quantity awareness is a measurement, not only a control.** Both arms are priced every
  pass over the same snapshot and both are counted. The switch selects which may authorise.
  This comparison is a primary deliverable and it is already built — do not let Phase 5 or
  6 quietly stop computing the arm that cannot trade.
- **Margin blocks admission rather than ranking it**, and releases only on an
  Executioner-confirmed close. Amended by
  [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md): the
  blocking moves to an exact pre-dispatch call, scan time uses a padded approximate filter,
  a missing entry **passes** the filter rather than blocking it, and no reservation is taken
  at scan time at all.
- **Both slippage allowances are kept**, deducted separately at detection. `N_entry` drops
  the entry allowance after the fill because that deterioration is already inside
  `D_filled`.
- **Charges are local, synchronous and versioned, inside the Watcher's net gate.** The
  drawing's Margin Sense node claims otherwise and is stale on that point.
- **No gross-edge gate.** The reference system's `minGrossEdge` prefilter is safe only
  while it stays at or below the net gate and nothing enforces that, which is why it is
  dropped rather than tuned.

## 5a. Why a zero-residual abort releases margin, and why Phase 6 may not inherit it

`Reservations` releases on a settlement, and on an abort whose residual is zero. The second
is not a second exception to "release only on a confirmed close" — it is the same rule, and
the reasoning has to be written down because the next reader will otherwise either delete it
or, worse, carry it into the live adapter.

**Why it is sound in paper.** The reducer does not take the abort record's word for it. It
recomputes the residual from the leg records it has already accepted — confirmed fills, each
deduped by fill id — and refuses the record if the claim disagrees
(`ResidualMismatch`). A residual of all zeros therefore means every leg is confirmed to hold
nothing. And in paper the fill model *is* the authority: the filler runs in-process,
synchronously with the dispatch record, against the book carried on the proposal. There is no
second party who could have filled an order we believe was cancelled. Holding margin forever
against a box that provably never existed would be the wrong kind of caution: it would starve
the budget and, because a live box key is also suppressed from re-proposal, silently remove
that underlying from the depth-aware versus depth-blind comparison the sessions exist to
produce.

**Why it stops being sound live.** Under a real broker, local leg state is a belief, not a
fact. A cancellation the exchange did not honour reads as flat locally and is filled
upstream; a fill postback can arrive after the abort; `TRANSIT` means Dhan has not told us
whether the exchange took it. Every one of those makes a locally-zero residual compatible
with a real position.

**What Phase 6 must do instead.** Re-derive flatness from broker state — the order book, the
trade book, and `GET /orders/external/{correlation-id}` for a leg whose id was lost — before
any release. Do not extend the paper rule by widening the condition; make the live path ask,
and keep the paper path as the separate, narrower case it is. The `Mode` on every intent
record is what lets the two be told apart after the fact.

## 5b. What Phase 5 left open

- **An aborted box with residual is unwound in paper, not live.** `driver::unwind` offsets the
  confirmed residual at the reversed side, journals `UnwindIntent`/`Unwound`, and releases the
  margin only when the residual reaches zero. A partial unwind keeps the margin and may not
  state a realised figure; the realised result is computed once, on the flat transition, from
  the accumulated unwind credit against the partial entry debit. The operator triggers it with
  `POST /api/execution/{intent}/unwind`, or `execution.immediate_partial_unwind` does it
  without asking. The live equivalent needs the adapter and belongs to Phase 6.
- **`watcher.duplication` refuses `multiple_per_underlying`.** The evaluator keeps one best box
  per underlying, and no document specifies the per-underlying cap the other mode would need,
  so validation rejects it rather than accepting a control nothing honours. Specify the cap
  before building it.
- **The reserved figure is `estimated`, not `exact`.** It stays that way until the four Phase 0
  questions in §9 of
  [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md) are
  answered against a live token.
- **`margincalculator` is metered as an Order API, and that assumption changes the margin
  design.** The bucket is undocumented, so the pacer takes the tightest plausible one and
  labels it `margincalculator-as-order-bucket-unverified`. Follow the arithmetic before
  designing against it: the Order bucket caps the day at 7,000 calls, so §5 of the margin
  document's 9,030-key rotation **cannot complete even once**, and the 2,580-key
  width-collapsed fallback it holds in reserve costs 2,580 of 7,000 — **37% of the day's
  order budget** — for one pass, competing with the order placements it exists to protect.
  Under the Non-Trading reading the same rotation is free of any daily cap and the question
  is only pacing. The two readings therefore imply different designs, not different tuning:
  do not specify the rotation until the operator has the answer. Recorded here so the margin
  phase is not built against a ceiling that may not exist.
- **Phase 6 cannot be closed by an implementer.** Its acceptance needs tariff and API
  prerequisites the operator supplies, and the margin rotation is blocked on live calls.
  Build the typed requests, the rate scheduler and reconciliation against mocks; leave the
  gate open and say so.

## 6. Margin is the live problem — read this before Phase 5

Phase 4 shipped a margin path that passes its own tests and **cannot admit a box on a real
session.** The operator found this after the phase was reported; the analysis is
[margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md) and it is
authoritative over §9 of the plan. Three defects, of which one is fixed.

**Fixed, in `2003923`.** The evaluator committed a reservation for every candidate that
passed admission, before `better()` chose the single proposal per underlying, into a ledger
with no removal method. Margin was consumed by candidates that were only priced;
`entries_stopped` latched and every later scan in the process was starved. The engine could
propose about one box, once. `Reservations` is now the durable ledger and is not written at
scan time at all; scan-local contention lives on `Headroom`, resets each pass, and is
charged only for the emitted proposal. `committed_total` returns `Option` and fails closed
rather than reporting an overflowing sum as zero committed.

**Still broken, and both are one-line-shaped but Phase-0-gated.**

- `read_total` in `src/margin/provider.rs` parses `total_margin` as `f64`.
  `/margincalculator/multi` returns it as a **JSON string** — `"150000.00"`. Serde raises a
  hard type error, so every response becomes `Estimate::Unknown` and every box is
  `margin_unknown`. My tests passed because I wrote the fixtures as floats, which tested my
  assumption rather than the vendor's contract. **That is the lesson worth carrying: a
  parser fixture that you authored from the same belief as the parser proves nothing.**
- `/fundlimit` is never called, so `Budget::account_available` is never populated and
  `MarginSource::AccountMargin` permanently yields `NoAuthoritativeBudget`. The field name
  is `availabelBalance` — Dhan's own typo — and binding the correct spelling silently
  yields `None`.

**The cache key is wrong by design, not by mistake.** §9 told it to key on prices and
quantity; `MarginKey` does, faithfully; and both change every snapshot, so the key churns
and the cache can never hit. The replacement is **§4 of the margin document as revised in
`3707145`**, which keys on `[underlying, expiry, width, direction, product, session]` at one
lot and scales by lots at read time — *not* on contract ids, which an earlier revision of
that section proposed and which cannot complete a pass inside a 7,000/day order budget. Read
§4 before writing any of it, and note two things it does not yet settle: the key names a
class of box but the request needs a concrete strike pair, so the rotation has to choose a
representative pair per `(underlying, width)`; and its closing bullet still justifies
session-scoped invalidation by saying a universe change changes `contract_ids`, which the new
key no longer contains.

**The shape changes, not just the key.** Margin becomes two mechanisms: an approximate,
rotating, padded filter read from an immutable published table with no channel and no await
in the hot path, and an exact `/margincalculator/multi` call for one box immediately before
the Executioner dispatches it. The reservation is taken there, against the exact figure, and
nowhere else. That means **the hint channel in `src/margin/sense.rs` and the
`Watcher::attach_margin` plumbing are to be deleted**, not extended, and the publication
pattern to copy is `market_data::snapshot`'s `watch::Sender<Arc<…>>` with its buffer pool.

**Do not start rebuilding it.** §9 of the new document lists four questions, two of which
need a live call against a real token: which rate-limit bucket `margincalculator` occupies,
whether `totalMargin` includes premium payable, which of the contradictory request field
names Dhan actually accepts, and whether the response fields are genuinely strings. The
document says plainly that none of it is worth implementing until those are answered, and
the answers are to be recorded in its §2 with the raw response, dated.

**What this means for sequencing.** Phase 5 is durable paper execution and does not depend
on a working margin table — paper fills, the journal, the reducer and quantity ownership are
all independent of it. Phase 5 *does* own the confirmed-close path that finally writes and
releases `Reservations`, and under the new design the reservation is taken at dispatch
against the exact figure, so build that hook to the new document's §8 rather than to §9.
Ask the operator whether the margin rebuild comes before or after Phase 5.

## 7. Conventions

1. **No comments anywhere in `src/` or `ui/src/`.** No `//`, no `///`, no banners.
2. **Rust tests in `tests/` mirroring `src/`**, attached with
   `#[cfg(test)] #[path = "../tests/…"] mod tests;` at the foot of the source file. Console
   tests in `ui/tests/`. Shared fixtures in `tests/support/` and `ui/tests/support/` —
   there are already `box_fixtures.rs`, `profile_fixtures.rs` and `tests/watcher/support.rs`
   to reuse.
3. **Test what matters:** money, quantity and strike arithmetic, order construction and
   execution paths, and whether the interface can tell live data from stale. Not a test per
   function.
4. **Commit to `main`, no branches.** Body 150–200 words, under 250. Cover the constraint
   that forced the change, what was verified with real numbers, tradeoffs, and corrections.
   Do not restate the diff. Recent bodies run 167–240 words; match that.
5. **Files 200–400 lines normally, 800 maximum.** Currently over 400 and on a growth path:
   `src/server/http.rs` 717, `src/server/engine.rs` 612, `src/market_data/state.rs` 609,
   `ui/src/types/api.ts` 413. **Split these when your phase touches them**, not later —
   `state.rs` was allowed to reach 1,338 before the operator caught it, and both extractions
   are in the log (`3900182`, `207272e`) as the pattern to follow.
6. **Never deploy.** Images are built locally and shipped as tarballs; the operator runs
   deployment.

## 8. Verification

Run all of these at every phase boundary:

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
cd ui && npm run typecheck && npm test && npm run build
```

There is **no coverage tooling configured**. Report test counts and the §19 matrix rows you
closed by name; do not assert a percentage, and do not install a coverage tool to produce
one.

## 9. Prohibitions

Violating any of these fails the pass regardless of test results.

- **No gross-edge gate.** Entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics.
  Generation liveness and data presence are not age rejections and are allowed.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the
  evaluator**, and no `await` in it. A test enforces this; keep it passing honestly rather
  than by renaming.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task
  panic. Unknown is unknown.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This has caught real regressions four times now, including a corrupt depth level
  reading as 4.29 billion units and my own miscomputed gate fixture.
- **Do not invent defaults** for tariffs, tick-size units, the contract multiplier, or any
  §3 assumption-table row. Show unconfigured status instead. Phases 2 and 4 both shipped
  with the engine evaluating nothing rather than guessing a threshold; that was correct.
- **Nothing in these phases may place a live order.** Live enablement is a separate explicit
  action by the operator after Phase 9.

## 10. Open, and honestly unresolved

Nothing below has been closed. Do not treat any of it as settled.

- **Tariffs are unverified.** The card is `dhan-nse-options-2026-04-01-unverified`. Its buy
  leg of 100 at 100.00 totals ₹28.10, matching the reference's published worked example,
  and its sell differs from that example by exactly the 0.05% sell-STT gap between the two
  brokers — so it is corroborated, not broker-confirmed. `--box-math` prints it head by
  head for comparison against a real contract note.
- **Tick size is read as paise**, a unit Dhan does not document, protected only by a range
  guard. Nothing may price an order from it without confirmation. It currently rounds a
  limit and nothing more.
- **Contract multiplier is not carried.** `Q = lot_size × lot_multiplier`. A multiplier
  other than 1 would be silently wrong. Confirm whether Dhan states one separately.
- **The §3 assumption table is unresolved.** Every row is still "Proposed".
- **No broker round trip has been timed.** See the Phase 6 caveat.
- **`UnpricedCharges` is unreachable with the shipped card** — no realistic turnover
  overflows an `i128` rate product — so its tests reach it through a pathological card. The
  variant is kept because §7.2 anticipates a card that cannot price a head.
- **The four margin Phase 0 questions** in §9 of
  [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md): the
  rate-limit bucket, whether `totalMargin` includes premium, which request field names Dhan
  accepts, and whether the response is string-typed. Two need a live call. Nothing under
  `src/margin/` should be rebuilt before they are answered and recorded.
- **The funds endpoint is not built**, so `MarginSource::AccountMargin` is permanently
  `NoAuthoritativeBudget`. The field is spelled `availabelBalance`.
- **The multi-margin response parser is wrong** — `f64` against a string-typed field. See §6.
- **Margin rotation, the pad, and the published table are not built.** What exists is a
  demand-driven hint channel at concurrency one, which the new document replaces rather than
  extends.
- **The realised P&L ledger has no source.** `effective()` takes totals, so
  accumulating-per-tick is impossible by construction, but Phase 4 passes
  `Ledger::default()`. Phase 8's Collector fills it.
- **Per-underlying evaluation reuse is not built**, deliberately. §15 puts book-version
  caching after the correctness baseline and a full ±3 scan is p99 1454µs against a 5 ms
  target. The operator has explicitly accepted this and asked that it not be retrofitted
  without a measurement that demands it.
- **The capture floor is the plan's proposed 2 ms, not measured.** `frame_interval_p50_us`
  is on the wire so it can be set from evidence.
- **The 55-slot subscription ceiling** binds once roughly 13 concurrent boxes hold legs
  outside a re-centred band.
- **`docs/PROGRESS.md` and the architecture docs were not updated** across Phases 1 to 4.
  The plan says to update conflicting descriptions only after implementation; that debt is
  outstanding and the operator knows.

## 11. Traps that cost me time

- Tests attach with `#[path]` whose depth is relative to the source file's nesting:
  `../tests/…` from `src/x.rs`, `../../tests/…` from `src/a/b.rs`. Both appear in the repo
  and both are correct.
- Test modules use `use super::*`, so they see the parent's private imports. Removing an
  import from a source file can break its test module and the error appears in the test file.
- `git add src/market_data` does not stage the deletion of `src/market_data.rs`. Check
  `git ls-tree HEAD` after a file becomes a directory.
- `cargo build` does not compile `#[cfg(test)]`, so a missing test file only fails under
  `cargo test` or `cargo clippy --all-targets`. Run clippy with `--all-targets`.
- clippy's `inconsistent_digit_grouping` rejects `100_000_00`; write paise as
  `10_000_000`. It also caps functions at seven arguments, which is why admission state is
  bundled into `AdmissionState` rather than passed as three parameters.
- A `watch` receiver's borrow guard must be dropped before evaluation. `latest()` in the
  scheduler exists for exactly that and clippy will push you toward the correct one-liner.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan you found wrong. The plan has been
corrected several times from implementation findings and that is the expected direction of
travel. State what you verified and what you could not. **Do not declare a gate closed —
the operator does that.**
