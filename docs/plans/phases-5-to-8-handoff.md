# Handoff — Phases 5 to 8

Authorised scope: Phases 5 through 8 of
[the watcher plan](depth-aware-watcher-executioner-and-live-console.md). Phase 9 and live
enablement remain a separate explicit decision by the operator. Phases 1 to 5 are done and
committed and Phase 6 is part-built; §2 below is what they left you.

Where this file and the plan disagree, this file wins. Where the plan and the operator's
drawing disagree, the plan wins.

## 1. What to read, and what to disbelieve

**Authoritative and live, in this order:**

1. **`git log`.** This repo carries no comments in `src/` or `ui/src/`, so the commit body
   is the only place reasoning lives. It is not a changelog — it is the design record, and
   it is current. Read the whole unpushed range before writing anything:

   ```sh
   git log origin/main..HEAD --stat
   git log origin/main..HEAD          # the bodies are the point, not the subjects
   ```

   Do not trust a commit count written here; the operator pushes between sessions and the
   range moves. When a line looks arbitrary, `git blame` it and read the commit; that is the
   contract the convention buys you.
2. **`docs/plans/`** — the live design pointers. This file, then
   [phases-2-to-8-handoff.md](phases-2-to-8-handoff.md) for the console specification in
   its §4 and the decisions in its §2, then
   [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md), then
   the plan itself. §0 of the plan lists what had landed as of Phase 1 and is *not*
   maintained past that; this file supersedes it.
   [dhan-order-execution-api.md](dhan-order-execution-api.md) is the order API reference
   Phase 6 needs, and its §8 lists the six questions only a live one-lot trial can settle.

   **`margin-sense-rotation-and-admission.md` supersedes §9 of the plan** and §9 now carries
   a banner saying so. Its **§4 was revised in `3707145`** and the key it now specifies is
   *not* the one an earlier revision proposed — read §4 itself, not a summary, before
   touching anything under `src/margin/`. §6 of this file explains what that means for the
   code as it stands.

   **§12a, §12b and §12c of the plan were added after Phase 5** and specify switch authority:
   the resolution order, two new controls, and an audit of three that did not enforce what the
   console claimed. They are built; §5d of this file records what they cost and the two
   readings the text did not settle.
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

**The fastest way to orient in the code**, none of which needs credentials or a network:

```sh
cargo run -- --box-math               # charge card, entry and exit fixtures, one walked box
cargo run -- --paper-box              # one paper box: intent, fills, settle, abort, unwind
cargo run --release -- --box-scan     # full band scan benchmark over a synthetic universe
```

`--paper-box` is the best single read of the execution half. It walks a box from durable
intent through paper fills, establishment, a converged exit and settlement; then a second box
that half fills, aborts with residual and is unwound flat at a recorded loss; then it replays
the 71-record journal it just wrote and checks the reconstruction against the state built as
the records landed, and finally cuts the tail to show torn-tail detection.

## 2. Where you are starting

HEAD is the commit that added §5e below; the working tree is clean.
**573 Rust tests, 96 console tests, `cargo fmt --check` clean,
`cargo clippy --all-targets --offline -- -D warnings` clean, console typecheck and build
clean.** Those are the numbers to beat, not regress.

### Built, and the invariant each carries

| Module | What it is | Invariant you must not break |
| --- | --- | --- |
| `src/strategy/money.rs` | `Price`/`Quantity`/`Money`/`Rate`, checked throughout | `i64` price units at 100,000 per rupee; `i128` totals; no floats in a decision; rounding is half away from zero and explicit per head |
| `src/strategy/depth.rs` | the fixed-Q five-level walk and the touch-only walk | absent levels are skipped, not trusted; nothing extrapolates past L5; the limit is the worst consumed price on tick, never the VWAP |
| `src/strategy/fees.rs` | the versioned charge card | `Rate::plus` combines exchange and IPFT **before** rounding; splitting that changes every fee. Version reads `-unverified` and must keep saying so until a contract note confirms it |
| `src/strategy/box_math.rs` | roles, entry predicate, §7.3 exits, `realised_net` | entry is `N_detected >= EntryGate` and nothing else; `realised_net` cannot see a buffer or allowance because they are not parameters. `ClosingLeg` carries the tick-rounded `limit_price`, because an exit cannot be dispatched without one |
| `src/strategy/oracle.rs` | the deliberately slow reference | it is the equivalence authority for every optimisation. Do not delete it, do not speed it up |
| `src/strategy/selector.rs` | ATM, window, pairs, recentre | ATM from the ladder's own strikes with the lower tie; clip at chain edges; recentre past 65% of a step |
| `src/market_data/snapshot.rs` | the projection, pool and publisher | reclamation is `Arc::into_inner`, so a buffer a reader holds is never reused; capture is incremental against a dirty set |
| `src/watcher/summaries.rs` | the A/B side bundles with folded charges | A and B are strike-local and direction-free; that is why `A[i]+B[j]` and `B[i]+A[j]` work |
| `src/watcher/evaluator.rs` | the pair loop, both arms, admission | no `await`, no client, no clock. A test greps the file for `reqwest`, `tokio`, `Instant` and friends |
| `src/watcher/scheduler.rs` | the evaluation task, and position resolution | one evaluation at a time; `watch` means coalescing, never a backlog. Held positions arrive keyed by **security id** and are re-resolved to snapshot indices every pass, because an index is only valid inside one universe version |
| `src/watcher/dispatch.rs` | proposals and exit signals into execution commands | a proposal carries the depth it was priced on; the Executioner holds no snapshot and a later book is not a fair reference for a fill |
| `src/watcher/monitor.rs` | exit signalling over held positions | an unpriceable leg is `unpriced`, never a closed box |
| `src/execution/journal.rs` | the durable execution log | `<crc32 hex> <json>` per line, fsynced before the leg it authorises; a torn tail is truncated on open, and damage or a sequence gap anywhere else refuses to open rather than dropping records |
| `src/execution/book/` | the validated reducer | it recomputes rather than trusts: an establishment must match the debit its own fills give, a settlement the credit and `realised_net`, an abort its residual. **Validate before mutating — a refused record must leave the book byte-equal** |
| `src/execution/legs.rs` | per-leg quantity ownership | filled units never decrease; fill ids dedupe; a cancelled leg keeps its fills; a late acknowledgement cannot roll the status back |
| `src/execution/driver/` | the shared dispatch engine | one path for the Executioner and the walkthrough, so `--paper-box` exercises production code. Every stage boundary is timed |
| `src/execution/executioner.rs` | the task that owns the journal | spawned per trading day from `engine::run`, so it outlives a feed connection; refuses a duplicate box key; publishes reservations and exposure after every change |
| `src/execution/paper.rs` | the paper fill model | limit-bounded, partial-capable, and liquidity is owned per `(security_id, side)` so two boxes cannot be filled from the same resting units and a buy cannot consume the bids its own exit needs. No latency, no haircut — optimistic and uncalibrated |
| `src/dhan_api/orders/` | the `/orders` wire: typed request, defensive reply, the recovery reads | the request refuses rather than rounds — a sub-paise limit, an index segment, a correlation id outside 30 characters or the broker's character set, a market order anywhere but a drain exit. The readers treat anything they cannot read as **unknown, never failed**, and **absence only ever follows from a complete list** — a failed lookup is not evidence an order was never taken. A price from the broker is carried as text until a capture says it can be money |
| `src/dhan_api/static_ip.rs` | the whitelist assertion | everything that is not a match refuses placement, and an unreadable whitelist is unknown rather than wrong. The seven-day lock is why the date is reported, not just the mismatch |
| `src/dhan_api/pacing.rs` | the single REST pacer | one scheduler, four windows; every Dhan REST call this process makes asks it first. `background_per_second` is reserved capacity orders can always take, and `Window::new` refuses a window that leaves none |
| `src/margin/` | budget, cache, admission, provider, Margin Sense | unknown is never zero; margin blocks rather than ranks; nothing reserves at scan time. **Read §6 — this module is known not to work end to end** |
| `src/control/authority.rs` | `Authority`, `RunState`, `Drain` | `Authority` is **projected** from `Settings` by a `const fn`, never stored beside it, and `RunState` is derived from it plus what is open — there is no third persisted value to fall out of step |
| `src/control/switches.rs` | the seven switches and how they persist | `refusal(switch, settings, environment, wanted)` is the one rule the console and the setter both ask, so a lock cannot be enforced in one place and explained in another |
| `src/server/engine/schedule.rs` | the four session edges | `next_edge` is pure over `(now, holidays)`; the 09:15 edge is gated by auto start and 15:20, 15:30 and 15:43 are not, so an engine switch never survives a session and a drain that misses its window always alerts |
| `src/control/` | switches, profile schema, revisions | Save never activates; Apply is a compare-and-swap on the expected revision; validation refuses, never clamps |

