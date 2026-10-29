# The Dhan library: open questions

Moved out of [the plan's §0a](../plans/depth-aware-watcher-executioner-and-live-console.md) on
2026-10-08 (ALG-6), row numbers unchanged. These are facts about Dhan that only a live session or
the operator can settle.

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.
**Row numbers are the project's, in one sequence across every group's file, and are never
reused** (the last used is 129, 2026-10-29; the next is 130). Rows 102, 123 and 124 were answered or retired on 2026-10-24 (AUTH-3). Rows 57, 58 and 66 left on 2026-10-27: they asked about the depth feed and its probe, which FEED-19 retired (recorded under §4 of [decisions.md](decisions.md)). **Answered on 2026-10-29:** row 128 (the order-update socket stays connected under kill, UPD-8), and that afternoon row 32 (the order-update socket's endpoint and login verified by the live sessions of 2026-09-25 and 2026-10-05, UPD-9). When the operator answers, the decision goes into
the group's decisions file citing the row's number, and the row leaves this list.

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 22 | Is the margin calculator really a Non-Trading API (20 a second, no daily cap)? Dhan's support summary says so; the page was unreachable from the build container. | Paced as Non-Trading at background priority (8 a second), labelled `-unverified` at startup. |
| 34 | Which `omsErrorDescription` / `ReasonDescription` texts mean "could not fill" and which mean a refusal? Dhan lists none. | Built from common exchange and RMS wording as `COULD_NOT_FILL_UNVERIFIED` and `REFUSED_UNVERIFIED`; a refusal outranks a fill phrase, and an unrecognised reason is read back, then rewinds. Adjust from the first live rejections. |
