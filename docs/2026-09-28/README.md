# 2026-09-28

Documentation only; no code changed on this day's entries. The build follows.

| file | what |
| --- | --- |
| [partial-entry-and-rewind-as-built.md](partial-entry-and-rewind-as-built.md) | What the executioner, the watcher and the pre-trade stage do today when a box's legs do not all fill: who decides, how endings are classed, the sequence with the day's settings, paper mode and Dhan's quote, what it does not do, and the settings rules. |
| [paper-session-morning.md](paper-session-morning.md) | The 09:15–09:37 paper session on algo_engine: the applied profile, six boxes, why Margin Sense blocked, and what the results do and do not prove. |
| [order-prices-limit-average-and-dhan-quote.md](order-prices-limit-average-and-dhan-quote.md) | Why a leg shows a LIMIT and an AVERAGE, and that Dhan's REST quote, not the websocket, prices every order. |
| [live-trade-telemetry-and-manual-exit-plan.md](live-trade-telemetry-and-manual-exit-plan.md) | The Trade Telemetry page as built (what is live, what is not, the frozen opportunity table), and the plan: live marks, a live page and opportunity table, and a manual exit per open trade. |
| [implementation-prompt-live-telemetry-and-manual-exit.md](implementation-prompt-live-telemetry-and-manual-exit.md) | The self-contained build brief for the live page, the live opportunity table, live marks, running P&L, the manual exit and newest-first tables. |
| [partial-entry-retry-and-loss-failsafe-plan.md](partial-entry-retry-and-loss-failsafe-plan.md) | The operator's plan: retry the failed legs while the box qualifies, rewind when it disappears, and a fail-safe that rewinds once the filled legs lose more than the expected net. Terms, proposed behaviour, the gap against today, design notes, decisions needed, edge cases and proof. |

Settings note for the day's paper session: the profile rules require
`retry_percent > confirmation_poll_percent > rewind_percent`. The session runs poll 80, rewind 50,
retry share 85, retry attempts 2.
