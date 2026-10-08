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
sequence, and never reused (the last used is 121). **Answered on 2026-10-08:** row 108 (what a
switch does, ALG-7), row 109 (kill and live trading, ALG-8), row 116 (machine learning, ALG-11) and
row 118 (splitting the authorities, ALG-6).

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
| 91 | `evaluation.sequence`, the number of the last snapshot captured, is published and read by nobody, and CON-7's 24 cuts did not name it: the plan's inventory counted eleven capture statistics and left it out. The watcher's `last_sequence`, which the engine report shows, says the same thing a pass later. Drop it with the other capture statistics? (step 4a) | As decided: only the 24 named fields go. It stays, written once a capture, and after CON-8 as one relaxed store on the telemetry path rather than through the console's lock. |
| 97 | REC-8 counts the engine's own stdout and stderr lines as logs for PostgreSQL. Capturing them needs the process's output redirected through a pipe the engine reads; Docker's json-file log keeps them meanwhile. Build it, and how? (REC-8, handoff §6bu) | Not built: the tables, writers and prune came first, as the handover allowed. Docker's log (5 files of 10 MB) stays the only copy. |
| 98 | REC-8's per-box figures include "its marks while open". Marks are computed each pass and never journalled, so the collector cannot project them. Journal a mark per box at some interval, or keep the figures to what the journal holds? (handoff §6bu) | As built: `box_figures` holds the stage times, entry slippage, sources and margin estimate, all from the journal; no marks. |
| 99 | The charge check is stored one row per day with its heads (as JSON), not per order: the check compares heads over the day's orders, not order by order. Is per day enough? (handoff §6bu) | As built: one row per day, upserted when a later check of the same day differs. |
| 110 | **How Dhan's limits are split between algorithms:** each REST category (Order 10/s, Data 5/s, Quote 1/s, Non-trading 20/s, PACE-1, with the helper account for quote and Non-trading, ACC-1), the Option Chain API's one unique request every 3 s, and the five websockets. | Box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it; nothing raises a limit; one main feed and one order-update socket serve every algorithm. Collection plan §5. |
| 111 | **Money on one account:** how the margin is divided between algorithms, and whether each keeps its own budget or the account margin (MRG-11, MRG-13) is shared. | Each algorithm has its own budget and risk limits in its own profile, set by the operator with no default (SAF-6, ALG-10), and admits nothing without them; **at most one algorithm trades live at a time** until this and row 110 are answered. |
| 112 | **May two algorithms hold the same contract?** Dhan nets positions per contract and product, so the broker's position no longer says whose it is. | No: an entry on a contract another algorithm holds or has in flight is refused, and says why. Every order's `correlationId` starts with its algorithm's tag, so order updates reach their owner. |
| 113 | **The joined subscription:** when every switched-on algorithm's list (ALG-3) does not fit the one main feed (5,000 instruments, FEED-15, FEED-17), which list gives way? | Box arbitrage's list goes first, as today; the next algorithm subscribes only into the room left and reports what it left out. |
| 119 | **May more than one algorithm be switched on at once?** The operator said "one algo per switch" and "switching between algo's" (ALG-7): that reads as one switch for each algorithm, but not whether two may be on together. | One switch per algorithm; more than one may be on, each with its own pages and its own paper or live path, and **at most one trades live at a time** (row 111). Box arbitrage starts on and every new algorithm off. |
| 120 | **The clock window that locks the algorithm switches** (ALG-7): "between the trading session or while market is open", and before the subscription universe is prepared. | Locked from the instrument download at 08:45 IST (`UNIVERSE_LABEL`) until the end-of-day reset at 15:45 IST (`RESET_LABEL`), on every day; free outside it. The switches are refused with that reason in the window, whatever the day. |
| 121 | **Switching off an algorithm that still holds exposure** (ALG-7): box arbitrage may carry a box overnight (`carry_overnight`), and the switches are free outside the locked window, so an operator could switch it off with a box open. Deactivated means "not used", which would leave the box unwatched. | **Refused with the reason:** an algorithm holding any exposure, paper or live, cannot be switched off; the switch says what it holds. |

## 7. Exact mathematical contract

This section is the implementation authority for the new engine's arithmetic.
It follows the reference entry/exit logic while generalizing touch pricing to depth
and obeying the user's expected-net-only entry instruction.

### 7.1 Roles, quantity, depth totals

Let K1 < K2, W = K2 − K1, direction d = +1 long or −1 short. All four contracts must
share underlying, expiry, and compatible lot/multiplier/settlement metadata.
Q = checked(lot multiplier × contract lot size) units for each leg.

| Role | Long entry | Short entry |
| --- | --- | --- |
| K1 call | Buy asks | Sell bids |
| K2 call | Sell bids | Buy asks |
| K2 put | Buy asks | Sell bids |
| K1 put | Sell bids | Buy asks |