### Facts about the running engine

- **With no profile revision applied, the engine evaluates nothing.** It connects,
  subscribes, captures snapshots and reports capture telemetry, and the console says
  `unconfigured`. This is deliberate — every threshold is an operator decision and none has
  a default. Configure with `POST /api/profiles/{name}` then
  `POST /api/profiles/{name}/apply` carrying `expected_active_revision`.
- **The execution loop is closed, in paper.** A proposal crosses a 32-slot bounded channel
  to the Executioner, which journals the intent, fills it against the depth the proposal
  carried, and publishes `Arc<Reservations>` and `Arc<Exposure>`. The Watcher reads both:
  reservations bound its headroom, positions become monitorable, and a box key already live
  is not proposed again. Exit signals cross back the same way and settle.
- **Margin held survives a reconnect and a restart.** `Reservations` is derived from the
  journal-backed book, not owned by the `Watcher`, because the `Watcher` is rebuilt on every
  feed connection and used to lose every committed rupee with it. Recovery replays the day's
  journal **before authentication** and publishes the table, so nothing evaluates against a
  budget that reads free.
- **Nothing can place a live order.** There is no broker client under `src/execution/`, and a
  test greps the core for one. `Environment.live_execution_built` is `false`, so the live
  trading switch reports unavailable with the reason that only paper execution is built. The
  typed request and the reply parser exist under `src/dhan_api/orders/`, reachable only from
  the `--order-wire` diagnostic; nothing calls them over a socket.
- **Stopping the engine drains the book; it does not strand it.** A `RunState` derived from
  the switches, the clock and what is open decides whether entries are priced at all and
  whether an exit is forced regardless of §7.3. `Kill` over live exposure closes the book
  before it halts; `Kill` over paper halts at once. Entries close at 15:20, the engine stops at
  15:30, and a drain that has not finished by then alerts three times. Every refusal is counted
  and reaches the console. **§5d is the section to read before touching any of this**, because
  §12b of the plan still contains the instruction the operator reversed.
- **Every Dhan REST call is paced.** One scheduler, four windows, orders prioritised over
  margin and quote work with reserved capacity they can always take. Startup prints the
  bucket `margincalculator` is assumed to occupy, because that assumption is unverified.
- **Margin Sense still issues real `POST /margincalculator/multi` calls** once a profile is
  active and candidates qualify — now through the pacer, but still on the demand-driven hint
  channel the margin document replaces. **Every one of those calls still fails to parse** —
  see §6. The operator was offered a switch to keep it dark and has not answered; ask before
  assuming.

## 3. The constraint that will shape your work

`clippy -D warnings` fails on an unread field, an unused method and an unconstructed enum
variant, and there is **no `#[allow]` anywhere in `src/`**. Combined with building a phase
whose consumer is the *next* phase, this is the dominant design pressure in this repo, and it
keeps finding real design gaps rather than being mere friction:

- it forced `--box-math` into existence, which is now the surface where unverified tariffs
  can be held against a contract note, and `--paper-box` for the same reason one phase later;
- it found `product` missing from the profile, because `Product::Intraday` had no
  constructor;
- it found `UnderlyingQuote` carrying four fields nothing read;
- it made the absence of a margin release path explicit rather than accidental;
- it refused a `Granted { bucket, waited }` permit whose fields nothing consumed, which is
  why `Pacer::permit` returns a bool and the wait time will arrive with its reader;
