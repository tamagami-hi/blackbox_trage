> **Archived 2026-09-29. History, never rewritten.** The handoff as it stood on 2026-09-29 at `c607b36`, word for word: the working agreement, the phase record (§0–§5e), margin (§6), the dated log §6a–§6ad, and §7–§12 as they then read. Section numbers are unchanged, so a reference such as "handoff §6u" or "§5d" in a commit body or another document resolves here.
> What is decided now is [decisions.md](../../plans/decisions.md); the living copy of this file is
> [phases-5-to-8-handoff.md](../../plans/phases-5-to-8-handoff.md). Where this archive and those differ, they win.

# Handoff — Phases 5 to 8

Authorised scope: Phases 5 through 8 of
[the watcher plan](../../plans/depth-aware-watcher-executioner-and-live-console.md). Phase 9 and live
enablement remain a separate explicit decision by the operator. Phases 1 to 5 are done and
committed, Phase 6 is paused at placement, and **Phase 7's four handoff items are built as of
2026-09-24**, with the Trade Telemetry page and the live engine flowchart the operator added on
top — its gate is the operator's to assess, §6a. **Phase 8 is built as of 2026-09-24** — §6b —
and its gate is likewise the operator's to close. **Nothing in Phases 5 to 8 is left to build
without an operator decision or a live capture**; §10 is what remains. §2 below is what they
left you.

Where this file and the plan disagree, this file wins. Where the plan and the operator's
drawing disagree, the plan wins.

## 0. The working agreement, set 2026-09-23

**Collect questions; do not ask them mid-build.** The operator has asked that open questions
be written down and raised in one pass **after Phase 7 lands**, rather than interrupting the
work. So when you hit an unknown: take the conservative reading, record the assumption in the
section it belongs to, add a row to §0a of the plan, and keep going.

Nothing in that list may quietly become a default. An unanswered question either has a safe
behaviour that is written down, or it blocks the thing that depends on it. And this does not
extend to anything that would place an order or move money — live enablement is still a
separate explicit action.

§0a of [the plan](../../plans/depth-aware-watcher-executioner-and-live-console.md) holds the current
list and the conservative behaviour taken for each.

## 0b. What leads, set 2026-09-24

The operator settled the order of authority, because the documents had started to disagree:

1. **This file is the source of truth.** It was updated after the latest work.
2. **The commit bodies are the log.** Read the last twenty or thirty before building; a body
   that reverses an earlier one wins, and the later of two bodies is the current decision.
3. **[The plan](../../plans/depth-aware-watcher-executioner-and-live-console.md) is the master guide.** It
   was derived from the operator's blueprint by the operator and several agents working
   through the facts, and it is what this file refines.
4. **The blueprint image is a skeleton**, not a specification. Many things have changed since
   it was drawn. The complete one is [assets/Pasted image.png](../../plans/assets/Pasted%20image.png); its
   PNG, SVG and Excalidraw sources live outside the repository in
   `/home/nethunter07/Learning/1. RUST/Raw`. Build from the `.md` files, never from the drawing.

The blueprint shows four pages — Engine Master Control, Trade Control, **Trade Telemetry** and
About — plus a Spectator/Master mode. Only the first two are in the plan. **The operator has
asked for the Trade Telemetry page next**, after the trade controls and before the rest of
Phase 8: per-underlying trade cycles from execution to close, time-stamped, with the
box-versus-broker delta when live, and the order ids and postbacks per leg. The About page and
Spectator/Master mode are not scheduled; row 8 of §0a in the plan holds them.

## 1. What to read, and what to disbelieve

**Authoritative and live, in this order:**

1. **`git log`.** This repo carries no comments in `src/` or `ui/src/`, so the commit body
   is the only place reasoning lives. It is not a changelog — it is the design record, and
   it is current. Commits are pushed as they land (since 2026-09-25), so read the last 20 to
   30 bodies before writing anything (`git log -30`).

   Do not trust a commit count written here. When a line looks arbitrary, `git blame` it and read the commit; that is the
   contract the convention buys you.
2. **`docs/plans/`** — the live design pointers. This file, then
   [phases-2-to-8-handoff.md](../superseded/phases-2-to-8-handoff.md) for the console specification in
   its §4 and the decisions in its §2, then
   [margin-sense-rotation-and-admission.md](../margin/margin-sense-rotation-and-admission.md), then
   the plan itself. §0 of the plan lists what had landed as of Phase 1 and is *not*
   maintained past that; this file supersedes it.
   [dhan-order-execution-api.md](../../reference/dhan/dhan-order-execution-api.md) is the order API reference
   Phase 6 needs, and its §8 lists the six questions only a live one-lot trial can settle.

   **`margin-sense-rotation-and-admission.md` supersedes §9 of the plan** and §9 now carries
   a banner saying so. Its **§4 was revised in `3707145`** and the key it now specifies is
   *not* the one an earlier revision proposed — read §4 itself, not a summary, before
   touching anything under `src/margin/`. §6 of this file explains what that means for the
   code as it stands.

   **§12a, §12b and §12c of the plan were added after Phase 5** and specify switch authority:
   the resolution order, two new controls, and an audit of three that did not enforce what the
   console claimed. They are built; §5d of this file records what they cost and the two
   readings the text did not settle. **§12d was added after Phase 7's controls landed** and
   records what building them settled; §6a of this file is the resume point for that work.

   **[stage-flow-pools-and-latency-universe.md](../pipeline/stage-flow-pools-and-latency-universe.md) was
   added on 2026-09-24** from the operator's description of the stage flow. It is the design
   for the in-flight pool between the Watcher and the Executioner, the edge cases around it,
   the latency universe by stage and the Trade Telemetry layout, and it reverses one sentence
   of the plan's §9: a box that does not fit no longer stops the others. §6d says what landed.

   **§0a of the plan is the question list** the operator asked to be collected rather than
   raised mid-build — see §0 of this file.

   **A module path in a section dated before 2026-09-26 is the path of its day**, and
   `src/dhan_api/`, `src/strategy/`, `src/watcher/`, `src/execution/` and `src/margin/` no longer
   exist. **§6o maps every old path to its new one**; the live sections (§7 conventions, §8
   verification, §10 open, §11 traps) carry current paths and are corrected when the code moves.

   **§7.4 of the plan changed on 2026-09-23.** Statutory rates are operator-editable, live in
   the profile, and the card version is a fingerprint of the values rather than a written
   label. Its old note about "Dhan 0.1% versus Zerodha 0.15% STT" read as a dispute between
   two brokers and was a dispute between two dates.
3. **`README.md`** in full. Since 2026-09-28 it is the short rulebook: the rules, how to
   prepare context, and how the docs are kept after a change lands (its rule 18). The
   operating detail it used to hold is in `docs/manual/`.

**Removed on 2026-09-24, as stale.** `docs/ARCHITECTURE_BUILT.md`,
`docs/ARCHITECTURE_PLAN.md`, `docs/PROGRESS.md`, `docs/SESSION_HANDOFF.md` and
`docs/LATENCY_METRICS_AUDIT_HANDOFF.md` described the engine before the strategy half
existed, and the operator had confirmed them stale. What they held that was still true and
held nowhere else was carried first: the feed protocol facts into §"Verified protocol facts"
of [the websocket document](../../reference/dhan/websocket-market-data-and-option-state.md), and the traps into
§11 below. The latency audit's findings concern fields that no longer exist; the staleness
metric now publishes a timestamp and ages it at publish time. Two files of the old
TypeScript system nothing cited, `box-live-execution.md` and `box-page-reference.md`, went
with them. All seven stay in git history:

```sh
git log --diff-filter=D --format=%h -1 -- docs/PROGRESS.md   # the removing commit
git show <that commit>^:docs/PROGRESS.md
```

**Reference only.** `docs/reference/arbitrage-engine/` documents an earlier TypeScript system. Its
entry and exit formulas, charge heads and exit-reason priority are the reference the
arithmetic was verified against, and
[market-data-calculations-and-margin.md](../../reference/arbitrage-engine/market-data-calculations-and-margin.md)
is where the rate card came from. Its MongoDB, Kite endpoints, one-lot touch gate, age
cutoffs and gross prefilter are **not** migration targets.
`docs/reference/arbitrage-engine/ARBITRAGE_ALGO.md` is excluded unless the operator asks for it.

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

HEAD is `a982bd0` plus the documentation commit that carried this text, then the two code
fixes, the README corrections, the docs clean-up and the bug hunt recorded in §6c. **624 Rust
tests, 157 console tests, 18 end-to-end checks as last run, `cargo fmt --check` clean,
`cargo clippy --all-targets --offline -- -D warnings` clean, console typecheck, test and
build clean.** Those are the numbers to beat, not regress.

**Read the last commits before anything else.** They are the current design record and they
changed things this file used to say:

```
a982bd0 feat(collector): project the journal to PostgreSQL and announce outcomes
782a43b fix(execution): carry every box still open at the close into the next day
fd72213 feat(console): draw the engine's runtime flow beside the trade controls
53ffed6 feat(console): add a trade telemetry page read from the execution journal
6b54e5c fix(console): fit a phone, and stop claiming nothing is active when it is
9a5986f test(console): drive Save to Apply and a reconnect against a real engine
ddbcdce feat(console): put the run switches and the execution book on the trade page
91b5235 fix(execution): publish the boxes held now, not the ones recovery found
b0852e4 refactor(console): split the wire types by concern
706c773 chore: strip the comments that crept into src, ui/src and tests
75495b4 feat(console): put live evaluation beside the trade controls
25b2726 feat(console): build the trade controls page and the profile draft
a470d4f feat(fees): put the statutory rates in the profile, and correct STT to 0.15%
```

`706c773` matters for the next reader: three commits had added 230 lines of comments to
`src/`, `ui/src/` and `tests/`, against the first convention. They are gone, and the reasoning
they held is in the commits that added them.

### Built, and the invariant each carries

| Module | What it is | Invariant you must not break |
| --- | --- | --- |
| `src/strategy/money.rs` | `Price`/`Quantity`/`Money`/`Rate`, checked throughout | `i64` price units at 100,000 per rupee; `i128` totals; no floats in a decision; rounding is half away from zero and explicit per head |
| `src/strategy/depth.rs` | the fixed-Q five-level walk and the touch-only walk | absent levels are skipped, not trusted; nothing extrapolates past L5; the limit is the worst consumed price on tick, never the VWAP |
| `src/strategy/fees.rs` | `Tariffs`, `RateCard`, `RateCardVersion` | `Rate::plus` combines exchange and IPFT **before** rounding; splitting that changes every fee. **Rates are operator-editable and live in the profile**, stored as micro-percent (percent x 1,000,000). `RateCard::of` is the only constructor, because the version is a fingerprint of the values and must never be writable beside them |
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
| `src/execution/paper.rs` | the paper fill model | partial-capable, and liquidity is owned per `(security_id, side)` so two boxes cannot be filled from the same resting units and a buy cannot consume the bids its own exit needs. **`take` now takes an `OrderType`**: at a limit the walk stops at the first level worse than the leg's price, at market it takes every level the book shows. Still bounded by five levels. No latency, no haircut — optimistic and uncalibrated |
| `src/dhan_api/orders/` | the `/orders` wire: typed request, defensive reply, the recovery reads | the request refuses rather than rounds — a sub-paise limit, an index segment, a correlation id outside 30 characters or the broker's character set, a market order anywhere but a drain exit. The readers treat anything they cannot read as **unknown, never failed**, and **absence only ever follows from a complete list** — a failed lookup is not evidence an order was never taken. A price from the broker is carried as text until a capture says it can be money |
| `src/dhan_api/pacing.rs` | the single REST pacer | one scheduler, four windows; every Dhan REST call this process makes asks it first. `background_per_second` is reserved capacity orders can always take, and `Window::new` refuses a window that leaves none |
| `src/margin/` | budget, cache, admission, provider, Margin Sense | unknown is never zero; margin blocks rather than ranks; nothing reserves at scan time. **Read §6 — this module is known not to work end to end** |
| `src/control/authority.rs` | `Authority`, `RunState`, `Drain` | `Authority` is **projected** from `Settings` by a `const fn`, never stored beside it, and `RunState` is derived from it plus what is open — there is no third persisted value to fall out of step |
| `src/control/switches.rs` | the seven switches and how they persist | `refusal(switch, settings, environment, wanted)` is the one rule the console and the setter both ask, so a lock cannot be enforced in one place and explained in another |
| `src/server/engine/schedule.rs` | the four session edges | `next_edge` is pure over `(now, holidays)`; since `dc51935` the 09:15, 15:20 and 15:30 edges act only while auto start is on, so with it off only the operator moves the engine switch (§6e); 15:43 always alerts on a drain that missed its window |
| `src/control/` | switches, profile schema, revisions | Save never activates; Apply is a compare-and-swap on the expected revision; validation refuses, never clamps. `Profile` now carries a `tariffs` group, `#[serde(default)]` so a profile saved before it existed loads as the published rates — which is what it was priced with |
| `ui/src/stores/profile.ts` | the console's profile draft | draft, saved and active are three different things and stay apart. A dirty draft cannot be applied; nothing subscribing to the stream may write the draft; a save sends the whole profile back so a group this build does not know about survives the round trip |
| `ui/src/components/Field.tsx` | the control primitives | `TypedInput` holds the typed text and commits the parsed value as it parses. Do not "simplify" it to a controlled input bound to the value — see §11 |
| `ui/src/panels/SwitchList.tsx` | the one switch row, for both pages | §12a: the master panel and the trade page's Run panel render the same `snapshot.switches` entry and post to the same route. Never give a page its own boolean |
| `ui/src/panels/controls/ExecutionBook.tsx` | the execution view and the unwind button | reads the engine's lists and never mutates them optimistically; a box the Executioner already holds a request for cannot be asked twice |
| `src/collector/` | the trade history fold, the day reader, the postback reader | a box's state comes from `Book::replay`, the validated reducer, never from a second fold; a journal that will not replay or reduce reports its damage rather than an empty day; the day is parsed as a date before it names a file |
| `src/execution/carry.rs` | what crosses a trading day | a box still holding exposure at the end of a journal day has every record copied, fsynced, into the next day's journal before any command; the copy dedupes per record, so a crash mid-copy resumes; a previous journal that will not replay or reduce stops the day from opening |
| `src/collector/task.rs`, `projection.rs`, `store.rs`, `outbox.rs` | the Collector | the journal is the only source of truth; projections are idempotent and only move forward by journal day; a per-day durable cursor for projection and for notices, and every run sweeps recent days still behind; a notice advances its cursor only after a confirmed send |
| `src/server/state/runtime/` | the nine-node runtime view | every node state is derived from the snapshot on each derive, never from startup stages; an edge carries a cumulative counter or `None`, and the broker edge is `None` while only paper is built |
| `ui/src/flowchart/RuntimeFlow.tsx` | the live engine flowchart | an edge moves only when its counter rises between two frames, never on the first frame, never while the stream is lost, never on the broker path in paper |
| `ui/scripts/e2e.mjs` | the end-to-end run, `npm run e2e` | boots the real binary in a temp `BLACKBOX_HOME` with no credentials; it must never be pointed at the operator's `data/` |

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
- **The console can edit and apply a profile, run the engine from either page, and unwind a
  residual box.** `ui/src/pages/TradeControls.tsx` is page two, in two columns: the Run
  switches and every profile group on the left, live evaluation and the execution book on the
  right, stacked at 900px. Every profile group is editable there. Save persists an immutable revision and
  activates nothing; Apply is a separate action carrying the expected active revision and is
  refused while the draft is dirty. **Note the consequence for a fresh box:** there is no
  `data/profiles.json` until one is saved, so the trade page correctly shows its empty state
  and the engine evaluates nothing.
- **Nothing can place a live order.** There is no broker client under `src/execution/`, and a
  test greps the core for one. `Environment.live_execution_built` is `false`, so the live
  trading switch reports unavailable with the reason that only paper execution is built. The
  typed request and the reply parser exist under `src/dhan/orders/` (superseded on 2026-09-25:
  live execution is unlocked, the order desk places real orders behind the Live Trading switch,
  and `--order-wire` was removed; see §6h).
- **Stopping the engine drains the book; it does not strand it.** A `RunState` derived from
  the switches, the clock and what is open decides whether entries are priced at all and
  whether an exit is forced regardless of §7.3. `Kill` over live exposure closes the book
  before it halts; `Kill` over paper halts at once. With engine auto start on, entries close at
  15:20 and the engine stops at 15:30; with it off the switch stays where the operator put it and
  the close alone ends trading (§6e). A drain that has not finished by then alerts three times. Every refusal is counted
  and reaches the console. **§5d is the section to read before touching any of this**, because
  §12b of the plan still contains the instruction the operator reversed.
- **A drain exit goes to market.** `ExitReason::Drain` maps to `OrderType::Market` and every
  other reason to `LIMIT`, in one function, `plan::exit_order_type`. `ExitIntent` carries the
  resulting `order_type` — it carried none at all before, so an exit was journaled with no
  statement of what it was sent as. `Kind::for_exit` derives the wire kind from the same
  reason, because `place` refuses a market order on `Kind::Exit` and the two must agree.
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
| 7 | Runtime console | Save→Apply and reconnect verified end to end; no fabricated live values; reduced-motion and narrow-width checks pass | **The four handoff items are built (2026-09-24)**: the run switches on page two, the execution book, the E2E and the browser checks. `npm run e2e` passes 17 checks. The gate is the operator's to close; §6a says what the evidence does not cover |
| 7b | Trade Telemetry page and engine flowchart | not in the handoff; operator's instruction, §0b | **Built 2026-09-24** (`53ffed6`, `fd72213`) |
| 8 | Collector and session integration | Outages lose no outcome; nothing unfinished is deleted at feed close or reset; recovery runs at boot | **Built 2026-09-24** (`782a43b`, `a982bd0`). Verified against a real PostgreSQL container, including an outage. §6b says what that does not cover |

**Phase 7 notes.** §4 of [phases-2-to-8-handoff.md](../superseded/phases-2-to-8-handoff.md) is the console
specification and it is detailed — read it rather than the drawing, and read **§12d of the
plan** for what building the page actually settled. The wire carries `WatcherView`,
`EvaluationView`, `ProfilesView`, `ProposalView`, `ExitSignalView` and `ExecutionView`;
money crosses as decimal strings. `EngineMasterControl` is page one and survives unchanged;
`TradeControls` is page two, selected by a two-entry nav in `App.tsx` rather than a router.
`ExecutionView` is now read, by the execution book, and §12a's one-field-two-views rule holds:
the Run panel renders the same `SwitchView` through the same `SwitchList` as the master page.

