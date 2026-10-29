# The Dhan library: open questions

Moved out of [the plan's §0a](../plans/depth-aware-watcher-executioner-and-live-console.md) on
2026-10-08 (ALG-6), row numbers unchanged. These are facts about Dhan that only a live session or
the operator can settle.

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.
**Row numbers are the project's, in one sequence across every group's file, and are never
reused** (the last used is 129, 2026-10-29; the next is 130). Rows 102, 123 and 124 were answered or retired on 2026-10-24 (AUTH-3). Rows 57, 58 and 66 left on 2026-10-27: they asked about the depth feed and its probe, which FEED-19 retired (recorded under §4 of [decisions.md](decisions.md)). When the operator answers, the decision goes into
the group's decisions file citing the row's number, and the row leaves this list.

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 22 | Is the margin calculator really a Non-Trading API (20 a second, no daily cap)? Dhan's support summary says so; the page was unreachable from the build container. | Paced as Non-Trading at background priority (8 a second), labelled `-unverified` at startup. |
| 32 | The Live Order Update socket's endpoint and login message. Nothing in the repository records them. | Built against `wss://api-order-update.dhan.co` with `{"LoginReq":{"MsgCode":42,"ClientId","Token"},"UserType":"SELF"}` and `Type: "order_alert"` messages, as Dhan's Python client uses them. The constant is `ORDER_STREAM_URL_UNVERIFIED`, and an open failure names it. Paper never opens the socket; postbacks and REST reads cover it until one live session confirms it. **Probed 2026-09-25 on algo_engine_2** with `--order-stream`: HTTP 101, the login sent, and the socket still open 15 s later with no message. The endpoint exists and did not refuse the session; the first live order's update is the proof. **Settled live 2026-09-25:** the first live box streamed `{"Data":{…},"Type":"order_alert"}` with camel-case keys (`orderNo`, `txnType`, `status`, …), not the documented capitals; the reader takes both. **Noted 2026-10-27:** that live evidence answers the question, but no decision records it, so the row waits for the operator and the constant keeps its `_UNVERIFIED` name. |
| 34 | Which `omsErrorDescription` / `ReasonDescription` texts mean "could not fill" and which mean a refusal? Dhan lists none. | Built from common exchange and RMS wording as `COULD_NOT_FILL_UNVERIFIED` and `REFUSED_UNVERIFIED`; a refusal outranks a fill phrase, and an unrecognised reason is read back, then rewinds. Adjust from the first live rejections. |
| 128 | **The order-update socket under the kill switch.** Once the book is flat, ALG-8 lets nothing reach Dhan, yet the order-update websocket stays connected under kill (`d5b8913`). It is no REST poll, and a late fill is never inferred away. D1 says "Say so if it should close once the book is flat" ([build-log.md](build-log.md) D1; handoff §6db). Should it close under kill once the book is flat, and reopen when kill lifts? | As built, kill leaves it alone. It follows the session and live exposure as before (UPD-3), so a late fill still reaches the book: it is wanted while the executioner's mode is live (Live Trading on and box arbitrage's mode live) or a live box has working legs (`wanted` in `dhan/order_stream.rs`), closes `execution.order_stream_tail_ms` after neither holds, and reconnects when the day's session changes (`server/engine/order_updates.rs`). Nothing on that path reads the kill switch. |
