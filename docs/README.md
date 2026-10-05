# docs

Only documents that describe this engine as it is, or that it was verified against, live here,
sorted by status. [`README.md`](../README.md) governs the rules, how to prepare context, and how
these documents are kept (rule 18: update them after every change lands). For the engine itself,
[decisions.md](plans/decisions.md) comes first, then the handoff, the `git log` bodies, the plan,
`completed/` and `manual/`.

| folder | status | holds |
| --- | --- | --- |
| [plans/](#plans--active) | **active** | the three living authorities (decisions, handoff, plan), and `next/` for work decided but not built |
| [manual/](#manual--the-engine-as-operated) | **current** | how the engine is run, configured, deployed, reached and laid out; kept in step with the code |
| [completed/](#completed--built) | **built** | plans and specs whose work is done, by topic; still accurate. `history/` holds the archived handoff and plan, never rewritten |
| [reference/](#reference--facts-from-outside-the-engine) | reference | Dhan's order API and feed, and the earlier TypeScript system |
| [reports/](#reports--dated-findings) | findings | one folder per day: what a server showed; never rewritten |

**Moving a document.** When a plan in `plans/next/` is built, `git mv` it to
`completed/<topic>/`, update its status line and this index, and name the commits in the handoff.
The operator's `prompts/` folder is untracked and is not part of this index.

## plans/ — active

The living authorities. Their paths are cited throughout `CLAUDE.md` and the commit history, so
they do not move. On 2026-09-29 the handoff and the plan were archived word for word in
[completed/history/](#completed--built) and cut down to what is current, and the decisions were
locked in one place.

| document | what it is for |
| --- | --- |
| [decisions.md](plans/decisions.md) | **What is decided, locked.** Every decision in force by area, with its source and whether it is built; the operator's values (§19); the build order (§20); decisions replaced (§21); facts that look wrong (§22). Read whole at the start of every session. |
| [phases-5-to-8-handoff.md](plans/phases-5-to-8-handoff.md) | **What is built.** The build log of the step in progress (from §6bf), what is open (§10), the traps (§11), conventions and reporting. Its §6 table says where every closed step's sections went (`completed/build-log/`, numbers unchanged). |
| [depth-aware-watcher-executioner-and-live-console.md](plans/depth-aware-watcher-executioner-and-live-console.md) | **The plan:** the open questions (§0a), the exact maths (§7), switch authority (§12a, §12d) and the phase gates (§18). |
| `plans/assets/` | The operator's blueprint (`Pasted image.png`, a skeleton only, never built from) and the trade-controls drawing the plan's §1 cites. |

### plans/next/ — decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [twenty-level-sockets-metrics-and-trust-plan.md](plans/next/twenty-level-sockets-metrics-and-trust-plan.md) | **§3 and §7 built 2026-09-29** (step 1, `c607b36` to `aac0ea7`; the probe's fixes `0df7a45`, `74541cd`); §4–§6 not built | Why blue/green depth sockets were dropped; the socket budget (a main feed and two warm depth sockets fixed, the order-update socket while live, the pool growing into the free slots, never a sixth); warm sockets and failover; two metrics on Trade Controls (is the 20-level feed real time, does it agree with Dhan's quote); three steps to trusting the 20-level book; a depth probe; the combined build order it first carried now lives in decisions.md §20. Plan §0a rows 57, 58, 60, 62–66. |
| [audits-and-redesign-roadmap.md](plans/next/audits-and-redesign-roadmap.md) | **proposed 2026-09-29** | The phases: A the metrics inventory, B the telemetry path, C the console redesign, D the pre-deploy audit (AUD-1), E the later audits (AUD-2); how each runs and where it sits against the build. |
| [pre-deploy-audit-plan.md](plans/next/pre-deploy-audit-plan.md) | **phase D, approved 2026-09-29 (D1–D4); D1 answered again 2026-09-30: the candidate is cut after step 3** | The audit before any deploy past `0.1.1-dev.329` (AUD-1): the freeze, ten areas each checked against every decision in force, what is run (the sweep, the diagnostics, the operator's probe, a paper day), the reports it produces, proposed deploy criteria, and why going live is a separate list. |
| [depth-feed-health-plan.md](plans/next/depth-feed-health-plan.md) | **built `d66b734` but for stage 2's card, which lands with step 4b** | The 20-level depth feed's health and latency figures, like the main feed's (FEED-13): what exists and what is missing, the figures and the question each answers, how they are computed without the console's lock, where they appear, the guards; step 4. |
| [console-redesign-plan.md](plans/next/console-redesign-plan.md) | **phase C, approved 2026-09-29 (CON-9 to CON-12); step 4b, its first two commits with step 2** | The redesign (CON-5): rules for every page; the Engine page by stage with a status strip; Trade Controls' settings in eight groups in flow order; Trade Telemetry's tables capped at 8 rows and its postbacks parsed; the engine flow in three lanes with both watcher stages and Dhan's websockets; where every panel goes; the build as step 4b. |
| [retention-and-postgres-records-plan.md](plans/next/retention-and-postgres-records-plan.md) | **decided 2026-09-30 (REC-8), not built; after the paper day** | What goes to PostgreSQL and how long it stays: the trade history, per-box figures, charge checks and live broker messages forever, the rest 7 days; where each record stands today, the gaps, a build sketch and three open questions. |
| [quote-authority-promotion-and-deltas-plan.md](plans/next/quote-authority-promotion-and-deltas-plan.md) | **decided 2026-10-01, not built** | Dhan's quote as the authority; the five-step structure and its switches; the quote at promotion before the 20-level socket (PRE-7); one shared quote poll and its riders within 1,000 instruments (PRE-8); the quote before orders as a switch (PRE-6); the delta record that decides which source is authoritative (PRE-9). |
| [steps-4-to-7-handover.md](plans/next/steps-4-to-7-handover.md) | **working handover, 2026-09-30 evening; remove once steps 4a to 7 close** | The build agent's run through steps 4a, 4, 4b, 5, 6 and 7, re-split by the operator that evening (step 7, MRG-8 and UNI-4 to the planning agent; its §3): the tagged candidate that stays safe, what to load, each step with its plan's sections and the traps found tonight, how work lands, the docs numbering (§6bf on, §0a rows 91 to 119), and the prompt. |

The live telemetry and manual exit plan moved to [completed/telemetry/](#completed--built) on
2026-09-28; the REST pacing brief and the review-fixes brief that followed it both moved to
[completed/pacing/](#completed--built) the same day. The 20-level depth and core split
plan was built on 2026-09-29 and moved to [completed/depth/](#completed--built). The
multiple-boxes plan and the session-close plan were built on 2026-09-30 and moved to
[completed/pipeline/](#completed--built) and [completed/execution/](#completed--built), and the
partial-entry plan, built in step 3 the same day, to [completed/execution/](#completed--built).
The console metrics and telemetry plan, built in step 4a, moved to
[completed/telemetry/](#completed--built) the same evening.

## manual/ — the engine as operated

Moved out of `README.md` on 2026-09-28, which kept only the rules. Every change to a route, an
environment variable, a command, a deployment step or a module path updates these in the same
change.

| document | what it covers |
| --- | --- |
| [running-and-configuration.md](manual/running-and-configuration.md) | Starting the engine and its diagnostics (`--box-math`, `--paper-box`, `--box-scan`, `--telemetry-bench`, `--order-reads`, and the operator's `--depth-probe`), the toolchain, `.env`, and the instrument master. |
| [containers-and-deployment.md](manual/containers-and-deployment.md) | The image and volume, the two hosts and their selectors, the release pipeline, and the public site. |
| [console-and-http.md](manual/console-and-http.md) | Every HTTP route, health and readiness, the stream envelope, access control at the edge, and building and checking the console. |
| [authentication.md](manual/authentication.md) | Dhan's OAuth consent flow, the unattended login window, sessions, TOTP, and the login sidecar. |
| [layout-and-tests.md](manual/layout-and-tests.md) | What lives where since the 2026-09-26 module move, and where tests live. |

## completed/ — built

The work each describes is in the code. They stay accurate as references; where the build went
differently, the handoff says so.

**history/**, archived 2026-09-29 and never rewritten:

| document | what it covers |
| --- | --- |
| [handoff-to-2026-09-29.md](completed/history/handoff-to-2026-09-29.md) | The whole handoff as it stood at `c607b36`: the working agreement, the phase record, §5a (why a paper abort releases margin), §5d (the run state and drains), §5e (Dhan's types), §6 (margin) and the dated log §6a–§6ad. "History §N" in `CLAUDE.md` and `decisions.md` means this file. |
| [master-plan-to-2026-09-29.md](completed/history/master-plan-to-2026-09-29.md) | The whole master plan as it stood at `c607b36`: the design of 2026-09-22 (§1–§20), the switch analysis (§12b, §12c) and every answered §0a row, numbers unchanged. |

**execution/**

| document | what it covers |
| --- | --- |
| [live-order-cycle.md](completed/execution/live-order-cycle.md) | The live order cycle in one place: the operator's execution, position and margin decisions of 2026-09-25, the flow, the Phase 3–5 build and the live unlock gate. Read it before any live work. |
| [partial-entry-and-rewind-as-built.md](completed/execution/partial-entry-and-rewind-as-built.md) | How a partial entry is retried or rewound (2026-09-28, with step 3's changes of 2026-09-30 marked): who decides each step, how leg endings are classed, paper mode and Dhan's quote, what it does not do, the settings rules. |
| [partial-entry-retry-and-loss-failsafe-plan.md](completed/execution/partial-entry-retry-and-loss-failsafe-plan.md) | Built 2026-09-30 in step 3 (`db3aaee`, `6d02930`, `15254a9`, `71feb70`; handoff §6bb to §6bd): retry the failed legs while the box clears its entry gate and the retry share, rewind when it disappears, a fail-safe once unwinding the fills would lose more than the expected net, a drain rewinding, a Quote pause waited out. Decision ENT-6; plan §0a rows 37, 53, 82, 83. |
| [order-prices-limit-average-and-dhan-quote.md](completed/execution/order-prices-limit-average-and-dhan-quote.md) | Why a leg shows a LIMIT and an AVERAGE, and that Dhan's REST quote, not the websocket, prices every order (2026-09-28). |
| [session-close-and-charges-reconciliation-plan.md](completed/execution/session-close-and-charges-reconciliation-plan.md) | Built 2026-09-30: §2, the day's close (`b79a892`, handoff §6au), and §3, the charge check against Dhan's Trade History (`3ab1d1d`, §6aw), both by the planning agent. Decisions CLK-3 to CLK-5 and CHG-4; plan §0a rows 1, 33, 67–69. |
| [hedge-first-entries-exits-and-open-box-tracking-plan.md](completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md) | Built 2026-09-30 and 2026-10-01: §2 hedge-first entries in step 3 (`dcbe600`); §3–§5 in step 5, hedge-first exits and unwinds (`bd59e18`), the exit's depth cover (`de3e3e0`, its 20-level walk a switch `e303056`), the pre-quote and the shared quote poll (`13c830c`), with the quote at promotion (`0005f90`, from the quote plan). Buy-backs before sells, completing a partial exit, tracking open boxes on the feed and every quote call, what Dhan's Data APIs offer. Plan §0a rows 26, 36, 50–55. |

**telemetry/**

| document | what it covers |
| --- | --- |
| [live-trade-telemetry-and-manual-exit-plan.md](completed/telemetry/live-trade-telemetry-and-manual-exit-plan.md) | Built 2026-09-28 (`8d1a060`, `0b97a61`, `aea73ef`, `33ae443`, `a33808d`): a live opportunity table holding the current pass only, a mark on every open box each pass, running P&L per mode, a manual `MANUAL` exit per open trade, and newest rows first. §4 records what acceptance met and the three departures; handoff §6s has the numbers. |
| [implementation-prompt-live-telemetry-and-manual-exit.md](completed/telemetry/implementation-prompt-live-telemetry-and-manual-exit.md) | The brief the build followed: files, data shapes, the tests that had to fail with their fix undone, verification and commits. Kept as the record of what was asked for. |
| [console-metrics-and-telemetry-plan.md](completed/telemetry/console-metrics-and-telemetry-plan.md) | Built 2026-09-30 in step 4a (`68ac8ff`, `32abcad`, `934ae78`, `e19503f`; handoff §6bf): how a figure reached the console and what it cost the trading path, the fields no one read, the rules for what stays (CON-6), the 24 cuts and 12 surfaced (CON-7), and the telemetry path that took the console off the trading path (CON-8). |

**depth/**

| document | what it covers |
| --- | --- |
| [twenty-level-depth-and-core-split-plan.md](completed/depth/twenty-level-depth-and-core-split-plan.md) | Built 2026-09-29 (`43696c2`, `a9ce7c5`, `9d2b206`): Dhan's 20-level depth feed for open boxes' legs and boxes near qualifying, two-stage evaluation (5 levels, then 20 before Dhan's quote), the three-connection budget, and the core split into a trading and a background runtime with the background 10 nicer. §6 records why pinning was dropped for priority; handoff §6aa and §6ac have the numbers and the departures. |

**margin/**

| document | what it covers |
| --- | --- |
| [margin-sense-rotation-and-admission.md](completed/margin/margin-sense-rotation-and-admission.md) | Supersedes §9 of the plan. Read its §4 before touching `src/box_arbitrage/margin/`. |
| [margin-checks-and-selector-interval-plan.md](completed/margin/margin-checks-and-selector-interval-plan.md) | Built 2026-09-30 and 2026-10-01: Margin Sense's 16 of 20 calls in batches and the selector's minimum (`6632dc1`, `265bee6`), the exact margin started alongside the quote and re-measured when Dhan's buy limits raise the premium (MRG-9), and Margin Sense's estimate and its age beside every exact figure (MRG-10, `5101c03`). Why the per-entry exact check stays; plan §0a rows 42, 43, 47, 48. |

**pacing/**

| document | what it covers |
| --- | --- |
| [implementation-prompt-rest-pacing-and-refusal-fixes.md](completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md) | Built 2026-09-28 (`6296ce9`, `5432f17`, `7fc0788`, `e814cf5`, `95bb4b9`), after Dhan's quote answered 429 five times: background permits count against the category's total, a 200 ms guard on the Quote window, a 5 s pause after a 429 with the stage never waiting more than 2 s, a box refused on exact margin held until headroom covers it, and one quote for every waiting command. Handoff §6u has the numbers and the four departures. |
| [implementation-prompt-pacing-review-fixes.md](completed/pacing/implementation-prompt-pacing-review-fixes.md) | Built 2026-09-28 (`d1aec1b`, `7886cf8`, `6d44bc9`, `f10ca27`, `97d0d42`) from a review of the five commits above: the stage's margin permit bounded at 2 s, an entry whose exact margin cannot be measured held rather than sent on the estimate (row 49), row 45's flake traced to a freed test port, a command that does not fit a batch carried to the next, and the reason a quoted book was unusable kept. Handoff §6x. |

**pipeline/**

| document | what it covers |
| --- | --- |
| [stage-flow-pools-and-latency-universe.md](completed/pipeline/stage-flow-pools-and-latency-universe.md) | The operator's stage flow evaluated against the code: the evaluation, in-flight and tracking pools, the edge cases, the latency universe by stage, and the Trade Telemetry layout. Amends one sentence of the plan's §9. |
| [multiple-boxes-per-underlying-plan.md](completed/pipeline/multiple-boxes-per-underlying-plan.md) | Built 2026-09-30 (`4d1461d`, handoff §6av). Using `multiple_per_underlying`: every box clearing the gate eligible, one per strike pair in its better direction, a pair open or in flight in either direction skipped before it is priced, headroom in expected-net order; row 73, two boxes sharing a leg. Decision EVAL-12. |

**telegram/**

| document | what it covers |
| --- | --- |
| [telegram-notices.md](completed/telegram/telegram-notices.md) | Telegram's limits and where they are enforced, the pacer and batching, the message shape, and the catalogue of which events notify. |
| [telegram-control.md](completed/telegram/telegram-control.md) | Inbound Telegram commands: master and spectator, operator-id authority, and the TOTP gate on commands that add risk. Decided and built 2026-09-26 (handoff §6k). |

**superseded/**

| document | what it covers |
| --- | --- |
| [phases-2-to-8-handoff.md](completed/superseded/phases-2-to-8-handoff.md) | Superseded by the Phases 5 to 8 handoff, except §2 (decisions) and §4 (the console specification). |

**build-log/**, a closed step's handoff sections, moved word for word with their numbers unchanged
(2026-09-30); read one only when your task touches that step:

| document | what it covers |
| --- | --- |
| [step-1-2026-09-29.md](completed/build-log/step-1-2026-09-29.md) | §6ae–§6an: the websocket budget and its review fixes, the order-update socket, the main feed's recovery, dynamic depth sockets, the give-way reconnect, the depth probe; the docs restructure and the decisions of 2026-09-29. |
| [step-2-2026-09-30.md](completed/build-log/step-2-2026-09-30.md) | §6ao–§6az: the probe's fixes, spots by REST and the capacity guard, the broker-update bypass, the late fill, limit drains, the dead-unwind alert, the day's close, multiple boxes per underlying, the charge check, the 8-row tables, parsed postbacks, the audit fixes. |
| [step-3-2026-09-30.md](completed/build-log/step-3-2026-09-30.md) | §6ba–§6be: hedge-first entries, the drain and restart rewinds, the loss fail-safe, the retry floor and named rewinds, Quote pauses, the Telegram notices. |

**handovers/**, the working handovers of closed steps, kept as written:

| document | what it covers |
| --- | --- |
| [step-2-resume.md](completed/handovers/step-2-resume.md) | Step 2's handover: what was built when, the task text for items 1 to 9, the split between the build agent and the planning agent (§9), and the prompt that resumed the build agent. |
| [step-3-handover.md](completed/handovers/step-3-handover.md) | Step 3's handover, shared by both agents: the split (the hedge-first core and P1 to P3, F1 to F3), how work landed on `main`, the docs numbering, and the planning agent's resume notes (§8). |

## reference/ — facts from outside the engine

**dhan/**

| document | what it covers |
| --- | --- |
| [dhan-order-execution-api.md](reference/dhan/dhan-order-execution-api.md) | The order API reference; §8 lists what only a live one-lot trial can settle. |
| [websocket-market-data-and-option-state.md](reference/dhan/websocket-market-data-and-option-state.md) | The feed, the retained option state, and the verified protocol facts. |

**arbitrage-engine/ — the earlier TypeScript system, reference only**

Its entry and exit formulas, charge heads and exit-reason priority are what this engine's
arithmetic was checked against; its storage, endpoints and gates are not migration targets. The
documents are frozen, apart from links to files not kept here; their source-map links point into
that system's own repositories, `Cal_Spread` and `Cal_Spread_Backend`, which are not part of this
one.

| document | why it is kept |
| --- | --- |
| [box-entry-exit-repository-comparison.md](reference/arbitrage-engine/box-entry-exit-repository-comparison.md) | Source-verified GAR versus Cal entry and exit formulas, conditions, defaults, differences and worked examples. It does not change this engine's specification. |
| [box-arbitrage.md](reference/arbitrage-engine/box-arbitrage.md) | Entry and exit strategy, exit-reason priority; cited by the plan and the websocket document. |
| [market-data-calculations-and-margin.md](reference/arbitrage-engine/market-data-calculations-and-margin.md) | Where the rate card came from; cited by the handoff and the plan. |
| [ARBITRAGE_ALGO.md](reference/arbitrage-engine/ARBITRAGE_ALGO.md) | A worked explanation of the maths. Skip it unless the operator asks. |

## reports/ — dated findings

What was measured on a server, what went wrong and what changed, one folder per day, newest day
first. Each names its commits; the handoff carries the same facts in context. A report is never
rewritten: a later finding gets its own report.

### [2026-10-05/](reports/2026-10-05/)

| report | what it covers |
| --- | --- |
| [live-partial-entries-on-quoted-levels-that-did-not-trade.md](reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md) | Two live partial entries on `algo_engine_2` (−₹1,522.75): IOC orders at Dhan's quoted levels that the exchange never filled, the 2026-09-25 failure with the quote as the authority, and what would stop it. |

### [2026-09-30/](reports/2026-09-30/)

| report | what it covers |
| --- | --- |
| [pre-deploy-audit.md](reports/2026-09-30/pre-deploy-audit.md) | Closed at the step-3 candidate, by the planning agent: its reviews of the build agent's step-2 commits, the audit's findings so far (A1 postbacks, R1 false disconnects, L1 the slot lookup, all fixed), the areas read (access and secrets, operations after the server's resize, the maths) and what is left before the deploy (AUD-1). |

### [2026-09-28/](reports/2026-09-28/)

| report | what it covers |
| --- | --- |
| [paper-session-morning.md](reports/2026-09-28/paper-session-morning.md) | The 09:15–09:37 paper session on algo_engine: six boxes, +₹5,097.62, all confirmed at Dhan's quote; why Margin Sense blocked (expiry-eve margins); what it does and does not prove. |
| [quote-429s-and-margin-refusal-loop.md](reports/2026-09-28/quote-429s-and-margin-refusal-loop.md) | Why Dhan's quote answered 429 five times: runs of quotes spaced exactly 1 s apart, three of them a box refused on exact margin and re-proposed every second; four defects in the pacer and the refusals; broker updates sharing the pre-trade stage. |

### [2026-09-25/](reports/2026-09-25/)

In the order the day ran:

| report | what it covers |
| --- | --- |
| [pre-live-verification-and-unlock.md](reports/2026-09-25/pre-live-verification-and-unlock.md) | The paper session checked before live, the operator's rulings, Cloudflare and postbacks, the socket probe, the unlock. |
| [live-budget-counted-paper-profit.md](reports/2026-09-25/live-budget-counted-paper-profit.md) | Paper profit inflating the live budget, paper legs counted as broker orders, and the fix. |
| [first-live-box-mfsl.md](reports/2026-09-25/first-live-box-mfsl.md) | The first live box: Dhan's book, the four engine defects it exposed, and the fixes. |
| [cancelled-live-entries.md](reports/2026-09-25/cancelled-live-entries.md) | Two live entries the rewind cancelled, why the legs did not fill, and dispatching without waiting. |
| [live-boxes-legged-on-dead-strikes.md](reports/2026-09-25/live-boxes-legged-on-dead-strikes.md) | Eight live boxes that filled one strike and never the other: Dhan's books, the stale-quote pattern, the −₹3,024.05, and what would stop it. |
| [dhan-feed-probed-and-quote-confirmation.md](reports/2026-09-25/dhan-feed-probed-and-quote-confirmation.md) | Dhan's socket probed at 12 and 4,730 contracts against its REST quote, DAY versus IOC, and every order confirmed on Dhan's quote. |

## Removed

On 2026-09-24 the pre-strategy architecture, progress and session documents, the old latency
audit, and two uncited files of the TypeScript system were removed as stale, after what was still
true in them was carried into the handoff and the websocket document. §1 of the handoff lists them
and says how to read them from git history. Do not recreate them.
