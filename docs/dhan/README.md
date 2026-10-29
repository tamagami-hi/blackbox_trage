# The Dhan library

**What it is:** everything that talks to Dhan, to be the project's own library used by every
algorithm (ALG-2, the operator, 2026-10-05). Today it is `src/dhan/` inside the one crate, and it
still reaches into box arbitrage and the engine in 14 files (counted at `5a7f70d` with
`git grep -l -E 'crate::(box_arbitrage|server|control|telegram|pipeline|metrics)\b' -- src/dhan`);
the cut, file by file, is the [collection plan](../plans/next/algorithm-collection-plan.md) §3,
whose table lists the 14 in eight rows. **Making it the library is step B of the build order**
(the boundary with its guard test, then its own crate), approved into
[decisions §20](../plans/decisions.md#20-build-order) on 2026-10-29 (ALG-16) and not started: it
waits until the token fetch is deployed and a paper day passes.

**What it holds and what it does not (ALG-3):** the token, fetched from the operator's broker
login service for the one trading account (AUTH-3: the engine has no login of its own), the
instrument master's download and parse, the subscription mechanics (the pool, Dhan's per-message
and per-connection limits, the five sockets), the feed and order-update websockets, every REST call
and the pacer. It does **not** hold any algorithm's subscription list: each algorithm prepares its
own, and the engine joins them into the one feed.

**Above it all, the kill switch (ALG-8):** the pacer's stand lets only the orders and quotes a
drain needs through while a live box is open, nothing once the book is flat, and no token is
fetched (PACE-4, AUTH-1). The order-update socket, which makes no REST call, stays connected under
kill (UPD-8).

Its decisions are in [decisions.md](decisions.md) (the feed's sockets and recovery, orders,
broker updates, REST pacing, the token), its open questions in
[questions.md](questions.md), its build log in [build-log.md](build-log.md); the engine's decisions,
with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: 22 rows, 16 of the 23 (§2, §4, §10, §11, §12) moved from the engine's file on 2026-10-08, and PACE-4, AUTH-1 to AUTH-3, UPD-8 and UPD-9 (UPD-8 and UPD-9 on 2026-10-29); ACC-1 retired; FEED-5 to FEED-11, the depth sockets, retired by FEED-19 and kept in the engine's §21. |
| [questions.md](questions.md) | Its open questions: what only a live session or the operator can settle about Dhan (rows 22 and 34). |
| [build-log.md](build-log.md) | What was built in the library from 2026-10-08. |
| [token.md](token.md) | The token: since 2026-10-24 the only path, fetched every day from 08:30 IST from the operator's broker login service (AUTH-2, AUTH-3), cached, stopped on a refusal until the console asks, refetched once when Dhan refuses it on the feed. Was `authentication.md` (the engine's own OAuth login, the sidecar and the helper), which is in git history and on the branch `algoengine-standalone`, never merged, cherry-picked or copied from (AUTH-3). |
| [reference/dhan-order-execution-api.md](reference/dhan-order-execution-api.md) | What Dhan's order API allows, read 2026-09-22: order types, validity, the order-update socket, postbacks. |
| [reference/websocket-market-data-and-option-state.md](reference/websocket-market-data-and-option-state.md) | Dhan's market-data websocket and how option state is held, 2026-09-21. |
| [reference/option-chain-api.md](reference/option-chain-api.md) | Dhan's Option Chain API, read 2026-10-05: IV, greeks, OI and top of book per strike, one unique request every 3 s. For IV blast. |
| [completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md](completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md) | Built 2026-09-28 (`6296ce9`, `5432f17`, `7fc0788`, `e814cf5`, `95bb4b9`), after Dhan's quote answered 429 five times: background permits counted against the category's total, the Quote window's 200 ms guard, a 5 s pause after a 429, and the stage never waiting more than 2 s. Handoff §6u. |
| [completed/pacing/implementation-prompt-pacing-review-fixes.md](completed/pacing/implementation-prompt-pacing-review-fixes.md) | Built 2026-09-28 (`d1aec1b`, `7886cf8`, `6d44bc9`, `f10ca27`, `97d0d42`) from a review of the five commits above. Handoff §6x. |

**Elsewhere:** the websocket budget's design for the 20-level depth feed, §3 of box arbitrage's
[sockets plan](../algos/box_arbitrage/completed/depth/twenty-level-sockets-metrics-and-trust-plan.md), was
retired with that feed (FEED-19, 2026-10-01); today's budget is two of Dhan's five, counted in
`src/dhan/sockets.rs` (FEED-15). The order cycle as box arbitrage uses it is its
[live order cycle](../algos/box_arbitrage/completed/execution/live-order-cycle.md).