Do not label roles permanently ITM/OTM; spot may move relative to either strike.
For a side with ordered prices p[l] and available quantities q[l], consume
`a[l] = min(q[l], Q − sum(previous a))` for l=1..5. Total T = sum(a[l] × p[l]).
Success requires sum(a)=Q; no extrapolation beyond L5. Skip explicitly unavailable
levels; malformed ordering/invalid prices must be handled explicitly, not trusted.
Buys use ascending asks, sells descending bids. Order count is not quantity.

**LANDED (`5f1b416`), at the decoder rather than here.** A Full packet whose present bids
stop descending or present asks stop ascending is refused before it reaches retained state
and counted as `depth_unordered`; absent levels carry the previous present price forward and
never read as a violation. The walk may therefore assume ordering, and a contract with a
corrupt book keeps its prior one and ages out of liveness rather than being priced wrongly.
Invalid prices were already `None` rather than a sentinel zero.

Compute and cache for each contract/Q: buy total, sell total, sufficiency, level
allocations, last consumed price, and quantity headroom inside proposed limits.
Calculate each side once per snapshot or keyed book-revision/Q combination.

Each leg may use a different number of levels. Limit price is not VWAP: buy maximum
and sell minimum are derived from the worst permitted consumed price, with valid
tick rounding. A policy may authorize extra chase ticks, but no hidden allowance.

### 7.2 Entry gate — expected net only

All monetary symbols below are total box amounts, not per-unit values:

```text
D = sum(entry BUY depth totals) − sum(entry SELL depth totals)
G = d × W × Q − D

N_detected = G − F_entry_est − F_exit_est
               − S_entry_extra − S_exit_extra − B

profitability_pass = N_detected >= EntryGate
```

G is gross edge; N_detected is expected net edge. **A large G never authorizes an
entry when N_detected is below EntryGate. Equality at the expected-net gate passes.**
Missing fees or incomplete prices produce unavailable economics, not zero costs.
Validity, margin, permissions, and duplicate controls are additional requirements.
Do not port the old independent ₹1,200 gross prefilter or legacy second net threshold.

That prohibition is not because the prefilter is sloppy. The reference defends it as a
safe lower bound, and its own comment is convincing: the real gate needs
`requiredNetProfit + charges + executionCost + buffer` of gross, which is strictly more
than the prefilter, so the prefilter cannot discard a box that would have qualified. The
argument holds only while `minGrossEdge <= requiredNetProfit`, and nothing enforces that.
Both default to ₹1,200, so it sits exactly on the boundary. Raise the prefilter above the
net gate and it begins discarding boxes that would have passed, leaving
`reject: "below_gross_prefilter"` as the only trace. A derived bound is safe; a configured
constant that happens to sit below the gate is safe only by convention, and conventions
are not checked at three in the afternoon. That is the distinction §8 draws between a
proven optimistic bound and an arbitrary threshold, and it is why this gate is dropped
rather than tuned.

F_entry_est prices proposed entry orders locally. For reference-compatible initial
F_exit_est, reverse transaction sides at the same proposed entry prices/quantities;
this is an estimate, not a claim about future exit prices. Retain its model/version.
Walking depth is already in D. S_entry_extra/S_exit_extra budget deterioration beyond
the priced observation. Never charge depth impact again as the same slippage.

Reference arithmetic fixture (not recommended settings): G=₹2,362.50, entry fees=₹176,
exit estimate=₹248, entry allowance=₹250, exit allowance=₹250, buffer=₹150:
N_detected=₹1,288.50; gate ₹1,200 passes. Change fees/budgets so net falls below
₹1,200 and it must fail despite unchanged positive gross edge.

After confirmed full entry:

```text
D_filled = sum(actual BUY entry totals) − sum(actual SELL entry totals)
G_entry = d × W × Q − D_filled
N_entry = G_entry − F_entry_incurred − F_exit_est_after_fill − S_exit_extra − B
```

Remove S_entry_extra because actual entry deterioration is already in D_filled.
Keep N_detected and N_entry separately; store G_entry separately as well. Executioner
performs the same net test during admission/repricing and calculates post-fill net.
If fills invalidate the policy, retain the actual exposure and enter explicit
recovery/unwind; never retroactively claim an executed order did not happen.

### 7.3 Exit logic — preserve exact reference conditions and priority

For a fully established equal-Q box, walk opposite sides at current depth:

```text
X = sum(closing SELL totals) − sum(closing BUY totals)
P_gross = X − D_filled
P_net = P_gross − F_entry_incurred − F_exit_current_est
P_realisable = P_net − S_exit_extra

R = d × W × Q − X                         (remaining gross edge)
C = G_entry − R = P_gross                 (captured gross edge)
capture_ratio = C / abs(G_entry)          (undefined if G_entry = 0)
T = max(convergence_floor, convergence_fraction × N_entry)
P_target = profit_capture_fraction × N_entry
floorNet = P_realisable by default; P_net only if explicit policy selects it
```

Use the stored fill-based N_entry for T and P_target; never substitute G_entry or
the latest changing hypothetical entry result. Snapshot the applicable current exit
policy revision for each evaluation. Entry economics remain immutable.

