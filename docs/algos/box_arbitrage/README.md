# Box arbitrage

**What it is:** box-spread arbitrage on Indian index and stock options: four legs at two strikes
whose payoff at expiry is fixed, entered only when Dhan's quote shows the box costing less (or
paying more) than that payoff by more than charges and the operator's gate. The first algorithm of
the collection (ALG-1), and the only one built.

**Where it stands:** built and trading. `algo_engine` has run `0.1.1-dev.562` (`dbc3fec`) since
2026-10-22 (`5f850ba`'s record), which carries the trade proof, stock options out of live and the
quote journalled (PRE-10, PRE-11, EVAL-14; `4c947ce`, `da77943`). `algo_engine_2` was live on
`0.1.1-dev.544` on 2026-10-05, before those three; its state since is unverified. `CLAUDE.md`
"Where the project stands" is the current state.

**Its rules are its own (ALG-10).** The entry gate, the cover rule, the trade proof, the margin and
budget rules, the stock-option limits and the rest are box arbitrage's, in [decisions.md](decisions.md);
they do not govern any other algorithm, and another algorithm's do not govern this one. What it
shares is the engine's (the clock, the switches, the kill switch above everything, the run state,
the console's shell, Telegram, storage) and the [Dhan library](../../dhan/README.md). Its build log
to 2026-10-08 is the engine's [handoff](../../plans/phases-5-to-8-handoff.md); later entries are in
[build-log.md](build-log.md). Its open questions are in [questions.md](questions.md); its maths is
[maths.md](maths.md) (the old plan §7, numbers kept); switch authority (§12) is the engine's, in
[the plan](../../plans/depth-aware-watcher-executioner-and-live-console.md). Source: `src/box_arbitrage/`
and `ui/src/box_arbitrage/`, with parts still inside the engine that the
[collection plan](../../plans/next/algorithm-collection-plan.md) §5 lists.

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | Box arbitrage's decisions: 89 rows (universe, the main feed, the watcher, margin, the pre-trade stage, entries, exits, its orders and reconciliation, charges, its journal and pages) and §19, the operator's values; moved from the engine's file on 2026-10-08, with CON-13 (reset to saved) added on 2026-10-29. The seven rows FEED-19 retired (FEED-2 to FEED-4, FEED-12, FEED-13, EVAL-9, PRE-7), and EXT-0, which EXT-6 replaced, are in the engine's §21, as are MRG-8's 16 a second and UNI-4's fixed ÷16 (2026-10-29). |
| [questions.md](questions.md) | Its 18 open questions, moved from the plan's §0a. Answered on 2026-10-29: rows 126 and 127, added on 2026-10-27 (PRE-9, UPD-7: step 4c), and that afternoon rows 5, 96, 100 and 129 (CON-13, PRE-8, MRG-8 and UNI-4); row 77 stays open. |
| [build-log.md](build-log.md) | What was built here from 2026-10-08. |
| [maths.md](maths.md) | The exact mathematical contract: roles, quantity and depth totals, the entry gate (expected net only), the exit logic and its priority, local charges. Moved from §7 of the engine's plan on 2026-10-08, text and numbering unchanged. |

Moved here from `docs/completed/`, `docs/reference/`, `docs/plans/next/` and `docs/reports/` on
2026-10-05 (ALG-6); [docs/README.md](../../README.md) maps the old paths.

## next/ — decided or open, not built

Nothing at present. The five plans that were here were all built, and some retired since by
FEED-19; they moved to `completed/` below on 2026-10-27 ([docs/README.md](../../README.md#moved-on-2026-10-27)
maps the old paths).

## completed/ — built

**execution/**

| document | what it covers |
| --- | --- |
| [live-order-cycle.md](completed/execution/live-order-cycle.md) | The live order cycle in one place: the operator's execution, position and margin decisions of 2026-09-25, the flow, the Phase 3–5 build and the live unlock gate. Read it before any live work. |
| [partial-entry-and-rewind-as-built.md](completed/execution/partial-entry-and-rewind-as-built.md) | How a partial entry is retried or rewound (2026-09-28, with step 3's changes of 2026-09-30 marked): who decides each step, how leg endings are classed, paper mode and Dhan's quote, the settings rules. |
| [partial-entry-retry-and-loss-failsafe-plan.md](completed/execution/partial-entry-retry-and-loss-failsafe-plan.md) | Built 2026-09-30 in step 3 (`db3aaee`, `6d02930`, `15254a9`, `71feb70`; handoff §6bb to §6bd): retries while the box clears its gate and the retry share, the fail-safe, drains rewinding, Quote pauses waited out. ENT-6. |
| [order-prices-limit-average-and-dhan-quote.md](completed/execution/order-prices-limit-average-and-dhan-quote.md) | Why a leg shows a LIMIT and an AVERAGE, and that Dhan's REST quote, not the websocket, prices every order (2026-09-28). |
| [session-close-and-charges-reconciliation-plan.md](completed/execution/session-close-and-charges-reconciliation-plan.md) | Built 2026-09-30: the day's close (`b79a892`, §6au) and the charge check against Dhan's Trade History (`3ab1d1d`, §6aw). CLK-3 to CLK-5, CHG-4. |
| [hedge-first-entries-exits-and-open-box-tracking-plan.md](completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md) | Built 2026-09-30 and 2026-10-01: hedge-first entries (`dcbe600`), exits and unwinds (`bd59e18`), the exit's depth cover (`de3e3e0`, `e303056`), the pre-quote and the shared quote poll (`13c830c`), the quote at promotion (`0005f90`). |
| [cover-led-legging-and-requote-plan.md](completed/execution/cover-led-legging-and-requote-plan.md) | Built 2026-10-02 (`dbd91f9`, `fc73d55`, `6170b03`, with `427f2e5` and `c823370`; handoff §6ck to §6cp): the cover rule for every round (ENT-11, ENT-15, EXT-8), retries at the cycle's quote and the re-quote (ENT-12, ENT-13), the in-flight checks on Dhan's quote (ENT-14), the underlying guard (EVAL-13), the wait after a DH-904 (ORD-8) and the order windows (ORD-9). |

**margin/**

| document | what it covers |
| --- | --- |
| [margin-sense-rotation-and-admission.md](completed/margin/margin-sense-rotation-and-admission.md) | Supersedes §9 of the plan. Read its §4 before touching `src/box_arbitrage/margin/`. |
| [margin-checks-and-selector-interval-plan.md](completed/margin/margin-checks-and-selector-interval-plan.md) | Built 2026-09-30 and 2026-10-01: Margin Sense's share in batches, planned and built at 16 of 20 calls, 8 since `286abc6` and decided at 8 on 2026-10-29 (MRG-8), and the selector's minimum, dividing by Margin Sense's batch (UNI-4; `6632dc1`, `265bee6`), the exact margin re-measured on Dhan's buy limits (MRG-9), the estimate beside every exact figure (MRG-10, `5101c03`). |

**pipeline/**

| document | what it covers |
| --- | --- |
| [stage-flow-pools-and-latency-universe.md](completed/pipeline/stage-flow-pools-and-latency-universe.md) | The operator's stage flow against the code: the evaluation, in-flight and tracking pools, the latency universe by stage, the Trade Telemetry layout. |
| [multiple-boxes-per-underlying-plan.md](completed/pipeline/multiple-boxes-per-underlying-plan.md) | Built 2026-09-30 (`4d1461d`, §6av): every box clearing the gate eligible, one per strike pair, headroom in expected-net order. EVAL-12. |
| [quote-authority-promotion-and-deltas-plan.md](completed/pipeline/quote-authority-promotion-and-deltas-plan.md) | Decided 2026-09-30 and 2026-10-01: Dhan's quote as the authority; one shared quote poll (PRE-8, `13c830c`, in force); the delta record (PRE-9, `f35bed2`, its remainder step 4c, row 126); the quote at promotion (PRE-7, `0005f90`) and the quote-before-orders switch (PRE-6's, `0c1e0cf`), both retired by FEED-19. |
| [stage-one-quote-path-and-runtime-flow.md](completed/pipeline/stage-one-quote-path-and-runtime-flow.md) | Built 2026-10-01 (`4dc5416`, FEED-18, handoff §6ce), superseded the same day by FEED-19 (§6cg): stage 1 quote checks without stage 2, and an engine flow drawn as the backend runs. |

**telemetry/**

| document | what it covers |
| --- | --- |
| [live-trade-telemetry-and-manual-exit-plan.md](completed/telemetry/live-trade-telemetry-and-manual-exit-plan.md) | Built 2026-09-28: the current-pass opportunity table, a mark on every open box each pass, P&L per mode, the manual exit. Handoff §6s. |
| [implementation-prompt-live-telemetry-and-manual-exit.md](completed/telemetry/implementation-prompt-live-telemetry-and-manual-exit.md) | The brief that build followed. |
| [console-metrics-and-telemetry-plan.md](completed/telemetry/console-metrics-and-telemetry-plan.md) | Built 2026-09-30 in step 4a (`68ac8ff`, `32abcad`, `934ae78`, `e19503f`; §6bf): the cuts (CON-7), what stays (CON-6), the telemetry path off the trading path (CON-8). The path itself is the engine's. |

**depth/**

| document | what it covers |
| --- | --- |
| [twenty-level-depth-and-core-split-plan.md](completed/depth/twenty-level-depth-and-core-split-plan.md) | Built 2026-09-29 (`43696c2`, `a9ce7c5`, `9d2b206`): the 20-level depth feed and two-stage evaluation, since retired (FEED-19); **§6, the trading and background runtimes, is the engine's and still in force** (RT-1). |
| [twenty-level-sockets-metrics-and-trust-plan.md](completed/depth/twenty-level-sockets-metrics-and-trust-plan.md) | Built 2026-09-29 to 2026-10-01 (step 1 `c607b36` to `aac0ea7`, step 4's metrics, step 7's evaluation), then retired whole by FEED-19 (`4ffb35c`): why blue/green depth sockets were dropped, the socket budget, two metrics, three steps to trusting the 20-level book, a depth probe. The main feed's recovery (FEED-14) and the order-update socket (UPD-3) outlived it. |
| [depth-feed-health-plan.md](completed/depth/depth-feed-health-plan.md) | Built `d66b734` (FEED-13, handoff §6bg) but for stage 2's card, then retired with the depth feed by FEED-19: the 20-level depth feed's health and latency figures. |

## reference/arbitrage-engine/ — the earlier TypeScript system, reference only

Its entry and exit formulas, charge heads and exit-reason priority are what this algorithm's
arithmetic was checked against; its storage, endpoints and gates are not migration targets. The
documents are frozen; their source-map links point into that system's own repositories,
`Cal_Spread` and `Cal_Spread_Backend`, which are not part of this one.

| document | why it is kept |
| --- | --- |
| [box-entry-exit-repository-comparison.md](reference/arbitrage-engine/box-entry-exit-repository-comparison.md) | Source-verified GAR versus Cal entry and exit formulas, conditions, defaults, differences and worked examples. |
| [box-arbitrage.md](reference/arbitrage-engine/box-arbitrage.md) | Entry and exit strategy, exit-reason priority; cited by the plan and the websocket document. |
| [market-data-calculations-and-margin.md](reference/arbitrage-engine/market-data-calculations-and-margin.md) | Where the rate card came from; cited by the handoff and the plan. |
| [ARBITRAGE_ALGO.md](reference/arbitrage-engine/ARBITRAGE_ALGO.md) | A worked explanation of the maths. Skip it unless the operator asks. |

## reports/ — dated findings, newest first, never rewritten

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-05 | [live-partial-entries-on-quoted-levels-that-did-not-trade.md](reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md) | Two live partial entries on `algo_engine_2` (−₹1,522.75): IOC orders at Dhan's quoted levels the exchange never filled, and what would stop it. |
| 2026-09-28 | [paper-session-morning.md](reports/2026-09-28/paper-session-morning.md) | The 09:15–09:37 paper session on algo_engine: six boxes, +₹5,097.62, all confirmed at Dhan's quote; why Margin Sense blocked. |
| 2026-09-28 | [quote-429s-and-margin-refusal-loop.md](reports/2026-09-28/quote-429s-and-margin-refusal-loop.md) | Why Dhan's quote answered 429 five times; four defects in the pacer and the refusals. |
| 2026-09-25 | [pre-live-verification-and-unlock.md](reports/2026-09-25/pre-live-verification-and-unlock.md) | The paper session checked before live, the operator's rulings, Cloudflare and postbacks, the socket probe, the unlock. |
| 2026-09-25 | [live-budget-counted-paper-profit.md](reports/2026-09-25/live-budget-counted-paper-profit.md) | Paper profit inflating the live budget, paper legs counted as broker orders, and the fix. |
| 2026-09-25 | [first-live-box-mfsl.md](reports/2026-09-25/first-live-box-mfsl.md) | The first live box: Dhan's book, the four engine defects it exposed, and the fixes. |
| 2026-09-25 | [cancelled-live-entries.md](reports/2026-09-25/cancelled-live-entries.md) | Two live entries the rewind cancelled, and why the legs did not fill. |
| 2026-09-25 | [live-boxes-legged-on-dead-strikes.md](reports/2026-09-25/live-boxes-legged-on-dead-strikes.md) | Eight live boxes that filled one strike and never the other, −₹3,024.05. |
| 2026-09-25 | [dhan-feed-probed-and-quote-confirmation.md](reports/2026-09-25/dhan-feed-probed-and-quote-confirmation.md) | Dhan's socket probed at 12 and 4,730 contracts against its REST quote, DAY versus IOC, every order confirmed on Dhan's quote. |

The engine-wide release checks of 2026-09-30 (the pre-deploy audit) and 2026-10-01 (pre-open
verification) stay in `docs/reports/`.