**Phase 8 notes.** `0002_execution` replaced the need for `0001_init`'s `box_candidate`,
`box_order`, `box_fill` and `pnl_day`, which nothing writes and which could not have held the
data: no box identity, no idempotency key, `security_id` as `TEXT`, and `NUMERIC(14,4)` short of
the fifth decimal. They are left in place, empty, rather than dropped by a migration; row 10 of
the plan's §0a asks. `src/storage/db.rs` compiles the files in, so the VPS never needs the
repo.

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
  [margin-sense-rotation-and-admission.md](../margin/margin-sense-rotation-and-admission.md): the
  blocking moves to an exact pre-dispatch call, scan time uses a padded approximate filter,
  a missing entry **passes** the filter rather than blocking it, and no reservation is taken
  at scan time at all.
- **Both slippage allowances are kept**, deducted separately at detection. `N_entry` drops
  the entry allowance after the fill because that deterioration is already inside
  `D_filled`.
- **Charges are local, synchronous and versioned, inside the Watcher's net gate.** The
  drawing's Margin Sense node claims otherwise and is stale on that point.
- **The rates themselves are the operator's, not the build's.** They move by government
  circular, so they live in the profile as `Tariffs` and change by edit and Apply rather than
  by deploy. Stored as micro-percent because every source prints a percentage. The card
  version is **derived from the values** — a written label was honest while the rates were a
  constant and became a lie the moment they could be edited, because it would have gone on
  every trade regardless of what was charged.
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
  unwind credit against the partial entry debit. Since 2026-09-25 (all or none) every
  residual is unwound without asking; `POST /api/execution/{intent}/unwind` still works and is
  redundant. The live equivalent needs the adapter and belongs to Phase 6.
- **`watcher.duplication` refuses `multiple_per_underlying`.** The evaluator keeps one best
  box per underlying, and no document specifies the per-underlying cap the other mode would
  need, so validation rejects it rather than accepting a control nothing honours. The operator
  has explicitly deferred specifying that cap: it interacts with margin headroom, and until
  the rotating margin table exists any number is unfalsifiable. **Keep the refusal.**
- **The reserved figure is `estimated`, not `exact`.** It stays that way until the four Phase
  0 questions in §9 of
  [margin-sense-rotation-and-admission.md](../margin/margin-sense-rotation-and-admission.md) are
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

Run `cargo run -- --order-wire`, place one live one-lot order, and diff the two (superseded: the operator ruled the hand order out and the command was removed on 2026-09-25, §6h). §8 of the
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
   printed the four bodies one box produces and how ten handwritten replies read — **diff a live
   capture against them rather than trusting either** (the command was removed on 2026-09-25,
   §6h; the fixtures it printed are in the order tests). §3 of the order document was corrected in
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
   **The exit planner half is now done** (`7e8a005`): `plan::exit_order_type` maps
   `ExitReason::Drain` to `MARKET`, `Kind::for_exit` derives the matching wire kind, and
   `ExitIntent` records which it was. What is left here is the seam itself.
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

Left open: **the trade control page now exists and carries no switches.** §12a's rule that
`EngineRun`, `EngineAutoStart` and `LiveTrading` are one field rendered on two pages is
therefore still unmet — page two must render the same `SwitchView` posting to the same route,
not a second boolean. It *does* already show `Draining`, from `WatcherView.run_state` and
`run_state_detail`, in the live evaluation panel. See §6a.

## 5e. What the broker's own types have cost, and the one that still blocks fills

Dhan's documented types are known wrong in several places, and the pattern matters more than
any one of them: **the parameter tables are a hint, not a contract.** Anything parsed from
them gets a defensive reader and a refusal, never a coercion.

| Where | The table says | What is true | State |
| --- | --- | --- | --- |
| `/margincalculator` | `totalMargin` float | genuinely a JSON number | confirmed 2026-09-23 |
| `/margincalculator/multi` | `total_margin` float | JSON string `"150000.00"` | confirmed; parser accepts either, `21e9339` |
| `/orders` reply | three statuses | six on placement, seven on a read | handled |
| order row | `averageTradedPrice` integer | **a decimal** — `1917.45`, `106.49`, `11.03` | **resolved 2026-09-23** |
| trade row | `exchangeTradeId` a trade identity | equals `exchangeOrderId` in the vendor's own sample | **still blocking fill accounting** |

**`averageTradedPrice` is settled.** Dhan's Live Order Update document types the same field as
a float, and real `GET /orders` payloads carry fractional values. Unexecuted orders return
`0`, which is probably how the schema came to say integer. Parse it as a decimal. Nothing had
to change — `reads.rs` carries it as the text it arrived as and never coerced — but the Phase 6
blocker it represented is closed.

**What still blocks, precisely.** Journalling a fill needs a price *and* an identity to
deduplicate on. The price is now settled; the identity is not. `exchangeTradeId` is the only
candidate, and **Dhan's own trade-book sample gives it the same value as `exchangeOrderId`**.
An identity that collides with its order cannot distinguish a second fill from a repeat of the
first: dedupe on it as shown and either two fills collapse into one or one is counted twice.
Both are wrong money.

`--order-reads` measures that question on live rows and prints the verdict. **That measurement
is what unblocks step 3** — it is a measurement, not a decision, and it is the operator's to
run.

**Static IP was removed on the operator's instruction (`93504e7`).** The documentation is
precise: whitelisting is required for the Order Placement APIs — Orders, Super Order, Forever
Order — and *fetching order or trade details requires none*. The IP is whitelisted on the
dashboard and the operator did not want the engine asserting it, so
`src/dhan_api/static_ip.rs`, `Stage::StaticIp`, the `getIP` read and the `LiveTrading`
availability reason are all gone. `DHAN_STATIC_IP` is left inert in the operator's `.env`
files. The commit body records why the check existed in case it is ever wanted back: the
seven-day edit lock means a drifted address cannot be corrected on the day it breaks. **Do not
reinstate it without being asked.**

## 6. Margin is the live problem — read this before touching `src/margin/`

Phase 4 shipped a margin path that passes its own tests and **cannot admit a box on a real
session.** The operator found this after the phase was reported; the analysis is
[margin-sense-rotation-and-admission.md](../margin/margin-sense-rotation-and-admission.md) and it is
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

**Two of §9's five questions are now closed** (2026-09-23, recorded in §2 of the margin
document): the multi response *is* string-typed while the single-order endpoint returns real
numbers, and `read_total` already handles both. **Three remain and all need a live token:**
which rate-limit bucket `margincalculator` occupies, whether `totalMargin` includes premium
payable, which of the contradictory request field names Dhan accepts, and whether margin is
linear in strike width. `build_request` is still wrong — it sends `includePositions`, which
matches neither vendor sample, and an `orderType` that is not a documented parameter of
either margin endpoint.

~~**Do not start rebuilding it.**~~ **Rebuilt on the operator's instruction of 2026-09-24
evening** (`51fd6e3`, §6e): the rotating table replaces the cache and the hint channel, on the
documented answers, labelled unverified. The Phase 0 answers are still owed and still belong
in §2 of the margin document with the raw response, dated.

## 6a. Phase 7: what is built, and the two defects it found

`ui/src/pages/TradeControls.tsx`, the controls in `ui/src/panels/controls/`, one draft in
`ui/src/stores/profile.ts`, the primitives in `ui/src/components/Field.tsx`. **§12d of the
plan is the design record; read it.** What matters for resuming:

- **Three states, held apart in the store rather than in each panel.** A profile is a *draft*
  on screen, a *saved* immutable revision, and an *active* revision the engine evaluates
  against — routinely all different. A dirty draft cannot be applied, because Apply names an
  exact saved revision. Switching profiles is blocked while edits are unsaved.
- **Nothing subscribing to the stream may write the draft.** The snapshot arrives several
  times a second. The profile is read once, when the active name first becomes known, and
  never re-read. A test pushes a fresh snapshot mid-edit and asserts the draft survives.
- **A control that is not built is rendered, disabled, with the reason.**
  `multiple_per_underlying`, `account_margin` and a `MARKET` entry all appear that way.
  Hiding them would let the console disagree with the schema that still refuses them.
- **A save sends the whole profile back.** The console replaces only the groups it
  understands; `SavedProfile`'s index signature exists so a group added to the engine but not
  yet to the console survives the round trip instead of being dropped.
- **The right column is live evaluation, not the pipeline flowchart.** Both arms' counts with
  the authorising one marked, the budget and what is committed against it, and the last
  pass's proposals and exit signals with the rate card version each was priced against. Every
  number is the engine's, read from the snapshot, **never computed from the draft** — the
  draft is what *would* apply and those are what the active revision *is* doing, and an
  operator comparing them is the reason the page holds both.

**Two defects the tests found. Both will be reintroduced by anyone "simplifying" the code:**

- *A controlled input bound to a parsed value cannot be typed into.* Every numeric field
  rejects what it cannot parse, so an empty box re-renders as the old number and the next
  keystroke lands inside it — clearing `0.15` and typing `0.2` gives `0.152`. Half a decimal's
  intermediate states (`0.`, `0.0`, empty) are unparseable and all are on the way somewhere
  legitimate. `TypedInput` holds the typed text and commits the parsed value as it parses,
  resyncing only when the value changes from outside. Its effect deliberately does not depend
  on the text.
- *A zustand selector ending `?? []` renders forever.* The fallback allocates a new array per
  call, reference equality reads it as a change, and the component re-renders without end.
  Select the field, default outside the selector.

**What the last four items cost, built 2026-09-24:**

1. **The switches on page two** (`ddbcdce`). `SwitchList` is the one row both pages render;
   a test changes the snapshot once and asserts both pages show the new value, the lock and the
   engine's reason.
2. **The execution book** (`ddbcdce`). Writing its first reader exposed a real defect, fixed in
   `91b5235`: `ExecutionView.open` and `.unresolved` were written once, at recovery, and never
   again, so a box that settled after a restart stayed listed as open while the count read
   zero. The report now carries the book's current boxes and the state layer replaces both
   lists on every change.
3. **The E2E** (`9a5986f`). `npm run e2e` boots the debug binary in a temp `BLACKBOX_HOME`
   with no credentials, serves the built console from it, and drives Chromium: save and apply
   over the API, edit in the browser while frames arrive, save r2, apply it, see the engine's
   stream report it; kill the engine and require the console to read disconnected; restart,
   check r2 survived on disk, apply r3 through the API and require the console to follow
   without a reload while the typed draft stays put; a stale expected revision returns 409.
4. **Reduced motion and narrow width**, in the same run. It found what jsdom could not
   (`6b54e5c`): the top bar was 629px wide at 375px on both pages, a table and a panel head
   overflowed the master page, `styles.css` imported `trade.css` after rules where a browser
   ignores `@import`, and live evaluation said "no profile revision is active" beside an
   `active r2` pill because the Watcher, built per feed connection, had never reported.

**What the evidence does not cover — say so when reporting the gate:**

- **The feed-reconnect leg.** The run has no credentials, so "reconnect" is the engine
  restarting and the console's stream reconnecting by itself. A feed dropping and resuming
  under a populated page has never been watched in a browser.
- **A populated live evaluation.** With no feed the Watcher never reports, so the right column
  has only ever rendered its unconfigured state in a real browser; jsdom covers the populated
  one.
- **A fresh box cannot create its first profile from the console.** The Header only lists
  saved names, so the first revision must be posted to `/api/profiles/{name}`. Row 7 of §0a in
  the plan asks whether the console should create one; every threshold is the operator's and
  none has a default, so a form would start blank and refuse to save until filled.
- ~~**The runtime graph of §13 was not built.**~~ The operator answered row 6 of the plan's
  §0a on 2026-09-24: deferred, not superseded, and wanted — a live flowchart showing each
  component's state the way the master page shows each boot stage, at stream cadence. Built in
  `fd72213` at the top of the right column; live evaluation and the execution book sit under
  it.

**The Trade Telemetry page, built 2026-09-24 (`53ffed6`).** Page three. `GET /api/trades?day=`
replays that day's journal through `Book`, so a box's state cannot disagree with the
Executioner's, and adds the timeline and every leg's correlation, broker reference, times,
fills and average from the records. Postbacks are read as text. It refreshes when today's
journal or postback count moves on the stream, and leaves a past day alone. Two readings it
corrected: `Book` overwrites `resolved_at_ms` at establishment and again at close, so the page
publishes `closed_at_ms` only once nothing is held; and leg timings need milliseconds, which
`formatInstant` gives. Paper says there is no broker fill to compare rather than showing a
delta. **Phase 8's projection is the same fold** — `src/collector/` is where it starts.

`.claude/launch.json` starts the console dev server on 5179 for a visual check. It runs vite
only; the engine is separate.

## 6b. Phase 8: what is built, and what it found

**The reset deleted unfinished boxes (`782a43b`).** The 15:45 reset dropped the day's execution
channels, and the next day opened a fresh Executioner that replayed only its own journal. A box
still open at the reset vanished — no margin held, no monitoring, no view — on underlyings that
settle physically. The 15:45 alert said nothing could close those boxes afterwards; in fact
nothing could see them. Now the engine reads the latest earlier journal when a day opens and
copies every record of each box still holding exposure into the new journal, fsynced, before any
command. The day's journal stays self-contained, so a restart replays one file; a box carried
twice is copied twice. A previous journal that will not replay or reduce stops the day opening,
because an unknown carry is not an empty one. Recovery reports what was carried as a problem
and Telegram hears it.

**The Collector (`a982bd0`).** Reads the journal after each execution change, every 30 s and at
the reset; the journal is the only source of truth and PostgreSQL never decides whether an
outcome exists.

- *Projection.* `0002_execution` keys boxes by intent, orders by `(intent, phase, leg)`, fills
  by fill id and events by `(journal_day, seq)`; prices are `BIGINT` units and anything that
  does not fit is refused, never truncated. Whole days re-project idempotently; box and order
  upserts only move forward by journal day; carried copies are skipped because their own day
  projected them.
- *Outages.* A durable `projected-<day>.txt` and `notified-<day>.txt` under `data/execution/`
  say how far each day has gone, and every run sweeps the 30 most recent journal days that are
  behind. **The first outage run found why:** without it, a day whose projection failed at boot
  was never revisited.
- *Telegram outbox.* Outcomes — settled, aborted, unwound flat, needs intervention — are
  announced after they are journaled, and the cursor advances only on a confirmed send. A
  failure holds the notice and touches nothing in execution. With Telegram unconfigured or
  updates switched off, the cursor advances without sending: the operator chose silence.
- *Status.* `CollectorView` feeds the flowchart's Collector node and the telemetry page:
  degraded with the backlog named while PostgreSQL is away, ready once it catches up.

**Verified against a real `postgres:17-alpine` container**, the operator's own image, on the
debug binary with a fixture journal in a temp home: both migrations apply; the day projects 1
box, 8 orders, 8 fills, 23 events; a restart writes nothing twice; with the database paused the
node read "degraded — 23 records wait for PostgreSQL" and after it resumed every day caught up
to the same counts. The same run exercised the carry: the fixture's open box was copied into
today's journal and projected under its own intent.

**What that does not cover — say so when the gate is assessed:**

- *Telegram delivery is untested against the real bot.* The outbox logic is unit-tested and the
  unconfigured path ran; no message has been sent. Delivery is at-least-once: a crash between a
  send and its cursor write re-sends that notice. Row 11 of the plan's §0a asks.
- *Carrying is paper-tested only.* No live box has crossed a day, and `Executioner::open` still
  opens in `Mode::Paper` — §14's "restart reconciles live obligations even if the profile says
  paper" belongs to the Phase 6 adapter.
- *The feed-close edge deletes nothing*, by reading: 15:43 parks the socket and the reset
  releases views; journals and cursors under `data/execution/` are outside every retention sweep.
- *No production database has been connected.* `DATABASE_URL` is unset on this box.

To repeat the database check:

```sh
docker run -d --rm --name bb-pg -e POSTGRES_PASSWORD=pw -p 127.0.0.1:55432:5432 postgres:17-alpine
DATABASE_URL=postgres://postgres:pw@127.0.0.1:55432/postgres BLACKBOX_HOME=$(mktemp -d) ./target/debug/blackbox_trage
```

## 6c. After Phase 8: fixes found by reading the code against the documents, 2026-09-24

- **Saved profiles were lost on every redeploy (`660cfb6`).** `revisions::path()` resolved
  `profiles.json` against `BLACKBOX_HOME`, not `data/`, so in the container it lived in the
  writable layer beside the volume. It is now `data/profiles.json`, which is what this file
  and the plan had always said. The run path moves a file left at the old place into `data/`
  once, and never overwrites one already there. Nothing else resolves outside `data/` except
  `ui/dist` and `.env`, both read-only. The store is now also written atomically, as the
  settings, session and master-list files already were: `load` reads a corrupt file as no
  profiles, so a torn write followed by a Save used to replace every saved revision.
- **The forced automated login contradicted its switch (`336de56`).** `bf0d551` gated every
  automated path on `broker_automated_login`, but the route still answered 202, "ignoring
  … the automated login switch", and the Login panel kept the button live. Both now refuse
  in the engine's order: live trading, the switch, a missing sidecar.
- **The README and `tests/README.md` had fallen behind** the sidecar, the second host, the
  seven switches and the files tests actually live in.
- **Rust 1.98 is the toolchain.** Clippy 1.94 fails `unnecessary_option_map_or_else` on this
  tree; 1.98.0, which the image and the operator use, is clean.
- **`docs/` now holds only the authoritative plans and the cited reference**; §1 lists what
  went and where what was still true now lives.

### The bug hunt of 2026-09-24

A module-by-module read of `src/` and `ui/src/`. Each fix below was proven by a test that
failed first and was seen to fail again with the fix removed. Rows 12 to 18 of the plan's §0a
hold what needs a decision instead.

- `360e3cb`: a profile that fails validation is never applied. A negative tariff in a
  hand-edited `profiles.json` used to panic `EngineState::new()` before the server started.
- `a0aa4f2`: the selector re-admits a strike whose book arrives after the plan is built.
  After every connect, the first plan froze with almost every strike excluded.
- `6504dcf`: a failed journal append is cut back, or the journal refuses further appends.
  A full disk used to leave damage mid-file that no restart could open.
- `ebe2de6`: a record is reduced before it is journaled, so a refusal never becomes
  durable and never locks the next day's replay.
- `869693c`: an unwind offsets only legs holding a residual. It used to need a quote on
  every leg, and it dispatched zero-unit orders the wire refuses.
- `eb4411f`: a recycled snapshot buffer copies everything it missed. Alternating buffers
  used to publish books two captures stale as live.
- `7233498`: wire prices decode to whole paise. The `f32`'s noise used to push sell limits a
  tick down.
- `60b4f6f`: the console turns stale when the stream falls silent, and not between idle
  heartbeats.

## 6d. The operator's requests of 2026-09-24, second half

Each commit body gives the reasoning and the evidence. This is the map.

