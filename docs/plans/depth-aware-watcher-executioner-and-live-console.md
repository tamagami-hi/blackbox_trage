# The plan: open questions, the maths, and switch authority

**Restructured on 2026-09-29.** The master plan of 2026-09-22 designed the engine; most of it is
built, and what was decided along the way is locked in [decisions.md](decisions.md). This living
copy keeps only what still governs:
- **§0a:** the questions still open for the operator, with the conservative behaviour taken
  meanwhile;
- **§7:** the exact mathematical contract;
- **§12a** and **§12d:** switch authority, and the trade controls page as built;
- **§18:** the phase gates, which only the operator closes.

Everything else is in [the archived plan](../completed/history/master-plan-to-2026-09-29.md), word
for word, with its section and row numbers unchanged: the original design (§1–§6, §8–§11,
§13–§20), the switch analysis (§12b, §12c), and every answered §0a row. A reference to "plan §9" or
"row 27" resolves there. Where §7 below cites a section not in this file, it means the archive's.
The handoff wins where the two disagree, and [decisions.md](decisions.md) says what is decided.

## 0a. Open questions: the engine's

**Split by group on 2026-10-08 (ALG-6):** this list holds the engine's and the project's own; the
Dhan library's are in [docs/dhan/questions.md](../dhan/questions.md), box arbitrage's in
[docs/algos/box_arbitrage/questions.md](../algos/box_arbitrage/questions.md) and IV blast's in
[docs/algos/iv_blast/questions.md](../algos/iv_blast/questions.md). Row numbers are unchanged, in one
sequence, and never reused (the last used is 128, 2026-10-27; the next is 129). **Answered on 2026-10-08:** row 108 (what a
switch does, ALG-7), row 109 (kill and live trading, ALG-8), row 116 (machine learning, ALG-11),
row 118 (splitting the authorities, ALG-6), row 119 (several algorithms on at once, a live switch
each, ALG-12), row 120 (the lock window, ALG-13) and row 121 (an algorithm holding a box, ALG-14).
**Answered on 2026-10-27:** row 91 (CON-7: cut).

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.