- it refused the pacer itself until it had a production caller, which is what turned "write a
  rate scheduler" into "wire every REST path through it" in one change.

The rule to work by: **wire a field to a real reader in the same change that adds it, or do
not add it yet.** When the only honest reader is telemetry, that is a legitimate reader.
When there is no honest reader, cut the field and add it with its consumer. A test-only
helper takes `#[cfg(test)]` so production cannot name it — that is how
`margin::admission::detached` keeps the live path from forgetting to supply a real
reservations receiver.

A counter added to `Frame` must be threaded through `Coverage`, the state view,
`ui/src/types/api.ts` and `ui/tests/support/factories.ts` or typecheck fails. Same for any
new view field.

## 4. Phases and gates

Build in order. Meet each gate before starting the next. Commit at each boundary; do not
deliver a phase as one commit if it can be split into steps that each compile and pass.

| Phase | Deliverable | Gate | State |
| --- | --- | --- | --- |
| 5 | Durable paper execution | Crash and partial-fill scenarios replay from the journal; paper cannot reach live placement; margin releases on a confirmed close and on nothing else | **Built; three gate criteria accepted by the operator.** §5a and §5b are what it left |
| 6 | Dhan adapter and recovery | Mocked full lifecycle including races passes; **per-leg dispatch, ACK and fill timings instrumented before the adapter can place anything** | **Paused at the pure boundary on the operator's decision** — see §5c |
| 7 | Runtime console | Save→Apply and reconnect verified end to end; no fabricated live values; reduced-motion and narrow-width checks pass | Not started |
| 8 | Collector and session integration | Outages lose no outcome; nothing unfinished is deleted at feed close or reset; recovery runs at boot | Not started. Recovery at boot already runs, from `Executioner::open` |

**Phase 7 notes.** §4 of [phases-2-to-8-handoff.md](phases-2-to-8-handoff.md) is the console
specification and it is detailed — read it rather than the drawing. The wire already carries
`WatcherView`, `EvaluationView`, `ProfilesView`, `ProposalView`, `ExitSignalView` and
`ExecutionView`, including both arms' counts side by side, the admission block reasons, the
budget figures, the execution counters and the residual boxes awaiting an unwind. Money
crosses as decimal strings. `EngineMasterControl` is page one and must survive unchanged; the
trade console is page two. Nothing in `ui/src/` has been written for the execution or
residual views yet — the types exist in `ui/src/types/api.ts` and no component reads them.
**§12a of the plan binds page two:** `EngineRun`, `EngineAutoStart` and `LiveTrading` appear on
both pages as the same `SwitchView` posting to the same route, not as a second boolean.

**Phase 8 notes.** `migrations/0001_init.sql` declares `box_candidate`, `box_order`,
`box_fill` and `pnl_day` and nothing writes them. Read them against
`src/execution/records.rs` before designing the projection: there is no box identity column,
no idempotency key on any of the three, `security_id` is `TEXT` where the feed carries `i32`,
and `NUMERIC(14,4)` cannot hold the fifth decimal of a price unit. A `0002_` migration is
needed; `src/storage/db.rs` compiles the files in, so the VPS never needs the repo.

## 5. Decisions that override the plan text

Carried forward from `b71b9b7`, `aa0bc88`, `e09ff50` and the Phase 5 sessions. Read those
commit bodies; the summary is here because getting them wrong is expensive.

- **Buy-first means dispatch order, not confirmed fills.** Four legs dispatch concurrently
  with the buys written first. Nothing waits on an ACK. The naked-short window this accepts
  is covered by recovery, not prevented.
- **Quantity awareness is a measurement, not only a control.** Both arms are priced every
  pass over the same snapshot and both are counted. The switch selects which may authorise.
  This comparison is a primary deliverable and it is already built — do not let a later phase
  quietly stop computing the arm that cannot trade.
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
- **The rate scheduler and the margin token bucket are one concern.** One Dhan account, one
  set of ceilings. Two independent pacers each believing itself compliant would breach the
  cap together. Margin rotation is a *client* of `src/dhan_api/pacing.rs`; it does not own a
  pacer. The buckets are not collapsed into one number, because a 1/s quote bucket and a
  10/s order bucket cannot share a rate — one pacer, four windows.

## 5a. Why a zero-residual abort releases margin, and why Phase 6 may not inherit it

`Reservations` releases on a settlement, on an abort whose residual is zero, and on an unwind
that reaches flat. None of these is an exception to "release only on a confirmed close" — they
are the same rule, and the reasoning has to be written down because the next reader will
otherwise either delete it or, worse, carry it into the live adapter.

**Why it is sound in paper.** The reducer does not take the abort record's word for it. It
recomputes the residual from the leg records it has already accepted — confirmed fills, each
deduped by fill id — and refuses the record if the claim disagrees (`ResidualMismatch`). A
residual of all zeros therefore means every leg is confirmed to hold nothing. And in paper the
fill model *is* the authority: the filler runs in-process, synchronously with the dispatch
record, against the book carried on the proposal. There is no second party who could have
filled an order we believe was cancelled. Holding margin forever against a box that provably
never existed would be the wrong kind of caution: it would starve the budget and, because a
live box key is also suppressed from re-proposal, silently remove that underlying from the
depth-aware versus depth-blind comparison the sessions exist to produce.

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

- **The unwind is paper-only.** `driver::unwind` offsets the confirmed residual at the
  reversed side, journals `UnwindIntent`/`Unwound`, and releases the margin only when the
  residual reaches zero. A partial unwind keeps the margin and may not state a realised
  figure; the realised result is computed once, on the flat transition, from the accumulated
  unwind credit against the partial entry debit. The operator triggers it with
  `POST /api/execution/{intent}/unwind`, or `execution.immediate_partial_unwind` does it
  without asking. The live equivalent needs the adapter and belongs to Phase 6.