| commit | what changed |
| --- | --- |
| `a67a59b` | **Switches.** A switch change no longer tears down the feed; only the kill switch releases it, and a killed live drain halts when flat. Engine run is dated and never carried into the next session. An unavailable switch left on can be turned off. |
| `c14db76` | **Telegram.** One pacer: 20 a minute, one a second. Bursts merge; long text is split, never cut. Notices carry topic, facts, `error:` and `next:`. The catalogue is in [telegram-notices.md](../telegram/telegram-notices.md). |
| `f2be828`, `c959190` | **Rate limits.** Margin calls are paced as Non-Trading. Every order leg is metered at 10/s, 250/min, 1,000/hr and 7,000/day. An entry needs room for its own exit; a restart resumes today's count from the journal. |
| `0a8588f` | **Margin Sense.** Per box, as it always was, with the request now in the documented `includePosition`/`includeOrder` form. It is cached per box, not per price, and refreshed on `margin.refresh_seconds`. |
| `7125cfc` | **Limits panel.** Each cap counts within its own window. |
| `201238a` | **Dispatch.** Buys, then a 0 to 20 ms gap, then sells. `aggressive_limit` adds ticks of room. A drain goes to market only on index options. |
| `d10ca5d`, `ee622b0` | **Tracking.** Correlation ids must be the derived ones. A broker order id belongs to one leg. Every exit and unwind leg names the contract its entry holds, on the reversed side. |
| `f0fa988` | **Duplication.** One box per underlying, the max-profit one, live or in flight. |
| `95910a7` | **Touch.** The touch is the best *available* level, not a cleared one. |
| `f73359c`, `e98527e` | **Consolidation.** One security-id parser, `ProductKind` in place of a mirror enum, one money formatter, one IST clock in the console, and one clamp for every signed wait. |
| `4ea9540` | **Feed.** A capture held back by the 2 ms floor is flushed on its deadline. An unusable price no longer erases the last good one. |

### Pages for the operator's local agent to read first

The build container's egress proxy blocks `dhan.co`, `knowledge.dhan.co`, `dhanhq.co`,
`docs.dhanhq.co`, `madefortrade.in` and `core.telegram.org`. So every vendor fact built on
2026-09-24 came from search summaries and is unverified. A local agent with open network
should read these pages before the live checks below, because reading costs no order.

For each item:
- read the page;
- write the finding into the named document, with the date it was read and a short
  paraphrase, not a long quote;
- if the page contradicts the build, change the named constant or rule in its own commit.
  The page decides, and the commit body says what it said.

