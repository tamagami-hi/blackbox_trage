# 2026-09-28

Documentation only; no code changed on this day's entries.

| file | what |
| --- | --- |
| [partial-entry-and-rewind-as-built.md](partial-entry-and-rewind-as-built.md) | What the executioner, the watcher and the pre-trade stage do today when a box's legs do not all fill: who decides, how endings are classed, the sequence with the day's settings, paper mode and Dhan's quote, what it does not do, and the settings rules. |
| [partial-entry-retry-and-loss-failsafe-plan.md](partial-entry-retry-and-loss-failsafe-plan.md) | The operator's plan: retry the failed legs while the box qualifies, rewind when it disappears, and a fail-safe that rewinds once the filled legs lose more than the expected net. Terms, proposed behaviour, the gap against today, design notes, decisions needed, edge cases and proof. |

Settings note for the day's paper session: the profile rules require
`retry_percent > confirmation_poll_percent > rewind_percent`. The session runs poll 80, rewind 50,
retry share 85, retry attempts 2.