- **`watcher.duplication` refuses `multiple_per_underlying`.** The evaluator keeps one best
  box per underlying, and no document specifies the per-underlying cap the other mode would
  need, so validation rejects it rather than accepting a control nothing honours. The operator
  has explicitly deferred specifying that cap: it interacts with margin headroom, and until
  the rotating margin table exists any number is unfalsifiable. **Keep the refusal.**
- **The reserved figure is `estimated`, not `exact`.** It stays that way until the four Phase
  0 questions in §9 of
  [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md) are
  answered against a live token. The `MarginBasis` on every intent record is what will let an
  estimated-era box be told from an exact-era one.
- **`margincalculator` is metered as an Order API, and that assumption changes the margin
  design.** The bucket is undocumented, so the pacer takes the tightest plausible one and
  labels it `margincalculator-as-order-bucket-unverified`, printed at startup. Follow the
  arithmetic before designing against it: the Order bucket caps the day at 7,000 calls, so a
  9,030-key per-box rotation **cannot complete even once**, the 2,580-key width-collapsed
  keying costs **37% of the day's order budget** for one pass, and the 860-key interpolated
  form costs 12%. Under the Non-Trading reading the same rotation has no daily cap at all and
  the question is only pacing. The two readings imply different designs, not different tuning.
- **The realised ledger now has a source, and it is not wired to the budget.**
  `Book::realised()` accumulates from settlements and flat unwinds, but
  `Watcher::new` still passes `Ledger::default()` into `effective`, so
  `increase_with_realised_profit` and `decrease_with_realised_loss` change nothing yet. The
  producer and the consumer exist and are not connected; connecting them is a small change
  with a real behavioural consequence, so do it deliberately rather than as a side effect.

## 5c. Phase 6: what is built, and what is next

Built, and why in this order:

- **`src/dhan_api/pacing.rs`** — the single pacer, described in §5. Every Dhan REST call in
  the process goes through it: consent and the token exchange, the instrument master, the spot
  quote poll and `margincalculator`. Verified with `start_paused` so the windows are
  exercised deterministically rather than by wall clock, and each assertion was checked to
  bite by disabling the window it guards.
- **The per-leg timings** — the caveat that cannot be recovered, done before any adapter can
  place. `order_placement` became four series, not one, because §10 of the plan asks for
  send, acknowledgement, first fill and final fill separately. Each is measured from the
  moment the leg's dispatch begins, so **the four are cumulative rather than disjoint**.
  `backend` is the whole command, accept to publish. `Measurement::not_built` is deleted;
  nothing is unbuilt any more. In paper these measure our own overhead — every stage boundary
  is an fsync, which §11 of the plan says to measure rather than assume — and the point is
  that the rings are already threaded to the console, so the first live order is measured
  instead of being the run where the plumbing gets discovered.

**Phase 6 is paused at placement, deliberately, by the operator's decision on 2026-09-23.**
Steps 1, 2 and the read half of step 4 are done. **Step 3 and the placement half of step 4
are not to be started until a live one-lot capture exists.** The reasoning, which the operator asked to be on the record:

- Wrong fill accounting is wrong money, where a transport bug is only a failed request. There
  is no live capture, so every parsing rule for fills would be a guess.
- `averageTradedPrice` is documented as `integer`, which cannot be true for an option premium.
  That is the **second** confirmed type error in these tables, after
  `/margincalculator/multi` returning string totals where the single-order endpoint returns
  floats. Two independent instances means the parameter tables are a hint, not a contract.
- The three gates that keep a live order impossible — `live_execution_built = false`, so
  `LiveTrading` cannot be turned on, so `Mode::Live` is never selected — are real, but the top
  one is a single line from being reachable. Building a placement path behind it is not worth
  that.

Run `cargo run -- --order-wire`, place one live one-lot order, and diff the two. §8 of the
order document lists what only that call can settle. **`cargo run -- --order-reads` is the
other half of the capture** and needs no order at all: it reads today's books on a live
account, prints exactly what came back, and measures whether `exchangeTradeId` can identify a
fill. Three of §8's questions may fall out of the reads alone — the `/orders` rate limit, how
slicing is counted, and the acknowledgement boundary.

Next, when that capture exists, in this order:

1. ~~**Typed `/orders` requests.**~~ Done in `860086e`. `src/dhan_api/orders/request.rs` builds
   the body from an `Envelope` (segment, product, order type, validity) and a `Leg`; it refuses
   an index segment, a correlation id outside the broker's 30 characters or its character set, a
   zero quantity, a non-positive or absurd limit, and **a limit finer than one paise**, because
   the wire carries two decimals and silently rounding a limit is worse than refusing it. The
   correlation rule moved here from `execution::records`, and `driver::commit` calls it, so paper
   enforces exactly what live will.
2. ~~**Defensive response parsing, separated from transport.**~~ Done in `860086e`.
   `src/dhan_api/orders/reply.rs` is `read_placement(http_status, body)` over bytes. Its rule:
   **unreadable never means failed.** Only an explicit `REJECTED` status, or a 4xx naming no
   order, is a refusal; a 5xx, a non-JSON body and a reply carrying no order id are all unknown,
   because a phantom leg costs more than a reconciliation read. `cargo run -- --order-wire`
   prints the four bodies one box produces and how ten handwritten replies read — **diff a live
   capture against it rather than trusting either.** §3 of the order document was corrected in
   the same commit: the status set is six values, not three.
3. **A paper/live adapter boundary.** §15 of the plan wants an enum at the boundary, not
   virtual dispatch per call. `Executioner` already carries `Mode`; the placement seam is the
   only thing that needs to vary, and paper must remain unable to name the live path.
   **The honest shape is not symmetric:** paper resolves a leg the moment it is sent, live
   learns only that the broker holds an id, and fills arrive later from postbacks or the
   reconciliation reads in step 4. A seam that pretends live returns fills is a lie, so the
   variant carrying fills should be constructible only by the paper arm.
   **Steps 3 and 4 are one commit, not two.** Splitting them ships a path that places four
   real orders and cannot account for them, and the no-dead-code rule would otherwise be
   satisfied only by an arm nothing constructs. Build the reader with the writer.
   `Kind::Drain` already exists on the request builder for the market order a drain exit is
   allowed to send; the exit planner that chooses it is part of this work.