1. **Order and API rate limits.** Built as 10/s, 250/min, 1,000/hr and 7,000/day for orders,
   5/s and 100,000/day for data, 1/s for quotes and 20/s for Non-Trading.
   - Read: [DhanHQ rate limits](https://docs.dhanhq.co/api/v2/guides/rate-limits),
     [DhanHQ v2 introduction](https://dhanhq.co/docs/v2/),
     [Dhan support: API rate limits](https://dhan.co/support/platforms/dhanhq-api/what-are-the-api-rate-limits-for-dhan/),
     [DhanHQ releases](https://dhanhq.co/docs/v2/releases/).
   - Confirm the minute and hour order windows, which come from an older reading. Also
     confirm whether a modify or cancel counts against the 7,000.
   - Change: the constants at the top of `src/metrics/limits.rs`; `execution::throttle`
     follows them. Record in §8a of the order document.
2. **Which category the margin calculator is in.** Built as Non-Trading, labelled
   `margincalculator-as-non-trading-per-dhan-support-unverified` in `dhan_api/pacing.rs`.
   - Read: the same rate-limit pages, and [Funds and margin](https://dhanhq.co/docs/v2/funds/).
   - If the page puts it under orders, move it back in `Bucket::of_margin_calculator`. If
     the page confirms it, remove `-unverified` from the label. Record in §2 of the margin
     document.
3. **The multi-margin request.** Built with `includePosition`, `includeOrder` and a
   `scripList` of `exchangeSegment`, `transactionType`, `quantity`, `productType`,
   `securityId`, `price` and `triggerPrice`, with no `orderType`.
   - Read: [Funds and margin](https://dhanhq.co/docs/v2/funds/), the multi-order section.
   - Confirm every field name, its type (string or number), and the response shape.
   - Change: `src/margin/provider.rs`. Record in §2 of the margin document.
4. **Market orders on stock options.** Built so that a drain on a stock option sends a
   LIMIT order, never a MARKET one (`exit_order_type` in `src/execution/plan.rs`).
   - Read:
     [Dhan: market price protection](https://dhan.co/support/orders-and-positions/order-placement-and-modifications/what-is-market-price-protection-mpp-i-placed-an-order-at-market-price-but-it-was-converted-to-a-limit-order-and-is-now-pending-why-did-this-happen/),
     [Dhan knowledge base: MPP](https://knowledge.dhan.co/support/solutions/articles/82000911330-what-is-the-mpp-market-price-protection-),
     [Dhan Risk Management Policy](https://dhan.co/risk-management-policy/),
     [Dhan: market orders on newly listed stocks](https://dhan.co/support/orders-and-positions/order-rejections/i-am-trying-to-place-a-market-order-but-it-says-market-orders-aren-t-allowed-for-newly-listed-stocks-why/),
     [Dhan: order rejection FAQs](https://dhan.co/support/orders-and-positions/order-rejections/).
     Also search MadeForTrade for "market order stock option".
   - Confirm: whether Dhan blocks market orders on stock options at all; the MPP band for
     stock options as distinct from index options, which the summaries give as ±5% or 10%;
     and what a converted order looks like in the order book.
   - For comparison only:
     [Zerodha's block](https://support.zerodha.com/category/trading-and-markets/margins/margin-leverage-and-product-and-order-types/articles/what-does-rms-blocked-for-optstk-mkt-mean)
     and its [bulletin](https://zerodha.com/marketintel/bulletin/52972/).
   - Record in §8a of the order document. The rule stays unless a Dhan page says market
     orders on stock options fill without conversion.
5. **Limit price protection.** Built as a ceiling of 100 on `aggressive_limit_ticks`
   (`MAX_AGGRESSIVE_LIMIT_TICKS` in `src/control/profiles.rs`), sized so it stays inside
   the band.
   - Read:
     [Dhan: limit price protection](https://dhan.co/support/orders-and-positions/order-placement-and-modifications/what-is-limit-price-protection-lpp/),
     [Dhan: rejected as out of the LPP range](https://dhan.co/support/orders-and-positions/order-rejections/my-order-was-rejected-with-price-is-out-of-the-current-lpp-range-what-is-lpp-and-how-can-i-fix-this/).
   - Confirm the band (±40% above ₹50 and ±₹20 below, per the summaries) and whether it
     differs for stock options.
   - Record in §8a of the order document.
6. **Order types on the wire.** Built on the reading that "aggressive limit" is not a Dhan
   type but a LIMIT priced across the spread.
   - Read: [Orders](https://dhanhq.co/docs/v2/orders/) and
     [Annexure](https://dhanhq.co/docs/v2/annexure/).
   - Confirm the `orderType` values, and whether MARKET on an option needs `price: 0` or
     no price.
   - Change: `src/dhan_api/orders/`, if needed. Record in §8a of the order document.
7. **Telegram's limits.** Built as 20 messages a minute to one group, one a second, and
   4,096 characters counted in UTF-16 units.
   - Read: [Bot API `sendMessage`](https://core.telegram.org/bots/api#sendmessage) and
     [Bot FAQ: limits](https://core.telegram.org/bots/faq#my-bot-is-hitting-limits-how-do-i-avoid-this).
   - Change: `MESSAGES_PER_MINUTE` and `MESSAGE_GAP` in `src/telegram/pacing.rs`, and
     `MAX_MESSAGE_CHARS` in `src/telegram/compose.rs`. Record in the table in §1 of
     [telegram-notices.md](../telegram/telegram-notices.md).

### Live checks for the operator's local agent

None of these can run in the build container: there are no credentials, and the vendors'
pages are blocked by its egress proxy. Each check says what to look for. Read the pages
above first.

1. **Telegram.** Work through §5 of [telegram-notices.md](../telegram/telegram-notices.md): the group
   cap, 4,096 against 4,097 characters, 2,048 emoji, and a bad chat id surfacing Telegram's
   own description.
2. **The margin calculator.**
   - One `/margincalculator/multi` call for a real four-leg box. Record the raw response in
     §2 of the margin document.
   - Confirm it accepts `includePosition`/`includeOrder` without `orderType`.
   - Confirm `hedge_benefit` is nonzero.
   - Watch that the calls do not reduce the order-API allowance, which confirms the
     Non-Trading category.
3. **The order limits.** Read Dhan's rate-limit page. If the minute and hour windows differ
   from 250 and 1,000, change `metrics::limits`, and the meter follows.
4. **Market orders on stock options.** Place a one-lot MARKET order on an illiquid stock
   option in a safe window. Dhan documents no outright block (§8a of the order document);
   its MPP converts a thin market order into a limit. Expect one of three outcomes and
   record the raw reply and the order-book row:
   - refused: record the message; the drain rule stands;
   - converted to a pending LIMIT: record the price and its distance from the last price,
     which is the stock-option MPP band; the drain rule stands;
   - filled in full at market: the rule could be relaxed, but only if the fill was inside
     the book the feed showed.
5. **Price protection.** Place a LIMIT outside ±40% of the last price on a premium above
   ₹50 and expect LPP's refusal. That calibrates the ceiling on `aggressive_limit_ticks`.
6. **Feed framing.** On a real session, `length_mismatch` in feed coverage must stay 0. A
   nonzero count means Dhan changed a packet size, and trading should stop until it is
   explained.
7. **The feed flush.** Near the close, confirm that the last book changes before a quiet
   spell appear on the console within milliseconds, not at the next frame.
8. **Postbacks,** when Phase 6 is built: match by correlation id or broker order id, and
   refuse a postback whose `securityId` does not equal the leg's contract (§8b of the order
   document).

## 6e. The operator's sixteen console and engine items, 2026-09-24 evening

The operator sent sixteen items in one list. Three needed a decision because they touched
money or reversed an earlier ruling, and were asked in one pass: **live orders — build, keep
locked; margin table — build on the documented answers, labelled unverified; time gates —
every switch clickable at any hour, only auto start acts on the clock.** A later instruction
added that enabling edits must never pause trading, and that a save re-enforces decisions.

| commit | items | what changed |
| --- | --- | --- |
| `dc51935` | 1, 2, 3, 7, 12, 13 | No switch is refused by the clock. The 15:20 entry stop, the 15:30 switch-off and the carried-run reset belong to **engine auto start** alone; with it off only the operator moves the engine switch, and an engine left on outside hours acts at the open, because `Authority` still needs a tradeable market. Data API calls and order polls are counted where calls are granted and read a true zero. Telegram spacing left the Limits panel. Switch reasons moved into the hover hint. The flow's "live" pill, which meant a fresh stream, reads **streaming**, beside a paper / live / idle mode |
| `108dffd` | 4 | The arbitrage engine panel reads the active profile (now on the snapshot), the book, the missed count and the realised ledger. The **trading engine stage** carried a reserved reason, "the strategy is not built", false since Phase 5, and was only ever written as blocked; it is now derived each frame from the run state. There is no trades-per-day cap in the profile, so that label is gone rather than invented |
| `0f5e221` | 6 | The activity panel is two halves: today's live ring left, the retained journal days right. `.claude/launch.json` gains a **sandbox** preview — the debug engine in a temp `BLACKBOX_HOME` on 18181 with an empty environment |
| `66f6091` | 5, 11, 14, 15 | The trade page: profile picker, a **new-profile** form and an **enable edits** switch share a row with compact run switches; controls left, the flow right with an **engine report** below it. Controls sit in a fieldset disabled until edits are enabled; **save and apply** is one step and locks them again. A new profile starts from a template whose thresholds are zero and whose tariffs are the engine's published card (now on the snapshot); saving is refused until the entry gate, budget, profit capture and margin pad are set. The flow is redrawn in reading order with a **Telegram** node fed by the Collector |
| `73ac740` | 16 | The evaluator records, per underlying, how many boxes cleared the gate on the authorising arm and which was best, at no cost unless one qualifies. A session ledger publishes the newest fifty as **opportunities by underlying**, above open trades. Every telemetry table uses a `box-table` style taken from the Cal_Spread box page. `watcher/outcome.rs` took the evaluator's types |
| `51fd6e3` | 9 | **The rotating margin table** — see below |

**What changed about margin, and what did not.** The per-box cache and the hint channel from
the Watcher are deleted, as §6 below said they would be. `margin::rotation` owns its own
sweep over `[underlying, expiry, width, direction, product]` at one lot, one representative
pair per width straddling ATM, never-measured first then oldest due, through the pacer, with a
one-minute backoff per failed key. It publishes an immutable `MarginTable` on a process-lifetime
`watch` channel the Watcher reads with no await; a new day and the 15:45 reset clear it. The
Watcher scales the one-lot figure by lots and **`margin.pad_percent`, a new profile field with
no default** — a profile without it is refused (`MarginPadUnset`), 100–500%. **Deliberately not
done:** §8.1 of the margin document lets an unmeasured key pass the filter. That is only safe
once the exact pre-dispatch call exists, and it does not, so an unmeasured key still blocks as
`margin_pending`. Every Phase 0 question in §9 of the margin document is still open; the table
runs on the documented request form and the console labels it unverified. Linearity in width is
not assumed — every width is measured.

**Item 8, live trading execution, reported rather than changed.** "Not built" is true: no
code sends an order to Dhan. `Environment.live_execution_built` is `false`, so the live
trading switch is unavailable, so `Mode::Live` is never selected. The typed placement
(`dhan_api/orders/request.rs`), the reply reader (`reply.rs`) and the reconciliation reads
(`reads.rs`) exist; the placement seam and the consumer do not.

**Item 10 is designed here and not built, and why.** The paper driver resolves each leg
inside one command: dispatch, acknowledgement, fills and a cancel of the remainder, then
`finish_entry` decides establishment. Live cannot: a placement returns an order id and fills
arrive later. Building the placement client alone fails clippy (no caller) or ships a path
that places four real orders and cannot account for them, which §5c forbids. The build, in
order, as one change:

1. `dhan_api/orders/client.rs` — place and cancel through the pacer at `Critical`, replies read
   by `read_placement`; tested against a local axum mock of Dhan.
2. `dhan_api/orders/update.rs` — a typed order-update reader, which also replaces the ad-hoc
   field extraction in `collector/postbacks.rs`.
3. **Fill identity from cumulative quantity** — a fill is an increase in an order's cumulative
   traded quantity, identified as `order_id:cumulative`, priced from the change in average
   price. This avoids `exchangeTradeId` (§5e) but derives a price that must be proved against a
   contract note; it is the money question of the phase.
4. A `Placer::{Paper, Live}` seam in `execution/driver`; the live arm journals `Dispatched`,
   places, journals `Acknowledged` with the real reference or leaves the leg unknown, and returns
   without deciding the box.
5. A `Command::BrokerUpdate` fed by `/dhan/order-updates` and by a reconciliation timer at
   `postback_wait_ms` that reads unknown legs with `reads.rs`; resolution reuses the
   establishment and abort arithmetic of `finish_entry` and `finish_exit`, cancelling working
   legs on an abort.
6. `live_execution_built` stays `false` until the operator's one-lot capture confirms steps 2
   and 3.

**Status of the six steps, 2026-09-25.** Steps 1 to 5 are built as Phases 3 and 4 of
live-order-cycle.md:
- Step 1 is `dhan_api/orders/desk.rs`.
- Step 2 is `updates.rs`.
- Step 3 is `execution/fills.rs`.
- Step 4 is `execution/venue.rs`.
- Step 5 is `Command::BrokerUpdate`. The reconciliation timer in step 5 was replaced by
  §6g's rule: a read is triggered by the poll share, never by a timer.

Step 6 holds. `live_execution_built` is still `false`, and §7 of that document is the unlock
gate.

**Verified at `51fd6e3`:** 726 Rust and 184 console tests, clippy and typecheck clean, e2e 21
of 21, scan p99 1537µs (1519µs before the table). Every commit body was held to the README's
150–200 words and a subject under 70 characters; `dc51935`'s first draft missed both and was
amended before the next commit.

## 6f. The operator's decisions of 2026-09-25

The operator compared the engine's entry and exit maths with the GAR and Cal Spread repositories
(`docs/reference/arbitrage-engine/box-entry-exit-repository-comparison.md`). The equations and the exit
priority match both; the differences found were deliberate (no gross prefilter, no age
rejection, exact integer money, STT at 0.15%). The operator then decided:

| commit | decision | what changed |
| --- | --- | --- |
| `1adc48b` | 21: adopt GAR's per-unit thresholds | Entry gate, safety buffer, both slippage allowances and the minimum exit net each take a per-unit rate; the effective value is the larger of flat and rate × lot size × lots. Resolved per underlying in the evaluator and per position in the monitor; the resolved budgets travel on the candidate to the Executioner |
| `26e590c` | 23: GAR's minimum distance to expiry, adjustable | `selector.min_days_to_expiry`, trading days, 1–30, replaces the calendar-day constant. Applied when the universe is built; zero is refused because most underlyings settle by delivery |
| — | 24: exercise STT is not priced | Confirmed as intended: expiry safety closes a box before settlement, so no exercise tax is modelled |
| — | 22: hold or unwind a filled box that misses the gate | **The operator will define it.** §0a row 27 |
| `e470c36` | The selector is its own stage on a timer | `selector.refresh_ms`, required, 10 ms–60 s. The watcher and the margin rotation read the published plan and never trigger it. Also fixed: a profile apply left the margin rotation running, one more per apply |
| `b20ede2` | Selector and Margin Sense are filters before the Watcher | Each window's widths are admitted before any pair is priced. Also fixed: a width was the distance in the eligible list, not in strike steps, so a dead strike shrank the boxes around it and understated their margin. The flowchart is one chain |
| `67420fb` | Carried boxes are retained | Below |

**The watcher was already asynchronous.** The operator asked that it free its thread between
passes. It does: `watcher::cycle::run` is a tokio task that awaits the next snapshot or the
heartbeat, and the evaluator inside it is synchronous and pure. Nothing changed; no dedicated
thread exists except the activity writer.

`dd77e9d` fixed a test that failed only on Fridays: its "Wednesday" fixture was the first weekday
on or after today.

**A carried box's contracts are now retained in the day's universe.** Before this, the
morning build subscribed each underlying's front series inside the ATM ±5 band and nothing
else. A box carried from an earlier day on a nearer series, one expiring that day, or one the
spot had drifted away from was absent from the feed; `monitor::locate` found nothing, and the
box was dropped from monitoring and unwinding without a word (§0a row 16 of the plan). Neither
a normal exit, `EXPIRY_SAFETY` nor a drain could price it, and most underlyings settle by
delivery.

- `Exposure.held_security_ids` lists every leg of every box whose state holds exposure — not
  only open and awaiting-unwind boxes, which is all `positions` and `residual` carry.
- The cycle reads it after execution recovers and before the universe phase. `Catalog::retaining`
  finds those ids in the day's master; any it cannot find are alerted by id.
- `MarketState` subscribes each held contract no ladder already covers into a **retained region
  after the ladders**: routed, captured into `snapshot.contracts`, found by `locate`. No
  underlying's strike list points into it, so the selector, Margin Sense and the evaluator
  never see a retained contract as a candidate.

`market_data/state.rs` was 649 lines and became `state/{mod,build,capture}.rs`.

**Verified at `67420fb`:** 747 Rust and 184 console tests, clippy and typecheck clean, e2e 21 of
21, scan p99 1,739 µs with every width admitted (1,537 µs at `51fd6e3`, which priced
before admitting and so priced the same boxes). Every guard added today was reinstated as its
bug and failed its test first.

## 6g. The operator's answers to the twenty build questions, 2026-09-25

The operator answered with links to Dhan's v2 pages and its official Python client. **Settled**
means build on it; **live** means only a capture on the operator's account settles it, and live
trading stays locked until it does; **manual** is an account-side check.

| # | Question | Answer | Status |
| --- | --- | --- | --- |
| 1 | Fill identity | `order_id:cumulative_filled_qty`; a fill is only a monotonic rise; its price is `(new_avg × new_qty − old_avg × old_qty) / (new_qty − old_qty)`. A quantity that moves backwards or conflicts stops derivation and reconciles with `GET /orders/{id}`. `exchangeTradeId` is not depended on | settled |
| 2 | Update source | Live Order Update WebSocket and postback race; the first valid newer state wins, later ones are deduplicated by cumulative state; REST reads are the fallback | settled |
| 3 | Update fields | WS: `OrderNo`, `CorrelationId`, `Status`, `ExchOrderNo` strings; `Quantity`, `RemainingQuantity`, `TradedQty` integers; `Price`, `TradedPrice`, `AvgTradedPrice` floats. Postback: `orderId`, `correlationId`, `orderStatus`, `filled_qty`, no average price. GET: `filledQty`, `remainingQuantity`, `averageTradedPrice` read as a decimal whatever the table says | settled |
| 4 | Number or string | JSON numbers, as the client sends; the string examples are stale | settled, already so |
| 5 | Cancel | `DELETE /orders/{id}` → 202 `{orderId, orderStatus: "CANCELLED"}`; it cancels the remainder only, so filled quantity is reversed separately | settled |
| 6 | Market price | `0.0`; Dhan's market price protection may still turn it into a bounded limit | settled, `2f32733` |
| 7 | Partial entry | Two live-P&L thresholds, no timer: the first starts REST verification, the second rewinds. A leg the broker fails while the others are placed rewinds. `immediate_partial_unwind` and the time-gated settings go | settled; the base of the percentage is open (§0a) |
| 8 | Status reads | REST reads are reconciliation, triggered by the first threshold rather than a wait | settled by 7 |
| 9 | Exact pre-trade margin | A stage between the Watcher and the Executioner, never inside it, with `includePosition` and `includeOrder` true | settled |
| 10 | `exchangeTradeId` distinct per fill | `--order-reads` | live |
| 11 | One one-lot order | Placement status matters (`TRANSIT` has not reached the exchange); rejection shape, WS/postback order, average versus contract note, tariffs | live |
| 12 | Order limits | 10/s, 250/min, 1,000/h, 7,000/day; a slicing call is metered as one request and each child against daily capacity | settled, already so |
| 13 | MARKET/IOC on thin strikes | API-permitted, acceptance unproven; entries stay marketable limits | live, only if enabled |
| 14 | Static IP | Confirm the whitelisted IPv4 is the trading box's egress | manual |
| 15 | Live unlock | 10, 11, 17 once live, the three-way race and the WS tail, a forced rewind that returns flat, 14, and one paper session through the live state machine; 13 only if MARKET/IOC entry is enabled | gate |
| 16 | Margin bucket | Non-Trading, 20/s, still labelled an inferred classification | settled, already so |
| 17 | Multi-margin keys | `scripList`, `includePosition`, `includeOrder`, no `orderType`, per the official client | settled, already so; one live call confirms |
| 18 | Premium in `totalMargin` | Unknown; Dhan says premium is considered after execution | live |
| 19 | Linear in width | Not assumed | live |
| 20 | Pad | Start at 120%, tune from observed error | settled, `2f32733` |

**Margin truth comes from funds, never from order updates.** Neither the order WebSocket nor
postbacks carry any margin field, so no "actual margin used" can be read from them, and the
formula `authoritative += cached − actual` has no documented input. The Executioner reserves the
cached (or exact pre-trade) margin at the signal; once every leg of a box is terminal it reads
`GET /v2/fundlimit` and rebases the authoritative available margin to `availabelBalance`
(Dhan's spelling), keeping `utilizedAmount` beside it. Per box it keeps cached, exact and
reserved; per account it keeps broker available, broker utilised and the last reconciliation.
**The broker wins where they disagree.** A before-and-after delta may later be recorded as an
*observed* account delta, never as a per-box margin Dhan supplied. Realised P&L stays per box,
from broker-confirmed fills.

**The order WebSocket's lifetime.** It opens with an execution cycle and stays open while any
tracked order is in flight. When the last one is terminal a configurable tail starts; a relevant
late update resets it; the socket closes only when the tail expires with nothing active. Another
box in flight keeps the same socket.

**Phase 2 of the live build, landed:** `49850f2` all or none, with the two P&L thresholds
replacing `immediate_partial_unwind`, `postback_wait_ms` and `rest_confirmation_fallback` (the
thresholds are validated and shown now, enforced once Phase 4 gives a leg an unconfirmed
state); `d264650` carry overnight, never over expiry; `9a9fff2` a leg the broker settled at
expiry is told apart from one the master lost. **Margin is never linear:** the operator ruled
out scaling or interpolating one width's margin from another, permanently.

**Phase 3 of the live build, landed 2026-09-25:**
- `de31879` typed readers for the postback and the order read, with `averageTradedPrice` as
  exact decimal price units.
  - `execution/fills.rs` derives a fill only from a rise in cumulative filled quantity, as
    `order_id:cumulative`.
  - A backwards source, a second average for the same quantity, or overfill flags the order
    until it is read. A postback rise has no average, so it waits unpriced.
  - `Command::BrokerUpdate` (G4.3, pulled forward) routes postbacks to their legs and is
    recorded even when stopped.
- `fadf9fb` the order stream socket.
  - It opens only while a live leg works, and closes after `execution.order_stream_tail_ms`
    with nothing working.
  - A matched update restarts the tail.
  - Its endpoint is unverified (plan §0a row 32).

**Phase 4 of the live build, landed 2026-09-25, still locked:**
- `2388d22` the order desk and the paper/live seam.
  - `POST /orders` and `DELETE /orders/{id}` go through the pacer at Critical. A rejection
    carries its `errorCode`.
  - `Placer::{Paper, Live}` sits behind a network-free `Venue` trait. A box with a working
    leg stays pending and is finished by the existing `finish_*` once no leg works.
  - The engine builds the live arm only if `live_execution_built` (false) and the switch
    are both on.
- `b9e1d98` the poll and rewind shares, enforced from the watcher's touch prices.
- `f4feaff` the failed-leg retry of live-order-cycle §3a.
  - Short entries wait on the classifier.
  - The watcher retries at a fresh walked limit while `retry_percent` holds; otherwise it
    rewinds.
  - Retries are tagged `-e{leg}r{n}`, and the book accepts only the current or next round.
- `live_execution_built` stays false (G4.5). Nothing here has placed an order.

**Phase 5 of the live build, landed 2026-09-25:**
- `4d9fd17` keys the margin table by exact box at the touch.
  - Six keys per underlying at ±1 (1,290 for 215), 20 at ±2 and 42 at ±3.
  - A box one strike over is its own key and is never borrowed from.
- `e824ded` adds the exact stage in front of the executioner.
  - It asks `/margincalculator/multi` about the whole box with `includePosition` and
    `includeOrder` true.
  - An affordable figure replaces the cached reservation. One over the admitted headroom
    becomes `MarginRefused`. An unmeasured one leaves the cached reservation standing.
- `28210cd` reads `/fundlimit` at launch and after every terminal box.
  - In live, the authoritative figure is the broker's available balance plus what was held
    when it answered.
  - The broker's figure also caps an entered budget. Paper is unchanged and labelled.
  - The console shows cached, exact and reserved margin per box, and the broker's figures
    per account.

**Position policy.** A box passes overnight, never over expiry: at 15:30 the active profile's
carry-overnight setting decides between holding and draining, and a box expiring that day is
always closed. Dhan squares off expiring positions itself, and a held contract's security id
changes only at expiry. The operator trades **one lot**, whose size differs by underlying; a
per-unit threshold multiplies that lot size.

**The operator's architecture note, where it adds to the above.** The Selector narrows the ±5
feed band to ±1–3 and hands boxes to Margin Sense; Margin Sense passes what fits; the Watcher
reserves cached margin at the signal, moves the box to a tracker that evaluates only its exit,
and streams its live P&L. The Executioner fires legs in sequence with the configured gap and
never blocks on confirmation. Only the Executioner releases margin and applies realised P&L to
the authoritative margin, after broker reconciliation. Its idea of reading actual margin from
the postback is superseded by the funds rebase above, for the reason given.

## 6h. Pre-live decisions and evidence, 2026-09-25

Read on algo_engine_2 during the session, in paper, with `live_execution_built` false.
**Nothing here closes a gate.** It records what the operator decided and what was measured,
so the operator can decide the rest.

**Measured on the host.** Feed: 4,945 instruments, about 1,400 updates a second, no book
missing. Selector: 215 underlyings at ±1. Margin: the rotation made thousands of
`/margincalculator/multi` calls with none failing; all 53 paper entries were priced by the
exact stage, never the cached figure, exact within −3.91% to +0.42% of cached (median
−1.50%). `/fundlimit`: 54 reads, none failing. Paper: 53 entered, 53 settled, no abort,
failure or unresolved box. The budget followed realised profit: base 250000.00 plus
101587.80 gave the 351587.80 admission used. No loss was realised, so the decrease side
rests on `tests/margin/budget.rs`.

**The operator's decisions.**
- **No hand-placed one-lot order.** The strategy scans 215 chains in ATM bands and exits
  within seconds, so no hand order resembles its trades. `--order-wire`, which existed only
  for that comparison, was removed (`1108fe0`). The first live session is the capture.
- **The margin endpoints are accepted** on the evidence above (live-order-cycle §7 item 17).
- **The full paper session is waived.** The operator ran full sessions on earlier versions of
  this engine.
- **Filled but below the gate (plan §0a row 27): missed, then unwound at once** (`b076d05`).
- **A two-second minimum hold** before a box may close on its merits (`899c0ea`). Paper showed
  sub-second round trips, which no non-HFT live path can make.
- **The order rate stays capped at 10 a second**, as an unregistered retail algo.
- **Cash.** Dhan reported ₹2,679.78 of cash against ₹13.6 lakh of pledged collateral. The
  operator keeps a ₹1 lakh cash reserve for premium. Live, the authoritative figure is Dhan's
  `available` plus held reservations, and `available` includes collateral; the operator
  handles the gap.
- **Static IP.** `DHAN_STATIC_IP` matches algo_engine_2's egress IP (compared on the host,
  not printed). The engine will not assert it now; the operator wants the check back later
  as a machine security update. It stays out until asked (§5, `93504e7`).

**Dhan's postbacks cannot reach algo_engine_2.** Two Cloudflare layers stand in front of
`console.gtsalgoresearch.online/dhan/order-updates`, read from the dashboard on the Free plan:
- **Bot Fight Mode is on.** A non-browser client from a datacenter IP, which is what Dhan's
  sender is, gets `403` with `cf-mitigated: challenge`. Cloudflare's documentation says Bot
  Fight Mode cannot be skipped by WAF custom rules or Page Rules; only Super Bot Fight Mode
  on a paid plan supports Skip. The fix is to turn it off for the zone (Security → Bots). The
  console stays behind Access; the apex and `www` lose the challenge.
- **One Access application, `console`, covers the whole host.** A self-hosted Access
  application for `console.gtsalgoresearch.online` with path `dhan/order-updates` and one
  Bypass policy that includes Everyone lets Dhan through. The login callback already works:
  the sidecar completes it on the host.
- Once public, the endpoint accepts anyone's POST. A forged update is ignored unless it names
  a real order id or correlation tag, but one that does can move that leg: an update from
  another source that trails it reads as stale, not as a conflict. A secret path segment in
  the postback URL registered with Dhan would close this. It is not built, and it should be
  before live trading is switched on.

The operator asked for these settings to be applied from the browser. They are security
settings on the operator's account, so the operator makes the two changes by hand.

**`--order-reads` is no longer what unblocks fills.** Phase 3 identifies a fill by order id
and cumulative quantity, so whether `exchangeTradeId` repeats the order id (item 10) no longer
decides anything. It still reads `/orders`, `/orders/{id}`, `/orders/external/{tag}` and
`/trades` with the session the engine cached, places nothing, and prints what came back. On
an account with no orders today it proves only that the endpoints and token answer and the
shapes parse. Skipped, the status reads meet their first live rows during a trade; a shape
they cannot read leaves a leg unknown, which rewinds and never reads as flat.

**Live unlocked, later on 2026-09-25.** The operator asked for `live_execution_built` to be
`true` with the switch alone deciding, and for rejections to be classified from what the
broker confirms. What was built and checked, every guard failing with its bug reinstated:
- **The switch decides each entry.** The Dhan venue is always attached. A new entry follows
  the Live Trading switch when it is sent, and its mode is journaled. Dispatch, retries,
  exits, unwinds, cancels and status reads follow the box's own mode, so a live box is still
  closed on Dhan after the switch goes off and a paper box never reaches Dhan after it goes
  on. A live box with no venue attached is an error, never worked on paper. The old
  "refused, live trading off" count went: off now means paper.
- **The executioner follows the switch between commands** and republishes at once, so the
  order socket, which is now wanted the whole time live is on, is connected before the
  first live leg is sent. `/fundlimit` adds back only live boxes' reservations.
- **Rejections.** A reason naming a refusal rewinds; one naming an unfillable price or book
  retries within the retry share and attempts; one with no reason, or on neither list, is
  read back from Dhan and rewinds if the read explains nothing. The two marker lists are
  `-unverified` (plan §0a row 34). A `DH-906` placement error naming an unfillable price
  retries; every other placement code keeps its §3a class.
- **Depth.** Live entries come only from the depth-aware arm: a touch-only profile with the
  switch on proposes nothing and the watcher says why. A quantity over either option's
  freeze limit is unpriced, since nothing slices an order.
- **Close-by is either/or** (operator, same day): close every box from close-by, or carry
  overnight and close only what expires today. An intraday profile cannot carry, and its
  close-by must leave five minutes before 15:18, when Dhan starts squaring intraday
  positions off (plan §0a row 33).
- **Telegram:** a live box is marked `LIVE`; turning live on is a problem-level notice and
  off an info one; a box missed after fill says it is being unwound in full.
- **`--order-stream`** opens the order socket with the cached session for 15 s and reports
  whether Dhan keeps it open. It places nothing. Run it on algo_engine_2 before switching
  live on: `docker exec bb-engine blackbox_trage --order-stream`.

**Before the operator switches live on:**
1. ~~Run `--order-stream` on algo_engine_2.~~ Done 2026-09-25 after the `0.1.1-dev.311`
   deploy: HTTP 101, login sent, open 15 s with no message, so no refusal. The operator also
   opened `/dhan/order-updates` through Cloudflare (Bot Fight Mode off, a Bypass application
   on that path); the engine answers there, and `DHAN_POSTBACK_URL` matches it.
2. The postback path is public. Setting `DHAN_POSTBACK_URL` and Dhan's portal to
   `/dhan/order-updates/<random>` makes it unguessable with no code change; the engine
   serves whatever path the variable names.
3. Confirm the cash reserve covers premium, and that the dashboard whitelist holds the
   egress IP.
4. Never deploy or restart while a live box is open: pending boxes live in the executioner's
   memory and come back unresolved.
5. Read the first real rejections and widen or trim the two marker lists.

## 6i. The first live box, 2026-09-25

The operator switched algo_engine_2 live at about 12:52 IST. At 13:00:01 the watcher sent
MFSL 1420/1440 long, 400 units. Dhan's book, read with `--order-reads`, is the record:
- entry: e0 bought 94240 at 31.55 and e3 sold 94241 at 9.65; e1 and e2 were cancelled
  unfilled by the rewind a refused cancel ("Order Has Traded") could not stop;
- unwind: u10 sold 94240 at 31.15 and u13 bought 94241 at 9.80, both at 13:00:03;
- the account was flat, about ₹220 down before charges. No manual order exists that day.

The engine was left "unwinding" with ₹58,300 held. Four defects, each now fixed and tested
against the captured sequence:
- **Dhan's postbacks arrive out of order.** For one order it sent TRADED 400 then PENDING 0
  within the same second. Phase 3 read a backwards move within one push source as a conflict
  and stopped deriving; a push that goes backwards is now stale, and only a read's backwards
  move is a conflict. The old test pinned the wrong belief and was rewritten.
- **A postback carries no average price,** so it can never price a fill. A fill a push cannot
  price is now read back from Dhan at once, for every phase. Before, only a rewind's cancel
  read legs back, so the entry priced and the unwind never did.
- **The order socket speaks camel case.** Every alert was dropped as unreadable.
- **A restart forgot live boxes in flight.** At execution open every working leg of a live box
  is read back, and an unwind whose legs are final finishes; an entry or exit left final is
  named for the operator, since its finishing order does not survive a restart. The reads
  use the cached session, so a restart before the morning login leaves them named instead.

**The depth pad (operator, 2026-09-25).** `watcher.depth_pad_percent`, 0 to 90, and 10 for a
profile saved before it existed. Before the depth-aware arm walks a leg, every level's
quantity is cut by that share, rounded down: the box qualifies only if the whole size fits
the thinner book, and its limit reaches as deep as that walk needs. The touch arm ignores size
and is untouched, and paper still fills against the real book. Trade Controls shows the pad
beside quantity awareness and how many strikes it left too thin in the latest pass.

## 6j. Dhan's quote before every order, and paper apart from live, 2026-09-25

The afternoon's live boxes legged on one strike each
([reports/2026-09-25/live-boxes-legged-on-dead-strikes.md](../../reports/2026-09-25/live-boxes-legged-on-dead-strikes.md)).
Probes of Dhan's socket
([reports/2026-09-25/dhan-feed-probed-and-quote-confirmation.md](../../reports/2026-09-25/dhan-feed-probed-and-quote-confirmation.md))
found it accurate at 12 and at 4,730 contracts: 712 of 720 REST samples
matched, the rest moments later. The engine's routing, snapshot copy and leg order were read
again and hold. Whether the engine's book or Dhan's data diverges from the exchange in the
same second is still open (§0a row 35).

What is built:
- **The pre-trade stage quotes Dhan** (`margin/confirm.rs`, `dhan_api/quotes.rs`) for every
  entry, retry, unwind and exit, paper and live alike, on the Quote pacer. An entry is re-priced
  with the evaluator's maths on Dhan's book and refused below its gate; a retry that no longer
  holds its share rewinds; an unwind walks Dhan's bid, or its deepest level; an exit re-runs
  `evaluate_exit`, and only a forced exit goes when the merit does not hold. An unreadable quote
  refuses an entry or merit exit and leaves a forced exit or unwind on the feed's book.
- **Refutations** (`orders::Refutation`): a refusal names the legs whose touch Dhan disputed,
  with their `book_revision` and the feed generation; the executioner keeps the last 256 and
  publishes them; the evaluator skips a refuted box and proposes the next best, and the
  scheduler holds a refuted merit exit, until a disputed leg's book moves. An entry that aborts
  with legs the exchange would not fill is refuted the same way.
- **Unwind escalation** (`plan::escalated`): attempt n prices n − 1 ticks deeper, never below one
  tick. MARKET is not used: Dhan converts it to a protected limit, and stock options may refuse it.
- **Per-mode tallies** (`execution/tally.rs`, `collector/totals.rs`): the execution view carries
  `paper` and `live`; the trade page's day, all-time and per-day totals are per mode; the mixed
  `realised_gains` and `all_time.realised` are gone. The close notice splits them.

Tradeoff: one quote a second serves every order kind, so a drain of ten boxes takes about ten
seconds, and the entry path is a quote round trip slower.

## 6k. Telegram control, 2026-09-26

The operator asked for inbound Telegram: master and spectator, turning live trading on and off,
and a Telegram-only way to activate and deactivate any switch. The contract is
[telegram-control.md](../telegram/telegram-control.md): the operator's six decisions, the order of the
authority checks, the command table, TOTP and deactivation.

- **Where it lives:**
  - `src/telegram/inbound/`, split into `command` (parsing), `gate` (the pure authority
    decision), `code` (TOTP window, replay and lockout), `seed` (the authenticator seed) and
    `mod.rs` (the long poll);
  - `src/server/state/telegram.rs`;
  - `src/server/http/telegram.rs`;
  - `ui/src/panels/TelegramControl.tsx`.
- **Shared maths:** the TOTP maths moved to `src/otp.rs`, and `dhan_oauth/totp.rs` keeps only
  its environment wrappers.
- **One switch path:** every command reaches the switches through `switch_set`, the console's
  own path. `telegram_master` is persisted in `Settings` and is deliberately not a `Switch`: no
  route can set it.
- **Tests:** each guard was checked by putting its bug back:
  - the chat check, the user check, the spectator check and the control-off check;
  - replay and lockout, and the ±1 step drift;
  - the seed's verified-secret check and no-clobber enrolment;
  - the parser's code-on-a-safe-command rule;
  - the deactivation direction and the console row lock.

  Every one failed its test. The no-clobber write first survived, because `enrol` checks for the
  file before writing, so a direct race test was added.
- **Real-engine check:** a throwaway engine returned the QR once with `no-store`, refused the
  second enrolment, wrote the seed at mode 600, and answered `no switch named telegram_master`
  to the switch route.
- **Before first use:**
  - set `TELEGRAM_OPERATOR_ID` in the VPS `.env`;
  - enrol from the console;
  - turn `telegram_control` on there;
  - give `algo_engine_2` its own bot token.

### 6k-bis. Correction the same day: master and spectator are the website's mode

The operator corrected the first reading. Master and spectator switch **the website**, not
Telegram. Telegram is authoritative every time a command comes from the operator id.

- The `telegram_control` switch is retired. `ORDER` has 6 switches, and a settings file that
  still carries `telegram_control` or `telegram_master` loads.
- `Settings.console_master` defaults to master, and it has no console control.
- `server/http/spectator.rs` refuses every `/api/` change with 423 while in spectator.
- The console shows a banner and disables its controls.
- The gate is now only chat, operator and parse.

**Tests:** the guard's rules each failed their test when broken. On a throwaway engine in
spectator, a switch change and an enrolment returned 423, reads returned 200, and the same
change as master was applied.

### 6k-ter. Spectator covers the profile form; the last-used profile opens; newest rows first

Three follow-ups from the operator on 2026-09-26:

- **Spectator also locks the Trade Controls profile form.** In spectator, the new-profile name
  box, **create**, **save and apply** and **reset to saved** were still enabled. They act
  through the profile store rather than calling the API directly, so a sweep for API calls
  missed them. The server already refused the save with 423; they are now disabled too. A
  sweep of every handler in `ui/src` found nothing else that changes the engine; the profile
  fields sit in the fieldset spectator already disables.
- **The last-used profile opens by itself.** The engine already restored the active profile
  from `data/profiles.json`, and the page opened it. `ProfilesView.last_used` is the active
  profile, or with none in force, the most recently saved one. That covers a fresh start and an
  active revision refused at startup. The page opens `last_used`.
- **Newest rows first.** Every time-ordered table on Trade Telemetry sorts through
  `ui/src/panels/trades/newest.ts`: rows without a time go last, and a tie puts the later row
  first. The tables and their keys:
  - trades: closed, else established, else opened;
  - orders: dispatch time;
  - timeline: step sequence;
  - postbacks: time received;
  - missed opportunities: first seen;
  - opportunities: last seen.

The live box had **no saved profiles** on 2026-09-26: they were on the EC2 disk. A profile has
to be created again there.

## 6o. Layout for more algorithms, 2026-09-26

The operator is adding more algorithms to this repository, so the modules were sorted by what
they belong to. This was a move only: no behaviour changed. 203 Rust files and 48 console files
were moved with `git mv`. Every `#[path]`, test `include_str!` and relative import was
recomputed from where each file actually is, not by counting `../`. Both source-reading guards
follow the new paths: the no-broker-client scan and the evaluator purity check.

| Before | After |
|---|---|
| `src/dhan_api/` | `src/dhan/` |
| `src/margin/provider.rs` (the `/margincalculator/multi` client) | `src/dhan/margin_calculator.rs` |
| `src/strategy/{money,fees,depth}.rs` | `src/common/` |
| `src/strategy/`, `watcher/`, `execution/`, `margin/` | `src/box_arbitrage/…` |
| `src/collector/` | unchanged: shared, because it saves trade telemetry and sends notices for every algorithm |
| `src/dhan_api/instruments/{band,master_list}.rs`, the catalog half of `subscription.rs`, `src/server/engine/universe.rs` | `src/box_arbitrage/universe/{band,master_list,catalog,load}.rs`: security selection is per algorithm |
| `src/dhan_api/instruments/subscription.rs` | keeps only `Subscription`, `Pool` and the feed's per-message and per-connection limits |
| `tests/…` | mirrors the same moves |
| `ui/src/pages/Trade{Controls,Telemetry}.tsx` | `ui/src/box_arbitrage/pages/` |
| `ui/src/panels/controls/` | `ui/src/box_arbitrage/controls/` |
| `ui/src/panels/trades/` | `ui/src/box_arbitrage/telemetry/` |
| `ui/src/flowchart/` | `ui/src/box_arbitrage/flowchart/` |
| `ui/src/panels/{BudgetLedger,TradingEngine}.tsx` | `ui/src/box_arbitrage/panels/` |
| `ui/src/stores/{profile,starter}.ts`, `ui/src/types/{evaluation,execution,profile,runtime,trades}.ts` | `ui/src/box_arbitrage/{stores,types}/` |
| `ui/src/panels/LoginPanel.tsx` | `ui/src/dhan/` |
| `ui/src/panels/TelegramControl.tsx` | `ui/src/telegram/` |

**Shared on purpose:**
- `collector/`, `control/`, `market/`, `market_data/`, `metrics/`, `storage/`, `server/`,
  `pipeline.rs`, `otp.rs`;
- `CollectorView` moved to `ui/src/types/collector.ts`.

Dhan keeps its API, orders, login (`dhan_oauth/`), and instrument download and parse
(`instrument_dl.rs`, `instruments/master.rs`, `segments.rs`, `spot.rs`), as the operator asked.

`--catalog` was run against the live instrument master of 2026-09-26 on the new layout. It
parsed 113,396 option contracts and selected 5 indices and 210 stocks: 4,945 instruments in 51
messages over 1 connection.
- in the console: `App`, the API client, `components/`, the engine store, `types/api.ts`, the
  Engine Master Control page, and its generic panels;
- CSS stays under `ui/src/styles/` by convention.

**Links still crossing the new lines, to be settled with the operator:**
- `src/dhan/` uses box types: `box_math` (`Role`, `BOX_LEGS`, `Direction`) in the order desk,
  the margin calculator and the feed. A second algorithm would want the Dhan layer to speak in
  legs, not boxes.
- `control/profiles.rs`, `revisions.rs` and `validation.rs` hold the box profile schema but sit
  in shared `control/`.
- `server/state/` and `server/http/` carry box-specific views and routes: execution,
  opportunities, missed, trades and the runtime nodes.
- `server/engine/` orchestrates the box pipeline.
- In the console, `types/api.ts` re-exports the box types and `Snapshot` carries box views.

## 6l. Login retries, the sidecar's leftovers, and a notice per failure, 2026-09-26

The operator asked for three things: a gap between failed TOTP logins, the sidecar left clean
after every login, and a Telegram notice after every failed attempt.

- **Gap.** After each failed browser login, the next browser attempt on any path waits 60 s,
  then 120 s, 240 s and at most 300 s. That includes a login forced from the console, which had
  no gap before. The wait is noted on the Auto login stage, it comes before a consent is spent,
  and a success resets it. The scheduled loop's 20 s `RETRY_GAP` and the fallback wait for a
  manual callback are unchanged, so scheduled attempts already sat about 3.5 min apart. The new
  gap binds mostly on the fourth attempt onwards and on forced ones.
- **A code is never sent twice.** `fresh_code` waits for a new 30 s step when the current step
  has already been sent, as well as when fewer than 25 s are left.
- **One notice per failed attempt.** A sidecar failure is announced at once, with the stage, the
  error and the earliest next browser attempt. Any other failure is announced when `login()`
  returns an error. A flag stops one attempt producing both. The end-of-window "every automatic
  login today failed" notice still follows.
- **The sidecar.** `browser.close()` did end Chromium, but node was PID 1, so its helpers stayed
  as zombies: 12 after 6 logins, counted on the live box. The login service now runs with
  `init: true`. `sidecar/reap.mjs` kills any Chromium still running after each login and logs
  what it found, and `/health` reports the count. The browser still starts per login and closes
  after it; the node server stays up between logins at about 38 MiB, because nothing on the box
  may start containers.

## 6m. The sidecar reads each box, and the login page is designed, 2026-09-26

**Cause of this morning's lockout.** The operator's manual login showed Dhan refusing the TOTP
for "too many attempts". The old sidecar filled "the next empty box" in order: account, then
code, then PIN. When Dhan rejected a code and cleared its boxes, the PIN went into them as a
second code, and empty submissions followed. Replayed against a local copy of the flow, the old
script submitted the TOTP form 11 times in one attempt. Five scheduled attempts meant about 55
wrong codes.

- **Prompt-driven fill.** `sidecar/prompt.mjs` classifies each empty box from its own
  attributes, then its label, then the nearest ancestor text that names something. TOTP beats
  PIN, which beats SMS OTP, which beats account, so a "Login with OTP instead" link beside a
  TOTP box does not mislead it. `login.mjs` fills only the value that box asks for, and never
  the same kind twice. It stops, typing nothing, on:
  - a Dhan refusal line after any entry;
  - an SMS OTP box;
  - a box it cannot name.

  Against the local copy of the flow, a wrong TOTP was submitted once, the PIN never was, and
  the refusal text came back verbatim. The good path returned the token. The SMS and unknown
  cases stopped with their own stages.
- **Stylesheets are loaded again in headless.** Text and visibility decide which box is which,
  and a page without its CSS shows hidden sections as visible.
- **The engine ends the day on a hopeless refusal.** A lockout (`-rejected` with "too many",
  "locked", "blocked" or "try again later") or an SMS OTP stops the scheduled attempts for the
  day with a problem notice. An ordinary wrong code does not.
- **The callback page.** `/dhan/callback` now answers with a designed HTML page, one per
  outcome, in the console's palette. Its CSS and JS are served from `/dhan/assets/`, because
  both edges' CSP forbids inline style and script, and `/dhan/*` is what the public edges
  forward. The page tries `window.close()` after 5 s. Tabs a link opened usually cannot close
  themselves, so it then goes to `BLACKBOX_CONSOLE_URL`. That is a new `.env` key, and without
  it the page only says the tab can be closed. The page never shows the token.
- **Sidecar tests.** `node --test tests/sidecar/*.test.mjs` is now part of the sweep in
  CLAUDE.md.

## 6p. Partial entry documented, and a loss fail-safe planned, 2026-09-28

Documentation only: `docs/completed/execution/partial-entry-and-rewind-as-built.md` and
`docs/plans/next/partial-entry-retry-and-loss-failsafe-plan.md`. The as-built record traces a partial entry through
`settle`, the leg classes, the watcher's three shares, the pre-trade stage's Dhan quote and the
unwind. Its findings:
- under IOC a partial entry is retried before it is rewound, up to `retry_attempts`, while the
  completion net holds the retry share;
- nothing measures what the filled legs would lose if the box were rewound now;
- a drain does not stop a retry;
- paper entries, retries and unwinds are all confirmed on Dhan's quote by the stage.

The operator's plan (not built) retries while the box qualifies, rewinds when it disappears,
and adds a fail-safe that rewinds once the filled legs lose more than the expected net. Its
seven open decisions are plan §0a row 37. The profile rule the session tripped on:
`retry_percent > confirmation_poll_percent > rewind_percent`.

## 6q. Order prices, live telemetry and a manual exit, documented, 2026-09-28

Documentation only: `docs/completed/execution/order-prices-limit-average-and-dhan-quote.md`,
`docs/completed/telemetry/live-trade-telemetry-and-manual-exit-plan.md` (then in `plans/next/`) with
its build brief beside it, and
`docs/reports/2026-09-28/paper-session-morning.md`:
- **Prices:** Dhan's REST quote sets every order's limit in the pre-trade stage; the websocket
  only finds the box. LIMIT is the padded walk's deepest level plus any aggressive ticks; AVERAGE
  is the fill, which in paper walks Dhan's unpadded book within the limit.
- **Telemetry as built:** the page moves only on journal events. Open boxes' marks are computed
  every pass but published only when they signal an exit. **The opportunity view refreshes only
  on a pass that detects something** (`server/state/telemetry.rs:150`), so it freezes when nothing
  qualifies, as it did while Margin Sense was blocked. That is a defect for the build to fix.
- **Plan:** live marks, a live page and a live opportunity table, and a manual exit per open trade
  as a forced `MANUAL` exit. Decisions are plan §0a rows 38 and 39.
- **Morning session:** six paper boxes, +₹5,097.62, all confirmed at Dhan's quote. Margin Sense
  blocked because tomorrow's-expiry stock options cost ₹1.7 to ₹1.9 lakh of margin a box.
- **Decided later that day** (plan §0a rows 38, 39): mark on the feed's touch; realised,
  unrealised and their sum per mode; no session history in the opportunity table; newest rows
  first in every time-ordered table (Trade Telemetry already has it in `0a64ce2`, not yet
  deployed; the execution book keeps the oldest 8 today); a forced `MANUAL` exit that skips the
  minimum hold, uses the profile's order type, with no "exit all". The build brief is
  `docs/completed/telemetry/implementation-prompt-live-telemetry-and-manual-exit.md`.

## 6r. README became the rulebook; the docs are sorted by status, 2026-09-28

Documentation only (`6a96c7e` and the commit after it):
- **`docs/` is sorted by status:**
  - `plans/`: the two living authorities, plus `plans/next/` for work not yet built;
  - `manual/`: the engine as operated;
  - `completed/<topic>/`: built specs;
  - `reference/`: external facts;
  - `reports/<date>/`: findings, one folder per day.
  `docs/README.md` is the index.
- **`README.md` is now the short rulebook** (18 numbered rules, how to prepare context, the doc
  checklist, the verification sweep). Its operating sections moved word for word into
  `docs/manual/`. Rule 18 is new: a change is not done until the docs describe it. The handoff,
  §0a, `plans/next/` → `completed/`, `manual/`, `reports/`, `docs/README.md` and `CLAUDE.md`'s
  state are each updated in the same commit or the next.
- **`CLAUDE.md`** now defers to `README.md` on rules, and carries the state, a task-to-documents
  map, the architecture and the settled facts.
- **The Kiro steering** includes `README.md` and `CLAUDE.md` with `#[[file:…]]` instead of copying
  them.
- **`tests/README.md`** uses the post-2026-09-26 paths.

## 6s. The live telemetry page and a manual exit, built, 2026-09-28

Built from [completed/telemetry/live-trade-telemetry-and-manual-exit-plan.md](../telemetry/live-trade-telemetry-and-manual-exit-plan.md)
and its brief, in five commits: `8d1a060` (the live opportunity table), `0b97a61` (live marks and
running P&L per mode), `aea73ef` (the manual exit), `33ae443` (newest rows first) and `a33808d`
(one message corrected by looking at the page).

**The opportunity table holds the current pass only.** The session ledger is gone from the view.
`Streaks` in `server/state/opportunities.rs` keeps one entry per underlying, expiry and box, and
`watcher_evaluated` publishes the current pass **every** pass, empty ones included, which is the
defect of `telemetry.rs:150` fixed. A row carries the box the pass acted on, its quantity,
expected net, gross edge, margin, how many of that underlying's boxes qualified, the pass its
unbroken streak began on, and the branch the evaluator took, from a new `Qualifying` enum on
`Detection`. When there are no rows the view says why, in the order a reader needs it: feed stale,
live trading on the touch arm, entries closed, then Margin Sense with its headroom.

- **Departure from the plan:** a box short of headroom cannot be a row. `WindowGate` records
  `Blocked::InsufficientHeadroom` before the pair is priced, so it never qualifies;
  `Headroom::reserve_for_proposal` returns false only on arithmetic overflow. The empty reason
  names the block instead — which is what the operator actually saw on 2026-09-28. A seventh
  status, **entries stopped**, was added for a qualifying box that reached no order and was not
  refuted.
- The row shows the **proposal's** box when the pass made one, so the row and its status agree
  even when a better box was refuted at Dhan's quote.

**Every open box is marked every pass.** `monitor()` already priced each open box's exit on the
feed and discarded all but the boxes that signalled; it now publishes a `BoxMark` for each, with
the unrealised net, realisable net, remaining edge, closing credit, the gap to the profit target,
the convergence and minimum-exit thresholds, time held, the mode and the age of the oldest leg's
book from `observed_us` against `captured_us`. A box whose legs are not live, whose closing walk
will not fill, that has no threshold at its quantity, or whose maths overflows is **unpriced with
its reason, never zero**, and its mode's unrealised sum is withheld rather than reported short.
`HeldPosition` and `MonitoredBox` carry the mode from the entry record, so the sums are per mode
in `Money` on the server.

**Running P&L per mode** shows realised today from the stream, unrealised now from the marks, and
their total, on Trade Telemetry and in Master Control. The total is added in the console in exact
paise through the bigint helpers, never floats. Past the feed's silence limit the figures and the
live cells grey out and say how old the feed is.

**A manual exit closes one open box.** `POST /api/execution/{intent}/exit` queues
`Command::RequestExit`; the executioner accepts it only for an `Open` box with no exit in flight,
publishes the intent in `Exposure.exit_requested`, and clears it the moment the box leaves `Open`
so the button cannot latch. A box that is unknown, closing or already exiting is refused, counted
in `exits_refused_request` and announced. The watcher then prices a forced `Forced::Manual` exit,
which skips the minimum hold and the refutation filter exactly as a drain does and outranks a
drain for the reason label. `Kind::for_exit(Manual)` is `Exit`, not `Drain`, so `MARKET` maps to
`LIMIT` for index and stock options alike.

- **Departure from the plan:** a merit reason still outranks a forced one, as it always has for a
  drain, so a box that would have closed on `PROFIT_CAPTURE` journals that rather than `MANUAL`.
  The exit still goes, still skips the hold and still prices at the profile's order type. My first
  test asserted otherwise and was the wrong side; the commit says so.
- The route is registered **before** the `route_layer` that applies `spectator::guard`, and a new
  source-reading guard fails if any `/api/` route is ever registered after it.

**Newest first.** `held()` and the residual list sorted ascending and kept the first eight, so
with more than eight boxes the ones dropped were the newest. All three sort by intent, newest
first, before the cap. Live evaluation's proposals and exit signals now lead with the largest
expected net and net P&L, compared in exact paise so an unreadable figure sorts last instead of
counting as zero. Trade Telemetry was already newest-first from `0a64ce2`.

**Splits, because the change touched them:** `box_math.rs` was 499 lines and its exit half is now
`strategy/exit_math.rs` (both near 250, re-exported so no caller moved); `server/state/views.rs`
was 457 and its evaluation views are now `state/watcher_views.rs` (338 and 243).

**Verified:** 958 Rust, 228 console and 6 sidecar tests pass; `cargo fmt --check`, `cargo clippy
--all-targets -- -D warnings` and the console build are clean; the end-to-end check passes 21 of
21. Eight guards were watched failing with their fix undone: the empty-pass refresh, marks behind
the exit signal, a total that counts an unpriced mark as zero, the stale greying, the spectator
route order, the two-step confirm, the spectator lock, and the newest-eight sort. The console was
opened against an engine in a temporary `BLACKBOX_HOME`: Trade Telemetry and Master Control render
the new groups at 1600 px and 375 px with no sideways scroll, and that look is what found
`a33808d` — before the first watcher pass the running P&L blamed an open box that did not exist.

**Not exercised:** a populated live table, a feed reconnect under a loaded page, and a manual exit
with real exposure. A pre-existing overlap of the long "success rate (established ÷ sent)" label
with its value in Counts and rates is visible at 1600 px; it predates this work and was left
alone.

## 6t. Dhan's quote answered 429; REST pacing and refusal fixes decided, 2026-09-28

Documentation only. The operator saw "Dhan's quote answered HTTP 429 Too Many Requests" on the
console and took it for Margin Sense. It came from the pre-trade stage instead: Margin Sense
calls only the margin calculator. `algo_engine`'s log and journal (read-only) give the numbers in
[reports/2026-09-28/quote-429s-and-margin-refusal-loop.md](../../reports/2026-09-28/quote-429s-and-margin-refusal-loop.md).

- **The day:** 42 boxes entered and exited, about 105 quote calls in all, and 5 answered 429.
- **The cause:** each 429 came in a run of quotes the pacer spaced exactly 1.000 s apart. Three of
  the runs were a box refused on exact margin, re-proposed every pass: 11 such refusals in the day.
- **Four defects:**
  - a margin refusal holds nothing back;
  - the quote meter has no margin;
  - nothing reacts to a 429;
  - background permits ignore the category's total, a class bug in `dhan/pacing.rs` that lets
    Non-trading reach 28 a second.
- **Also recorded:**
  - broker updates share the one-at-a-time pre-trade stage and the 32-slot line, and a full line
    drops them;
  - Margin Sense's one-lot estimate ran under the exact figure by at least 20% to 88% on expiry eve.

The fixes are specified, in order, in the brief, since moved to
[completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md](../pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md):

- A: background permits count against the total;
- B: a 200 ms guard on the Quote window;
- C: a 5 s pause after a 429, with the stage never waiting more than 2 s for a quote permit;
- D: a box refused on exact margin is held until headroom covers it;
- E: one quote for every waiting command.

Plan §0a rows 40 to 44. The operator's next item is the selector's minimum interval, derived from
Margin Sense's coverage time (row 43); the brief keeps Margin Sense's pacing out of scope so that
work starts clean. All five were built the same day — §6u.

## 6u. REST pacing and refusal fixes, built, 2026-09-28

Built from [completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md](../pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md),
in five commits, in the brief's order: `6296ce9` (A), `5432f17` (B), `7fc0788` (C), `e814cf5` (D)
and `95bb4b9` (E). The whole sweep was run after each, and every new guard was watched failing
with its own fix reverted.

**A — a background call counts against the category's total.** `Meter::ready_at` checked a
background ticket against `background_per_second` alone, over the background log, never against
the per-second total that critical grants had already spent. It now passes both over the same
second. The breach needs a **burst**, not sustained interleaving: a background grant is itself
logged against the total the criticals read, so a steady mix self-limits; it takes the total
saturated and then background arriving, which is the shape of the day's Margin Sense rotation. The
guard reproduces that and, with the fix reverted, prints "a one-second window saw 28 non-trading
calls against a ceiling of 20". The critical reserve is untouched — forty critical non-trading
tickets still reach twenty in a second. A background share of **zero** now means none: `Pacer`
holds the ceilings, so `permit` refuses before the ticket is queued, in under 5 ms, instead of
admitting one a second off an empty log. The universe's spot price poll relied on that and is
`Critical` now, four attempts 1.2 s apart.

- **Departure:** the brief's first test was an interleaved run over at least 3 s. It passed with
  the fix reverted, for the reason above, and was replaced by the burst. Refusing a zero share was
  put in `Pacer::permit` rather than in the scheduler, because a scheduler-side refusal needs a
  path that cannot hang.

**B — 200 ms of guard on the Quote window.** Grants were released at the oldest grant plus exactly
one second; the day's log lines are 0.89 to 0.99 s apart, so a slow answer made Dhan count a pair
closer than a second. `Window` now carries `guard_millis`, added to the one-second span everywhere
it is measured — the per-second check, the background prune, and the horizon a grant is kept for.
Quote gets 200 ms, so at most one call in any 1.2 s; every other category keeps 0, Non-trading
deliberately, because that is the operator's next decision (row 43). The cost is 0.83 quote calls
a second sustained instead of 1. The limits row says `per 1.2 s` so the console does not claim a
second. With the guard set to 0 the new test failed at "two quote calls 1s apart".

**C — a 429 pauses its category, and the stage never waits it out.** A 429 is now a typed
`Refusal { Throttled, Failed }` in `dhan/rate_limit.rs`, decided on `StatusCode` and never on
Dhan's words, returned by the quote, the margin calculator, the fund limits and the spot poll. The
caller holding the pacer reports it; the scheduler then grants nothing in that category for 5 s
(`THROTTLE_PAUSE_SECONDS`, evidence `dhan-429-cooldown-undocumented-unverified`), extended by a
later report, and leaves the others alone. Orders are not paused (row 41). The stage asks
`permit_within` with a 2 s deadline and otherwise takes the **existing** unquoted path from
`exact::confirmed`, so a broker update behind a throttled category waits out that bound and the
call it is batched with, never the 5 s pause. A box refused by a 429 or a pause carries
`Refutation.until_ms` and is held until then whatever its legs do; price refutations behave exactly
as before. A rotation call answered 429 records no `Entry::Failed`, so the box is not blocked for
60 s. `entries_unquoted` and `exits_unquoted` count apart from price refusals, and the limits view
shows 429s per category with the pause.

- **Departure:** the clock reaches the pure evaluator as `AdmissionState.now_ms`, not as an eighth
  argument to `evaluate` — clippy caps arguments at seven (§11).
- **Departure:** the brief asked for one activity note per 429 naming the category and the pause.
  The pre-trade stage emits exactly that (`exact::paused`, a `Note::Problem` carrying the category,
  the 5 s and the evidence string). Margin Sense's rotation and the fund read keep their **own**
  existing failure notes instead, which name the HTTP status but not the pause, because rewriting
  either path's reporting would have touched Margin Sense, which the brief puts out of scope.
- `pacing.rs` reached 439 lines, so its windows and meters moved to `dhan/meters.rs`; the pacer is
  246 lines and the meters 202.

**D — a box refused on exact margin is held back.** `MarginRefusal` now carries the Margin Sense
key, the quantity measured and `at_ms`. The executioner keeps the latest per box and quantity,
capped at the 256 refutations are, and publishes them on `Exposure.margin_held`. Admission takes
the **larger** of the padded table estimate and a held exact figure for that box at that quantity,
so NYKAA's measured 250,450.00 against 132,900.67 of headroom is blocked by the new
`Blocked::ExactAboveHeadroom` before anything is priced: no quote, no margin call. Headroom rising
above the figure admits it again and reserves the exact amount rather than the estimate; the hold
expires after `margin.refresh_seconds`, or lasts the session at 0. It is not journalled and is
never written into Margin Sense's table (row 42). With the larger-of removed, two admission guards
failed on the estimate admitting the box.

**E — one quote for every waiting command.** The stage quoted one command's four contracts per
call, so an exit sweep of eight open boxes cost eight calls, about 8.4 s at part B's spacing, with
everything else queued behind. It now takes the commands already waiting without blocking, up to
Dhan's documented 250 boxes or 1,000 contracts after de-duplication, and quotes the union once.
Each command is confirmed against its own four books and forwarded in ticket order, so a broker
update mid-batch keeps its place. Confirmed entries' exact margins are measured together: three
one-second measures cost about one second of paused time rather than three, so the shared quote
ages by one margin call. With the gathering undone, the batch guard failed at "four commands
behind one another cost one quote call, not three".

- **Departure, and the one contract change in this build:** `quotes::parse` returns the books it
  could read instead of failing the whole call on one bad id. A book Dhan left out, or one crossed
  and unusable, is absent, and only the commands needing it are refused. Two of its tests moved
  from asserting a whole-call error to asserting absence, and the refusal is now proven at the
  command level instead.
- `MAX_RESPONSE_BYTES` went from 256 KB to 2 MB: the fixture's contract is 330 bytes, so a
  thousand is about 330 KB.
- `exact.rs` would have passed 400 lines, so the batching pipeline moved to `margin/batch.rs`;
  `exact.rs` is 238 lines and `batch.rs` 267.

**Verified:** 982 Rust (from 958), 231 console and 6 sidecar tests pass; `cargo fmt --check`,
`cargo clippy --all-targets --offline -- -D warnings` and the console build are clean; the
end-to-end check passes 21 of 21, and `cargo run -- --paper-box` replays 71 records. During part C
the console was opened against an engine in a temporary `BLACKBOX_HOME` and checked at 1600 px and
375 px with no sideways scroll. What that could not show is a **non-zero** reading: with no
credentials there are no 429s and no held margin, so the 429 rows, the pause sentence and part D's
held count were only seen empty. Their populated shapes rest on the console tests and the
factories.

**Not exercised:** a real 429 against the new pause, a real batched quote of more than four
contracts, and a held exact figure surviving a funds rebase. Two order-desk tests
(`a_placement_that_never_reaches_the_broker_is_unknown_not_refused` and
`a_cancel_withdraws_the_remainder_and_reports_it_cancelled`) failed once in a full run and passed
alone and in every run since; they bind `127.0.0.1:0`, so it is not a port clash. Recorded as plan
§0a row 45 rather than chased.

## 6v. Margin checks, Margin Sense's share and the selector's interval, planned, 2026-09-28

Documentation only, in
[plans/next/margin-checks-and-selector-interval-plan.md](../../plans/next/margin-checks-and-selector-interval-plan.md).
The operator asked who shares the Non-trading budget, whether the executioner checks margin, and
whether the per-entry exact check can go now that Margin Sense caches every box.

- **Who shares the budget.** Leaving login aside, three callers share it in market hours: Margin
  Sense (background, all the time), the exact check (critical, once per entry that passes the
  quote: 53 on the day) and the fund limit read (after each finished box: about 43). The
  instrument list download is morning only. Margin calls cannot be batched across boxes (margin
  spec §4), so "20 at once" means twenty single-box calls in flight.
- **The executioner never calls Dhan for margin.** The pre-trade stage does, after the quote. The
  margin spec's §8 step 4 still says "the Executioner"; the build's placement is §6g row 9.
- **The exact check stays unless the operator decides otherwise (row 47, recommended).**
  - Re-centring does not refresh retained boxes.
  - The check refused 11 boxes Margin Sense had admitted.
  - Margin never comes back in a postback, and without the check a live entry can fill its buys
    and have its sells refused.
- **Proposed:** F, measuring the exact margin alongside the quote (row 48); G, closing the
  estimate's gap, starting by recording both figures side by side (row 42). The row 42 causes are
  narrowed: paper holds nothing at Dhan and `lot_multiplier` was 1.
- **The selector's minimum (row 43)** is designed with Margin Sense at 18 of the 20, which gives
  78.1 s for 1,270 boxes. That is past the selector's 60 s maximum, a conflict for the operator.
- **Found while checking:** the active profile's margin pad is 100. The pad counts from 100 to 500
  as a total, so 100 means no allowance; +25% is 125.

## 6w. Review of the REST pacing build, and five fixes decided, 2026-09-28

Documentation only. The five commits of §6u were read against their brief and the sweep re-run
here:
- 982 Rust, 231 console and 6 sidecar tests pass, and the end-to-end check passes 21 of 21;
- `cargo fmt` and `clippy -D warnings` are clean.

The build does what the brief asked, and its four departures stand. The review found five things,
briefed in order in
[completed/pacing/implementation-prompt-pacing-review-fixes.md](../pacing/implementation-prompt-pacing-review-fixes.md):

1. **The margin permit is unbounded.**
   - The stage's exact margin asks for its Non-trading permit with no bound.
   - A 429 from Margin Sense or the fund read pauses the category for 5 s, and every broker update
     batched with an entry waits it out.
   - The quote permit was bounded at 2 s; this one was not.
2. **An unmeasured entry is still sent on the estimate** (row 49). This has been so since
   `dev.320`, and it is the case row 47 keeps the check for. Recommended: hold it back, in paper
   and live.
3. **Row 45 is a test race, not the desk.** One test frees a port and expects it dead; a parallel
   test's mock can be handed that port.
4. **A command that does not fit a batch is refused, not carried to the next.** The 32-slot line
   keeps this unreachable today.
5. **`quotes::parse` drops the reason a book was unusable,** so a crossed book reads as one Dhan
   left out.

All five were built the same day — §6x.

## 6x. The five review fixes, built, 2026-09-28

Built from [completed/pacing/implementation-prompt-pacing-review-fixes.md](../pacing/implementation-prompt-pacing-review-fixes.md),
in order, one commit each: `d1aec1b` (1), `7886cf8` (2), `6d44bc9` (3), `f10ca27` (4) and
`97d0d42` (5). The whole sweep ran after each. `31fad68` came first, alone: the status line of the
pacing brief, which `0055a48` had left reading "decided, to build" in `completed/`.

**1 — the margin permit is bounded at 2 s.** The stage asked `permit(NonTrading, Critical)` with no
bound while its quote permit had one, so a 429 from Margin Sense's rotation or the fund read — not
from the stage — pauses the category for 5 s and `measured` joins a batch's margin calls before
forwarding any of it, making every broker update in that batch wait the pause out. The
permit-then-fetch is now `exact::measured_within(pacer, bucket, call)`, asking `permit_within` with
`EXACT_PERMIT_WAIT`; no permit in time reads as `Exact::Throttled`, the same as a 429. Taking the
call as a future keeps it lazy, so a guard proves the call is never made without a permit, with no
credentials. **Worst case is still 9 s** for an update batched with an entry: quote permit 2 s,
quote 2 s, margin permit 2 s, margin call 3 s. Routing updates around the stage is row 44.

**2 — an entry whose exact margin cannot be measured is held, not sent (row 49).** Since
`dev.320`, `settle` sent such an entry on Margin Sense's estimate — a 429, a pause, a timeout, an
error, or no cached session. That is the case row 47 keeps the check for, and on 2026-09-28 the
estimate ran 20% to 88% under the exact figure with the active pad at 100, which is no allowance.
It is now refused and held in **paper and live alike**: until the pause ends after a 429 or no
permit, and for `FAILED_RETRY_MS` (60 s) otherwise, the wait Margin Sense already uses after a
failed call. The constant moved to `margin/mod.rs` so both read one. The hold rides
`Refutation.until_ms`. `QuoteRefusal.unquoted: bool` became
`Because { Price, Unquoted, MarginUnmeasured }`, and `entries_margin_unmeasured` is counted apart
through the view, the console types, the factories and the execution book. The note now says the
reason and the seconds instead of "enters on its cached margin".

- **No new evaluator guard.** The hold uses the same `until_ms` part C added, whose evaluator guard
  already proves a refutation holds before that time while every leg ticks and clears after it with
  no tick. A second copy would test the same code.
- **Departure:** the brief asks to check the counter on Master Control and Trade Telemetry. It
  renders in the execution book, which is on **Trade Controls** — that is where the brief also says
  to put it, beside the other refusal counters, and neither of the other two pages carries them.
- **Corrected while checking it in a browser:** the first label, "entries held, the exact margin
  could not be measured", cost 37 px of sideways scroll at 375 px. It reads "entries held, exact
  margin unmeasured" and the page is back to the 1 px the rest of a populated Trade Controls costs.

**3 — row 45 was the tests, not the desk.**
`a_placement_that_never_reaches_the_broker_is_unknown_not_refused` bound `127.0.0.1:0`, read the
port and **dropped the listener**, expecting nothing to answer. The parallel
`a_cancel_withdraws_the_remainder_and_reports_it_cancelled` builds its `mock_dhan` on
`127.0.0.1:0` too, and Linux hands out 32768–60999, so it can be given the port just freed: the
placement reaches that mock, and the mock records a POST the cancel test never made. Both fail
together, which is the signature recorded. A scratch test reproduced it deterministically — the
outcome came back `Accepted { order_id: "112111182198", stated: Known(Pending) }` where `Unknown`
was asserted — and was not kept. The port is now held for the test's lifetime by a task that
accepts each connection and drops it, so the call fails on a closed connection, still
`Outcome::Unknown`, and nothing can take the port. **Swept for the class:** the four other tests
binding `:0` (`order_stream.rs`, `dhan_oauth/server_callbacks.rs`, `dhan_oauth/flow_tests.rs`,
`orders/reads.rs`) all keep and serve their listener; the fixed-port strings aim at 8081 and 9999,
outside the ephemeral range, or at port 1, and never connect.

**4 — a command that does not fit a batch waits for the next.** `gather` pushed it straight into
`waiting` without adding its contracts to the quote, so `confirm_one` looked up books the call had
never asked for and refused it with "Dhan's quote left out {id}" — blaming Dhan for our own
arithmetic. `gather` now returns the command that did not fit and `forward` carries it into the
next batch as its first command; ticket order is unaffected, because it is later than everything in
the batch it left and leads the one it joins. Unreachable today: the 32-slot line cannot reach 250
boxes or 1,000 contracts.

**5 — the reason a book was unusable is kept.** Part E's `parse` dropped it with `.ok()`, so a
crossed book, or one whose price will not convert to paise, read exactly like a contract Dhan left
out. `parse` returns `Quotes`: the books read, and a reason per contract it could not use.
`Quotes::why_not` gives "Dhan's book for 96649 is out of price order" for those and keeps "Dhan's
quote left out 96649" for one absent from the reply. The per-command contract is unchanged, so row
46 stays open.

**Verified:** 990 Rust (from 982), 232 console (from 231) and 6 sidecar tests pass; `cargo fmt
--check`, `cargo clippy --all-targets --offline -- -D warnings` and the console build are clean;
the end-to-end check passes 21 of 21. `cargo test --offline dhan::orders` ran **200 times with no
failure** after part 3. Every guard was watched failing with its own fix reverted: the bounded
permit ("the batch took 5s", and `Measured` where throttled was due), `settle` sending again (both
row 49 guards), the reason lumped into `entries_unquoted` (left 2, right 1), the carry undone (the
251st read "quote refusal" where "enter" was due), and the parse reasons dropped ("Dhan's quote
left out 96649" where the price order was due). File sizes after the work: `batch.rs` 276,
`exact.rs` 276, `quotes.rs` 185. No file was added or split.

**Not exercised:** a real 429 during a live batch, a batch that actually reaches Dhan's ceiling
(the line caps it at 32), a crossed book from Dhan rather than from a stub, and the new counter
with a non-zero value from a real margin failure rather than an injected frame.

## 6y. The operator's answers; hedge-first entries and exits planned, 2026-09-29

Documentation only. The operator answered the open questions:
- 22 plan §0a rows are struck through with their answers;
- the margin plan and the partial-entry fail-safe plan are now decided (their §7a and §6a);
- one new plan,
  [plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md](../../plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md),
  carries the rest.

**What was decided:**
- **Hedge-first entries (row 26).** Both buys first, and the sells only once the buys are
  confirmed filled. Every 2026-09-25 legged box had filled one strike's call and put: a synthetic
  future, which moves rupee for rupee with the underlying. Under the two stages no state can be
  one.
- **Exits to the entry's standard.**
  - Dhan's quote before every exit, which is already built.
  - A new pre-quote at 70% of the 2000 ms minimum hold, a setting below it in the exit panel.
  - The entry's depth pad on exit walks, which is still a question (row 52).
  - Buy-backs before sells.
  - Every order a limit: index drains still send MARKET today.
- **A partial exit is completed, hedge-first,** a tick deeper per attempt. Today it goes to
  `NeedsIntervention` and is unwound in no particular order.
- **Open boxes are tracked three ways:**
  - the main feed;
  - a 20-level depth websocket for their legs (row 55);
  - every quote call, which carries every open box's legs (a unified poll).
- **Margin Sense takes 16 of the 20** Non-trading calls, the selector's minimum counts only the
  boxes a re-centre adds, and proposal F and the gap record are wanted.
- **Order 429s stay a retry,** broker updates bypass the stage, a late fill after an abort is
  closed at once, a dead unwind alerts after 5 attempts, plain LIMIT only, and one lot.

**Dhan's documentation, read for this:**
- The quote is the only REST source of live depth: 1 a second, 1,000 contracts, 5 levels, a
  snapshot.
- The option chain gives the top of book only, one request per underlying every 3 s.
- Historical and expired data are not live.
- The market feed is tick-by-tick.
- The 20-level depth feed carries 50 contracts a connection.

So REST is not more real-time than the websocket, and the plan uses each for what it is good at.

**Corrected in passing:** the 72 orders the operator remembered were an unwind resending a stale
limit on 2026-09-25, fixed since `dev.320`, not aggressive limits.

**Answered later the same day:**
- **Row 50, the buy-fill wait:** no timer. Stage 2 starts on confirmation, and a missed buy is
  the partial-fill case.
- **Row 51, stage 2's prices:** at once.
- **Row 53, the retry floor:** keep `retry_percent` as a second floor.
- **Row 54, Margin Sense's share:** 16/3/1 confirmed.
- **Row 48, the premium difference:** re-measure when the quoted buy limits raise the premium.

**Still open:**
- **Row 52, the exit's depth:** the operator asked for a different approach from the entry's pad.
  Proposed in the plan's §3.2 item 2 (decide unpadded on Dhan's book, a cover multiple before a
  merit exit, limits at the cover level) and awaiting approval.
- **Row 56:** the operator's proposal of a 20-level watchlist for boxes near qualifying, assessed
  in the plan's §10.

Dhan documents 50 instruments a 20-level connection, and five websockets before the first is
dropped with 805. The main feed likely counts toward the five, so the plan caps depth connections
at 3.

## 6z. Twenty-level depth, two-stage evaluation and the core split, decided, 2026-09-29

Documented before building, on the operator's instruction:
[completed/depth/twenty-level-depth-and-core-split-plan.md](../depth/twenty-level-depth-and-core-split-plan.md).

**The operator decided:**
- **Build the 20-level depth feed now.** Open boxes' legs go on it, tick by tick, and so do boxes
  near qualifying.
- **Two-stage evaluation:** a box that qualifies on the 5-level feed is evaluated again on the
  20-level book, and only a box that passes both goes to Dhan's quote.
- **The core split:** trading work on cores 2 and 3, background work on cores 0 and 1.

**The build decided, and marks as such:**
- the 20-level book is kept separate from the 5-level one, for an independent second read;
- at most 3 depth connections, with one websocket left free, because an 805 drops the *first*
  socket, which is the main feed;
- capacity goes to open boxes, then qualifying boxes, then near boxes by rank;
- nearness is the 5-level expected net divided by the entry gate;
- a stage-1 pass without a 20-level book waits (row 59);
- pinning only on 4 or more cores; OS priority needs `SYS_NICE`, the operator's deploy setting.

**Dhan's protocol:** a 12-byte little-endian header, then 20 levels of 16 bytes. Bids (41) and
asks (51) come in separate 332-byte packets; subscribe is 23, unsubscribe 24; 50 instruments a
connection.

**Open:**
- whether the feed is truly tick by tick (row 57);
- whether the order socket counts toward the five (row 58);
- stage 2's wait (row 59);
- the watchlist's values (row 60);
- the exit's depth rule (row 52).

## 6aa. Twenty-level depth and two-stage evaluation, built, 2026-09-29

Built from
[completed/depth/twenty-level-depth-and-core-split-plan.md](../depth/twenty-level-depth-and-core-split-plan.md)
in two commits. The core split (decision 5) is not built, and is handed to the next agent.

**`43696c2`: the feed, the book, and the open boxes.**
- **The decoder** (`dhan/depth_packets.rs`), from Dhan's documentation and Dhan's Python client:
  - a 12-byte little-endian header (length, code, segment, security id, sequence);
  - 20 levels of 16 bytes, bids (41) and asks (51) in separate 332-byte packets, 50 for a
    disconnect;
  - a book out of price order is dropped and counted; an empty level reads unavailable, never
    zero.
- **At most 3 connections** (`dhan/depth_slots.rs`, `dhan/depth_ws.rs`), filled 50 at a time.
  - A contract stays on its connection when the wanted list reorders.
  - Any 805, on a depth socket or on the main feed, gives up one depth connection for the session
    (`EngineState::depth_shed`), because Dhan drops the first socket and the first is the main
    feed.
  - Reconnects back off 2, 5, 15, then 30 s.
- **The 20-level book** is kept per contract apart from the 5-level book (`market_data/deep.rs`,
  `state/deep.rs`) and carried into the snapshot for watched contracts only.
  - It is live only when both sides arrived in the current feed generation.
  - A test proves a 20-level packet never writes the main feed's book.
- **Open boxes' legs** always go on the feed. A mark, and its exit signal, is walked on 20 levels
  when all four legs have a live book, and each mark says which book it used. The guard: 4,000
  units that five levels of 500 cannot close are priced on twenty.
- **Master Control** gains the "20-level depth" panel.

**`a9ce7c5`: two-stage evaluation and the near watchlist.**
- **Stage 2** (`watcher/deep_stage.rs`) reprices a stage-1 pass on its four 20-level books, with
  the same pad, charges and gate.
  - A box with no live book waits ("awaiting depth"); one priced under the gate is held ("short at
    20 levels").
  - Every ask ₹50 dearer on the depth feed holds the box back without a quote spent.
- **Near** is the expected net's share of the gate, from `near_percent`, lingering
  `near_linger_ms`, set together or not at all.
  - Near rows reach the opportunity table with their share.
  - The watchlist (`watcher/watchlist.rs`) orders qualifying boxes, then near ones by share,
    capped at 37 boxes (what three connections carry), and feeds the depth pool.

**Departures from the plan:**
- **Stage 2 sits behind a profile switch,** `twenty_level_confirmation`, off for saved profiles.
  Waiting unconditionally would stop every entry if Dhan's depth feed does not carry options,
  which is unverified (row 57). The operator turns it on after a live run.
- **The proposal keeps its 5-level walk.** Stage 2 lets it through or holds it back; Dhan's quote
  re-prices every order as before.

**Verified:**
- 1029 Rust tests (from 990), 241 console (from 232) and 6 sidecar pass; the end-to-end check
  passes 21 of 21, fmt and clippy are clean.
- Guards watched failing: the 20-level mark, the price-order check, the stage-2 wait, and the
  near list.
- The evaluator's purity guard caught the word `awaiting` in its source; the counter was renamed
  to `waiting` rather than the guard weakened.
- `evaluator.rs` ended at 398 lines, after moving stage 2 and `Detection::of` out.

**Not exercised:** a real depth socket. Credential-free runs open none. The first live session
must check:
- that options stream at all;
- updates a second per contract against the main feed (row 57);
- whether the order socket counts toward Dhan's five (row 58).

## 6ab. Depth sockets, two metrics, trusting the 20-level book, and priority instead of pinning, decided, 2026-09-29

Documented before building, on the operator's instruction:
[next/twenty-level-sockets-metrics-and-trust-plan.md](../../plans/next/twenty-level-sockets-metrics-and-trust-plan.md)
and §6 of [completed/depth/twenty-level-depth-and-core-split-plan.md](../depth/twenty-level-depth-and-core-split-plan.md).
Plan §0a rows 57, 58 and 61–66. Nothing in this section is built; the core split is being built on
the amended decision.

**The operator decided:**
- **Blue/green depth sockets are dropped** (row 62). The operator proposed two sockets serving
  the 20-level data while two more are prepared with the next list and swapped in. A subscription
  change on an open socket already leaves the other contracts streaming, so there is no gap to
  remove. Meanwhile a new socket adds a handshake, four depth sockets and the main feed leave no
  spare before Dhan drops the main feed, and capacity halves.
- **Instead:**
  - warm sockets that open with the main feed and stay open when empty;
  - contracts that stay on their socket (built);
  - failover that moves open boxes' legs off a dropped socket at once;
  - linger against flapping (built).
- **Two metrics, shown on Trade Controls** (row 64):
  - is the 20-level feed real time, against the main feed;
  - does the 20-level book agree with Dhan's quote at every quote call.

  Each appears beside the setting it informs, in the "20-level depth" group, and in full on the
  engine report's Feed card and in Live evaluation respectively.
- **Trusting the 20-level book in three steps** (row 65):
  1. turn on confirmation after a live session;
  2. let the 20-level evaluation decide alone for a listed box with four live books, the quote
     still gating (decided);
  3. skip the quote, which is the operator's call on the metrics, not built until asked.

  Exits and unwinds keep their quote.
- **Priority, not pinning** (row 61):
  - two runtimes, unpinned, the background at nice +10 and trading at 0;
  - no `SYS_NICE`, no real-time scheduling;
  - container weights stay the operator's deploy setting.

  The core split was amended the same day, before its build was committed.

**Proposed by the build, to confirm:**
- **Count the order-update socket** toward the ceiling while it is open, until row 58 is
  answered: two depth sockets during live trading, three otherwise (row 63).
- **A `--depth-probe` diagnostic,** run by the operator with the engine stopped, answers rows 58
  and 66 (row 66).

**Found while documenting:**
- **The order-update socket** (`dhan/order_stream.rs`) is open during live trading and while a
  live order is in flight. If it counts toward Dhan's five, live trading with three depth sockets
  holds five and has no spare. That is row 63.
- **Dhan's Full Market Depth page labels the header's sequence "Message Sequence (to be
  ignored)".** Metric 1 therefore compares the two feeds' touches rather than counting sequence
  gaps.
- **On `algo_engine` at 11:00 IST,** running `0.1.1-dev.329` in market hours:
  - 4 cores, cgroup v2, all four containers at CPU weight 100;
  - the engine used about 55% of one core; Postgres, the login browser and Caddy were near zero;
  - the load average was about 1.

  Priority is insurance for spikes, not a fix for anything measured.

**Open:** rows 57, 58, 60 and 63–66.

## 6ac. The core split, built, 2026-09-29

Built from §6 of the depth plan, decision 5 on the operator's amended decision 11, in `9d2b206`.
The plan is now built end to end and moved to
[completed/depth/twenty-level-depth-and-core-split-plan.md](../depth/twenty-level-depth-and-core-split-plan.md).

**Two runtimes, not one.** `#[tokio::main]` is gone. `fn main` builds two multi-thread runtimes of
two workers each, `trading` and `background`, names their threads `trading-N` and `background-N`
so `top -H` tells them apart, and drives the program with `background.block_on`. `block_on` runs
the future on the calling thread, so `main` itself is neither runtime's worker — a guard says so,
because it is the sort of thing a reader assumes the other way.

**What runs where.** `server::run` takes the trading `Handle` and spawns `engine::run` on it, so
every nested `tokio::spawn` beneath it inherits: the main feed, the depth pool, the market state
and snapshots, the watcher, the pre-trade stage, the executioner, the order stream, and the
pacer's scheduler, which `paced()` now spawns on a handle it is given rather than on whatever
runtime called it. HTTP and SSE, `engine::schedule`, the collector and Telegram stay on
background. The handle travels `server::run` → `engine::run` → `cycle` → `ws_dhan_connection` →
`Launch`, both at exactly clippy's seven arguments.

**What had to be moved by hand.** `watcher/launch.rs` runs inside the feed loop, so its spawns
would have landed on trading. Margin Sense's rotation, the fund read and the ledger's blocking
read of yesterday's journals take the background handle from `Launch` explicitly.

**Priority, not pinning.** The background runtime's `on_thread_start` lowers its thread by 10;
trading's leaves it alone. Lowering needs no capability and the hook covers a runtime's blocking
threads too. `rustix`'s `setpriority_process(None, …)` is `setpriority(PRIO_PROCESS, 0, …)`, which
on Linux is the calling thread; no `unsafe` was added. No thread is raised, and there is no
real-time scheduling.

- **Departure, and the reason:** the target is **relative** to the nice the process started at —
  trading at that value, background 10 above it. The plan's 0 and 10 are what a container gives,
  and this is the same thing there. It matters because raising a thread back to 0 from a process
  started niced would need `SYS_NICE`: with an absolute 0 the gap would silently collapse. On this
  workstation the agent's shell starts the engine at nice 5, and the threads read 5 and 15 — the
  same 10 points, and the same ratio, since the kernel's weights are 1024 at nice 0 and 110 at
  nice 10, 335 and 36 at 5 and 15.
- **The startup line is read back from the threads,** by running a task on each and asking for its
  own nice value, never assumed. A value that did not take is named rather than hidden: "background
  at nice 0, not the 10 asked for". As printed here:

  ```
  Two runtimes of 2 workers on 22 cores, unpinned: trading at nice 5, background at nice 15
  ```

**Verified:** 1035 Rust tests (from 1029), 241 console and 6 sidecar pass; the end-to-end check
passes 21 of 21; fmt and clippy are clean. `cargo run --release -- --box-scan` gives p50 4204µs,
p95 4488µs, p99 4749µs against p50 4201µs, p95 5020µs, p99 5589µs on `a914eb0` — unchanged at the
median on a 22-core workstation, which is not the two-core target and settles nothing. The guard
was watched failing with the priority step removed: `left: Some(0), right: Some(10)`.

Live, against an engine in a temporary home, `/proc/<pid>/task/*/stat` read:

```
trading-0 nice=5   trading-1 nice=5
background-0 nice=15   background-1 nice=15
activity-journa nice=5   blackbox_trage nice=5
```

**Not exercised:** contention. Nothing here was measured under load, on four cores, or in market
hours; §6ab's reading was 55% of one core with a load average of 1, so priority is insurance for
spikes rather than a fix for anything seen. The plan's evidence to collect — frame gaps and scan
time before and after — still wants a real session. The activity journal's own thread is not a
tokio worker and keeps the process's nice.

## 6ad. The operator's answers: the socket budget, the exit's depth rule, the day's close, Dhan's charges, 2026-09-29

The operator answered the open questions of §6ab and the hedge-first plan after the core split
landed. Recorded in
[next/twenty-level-sockets-metrics-and-trust-plan.md](../../plans/next/twenty-level-sockets-metrics-and-trust-plan.md),
[next/hedge-first-entries-exits-and-open-box-tracking-plan.md](../../plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md)
and plan §0a. Nothing here is built.

**The operator decided:**
- **The socket budget is Dhan's five, all counted** (row 63):
  - one main feed, three depth sockets and one order-update socket;
  - three depth sockets are enough, because opportunities are scarce in the ATM ±1 band, and the
    band is not widening to ±2.
- **The depth probe is approved** (row 66). The operator runs it with the engine stopped.
- **The near values:** `near_percent` 80 and `near_linger_ms` 3,000 (row 60).
- **The exit's depth rule is approved, with `exit_depth_cover` at 2** (row 52). With 100 contracts
  held, a merit exit waits until every closing leg's book holds 200 within the levels walked, and
  each limit sits at the level 200 reaches. Forced exits never wait.
- **The combined build order** is the sockets plan's §8:
  1. the socket budget and the probe;
  2. the hedge-first safety items;
  3. hedge-first entries with the fail-safe;
  4. warm sockets, failover and the two metrics;
  5. exits;
  6. Margin Sense;
  7. the 20-level evaluation deciding;
  8. housekeeping.
- **L1:** trusting the 20-level book further is decided on the metrics from a small live test,
  which the operator runs and turns live trading on for (row 65).
- **The day's close** (rows 33, 67, 68; [next/session-close-and-charges-reconciliation-plan.md](../../plans/next/session-close-and-charges-reconciliation-plan.md)). Dhan squares off intraday derivatives from 15:25.
  The operator first chose a 15:00 close, then, the same hour, replaced it:
  - no new entries after 15:10: a new profile setting for the entry stop;
  - every box closed by 15:20: the profile's close-by starts the drain at 15:20;
  - NSE's 15:40 close needs no change, because trading ends by 15:20. The engine's own stop stays
    at 15:30;
  - `DHAN_INTRADAY_SQUARE_OFF_MINUTE` becomes 15:25, so an intraday close-by of 15:20 validates.
- **Dhan's charges** (rows 1, 69): use Dhan's official rates if its API provides them.
  - It does not: DhanHQ has no rate table.
  - Its Trade History returns what Dhan charged on each trade, head by head.
  - So pricing stays on the card, and the card is reconciled against those charges after each
    live box and after 15:30, on the "Statutory charges" panel.
  - The engine never rewrites the operator's card.

**The build added, to hold the budget without a spare:**
- The engine never opens a sixth socket.
- A socket lost without a clean close counts for 40 s, Dhan's ping timeout. A depth socket waits
  it out while its open legs move to the other depth sockets. The main feed or the order-update
  socket closes a depth socket first rather than wait.
- If the probe shows that the order-update socket does not count, the wait falls away.

**Found from Dhan and NSE (S1–S3):**
- **Charges (row 1):**
  - Dhan's pricing page confirms ₹20 per executed F&O order, SEBI's 0.0001%, and GST on
    brokerage, transaction charges, SEBI's fee and IPFT, as the card has them. Brokerage is also
    charged on options that expire, are exercised or are assigned.
  - The option-specific rows sit behind a tab that is not in the page's source, so STT, the NSE
    transaction charge, stamp duty and IPFT stay the published rates until a contract note.
- **Lot size (row 2):** Dhan's instrument list has `LOT_SIZE` and no multiplier column, so
  multiplier 1 is right.
- **Square-off (row 33):** Dhan's support page gives 15:25 for index and stock derivatives
  intraday, and 15:10 for equity cash, since NSE's closing auction session began.
  `DHAN_INTRADAY_SQUARE_OFF_MINUTE` stays 15:18, which is stricter.
- **The market closes at 15:40** (row 67). NSE extended equity derivatives trading to 15:40 from
  2026-08-03, with the cash market's closing auction. The engine still ends its session at 15:30,
  which needs no change now that trading ends by 15:20.

**Questions raised and answered the same day:** row 67 (the session end: no change), row 68 (an
entry stop before the close-by: 15:10), row 69 (Dhan's charges: reconcile).

**For the operator to set in the profile:**
- once a build with the near settings is deployed: `near_percent` 80 and `near_linger_ms` 3,000;
- once the entry stop is built: entry stop 15:10 and close-by 15:20. Until then, the close-by at
  15:10 is earlier than decided and never later;
- once built: `exit_depth_cover` 2.

The server runs `0.1.1-dev.329`, which has none of the near or exit settings.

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
   not later. Over 400 as of `a33808d`, at the post-2026-09-26 paths: `dhan/dhan_oauth/mod.rs`
   479, `dhan/instruments/master.rs` 419, **`server/state/execution.rs` 412** (next extraction
   due), `box_arbitrage/strategy/report.rs` 401. Four earlier entries are gone because the file
   was split: `market_data/state.rs` into `state/{mod,build,capture}.rs`,
   `server/state/views.rs` into `views.rs` and `watcher_views.rs` (`a33808d`),
   `strategy/box_math.rs` into `box_math.rs` and `exit_math.rs` (`aea73ef`), and
   `watcher/evaluator.rs` is 294. `ui/src/types/api.ts` was split in `b0852e4` and is 361.
   **`ui/src/styles/console.css` is 961**, past the 800 maximum; `6b54e5c` moved the top bar
   out and new rules go in their own file (`shell.css`, `trade.css`) rather than growing it.
   Re-count rather than quoting this. Test files have been allowed past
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

The sweep in `README.md` governs and is longer than the block above: it also runs
`node --test tests/sidecar/*.test.mjs` and the end-to-end check.

And the three credential-free diagnostics, because they exercise paths no test reaches in the
same order: `cargo run -- --box-math`, `cargo run -- --paper-box`,
`cargo run --release -- --box-scan`. `--order-wire` was removed on 2026-09-25 (§6h) and is no
longer part of this list. `cargo run -- --order-reads` and `--order-stream` need a cached
session, so they are the operator's to run, not part of the standing sweep.

**At a console boundary, also run the end-to-end check** — it needs both builds first:

```sh
cargo build && (cd ui && npm run build && npm run e2e)
```

It boots its own engine in a temp directory on a random port and cleans up after itself. Pass
a directory as its argument to keep full-page screenshots of each step.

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

- **The Azure box's automated logins of 2026-09-26 failed because the TOTP was locked out, not
  because of the box.** The cause, found the same day, was the old sidecar typing the PIN into
  the TOTP boxes (§6m). Still open: whether a fresh box, a new IP or a new device makes Dhan ask
  for an SMS OTP. The sidecar now stops at stage `otp` and says so if it does.

- **Telegram control has not met the real Bot API.** The poller, the backlog skip, the 409
  report and the reply path were built from the Bot API reference and tested only through their
  pure halves. The first live check:
  - `/status` from the operator;
  - a message from another member of the group, which must be ignored and journalled;
  - `/master` with a code, then `/live on` with a code in paper hours, then `/live off`.

Nothing below has been closed. Do not treat any of it as settled.

- **Tariffs are the published rates, not contract-note verified.** Corrected 2026-09-23:
  STT on an option sale is **0.15%** from 2026-04-01 under the Finance Act 2026, on premium
  turnover, paid by the seller. The card carried 0.10% — the rate that applied from
  2024-10-01 to 2026-03-31 — under a version string that already read `2026-04-01`. The
  walkthrough's realised result moved **1723.01 to 1676.01 on identical fills**; both golden
  totals in the tests moved with it. Published rates are a stronger source than the guesses
  they replace and still not a priced fill. `--box-math` prints the card head by head for
  comparison against a real contract note, and the console labels it unreconciled.
- **Tick size is settled, and the answer is counter-intuitive — do not "fix" it.**
  `TICK_SIZE` in the detailed master Dhan ships is **paise**: NSE option rows carry `5.0000`
  and `1.0000`, while `STRIKE_PRICE` in the same row is rupees (`18950.00000`). One file,
  two money columns, two units. NSE's contract specification and Dhan's own documentation
  both describe the tick in rupees (`0.05`), so a reader working from the documents will
  conclude the parser is wrong. It is not. Converting it to rupees would make every tick
  ₹5.00, `MAX_TICK_UNITS` would pass it, and every limit price would silently round to the
  nearest five rupees. The opposite mistake fails loudly, below `MIN_TICK_UNITS`. See §2 of
  the margin document for the measurement.
- **Contract multiplier is not carried.** `Q = lot_size × lot_multiplier`. A multiplier
  other than 1 would be silently wrong. Confirm whether Dhan states one separately.
- **The §3 assumption table is unresolved.** Every row is still "Proposed".
- **No broker round trip has been timed.** The instrumentation now exists and is exercised by
  paper, so the first live order will be measured; the numbers on the wire today are our own
  fsync overhead, not Dhan's latency, and must not be read as the latter.
- **The margin Phase 0 questions** in §9 of
  [margin-sense-rotation-and-admission.md](../margin/margin-sense-rotation-and-admission.md).
  **Mostly settled; two stay open:**
  - The request keys are settled (`0a8588f`). The response is string-typed, and the reader
    accepts either form (`21e9339`).
  - Linearity in width was ruled out by the operator on 2026-09-25: every width is measured.
  - **Open:** whether the margin calculator is truly a Non-trading call (plan §0a row 22), and
    whether `total_margin` includes premium (row 4). Both need a live call.
- ~~**The funds endpoint is not built.**~~ **Built 2026-09-25 in `28210cd`:** `/fundlimit`
  rebases the live figure after every terminal box, reading `availabelBalance` or
  `availableBalance`. (Noted 2026-09-28, when this entry was found still open.)
- ~~**The multi-margin request writer is wrong.**~~ **Fixed 2026-09-24 in `0a8588f`:** it sends
  `includePosition`, `includeOrder` and `scripList`, with no `orderType`. (Noted 2026-09-28.)
- ~~**Margin rotation, the pad, and the published table are not built.**~~ **Built 2026-09-24**
  (`51fd6e3` onwards): Margin Sense's rotating per-box table, the pad and admission. The open
  questions about them are plan §0a rows 42, 43, 47 and 48, and
  `docs/plans/next/margin-checks-and-selector-interval-plan.md`. (Noted 2026-09-28.)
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
- ~~**`docs/PROGRESS.md` and the architecture docs were not updated** across Phases 1 to 6.~~
  Closed 2026-09-24 by removing them, after carrying what was still true; see §1.
- **No live body of any kind has been captured yet.** Every parsing rule in
  `src/dhan/orders/` is handwritten from the documentation and from what
  `/margincalculator/multi` taught us. `--order-reads` exists to be diffed against a real
  account (`--order-wire`, which printed the four `POST /orders` bodies, was removed on
  2026-09-25); until then §8 of the order document is the list of open questions, and §5e is why
  two of them block money rather than plumbing.
- ~~**`OrderType::Market` still reaches the wire.**~~ ~~**Nothing yet chooses it.**~~ Both
  closed in `7e8a005`. A drain exit goes to market, the choice is derived from `ExitReason` in
  one place, and `ExitIntent` records it. **One thing stays open:** `place` sends the
  journaled limit as `price` on a `MARKET` order because the schema requires the field, and
  whether Dhan wants it zero is §3 of the order document's open question. One live drain
  settles it.
- ~~**Static-IP prerequisites are unverified.**~~ Removed on the operator's instruction. See
  §5e; do not reinstate without being asked.
- ~~**The console has never rendered a populated trade page in a browser.**~~ Closed
  2026-09-24 by `npm run e2e`, which saves a profile into a temp home and renders it at 1600px
  and 375px. What remains unwatched is a populated *live evaluation* — with no feed the
  Watcher never reports — and a feed reconnect under a loaded page. §6a.
- **Live trading may run at Dhan's websocket limit with no spare** (found 2026-09-29, rows 58 and
  63). During live trading the engine holds the main feed, the order-update socket and up to three
  20-level depth sockets. If the order-update socket counts toward Dhan's five, that is five, and
  a reconnect that overlaps a socket Dhan still holds makes six, which drops the **main feed**
  with 805. The operator kept this budget on 2026-09-29 (§6ad). The rule that holds it is planned,
  not built: a socket lost uncleanly counts for 40 s, and the main feed never waits. Until it is
  built, the 805 rule is the only backstop. The depth probe answers whether the order socket counts
  (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §3.3, §7).
- **The charge card has never been reconciled** (rows 1, 69). Dhan's API has no rate table;
  Trade History reports what Dhan charged on each trade, and the planned reconciliation compares
  the card with it. Until the first live trades, every net is priced on published rates.
- **A drain has never been exercised with a box open in a real session.** Everything in §5d is
  tested against fixtures. The 15:20 edge, the three alerts and the kill drain have never run
  against a live clock with exposure on the book.

- **Four things the pacing build of 2026-09-28 left open** (plan §0a rows 41 to 44, §6u):
  - **The Order category is not paused on a 429.** `DH-904` stays a retry-class ending
    (`execution/retry.rs`), because pausing mid-entry would leave legs unsent. Nothing has yet
    seen a 429 on an order.
  - **Margin Sense's one-lot estimate ran 20% to 88% under the exact figure** measured with
    positions and orders, on expiry eve. Part D holds the box back, which is right, but why the
    two differ that far is unanswered and the table is not corrected.
  - **The selector's minimum interval is not derived from Margin Sense's coverage time.** The
    operator's next item. Today `selector.refresh_ms` is validated between 10 ms and 60 s only,
    and the rotation measures one box at a time at background priority.
  - **Broker updates still pass through the pre-trade stage and the 32-slot line.** Part C caps
    their wait for a quote permit at 2 s; routing them around the stage is a separate decision.
    Nothing has been dropped. **Since `d1aec1b` the margin permit is bounded too**, so the worst
    an update batched with an entry can wait is 9 s — quote permit 2, quote 2, margin permit 2,
    margin call 3 — rather than a 5 s pause on top.

- ~~**An entry whose exact margin could not be measured entered on Margin Sense's estimate.**~~
  Closed 2026-09-28 in `7886cf8` (row 49): it is refused and held instead, in paper and live, until
  the pause ends after a 429 or no permit and for 60 s after any other failure. What stays open is
  **why** the estimate ran 20% to 88% under the exact figure (row 42), and whether the exact figure
  should ever correct the table.

- ~~**Two order-desk tests failed once and have not failed since.**~~ Closed 2026-09-28 in
  `6d44bc9`: it was the tests, not the desk.
  `a_placement_that_never_reaches_the_broker_is_unknown_not_refused` freed its port and expected it
  dead, and the parallel cancel test's `mock_dhan` could be handed it. The port is now held open by
  a task that accepts and drops each connection. Reproduced deterministically first, then 200 clean
  runs of `cargo test --offline dhan::orders`. Plan §0a row 45, §6x.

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
  a weak grep can look like it worked. It will also throw away in-progress edits to a *tracked*
  file without asking, which is how one part's work was lost and redone.
- **A multi-line search-and-replace stops matching after `cargo fmt`.** fmt rewraps arguments
  and chains, so text copied from before the format run no longer exists verbatim and a script
  that replaces on failure-is-silent semantics does nothing. Assert the replacement happened —
  count occurrences before and after — rather than trusting an exit code.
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
- **A controlled React input bound to a parsed value cannot be typed into.** If the field
  rejects unparseable text, clearing it re-renders the old value and the next keystroke lands
  inside it. This is not a test artefact; it is what an operator would hit. `TypedInput` in
  `ui/src/components/Field.tsx` is the fix and its effect must not gain a `text` dependency.
- **A zustand selector that builds a value renders forever.** `(s) => s.x?.y ?? []` allocates
  a fresh array per call; the default reference comparison reads every render as a change.
  Select the field and default outside the selector. The symptom is React's "Maximum update
  depth exceeded", which points at the store rather than at the selector.
- **`git rm` is not implied by deleting a file in a script.** Retiring
  `ui/src/panels/Tariffs.tsx` needed `git add -A` to stage the deletion; a plain `git add` of
  the new path leaves the old file tracked.
- **A browser ignores an `@import` that follows any rule.** `styles.css` carried the
  link-status rules above its imports, so an appended `@import "./styles/trade.css"` depended
  on the bundler forgiving it. `styles.css` is imports only; put rules in a file under
  `styles/`.
- **A view field with no reader can be wrong for months.** `ExecutionView.open` was filled at
  recovery and never again, and nothing noticed until a panel read it. When you add the first
  reader of a published field, check who writes it after boot, not only at boot.
- **Re-projecting only today loses an outage.** The first Collector projected today on every
  run and the previous day once at boot; a boot-time outage meant that day never reached the
  database. Any projection that runs on a schedule needs a durable record of how far each unit
  of work got, not an assumption that only the newest unit can be behind.
- **A day-keyed file is not a day-keyed history.** Journals are per day and recovery replayed
  one file, so the reset silently ended every open box's life. If you add another per-day store,
  ask what happens to the rows still in flight at midnight.
- **Playwright is not a declared dependency.** `ui/scripts/shot.mjs` and `e2e.mjs` import a
  local install that `npm ls` reports as extraneous; `npm ci` would remove it. That was chosen
  over a lockfile change for scripts the operator runs by hand — reinstall it if it vanishes.
- **Raw control characters inside a JSON string are not valid JSON.** A fixture built with
  `format!` and a literal `\n` inside quotes tests the not-JSON branch, not the branch you
  meant. Build such bodies with `serde_json::json!` so they are escaped.

Carried on 2026-09-24 from the retired `ARCHITECTURE_BUILT.md` §3.7 and §15 and
`SESSION_HANDOFF.md` §9, because nothing in the code or the tests holds them:

- **Dhan returns errors with HTTP 200.** `{"errorCode":"CONSENT_LIMIT_EXCEED",…}` arrives as a
  success status, so a decoder must look for the `{errorType, errorCode, errorMessage}`
  envelope before trusting the status, and must never interpolate the raw body, which can
  carry a token.
- **A Rust file at the top level of `tests/` is its own integration-test crate.** Cargo
  discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper.
- **`pkill -f` kills your own shell** when the pattern also appears in its command line. Use
  `[p]attern`, and measure a process by the pid from `$!`, not by a pattern.
- **`env -u DHAN_API_KEY` does not unset the variable for the engine.** It clears it from the
  inherited environment, which is exactly what lets dotenv fill it from `.env`.
- **Cloudflare Access's Same Site setting must be Lax, never Strict.** Strict locked the
  operator out: the return hop from the team domain is cross-site, so the browser withholds
  `CF_Authorization`. After any cookie change, clear cookies for the console domain and the
  team domain before retesting.
- **Cloudflare's Browser Cache TTL overrides the origin's `Cache-Control`.** At four hours a
  stale `style.css` looked exactly like a broken build. It must stay on Respect Existing
  Headers.
- **The Cloudflare dashboard makes programmatic clicks silent no-ops.** Use the API; where a
  click is unavoidable, dispatch `.click()` in page context.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan or in these documents you found wrong. The
plan has been corrected several times from implementation findings and that is the expected
direction of travel. State what you verified and what you could not. **Do not declare a gate
closed — the operator does that.**

Two habits the operator has asked for by name: when you fix a bug, ask whether it is an
instance or a class and sweep for the shape; and when you add a guard, reinstate the bug to
prove it bites before reporting it as covered.
