# The Dhan library: open questions

Moved out of [the plan's §0a](../plans/depth-aware-watcher-executioner-and-live-console.md) on
2026-10-08 (ALG-6), row numbers unchanged. These are facts about Dhan that only a live session or
the operator can settle.

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.
**Row numbers are the project's, in one sequence across every group's file, and are never
reused** (the last used is 124, 2026-10-23; the next is 125). Rows 102, 123 and 124 were answered or retired on 2026-10-24 (AUTH-3). When the operator answers, the decision goes into
the group's decisions file citing the row's number, and the row leaves this list.

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 22 | Is the margin calculator really a Non-Trading API (20 a second, no daily cap)? Dhan's support summary says so; the page was unreachable from the build container. | Paced as Non-Trading at background priority (8 a second), labelled `-unverified` at startup. |
| 32 | The Live Order Update socket's endpoint and login message. Nothing in the repository records them. | Built against `wss://api-order-update.dhan.co` with `{"LoginReq":{"MsgCode":42,"ClientId","Token"},"UserType":"SELF"}` and `Type: "order_alert"` messages, as Dhan's Python client uses them. The constant is `ORDER_STREAM_URL_UNVERIFIED`, and an open failure names it. Paper never opens the socket; postbacks and REST reads cover it until one live session confirms it. **Probed 2026-09-25 on algo_engine_2** with `--order-stream`: HTTP 101, the login sent, and the socket still open 15 s later with no message. The endpoint exists and did not refuse the session; the first live order's update is the proof. **Settled live 2026-09-25:** the first live box streamed `{"Data":{…},"Type":"order_alert"}` with camel-case keys (`orderNo`, `txnType`, `status`, …), not the documented capitals; the reader takes both. |
| 34 | Which `omsErrorDescription` / `ReasonDescription` texts mean "could not fill" and which mean a refusal? Dhan lists none. | Built from common exchange and RMS wording as `COULD_NOT_FILL_UNVERIFIED` and `REFUSED_UNVERIFIED`; a refusal outranks a fill phrase, and an unrecognised reason is read back, then rewinds. Adjust from the first live rejections. |
| 57 | Is the 20-level feed truly tick by tick? Dhan says "streamed real-time" and "sent … in real-time as the market moves", but not "tick-by-tick" as it does for the main feed. | Open. **Metric 1** answers it (decided 2026-09-29, row 64; docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §4.1): updates a second, touch changes, touches missed each way, and the depth feed's lead, per contract on both feeds. Dhan labels the depth header's sequence "to be ignored", so it cannot count gaps. |
| 58 | Does the order-update socket count toward Dhan's five websockets, alongside the main feed and the depth connections? | Open. The engine caps depth connections at 3 and sheds one on any 805 (docs/algos/box_arbitrage/completed/depth/twenty-level-depth-and-core-split-plan.md §3). **Found 2026-09-29:** the order-update socket is open during live trading, so if it counts, live trading holds five sockets with no spare. Row 63 counts it (answered). The depth probe, approved on 2026-09-29 (row 66, docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §7), answers this with the engine stopped. |
| 66 | Does Dhan close a depth socket that carries nothing, and does it send a contract's book at once on subscribe? ~~And should a credential-using `--depth-probe`, run by the operator with the engine stopped, answer these and row 58?~~ **The probe was approved on 2026-09-29.** | Open until the probe runs (docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §7). It also checks that row 63's budget holds for a minute with no 805. Warm sockets keep one contract subscribed only if Dhan closes an empty socket. |