4. **Unknown-order reconciliation.** The **reads are built** in
   `src/dhan_api/orders/reads.rs`: `GET /orders`, `GET /orders/{order-id}`,
   `GET /orders/external/{correlation-id}`, `GET /trades` and `GET /trades/{order-id}`, all
   through the pacer as `Bucket::Order` at `Priority::Critical` — §10 reserves capacity *for*
   recovery, so when placement lands it is the **entry** placement that should yield to these,
   not the reverse. `omsErrorCode` and `omsErrorDescription` carry the real rejection reason.
   The rule the module is built around: **absence is only ever concluded from a complete
   list.** `locate` over a whole day's book may answer `Absent`; a single-order lookup never
   may, whatever it returns, because a wrong `Absent` invents a phantom leg.
   What remains is the **consumer**: deciding which unresolved legs to ask about, and what to
   journal from the answer. That is fill accounting, and it is blocked — see §5e.
5. **The exact pre-dispatch margin call.** §3 and §8 of the margin document: one box, four
   legs, `includePosition: true`, called once by the Executioner immediately before it
   dispatches, and the only place a reservation is taken against an exact figure. This is the
   one use of `/margincalculator/multi` that survives the §4 revision — it prices a
   portfolio, which is exactly the marginal question admission asks at that moment. **Do not
   batch several boxes into one call**; §4 explains why the total cannot be decomposed back.

**The gate cannot be closed by an implementer.** Its acceptance row needs tariff and API
prerequisites the operator supplies, and the margin rotation is blocked on live calls the
operator has not made. Build against mocks, report honestly, and leave the gate open.

## 5d. Switch authority and the drain — what §12a to §12c cost, and what they left

Read §12a, §12b and §12c of the plan first. **§12b's "refuse every `Command`" instruction was
reversed by the operator in `9643925`**, and this section describes what is built, not what
that paragraph says.

### The run state, and why stopping is not a flip

`EngineRun` is not a boolean state. What every consumer asks is `RunState`, derived — never
stored — from `Authority { killed, running, entries_open, live_permitted }` and what is
actually open:

| | entries | exits and unwinds | reached when |
| --- | --- | --- | --- |
| `Running` | yes | yes | the switch is on, the market is open, before 15:20 |
| `Draining(Killed)` | no | yes | `Kill` engaged with **live** exposure open |
| `Draining(EntriesClosed)` | no | yes | 15:20 to 15:30 with anything open |
| `Draining(Halting)` | no | yes | the switch off, or the session over, with anything open |
| `Stopped` | no | no | nothing is open, or `Kill` over paper only |

Two enforcement points read it, and both are tested: the watcher suppresses entry pricing and
forces exits while draining, and the Executioner's intake refuses entries but accepts the
close. **A kill over paper exposure halts immediately** — paper is fiction, carries no
delivery obligation, and the residual unwind already frees its margin and box keys.

Everything else follows from that table rather than from a rule: a manual stop at 11:00 drains
and then stops, a manual stop when flat stops at once, 15:20 to 15:30 is the budget for
getting flat, and a process started at 16:00 with the switch left on is `Stopped` because the
market is shut.

### Two readings the documents did not settle

- **`EngineRun` off stops evaluation, not the feed.** §12c asked which; exiting needs prices,
  and releasing the socket is what `Kill` does — two switches that do the same thing are one
  too many.
- **The 15:30 off edge is unconditional; only the 09:15 on edge is gated by
  `EngineAutoStart`.** §12a says auto start fires twice and also says a manual start with auto
  start off still ends at 15:30. Both are true only if the off edge belongs to the session.

### What a drain does to an exit

Exits during either drain ignore §7.3. `evaluate_exit`'s `expiry_safety_active: bool` became
`Forced`, and `ExitReason::Drain` is new, because a journal that records `EXPIRY_SAFETY` when
a kill forced the close is lying about why. **An economic reason that fired on its own still
wins** — the action is identical and the reason is more informative. `Forced` replaced a
force path that nothing ever set to true, so wiring §7.3's expiry window means re-adding a
variant and finding the days-to-expiry input; it is no less built than it was.

### A drain that does not finish

Three escalating alerts, on the session walker in `src/server/engine/schedule.rs`: at 15:30
that the drain did not finish and exits keep being worked, at 15:43 that there is no feed left
to price a close with, at 15:45 that the reset is releasing execution and nothing inside the
process can close those boxes afterwards. Each reaches Telegram and the activity journal. They
fire on the clock rather than on the transition to flat, so a drain finishing at 15:29:59 is
silent and one finishing at 15:30:01 alerts once.

### The other two switches from §12b

- **`LiveTrading` gates entries only, never a close.** A live entry is refused while the
  switch is off; an exit never is, because refusing to close real exposure is the failure this
  whole section exists to prevent. Phase 6 extends this gate rather than adding one beside it.
- **`BrokerAutomatedLogin` gates every path.** The decision is the pure
  `automation_for(drive, permitted, endpoint)`; the old code chose the endpoint in one match
  and explained the skip in another, which is how it came to gate one path and explain the
  other.

`Authority` is projected from `Settings` by one `const fn` and published on its own `watch`
channel, written only where `Settings` is written, so there is no second copy of a boolean to
disagree with the first. Both new switches **default on**: a settings file written before they
existed described an engine that ran, and absent reading as stopped would silently kill a
session. A test pins the `Default` impl equal to the serde defaults.

Left open: **the trade control page does not exist**, so §12a's rule that `EngineRun`,
`EngineAutoStart` and `LiveTrading` are one field rendered on two pages has nothing to render
twice yet. Whoever builds it must render the same `SwitchView`, and must show `Draining` —
`WatcherView.run_state` and `run_state_detail` carry it.

## 5e. What the broker's own types have cost, and the one that still blocks fills

Three of Dhan's documented types are now known wrong, and the pattern matters more than any
one of them: **the parameter tables are a hint, not a contract.** Anything parsed from them
gets a defensive reader and a refusal, never a coercion.