**How rows are kept:** a new question takes the next number. When the operator answers, the
decision goes into the group's decisions file ([the engine's](decisions.md)), citing the row's
number, and the row leaves this list. Rows answered before 2026-09-29 are in the archive; later
ones live on in their decision and in `git log`. Rows 70 to 74 were answered on 2026-09-29, rows 93
to 95 on 2026-09-30 and row 65's step 3 on 2026-10-01 (PRE-6 to PRE-9, EXT-7); row 72 was not used.

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 23 | Are Telegram's limits 4,096 characters a message and 20 messages a minute to a group? The operator remembered "around 4,050". **Characters answered 2026-09-30:** 4,094 of visible text (REC-7). | 20 a minute, one a second; a burst is merged, long text split. [Telegram notices §5](../completed/telegram/telegram-notices.md) lists the live checks. |
| 97 | REC-8 counts the engine's own stdout and stderr lines as logs for PostgreSQL. Capturing them needs the process's output redirected through a pipe the engine reads; Docker's json-file log keeps them meanwhile. Build it, and how? (REC-8, handoff §6bu) | Not built: the tables, writers and prune came first, as the handover allowed. Docker's log (5 files of 10 MB) stays the only copy. |
| 98 | REC-8's per-box figures include "its marks while open". Marks are computed each pass and never journalled, so the collector cannot project them. Journal a mark per box at some interval, or keep the figures to what the journal holds? (handoff §6bu) | As built: `box_figures` holds the stage times, entry slippage, sources and margin estimate, all from the journal; no marks. |
| 99 | The charge check is stored one row per day with its heads (as JSON), not per order: the check compares heads over the day's orders, not order by order. Is per day enough? (handoff §6bu) | As built: one row per day, upserted when a later check of the same day differs. |
| 110 | **How Dhan's limits are split between algorithms:** each REST category (Order 10/s, Data 5/s, Quote 1/s, Non-trading 20/s, PACE-1, the helper account that shared quote and Non-trading retired on 2026-10-24, ACC-1), the Option Chain API's one unique request every 3 s, and the five websockets. | Box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it; nothing raises a limit; one main feed and one order-update socket serve every algorithm. Collection plan §5. |
| 111 | **Money on one account:** how the margin is divided between algorithms, and whether each keeps its own budget or the account margin (MRG-11, MRG-13) is shared. | Each algorithm has its own budget and risk limits in its own profile, set by the operator with no default (SAF-6, ALG-10), and admits nothing without them; **at most one algorithm trades live at a time** until this and row 110 are answered. |
| 112 | **May two algorithms hold the same contract?** Dhan nets positions per contract and product, so the broker's position no longer says whose it is. | **Today there is one algorithm** (`ALGORITHMS: [Algorithm; 1]`, `control/algorithms.rs`), so no contract is shared, and no order is tagged by algorithm: `check_correlation` (`dhan/orders/request.rs`) checks only the `correlationId`'s length and characters. **When a second algorithm comes** (collection step C): an entry on a contract another algorithm holds or has in flight is refused, and says why, and every order's `correlationId` starts with its algorithm's tag, so order updates reach their owner. |
| 113 | **The joined subscription:** when every switched-on algorithm's list (ALG-3) does not fit the one main feed (5,000 instruments, FEED-15, FEED-17), which list gives way? | Box arbitrage's list goes first, as today; the next algorithm subscribes only into the room left and reports what it left out. |
| 122 | **Telegram and an algorithm's mode:** `/live on <code>` arms Live Trading, the global permit, from the phone behind its own TOTP (telegram-control §3). With a mode per algorithm, that alone no longer makes any algorithm live: `live` must be selected on the console. Should a Telegram command select an algorithm's mode too (for example `/live box on <code>`)? | **No algorithm command in step A:** the phone arms only the permit, and an algorithm goes live only from the console. The safe direction; the phone's `/live off` and `/kill` still stop everything. |
| 125 | **The collection's build order.** The collection plan's §7 proposes these steps: B, the Dhan library's boundary, with its guard test, then its own crate; C, the engine's arbitration: the joined subscription and its routing, per-algorithm pacer shares, the order owner tag and the update fan-out; D, IV blast on paper; E, IV blast live. Step A is built (2026-10-22, handoff §6dg). Should B to E, or another order, be approved into decisions §20? ([collection plan](next/algorithm-collection-plan.md) §7) | Not in the build order. Nothing of B to E is built or started. The code holds one algorithm (`ALGORITHMS` in `control/algorithms.rs`), and the next build waits for the operator's order. |

## 7. Exact mathematical contract

