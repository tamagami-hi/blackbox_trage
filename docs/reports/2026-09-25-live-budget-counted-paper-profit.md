# The live budget counted paper profit — algo_engine_2, 2026-09-25

**Found:** minutes after Live Trading was switched on at 12:51 IST.
**Fixed in:** `3927cef`, deployed in `0.1.1-dev.315`.

## What was wrong

| figure | read | why it was wrong |
| --- | --- | --- |
| Authoritative budget | ₹4,03,713.12 | the entered ₹2,50,000 plus ₹1,53,713.12 realised today, all of it by paper boxes |
| Broker node "orders today" | 856 | 107 paper boxes of eight legs; none had reached Dhan |
| Funds panel | "paper: the broker's funds are never used" | its label changed only on a reconciliation, not when the switch did |

The realised ledger never asked which venue a box traded on. At about ₹1.34 lakh of exact
margin a box, live could commit roughly three boxes where one was intended. Dhan's cap could
not stop it: its `available` counts pledged collateral and read ₹14.6 lakh.

Paper legs were also paced, counted and charged against Dhan's 7,000-a-day cap, and a restart
counted every dispatch in the journal back.

## What changed

- The book keeps a realised log per mode; the executioner publishes the one matching the
  switch, and earlier journals total paper and live apart. A live budget moves only with live
  results. Earlier days were all paper, so live started from the entered budget.
- Only live legs are paced and counted, only live dispatches are counted back after a restart,
  and the daily cap refuses only a live box.
- The funds panel follows the mode as soon as it changes.

## Verified after the deploy

The live budget read ₹2,49,646.30: ₹2,50,000 less the ₹353.70 the first live box lost with
charges. Live orders today read 6, the first live box's own. The funds panel read "live:
rebased on the broker's /fundlimit after every terminal box".