| Where | The table says | What is true | What it cost |
| --- | --- | --- | --- |
| `/margincalculator/multi` | `total_margin` float | JSON string `"150000.00"` | every margin read was `Unknown`; fixed in `21e9339` |
| `/orders` reply | three statuses | six on placement, seven on a read | an unrecognised status would have read as an error |
| order row | `averageTradedPrice` integer | cannot be true of an option premium | **still blocking fill accounting** |

**The blocker, precisely.** Journalling a fill needs two things from the broker: a price, and
an identity to deduplicate on. Neither survives inspection:

- `averageTradedPrice` is documented `integer`. An option premium is not an integer, so either
  the type is wrong or the units are not rupees, and a parser that guesses gets money wrong.
- `exchangeTradeId` is the only candidate for a fill identity, and **Dhan's own trade-book
  sample gives it the same value as `exchangeOrderId`**. An identity that collides with its
  order cannot distinguish a second fill from a repeat of the first. Dedupe on it as shown and
  either two fills collapse into one or one is counted twice; both are wrong money.

So `reads.rs` carries both as **the text they arrived as** and never as `Money`.
`--order-reads` measures the identity question on live rows and prints the verdict; that
measurement is what unblocks step 3, not a decision.

**Static IP is settled and is not a prerequisite for the reads.** The documentation is precise:
whitelisting is required for the Order Placement APIs — Orders, Super Order, Forever Order —
and *fetching order or trade details requires none*. The earlier assumption in this repository
that it gated the whole phase was wrong in both directions. The IP is whitelisted on the
dashboard, and `src/dhan_api/static_ip.rs` asserts it at login: it compares both whitelisted
addresses against `DHAN_STATIC_IP` and reports the date from which either may next be changed,
because a whitelisted address is locked for seven days and that date is what makes a drift
fixable on a known day rather than discovered mid-session. Every outcome that is not a match
refuses placement, and an unreadable whitelist is unknown rather than wrong.

## 6. Margin is the live problem — read this before touching `src/margin/`

Phase 4 shipped a margin path that passes its own tests and **cannot admit a box on a real
session.** The operator found this after the phase was reported; the analysis is
[margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md) and it is
authoritative over §9 of the plan.

**Fixed, in `2003923` and `8bdf437`.** The evaluator committed a reservation for every
candidate that passed admission, before `better()` chose the single proposal per underlying,
into a ledger with no removal method — so margin was consumed by candidates that were only
priced, `entries_stopped` latched, and the engine could propose about one box, once. And
`Reservations` lived on the `Watcher`, which is rebuilt on every feed connection, so a
reconnect wiped every committed rupee and the engine read its whole budget as free.
`Reservations` is now derived from the journal-backed book and published on a `watch` channel
whose lifetime is the process; the `Watcher` reads it and cannot construct one itself.

**Still broken, and both are one-line-shaped but Phase-0-gated.**

- ~~`read_total` parses `total_margin` as `f64`.~~ **Fixed, parser only, on the operator's
  explicit authorisation.** It now walks a `Value` and accepts a string or a number at any of
  the documented keys, and the documented eight-field multi body from §2 of the margin document
  reads. **The lesson is still worth carrying: the old fixtures passed because they were
  authored from the same belief as the parser, so they tested the author rather than the
  vendor.** `build_request` was deliberately left wrong — it sends `includePositions`, which
  matches neither of the vendor's two samples, and an `orderType` that is not a documented
  parameter of either margin endpoint. Fixing the reader does not make the writer right, and
  §9's Phase 0 questions own the writer.
- `/fundlimit` is never called, so `Budget::account_available` is never populated and
  `MarginSource::AccountMargin` permanently yields `NoAuthoritativeBudget`. The field name
  is `availabelBalance` — Dhan's own typo — and binding the correct spelling silently
  yields `None`.

**The cache key is wrong by design, not by mistake.** §9 told it to key on prices and
quantity; `MarginKey` in `src/margin/cache.rs` still does, faithfully; and both change every
snapshot, so the key churns and the cache can never hit. The replacement is **§4 of the
margin document as revised in `3707145`**, which keys on
`[underlying, expiry, width, direction, product, session]` at one lot and scales by lots at
read time. It is *not* the contract-id key an earlier revision proposed, and that difference
is load-bearing: under the assumed order bucket the per-box keying cannot complete a pass in a
trading day and width keying can. Read §4 itself. Two things it does not settle:

- the key names a *class* of box, but the request needs a concrete strike pair, so the
  rotation has to choose a representative pair per `(underlying, width)` — presumably the pair
  straddling ATM — and what that choice means for the measurement is unstated;
- its closing bullet still justifies session-scoped invalidation by saying a universe change
  changes `contract_ids`, which the new key no longer contains. The session boundary still
  holds on the vendor's own "current trading session only" wording; the reason given for it
  does not.

**Linearity in width is a measurement, not an assumption.** §4's 860-key target depends on
margin being linear in width. Three calls settle it — widths 1, 3 and 6 on one underlying at
one lot, checking whether the middle point falls on the line through the outer two. Build both
paths and let the measurement select; it is a Phase 0 row and the calls are the operator's.

**The shape changes, not just the key.** Margin becomes two mechanisms: an approximate,
rotating, padded filter read from an immutable published table with no channel and no await
in the hot path, and an exact `/margincalculator/multi` call for one box immediately before
the Executioner dispatches it. The reservation is taken there, against the exact figure, and
nowhere else. That means **the hint channel in `src/margin/sense.rs` and the
`Watcher::attach_margin` plumbing are to be deleted**, not extended, and the publication
pattern to copy is `market_data::snapshot`'s `watch::Sender<Arc<…>>` with its buffer pool —
which `Executioner` now also demonstrates for `Reservations` and `Exposure`.

