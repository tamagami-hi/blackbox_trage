# docs

Only documents that describe this engine as it is, or that it was verified against, live
here. Where two disagree, the order of authority in `CLAUDE.md` decides: the Phases 5 to 8
handoff first, then the `git log` bodies, then the plan, then `README.md`.

## plans/ — authoritative

| document | what it is for |
| --- | --- |
| [phases-5-to-8-handoff.md](plans/phases-5-to-8-handoff.md) | **The source of truth.** What is built, the decisions that override the plan, what is open (§10), and the traps (§11). |
| [depth-aware-watcher-executioner-and-live-console.md](plans/depth-aware-watcher-executioner-and-live-console.md) | The master plan: the exact maths (§7), switch authority (§12a–§12d), phase gates (§18). §0a holds the questions for the operator. |
| [phases-2-to-8-handoff.md](plans/phases-2-to-8-handoff.md) | Superseded, except §2 (decisions) and §4 (the console specification). |
| [stage-flow-pools-and-latency-universe.md](plans/stage-flow-pools-and-latency-universe.md) | The operator's stage flow evaluated against the code: the evaluation, in-flight and tracking pools, the edge cases, the latency universe by stage, and the Trade Telemetry layout. Amends one sentence of the plan's §9. |
| [telegram-notices.md](plans/telegram-notices.md) | Telegram's limits and where they are enforced, the pacer and batching, the message shape, and the catalogue of which events notify. |
| [telegram-control.md](plans/telegram-control.md) | Inbound Telegram commands: master and spectator, operator-id authority, and the TOTP gate on commands that add risk. Specified 2026-09-26, not built. |
| [margin-sense-rotation-and-admission.md](plans/margin-sense-rotation-and-admission.md) | Supersedes §9 of the plan. Read its §4 before touching `src/margin/`. |
| [live-order-cycle.md](plans/live-order-cycle.md) | The live order cycle in one place: the operator's execution, position and margin decisions of 2026-09-25, the flow, the Phase 3–5 build plan and the live unlock gate. |
| [dhan-order-execution-api.md](plans/dhan-order-execution-api.md) | The order API reference; §8 lists what only a live one-lot trial can settle. |
| [websocket-market-data-and-option-state.md](plans/websocket-market-data-and-option-state.md) | The feed, the retained option state, and the verified protocol facts. |
| `plans/assets/Pasted image.png` | The operator's blueprint: a skeleton only, never built from. |
| `plans/assets/trade-controls-runtime-pipeline.png` | The trade-controls drawing the plan's §1 cites. |

## 2026-09-28/ — partial entry, order prices, live telemetry and manual exit, documented

Documentation only. [README](2026-09-28/README.md) indexes the day.

| document | what it covers |
| --- | --- |
| [partial-entry-and-rewind-as-built.md](2026-09-28/partial-entry-and-rewind-as-built.md) | How a partial entry is retried or rewound today, who decides each step, paper mode and Dhan's quote, and the settings rules. |
| [partial-entry-retry-and-loss-failsafe-plan.md](2026-09-28/partial-entry-retry-and-loss-failsafe-plan.md) | The operator's plan: retry while the box qualifies, rewind when it disappears, and a loss fail-safe. Not built; decisions listed. |
| [paper-session-morning.md](2026-09-28/paper-session-morning.md) | The morning paper session: six boxes, Margin Sense blocked by expiry-eve margins, and what it proves. |
| [order-prices-limit-average-and-dhan-quote.md](2026-09-28/order-prices-limit-average-and-dhan-quote.md) | LIMIT against AVERAGE, and Dhan's quote pricing every order. |
| [live-trade-telemetry-and-manual-exit-plan.md](2026-09-28/live-trade-telemetry-and-manual-exit-plan.md) | Live marks, a live page and opportunity table, and a manual exit per open trade. Decided 2026-09-28; not yet built. |
| [implementation-prompt-live-telemetry-and-manual-exit.md](2026-09-28/implementation-prompt-live-telemetry-and-manual-exit.md) | The build brief for that plan, for the implementing agent. |

## reports/ — dated findings

What was measured on a server, what went wrong and what changed. Each names its commits; the
handoff (§6h, §6i) carries the same facts in context.

| report | what it covers |
| --- | --- |
| [2026-09-25-pre-live-verification-and-unlock.md](reports/2026-09-25-pre-live-verification-and-unlock.md) | The paper session checked before live, the operator's rulings, Cloudflare and postbacks, the socket probe, the unlock. |
| [2026-09-25-live-budget-counted-paper-profit.md](reports/2026-09-25-live-budget-counted-paper-profit.md) | Paper profit inflating the live budget, paper legs counted as broker orders, and the fix. |
| [2026-09-25-first-live-box-mfsl.md](reports/2026-09-25-first-live-box-mfsl.md) | The first live box: Dhan's book, the four engine defects it exposed, and the fixes. |
| [2026-09-25-cancelled-live-entries.md](reports/2026-09-25-cancelled-live-entries.md) | Two live entries the rewind cancelled, why the legs did not fill, and dispatching without waiting. |
| [2026-09-25-live-boxes-legged-on-dead-strikes.md](reports/2026-09-25-live-boxes-legged-on-dead-strikes.md) | Eight live boxes that filled one strike and never the other: Dhan's books, the stale-quote pattern, the −₹3,024.05, and what would stop it. |
| [2026-09-25-dhan-feed-probed-and-quote-confirmation.md](reports/2026-09-25-dhan-feed-probed-and-quote-confirmation.md) | Dhan's socket probed at 12 and 4,730 contracts against its REST quote, DAY versus IOC, and every order confirmed on Dhan's quote. |

## arbitrage-engine/ — reference only

An earlier TypeScript system. Its entry and exit formulas, charge heads and exit-reason
priority are what this engine's arithmetic was checked against; its storage, endpoints
and gates are not migration targets. The earlier documents remain frozen, apart from
links to files not kept here; their source-map links point into that system's own
repositories, `Cal_Spread` and `Cal_Spread_Backend`, which are not part of this one.
The dated repository comparison separately records how the GAR and Cal implementations
differ; it does not change this Rust engine's specification.

| document | why it is kept |
| --- | --- |
| [box-entry-exit-repository-comparison.md](arbitrage-engine/box-entry-exit-repository-comparison.md) | Source-verified GAR versus Cal entry/exit formulas, conditions, defaults, differences and worked examples, reviewed 2026-09-24. |
| [box-arbitrage.md](arbitrage-engine/box-arbitrage.md) | Entry and exit strategy, exit-reason priority; cited by the plan and the websocket document. |
| [market-data-calculations-and-margin.md](arbitrage-engine/market-data-calculations-and-margin.md) | Where the rate card came from; cited by the handoff and the plan. |
| [ARBITRAGE_ALGO.md](arbitrage-engine/ARBITRAGE_ALGO.md) | A worked explanation of the maths. Skip it unless the operator asks. |

## Removed

On 2026-09-24 the pre-strategy architecture, progress and session documents, the old
latency audit, and two uncited files of the TypeScript system were removed as stale, after
what was still true in them was carried into the handoff and the websocket document. §1 of
the handoff lists them and says how to read them from git history.