**Moved on 2026-10-08 to [box arbitrage's maths.md](../algos/box_arbitrage/maths.md)** (ALG-6, ALG-10): it is that algorithm's arithmetic (roles, quantity and depth totals §7.1, the entry gate §7.2, the exit logic §7.3, local charges §7.4). The numbering is kept, so every "plan §7.x" citation reads there.

## 12. Switches

### 12a. Switch authority — the resolution order and who may override whom

Added 2026-09-23. This supersedes any earlier text that implies a switch is advisory, and
it is the specification for two new controls as well as a correction to three existing ones.

**The order. First match wins, evaluated top down.**

| | condition | result |
| --- | --- | --- |
| 1 | `Kill` engaged | halted. Nothing cycles, nothing dispatches, every switch below is irrelevant |
| 2 | outside `09:15–15:30` on a trading day | idle. The engine does not run and `EngineRun` cannot be set |
| 3 | `EngineRun` on | the engine runs |
| 4 | `EngineRun` off | idle |

`LiveTrading` appears nowhere in that table on purpose. It never decides whether the engine
runs, only whether the orders it places are real. It is subordinate to all four rows.

**`EngineRun` is the engine's run-state, not an override above it.**

This is the part most likely to be built wrong. `EngineRun` is not a manual flag consulted
alongside some separate notion of whether the engine is running — it *is* that notion. The
console reads engine state by reading this switch, and setting it is how the engine is
started or stopped. There is exactly one value.

**`EngineAutoStart` is edge-triggered, and it writes `EngineRun`.**

It fires twice a trading day and does nothing in between:

- at `MARKET_OPENS_AT` (09:15) on a trading day, it sets `EngineRun` on
- at `MARKET_CLOSES_AT` (15:30), it sets `EngineRun` off

That is the whole of its behaviour. It does not hold `EngineRun` at a value, does not
re-assert it, and does not watch it. The consequences are all intended:

- An operator who turns `EngineRun` off at 11:00 stays off for the rest of the day. Auto
  start already fired at 09:15 and will not fire again until tomorrow.
- An operator who turns `EngineRun` on at 11:00 with auto start off runs until 15:30.
- 15:30 turns `EngineRun` off whoever set it, so a manual start is a today-only decision
  and cannot latch into tomorrow. There is no expiry rule to write because the close does
  the work.

**`EngineRun` is locked outside market hours**, through the existing `locked()` and
`availability()` machinery, with a reason naming the session window. A switch that can be
set to a state it cannot act on is a switch that lies; refusing is better than accepting
and ignoring. Non-trading days lock it for the whole day.

**One value, two views.** `EngineRun` and `LiveTrading` both appear on the master control
page and on the trade control page. They are the same `Settings` field rendered twice,
posting to the same `/api/control/{switch}`, re-rendering from the same SSE state — not a
second boolean that means the same thing. Two booleans will disagree, and on the day they
do, neither page tells the truth.

§12b (the switches' audit of 2026-09-23) and §12c (the questions it raised, all answered) are in
the archive; the run state they settled is decided in [decisions.md](decisions.md) §14.

### 12d. The trade controls page, as built

`ui/src/pages/TradeControls.tsx`, with the controls in `panels/controls/` and one
draft in `stores/profile.ts`. The §12 table above is the contract; what follows is what
building it settled.

**The three states are held apart in the store, not in each panel.** A profile is a
*draft* on screen, a *saved* immutable revision, and an *active* revision the engine is
evaluating — routinely all different. Two rules fall out and are enforced in the store
rather than by convention: a dirty draft cannot be applied, because Apply names an exact
saved revision and would otherwise activate something the operator is not looking at; and
switching profiles is blocked while edits are unsaved rather than discarding them.

**Nothing subscribing to the stream may write the draft.** The snapshot arrives several
times a second. The profile is read once, when the active name first becomes known, and
never re-read. There is a test that pushes a fresh snapshot mid-edit and asserts the draft
survives it.

**A control that is not built says so instead of disappearing.** `multiple_per_underlying`,
`account_margin` and a `MARKET` entry are all rendered, disabled, carrying the reason.
Hiding them would make the console disagree with the profile schema, which still has to
refuse them.

**Two defects the tests found, both worth recording because neither is obvious:**

- *A controlled input bound to a parsed value cannot be typed into.* Every numeric field
  rejects what it cannot parse, so an empty box re-renders as the old number and the next
  keystroke lands inside it: clearing `0.15` and typing `0.2` yields `0.152`. Half the
  intermediate states of a decimal — `0.`, `0.0`, empty — are unparseable and all are on
  the way somewhere legitimate. `TypedInput` holds the typed text and commits the parsed
  value as it parses, resyncing only when the value changes from outside.
- *A zustand selector ending in `?? []` renders forever.* The fallback allocates a new
  array per call, reference equality reads it as a change, and the component re-renders
  without end. Select the field and default outside the selector.

**The right-hand column is live evaluation, not the pipeline flowchart.** §13 asks for
the engine flow beside the controls. The flowchart on the master page is a 1880-wide SVG
of the boot sequence, and squeezing it into half a column would say nothing about what a
setting does. What belongs beside a control is the admission it governs: both arms'
counts with the authorising one marked, the budget and what is committed against it, and
the proposals and exit signals of the last pass with the rate card each was priced
against. Change the entry gate, watch what qualifies.

Every number in that panel is the engine's, read from the snapshot, never computed from
the draft. The draft is what *would* apply; those are the admissions the *active*
revision is making. An operator comparing the two is the reason the page has both.

**Built 2026-09-24: the run switches, the execution book, and the E2E.** The page is now
two explicit columns — the Run switches and every profile group on the left, live evaluation
and the execution book on the right — and stacks at 900px with the controls first.
`EngineRun`, `EngineAutoStart` and `LiveTrading` render through the same `SwitchList` as the
master page, which is the §12a rule made structural rather than conventional.

`npm run e2e` boots the real binary in a temp home with no credentials and drives Save to
Apply in a browser, then kills and restarts the engine and requires the console to follow the
new stream without a reload while a typed draft survives. It also measures both viewports and
reduced motion, and that the engine flow draws its nine nodes. It found four defects no unit test could: execution lists frozen at recovery,
a top bar wider than a phone, an `@import` a browser would ignore, and live evaluation denying
an active revision because the Watcher had never reported. The handoff's §6a lists what the
run does not cover — chiefly a feed reconnect, which needs credentials.

## 18. Implementation phases and acceptance gates

| Phase | Deliverables | Acceptance before proceeding |
| --- | --- | --- |
| 0. Rebaseline/contracts — **PARTIAL (`5f1b416`)** | Read current code/docs, resolve assumption table, record API/tariff metadata evidence. Done: instrument metadata evidence recorded and the data-integrity faults found by the audit closed. Outstanding: the §3 assumption table is unresolved, tariff rates are unverified, and no broker round trip has been timed. | No hidden gross gate; units, exits, controls and lifecycle contract agreed; unchanged existing tests pass. |
| 1. Money/depth/math | Typed fixed-point helpers, depth side summaries, slow box oracle, net-only entry and exact exit predicates, versioned fees. | Golden/property tests pass; no API capability in evaluator dependencies. |
| 2. Snapshot/Selector | Coherent compact snapshots, dynamic windows/pair indices, generations, open-position subscription retention. | Concurrent feed update cannot change active snapshot; bounded memory; no age-only rejection. |
| 3. Watcher | 50 ms latest-snapshot evaluation, shared side costs, fixed lots, position monitoring, diagnostics. | Optimized output equals oracle; overrun skips backlog; release benchmark recorded. |
| 4. Profiles/Margin | Save/Reset/Apply revision semantics, local budget, asynchronous margin cache and eligibility. | No REST in Watcher; unknown margin blocks new admission; concurrent reservations consistent. |
| 5. Durable paper execution | Intent journal/replay, reducer, duplicate/quantity ownership, realistic paper fills, all outcome accounting. | Crash and partial-fill scenarios replay; paper cannot call live placement. |
| 6. Dhan adapter/recovery | Typed requests, rate scheduler, validated updates, unknown-order reconciliation, buy-first/validity policies, delta analysis. | Mocked full lifecycle including races passes; static-IP/product/tariff/API prerequisites verified. |
| 7. Runtime console — **handoff items built (2026-09-24); gate is the operator's** | Two-column controls + graph, all dependencies, honest readiness, exact economics labels, detail panels. Done: the trade controls page, every profile group editable, draft/saved/active held apart, Save/Reset/Apply, statutory charges, live evaluation, the run switches on both pages, the execution book with unwind, and `npm run e2e` (17 checks). Added on the operator's instruction: the live runtime flowchart with per-node detail (`fd72213`) and a Trade Telemetry page (`53ffed6`). | Save→Apply and reconnect E2E; no fabricated live values; reduced-motion/responsive checks. |
| 8. Collector/session integration — **built 2026-09-24; gate is the operator's** | PostgreSQL projections, Telegram outbox, kill/drain/session/reset ownership, recovery at boot. Done: `0002_execution` and an idempotent projection swept per day, a durable-cursor Telegram outbox, boxes carried across the reset instead of dropped (`782a43b`), and recovery plus a Collector sweep at boot. Verified against a real PostgreSQL through an outage. | Outages don't lose outcomes; no unfinished state deleted at feed close/reset. |
| 9. End-to-end qualification | Load/replay on deployment-class CPU, final maths review, failure matrix and docs. | All acceptance checks pass; performance evidence attached; live enablement remains a separate explicit action. |

Frontend shells can proceed alongside pure maths once contracts stabilize; live controls
remain unavailable until backend capability exists. Recovery and durable paper work
must precede any live execution. No implementation step authorizes an actual trade or
deployment merely because its code compiles.