**Do not start rebuilding it.** §9 of the margin document lists the Phase 0 questions, most
of which need a live call against a real token: which rate-limit bucket `margincalculator`
occupies, whether `totalMargin` includes premium payable, which of the contradictory request
field names Dhan accepts, whether the response fields are genuinely strings, and whether
margin is linear in width. The document says plainly that none of it is worth implementing
until those are answered, and the answers are to be recorded in its §2 with the raw response,
dated. **Margin Sense comes after the Phase 6 adapter**, on the operator's explicit
sequencing.

## 7. Conventions

1. **No comments anywhere in `src/` or `ui/src/`.** No `//`, no `///`, no banners.
2. **Rust tests in `tests/` mirroring `src/`**, attached with
   `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file, where the
   `../` depth is relative to that file's own nesting. Console tests in `ui/tests/`. Shared
   fixtures in `tests/support/` and `ui/tests/support/` — there are already
   `box_fixtures.rs`, `profile_fixtures.rs`, `pacing_fixtures.rs`, `tests/watcher/support.rs`
   and `tests/execution/support.rs` to reuse.
3. **Test what matters:** money, quantity and strike arithmetic, order construction and
   execution paths, and whether the interface can tell live data from stale. Not a test per
   function. **And check that a new guard bites** — reinstate the bug it is meant to catch and
   watch it fail. A guard that compares too little passes vacuously; `Book::matches` did
   exactly that until it was made to compare the unwind attempt and the offsets.
4. **Commit to `main`, no branches.** Body 150–200 words, under 250. Cover the constraint
   that forced the change, what was verified with real numbers, tradeoffs, and corrections.
   Do not restate the diff.
5. **Files 200–400 lines normally, 800 maximum.** Split a file when your change touches it,
   not later. Currently over 400 in `src/`: `market_data/state.rs` 609,
   `strategy/box_math.rs` 482, `server/state/views.rs` 434,
   `dhan_api/instruments/master.rs` 411, `watcher/evaluator.rs` 408,
   `strategy/report.rs` 401. `ui/src/types/api.ts` is 463. Test files have been allowed past
   it by long precedent — `tests/market_data/state.rs` is 1,157 — but do not add to that.
   Four extractions are in the log as the pattern to follow: `3900182`, `207272e`, `e049301`,
   `c1a376f`.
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

And the four credential-free diagnostics, because they exercise paths no test reaches in the
same order: `cargo run -- --box-math`, `cargo run -- --paper-box`,
`cargo run -- --order-wire`, `cargo run --release -- --box-scan`.
`cargo run -- --order-reads` needs a cached session, so it is the operator's to run, not part
of the standing sweep.

There is **no coverage tooling configured**. Report test counts and the §19 matrix rows you
closed by name; do not assert a percentage, and do not install a coverage tool to produce
one. **Check your own numbers before quoting them** — file sizes and test counts in a report
are checkable, and quoting them from memory has been wrong here before.

## 9. Prohibitions

Violating any of these fails the pass regardless of test results.

- **No gross-edge gate.** Entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics.
  Generation liveness and data presence are not age rejections and are allowed.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the
  evaluator**, and no `await` in it. A test enforces this; keep it passing honestly rather
  than by renaming.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task
  panic. Unknown is unknown. See §5a for the one narrow exception and why it is not one.
- **A refused record must not mutate.** Every reducer arm validates fully before it writes.
  This was violated twice and both were found by reading for the shape rather than by a test.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This has caught real regressions five times now, including a corrupt depth level
  reading as 4.29 billion units, a miscomputed gate fixture, and a `busiest_second` helper
  that counted grants before the window it was measuring.
- **Do not invent defaults** for tariffs, tick-size units, the contract multiplier, or any
  §3 assumption-table row. Show unconfigured status instead. Phases 2 and 4 both shipped
  with the engine evaluating nothing rather than guessing a threshold; that was correct. When
  a number must exist for the code to run at all, label it `-unverified` and print it, as the
  rate card and the assumed margin bucket both do.
- **Nothing before Phase 9 may place a live order.** Live enablement is a separate explicit
  action by the operator.

## 10. Open, and honestly unresolved

Nothing below has been closed. Do not treat any of it as settled.

- **Tariffs are unverified.** The card is `dhan-nse-options-2026-04-01-unverified`. Its buy
  leg of 100 at 100.00 totals ₹28.10, matching the reference's published worked example,
  and its sell differs from that example by exactly the 0.05% sell-STT gap between the two
  brokers — so it is corroborated, not broker-confirmed. `--box-math` prints it head by
  head for comparison against a real contract note.
- **Tick size is read as paise**, a unit Dhan does not document, protected only by a range
  guard. It now sets the limit price on every entry, exit and unwind leg in the journal, so
  confirming the unit matters more than it did.
- **Contract multiplier is not carried.** `Q = lot_size × lot_multiplier`. A multiplier
  other than 1 would be silently wrong. Confirm whether Dhan states one separately.
- **The §3 assumption table is unresolved.** Every row is still "Proposed".
- **No broker round trip has been timed.** The instrumentation now exists and is exercised by
  paper, so the first live order will be measured; the numbers on the wire today are our own
  fsync overhead, not Dhan's latency, and must not be read as the latter.
- **The margin Phase 0 questions** in §9 of
  [margin-sense-rotation-and-admission.md](margin-sense-rotation-and-admission.md): the
  rate-limit bucket, whether `totalMargin` includes premium, which request field names Dhan
  accepts, whether the response is string-typed, and whether margin is linear in width.
  Nothing under `src/margin/` should be rebuilt before they are answered and recorded.
- **The funds endpoint is not built**, so `MarginSource::AccountMargin` is permanently
  `NoAuthoritativeBudget`. The field is spelled `availabelBalance`.
- **The multi-margin response parser is wrong** — `f64` against a string-typed field. See §6.
- **Margin rotation, the pad, and the published table are not built.** What exists is a
  demand-driven hint channel at concurrency one, now paced, which the margin document
  replaces rather than extends.
- **`UnpricedCharges` is unreachable with the shipped card** — no realistic turnover
  overflows an `i128` rate product — so its tests reach it through a pathological card. The
  variant is kept because §7.2 anticipates a card that cannot price a head.
- **Per-underlying evaluation reuse is not built**, deliberately. §15 puts book-version
  caching after the correctness baseline, and a full ±3 scan is p50 1155µs, p99 2017µs on a
  workstation against a 5 ms target on a two-core host. The operator has explicitly accepted
  this and asked that it not be retrofitted without a measurement that demands it.
- **Position resolution scans the contract vector once per pass** when any box is held, to map
  security ids to snapshot indices. It is skipped entirely when nothing is held. Cheap at a
  handful of boxes and not measured under load.
- **The capture floor is the plan's proposed 2 ms, not measured.** `frame_interval_p50_us`
  is on the wire so it can be set from evidence.
- **The 55-slot subscription ceiling** binds once roughly 13 concurrent boxes hold legs
  outside a re-centred band.
- **The journal is version 1 and refuses a newer file, not an older one.** Adding an `Event`
  variant does not make existing files unreadable, so the version was not bumped for the
  unwind records. A binary downgrade mid-day would read a new record as malformed rather than
  as a version mismatch; that is not a supported scenario and is recorded rather than handled.
- **`docs/PROGRESS.md` and the architecture docs were not updated** across Phases 1 to 6.
  The plan says to update conflicting descriptions only after implementation; that debt is
  outstanding and the operator knows.
- **No live body of any kind has been captured yet.** Every parsing rule in
  `src/dhan_api/orders/` is handwritten from the documentation and from what
  `/margincalculator/multi` taught us. `--order-wire` and `--order-reads` exist to be diffed
  against a real account; until then §8 of the order document is the list of open questions,
  and §5e is why two of them block money rather than plumbing.
- ~~**`OrderType::Market` still reaches the wire.**~~ Decided and built: profile validation
  refuses it outright, and the request builder refuses it per leg unless the leg is a drain
  exit. **Nothing yet chooses it** — the exit planner always walks a limit, so the drain path
  that a market order exists for is still priced as a limit. That belongs with the exit planner
  in step 3 of §5c.
- ~~**Static-IP prerequisites are unverified.**~~ Satisfied: the IP is whitelisted, and the
  engine asserts it at login rather than assuming it. Whitelisting covers order placement only,
  so the reconciliation reads never needed it. See §5e.
- **A drain has never been exercised with a box open in a real session.** Everything in §5d is
  tested against fixtures. The 15:20 edge, the three alerts and the kill drain have never run
  against a live clock with exposure on the book.

## 11. Traps that cost me time

- **Serde's internally tagged enums cannot carry `i128`.** `#[serde(tag = "kind")]` buffers
  through a private `Content` type that has no i128 arm, so it fails at runtime, not at
  compile time. `Event` is externally tagged for exactly this reason. The same applies to
  `#[serde(flatten)]`.
