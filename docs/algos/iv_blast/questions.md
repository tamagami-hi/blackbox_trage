# IV blast: open questions

IV blast is a plan only (ALG-9), so these wait for the operator's discussion; none blocks anything built. Machine learning is a separate topic (ALG-11) and is not asked here.

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.
**Row numbers are the project's, in one sequence across every group's file, and are never
reused** (the last used is 128, 2026-10-27; the next is 129). When the operator answers, the decision goes into
the group's decisions file citing the row's number, and the row leaves this list.

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 114 | **What IV blast trades** (ALG-5): strategy one of the old project (sell the ATM straddle after 09:16, each leg out at 1.25× or 0.25× its sale price, or at 15:00), the dataset builder's simulation (entry 09:30 to 14:00 while IV is calm, 16 exit rules), or something new; on which underlyings and expiries, at what size, with which entry stop and close-by. | **Deferred by the operator, 2026-10-08 (ALG-9): a plan only, discussed later.** Nothing of IV blast is built until the operator writes its rules; when built it runs in paper first. [Origin](origin-fintech-kalinga-v2.md) §2, §3. |
| 115 | **IV blast's risk management:** how much it risks, what it may sell, whether it sells options with nothing covering them or buys wings (an iron butterfly), its stops and its daily loss. Its own rules and risk, never box arbitrage's (ALG-10). | **Deferred with row 114 (ALG-9).** IV blast places no order until its rules are written. |
| 117 | **The old project's data:** 18,486 NSE snapshots (258 MB) and 153 MB of Parquet exports. Brought into this repository, kept on the hosts under `data/`, or left where they are? | Left where they are and read by path when a backtest needs them; never committed here. |