| Priority | Reason | Conditions |
| --- | --- | --- |
| 1 | EDGE_CONVERGED | P_net > 0 AND floorNet >= minimum_exit_net AND R <= T. |
| 2 | PROFIT_CAPTURE | P_net > 0 AND floorNet >= minimum_exit_net AND (floorNet >= P_target OR capture_ratio >= minimum_capture_fraction). |
| 3 | EXPIRY_SAFETY | No normal rule fires and configured expiry safety window is active. Profit may be negative. |
| Explicit command | MANUAL / KILL / scheduled mandatory close | Bypass normal profit rules; preserve quantity, identity, and executable-price/recovery checks. |

The capture alternatives are **OR**, not AND. A passing profit floor alone is not
an exit. Convergence alone with negative net is not a stop-loss rule. Do not clamp
capture ratio to [0,1]. Compare rational ratios via checked cross multiplication
without display rounding; this intentionally avoids the historical rounded-ratio
decision boundary and must have boundary tests.

Regression examples from the reference: G_entry=₹2,000, N_entry=₹1,200,
round-trip estimated charges=₹300, exit allowance=₹250, T=₹240, P_target=₹900,
minimum_exit_net=₹600, minimum_capture=75%.
R=₹800 => C=₹1,200, P_net=₹900, P_realisable=₹650: HOLD.
R=₹500 => C=₹1,500, P_net=₹1,200, P_realisable=₹950: PROFIT_CAPTURE.
R=₹200 => C=₹1,800, P_net=₹1,500, P_realisable=₹1,250: EDGE_CONVERGED.
Expiry fallback can act when the normal floor fails; an existing normal reason
retains priority. Manual/risk exit is not blocked merely for expected loss.

Actual completed exit P&L is actual closing cashflow − actual entry cashflow − all
incurred entry/exit fees. Do not deduct safety buffer or hypothetical slippage again.
Each partial exit tracks its exact remaining quantities and prior realised cashflow.
Closed legs contribute no future mark/fee estimate. Unequal residuals use a residual
position calculation and recovery policy, not the complete-box convergence formulas.
Unknown marks remain unknown, not zero P&L. Aggregate day results include aborts and
all unwind attempts; do not reproduce the historical omission from headline P&L.

W is the expiry payoff reference for compatible contracts, not guaranteed immediate
profit. The normal monitor closes against actual reverse-side depth. Financing,
holding period, settlement/exercise costs, and product constraints require explicit
policy if holding beyond the intraday window. Do not silently discount W or substitute
a different valuation model into the user's entry formula; model changes need approval.

### 7.4 Local charges

Implement a synchronous, versioned Dhan rate card using rational integer rates and
explicit rounding. Fee heads: brokerage, sell-side STT, exchange/IPFT, SEBI, buy-side
stamp duty, GST on the appropriate charge base. Pin the charge version on each decision.
Verify current rates and rounding with Dhan/NSE evidence before live enablement;
historical Dhan 0.1% versus Zerodha 0.15% STT defaults are not current tariff authority.

**Rates are operator-editable and live in the profile. Built 2026-09-23.**

The note above about "Dhan 0.1% versus Zerodha 0.15%" read as a dispute between two
brokers and was in fact a dispute between two dates. STT on an option sale was 0.0625%
to 2024-09-30, 0.10% to 2026-03-31, and **0.15% from 2026-04-01** under the Finance Act
2026, charged on premium turnover and payable by the seller. The card carried 0.10% while
its own version string read `2026-04-01` — correctly labelled, wrongly valued, which is
the hardest kind of error to see. The corrected rate moves the walkthrough's realised
result from ₹1,723.01 to ₹1,676.01 on identical fills: forty-seven rupees that were never
ours, on one box.

That is why these rates no longer live in the binary. They move by government circular,
not by anything this engine does, so they sit in the profile as `Tariffs` and change by
edit and Apply rather than by deploy. They are stored as **micro-percent** — percent x
1,000,000 — because every source prints a percentage and an operator transcribing a
circular should type what the page says.

**The version is now derived, not written.** A hand-written label was honest while the
rates were a constant and became a lie the moment they could be edited: it would have gone
on every trade regardless of what was charged. `RateCardVersion` is a fingerprint of the
values, so changing any rate changes the version, and no journal record can claim a card
it was not priced with. `RateCard::of` is the only constructor, so the two cannot drift.

**Phase 0's tariff row is not closed.** These are the *published* rates, which is a
stronger source than the guesses they replace and still not a priced fill. A contract note
is the only thing that catches a head nobody modelled, and the console says which of the
two it is holding rather than letting the reader assume.

Charge per actual order boundary. Multiple fills of one order do not each incur a
new flat brokerage; additional replacement/unwind orders may. Slicing changes order
count and fees: never price a sliced order as one order without a documented rule.
Cache entry and reverse-side estimated exit fees for each leg plan where valid;
reversed-side exit estimate is not automatically equal to entry fees.

Live fee reconciliation belongs outside Watcher. Preserve the original estimate and
append actual/reconciled values without rewriting the decision evidence.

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