- **`Instant::duration_since` saturates to zero for an earlier instant.** A window helper
  that filters on `at.duration_since(from) < span` therefore counts everything *before*
  `from` as well. This made a correct pacer look broken.
- **`tokio::test(start_paused = true)` needs the `test-util` feature**, which `features =
  ["full"]` does not include. It is a dev-dependency only, so the shipped binary is
  unaffected.
- **`git checkout <path>` cannot restore an untracked file.** If you break a new file
  deliberately to check a test bites, keep a copy; `git checkout` will silently do nothing and
  a weak grep can look like it worked.
- **`git add src/foo` does not stage the deletion of `src/foo.rs`.** Check
  `git ls-tree HEAD` after a file becomes a directory. This bites on every extraction.
- Tests attach with `#[path]` whose depth is relative to the source file's nesting:
  `../tests/…` from `src/x.rs`, `../../tests/…` from `src/a/b.rs`, `../../../` from
  `src/a/b/c.rs`. All three appear in the repo and all are correct. Splitting a file into a
  directory changes the depth of every attached test path in it.
- Test modules use `use super::*`, so they see the parent's private imports. Removing an
  import from a source file, or splitting the file, can break its test module and the error
  appears in the test file. `tests/server/http.rs` had to start naming `now_millis`,
  `Duration` and `FEED_SILENCE_LIMIT_MS` itself after the split.
- `cargo build` does not compile `#[cfg(test)]`, so a missing test file only fails under
  `cargo test` or `cargo clippy --all-targets`. Run clippy with `--all-targets`.
- clippy's `inconsistent_digit_grouping` rejects `100_000_00`; write paise as
  `10_000_000`. It caps functions at seven arguments, which is why admission state is
  bundled into `AdmissionState` and dispatch state into `Working`. It also rejects
  `drop(x)` where `x: Copy`, and a `for` loop that maintains its own counter.
- A `watch` receiver's borrow guard must be dropped before evaluation. Clone the `Arc` out in
  one statement; `latest()` in the scheduler exists for exactly that.
- **A pacer ticket whose caller timed out used to spend a token.** The grant is now recorded
  only when the permit is delivered. Any queue that hands out capacity has this shape.
- **An enum variant is exempt from the dead-code lint if serde can construct it.** `Mode::Live`
  is never constructed in `src/`, and clippy is silent only because `Deserialize` is derived.
  Do not read a quiet build as proof that a variant is reachable.
- **Clippy's seven-argument cap decides where state lives, and sometimes for the better.**
  `watcher::scheduler::run` hit eight when the authority was passed in beside everything else;
  moving it onto `Watcher` was both the fix and the right home, and it made the gate testable
  because `Watcher` is what tests construct. The alternative — bundling two unrelated
  parameters into a struct — would have left the gate reachable only through `run`, which no
  test drives.
- **Raw control characters inside a JSON string are not valid JSON.** A fixture built with
  `format!` and a literal `\n` inside quotes tests the not-JSON branch, not the branch you
  meant. Build such bodies with `serde_json::json!` so they are escaped.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan or in these documents you found wrong. The
plan has been corrected several times from implementation findings and that is the expected
direction of travel. State what you verified and what you could not. **Do not declare a gate
closed — the operator does that.**

Two habits the operator has asked for by name: when you fix a bug, ask whether it is an
instance or a class and sweep for the shape; and when you add a guard, reinstate the bug to
prove it bites before reporting it as covered.
