# Live boxes legged on strikes the exchange did not have — algo_engine_2, 2026-09-25

**Session:** 13:48 to about 14:05 IST on `0.1.1-dev.318`, profile `box` r3: LIMIT with
1 aggressive tick (ignored, since the type was not aggressive limit), IOC, retry 95% share
and 5 attempts, entry slippage per unit ₹0.
**Result:** Dhan realised −₹3,024.05 for the day across nine contracts; 0 open positions.
Read from Dhan's `/v2/positions`, `/v2/orders` and `/v2/trades` with the engine's session.

## What Dhan's books say

- 154 live orders: 24 **TRADED in full**, 130 **CANCELLED with nothing filled**. No order was
  partially filled.
- 121 of the cancels read `EXCH:16388 : Order Cancelled By System`: the exchange cancelling an
  IOC order it could not match at its limit. 9 read `CONFIRMED`: the engine's own cancels of
  DAY orders earlier in the day.
- In every box the legs that never filled were the call and the put **at one strike**:

| box | filled | never filled, at these limits |
| --- | --- | --- |
| MFSL 1420 | e0, e3 | e1 sell 21.25, e2 buy 15.50 |
| JSWSTEEL 1240 | e0 sell 33.00, e3 buy 1.60 | e1 buy 6.35, e2 sell 17.70 |
| ADANIENT 2900 (two boxes) | e0, e3 | e1 buy 19.70, e2 sell 41.10 to 41.15, retried five times each |
| BAJFINANCE 990 (#117) | e1, e2 | e0 buy 14.75, e3 sell 3.60 to 3.65, retried five times each |
| BAJFINANCE 990 (#115) | e2 | e0, e1, e3 |
| HCLTECH 1260 | e3 | e0, e1, e2 |
| PNBHOUSING 1100 | none | all four |

- The retries went out at the **same limit** every time: ADANIENT's 19.70 and 41.15 five times
  over four seconds. The engine's book for that strike did not move while the exchange had
  nothing there.
- BAJFINANCE #117's unwind sold 57100 at 6.55 **72 times in 49 seconds**, every IOC cancelled,
  until one at 6.00 filled. The engine kept seeing a 6.55 bid that did not exist, on a contract
  that had traded normally seconds earlier.

## Why the money was lost

Each box qualified on quotes at one strike that were not executable. The real legs filled at
once, the dead ones could not, the retries re-priced against the same stale book, and the box
was unwound across the spread. Every rupee of the −₹3,024.05 is that crossing, contract by
contract: ADANIENT 2900 CE −865.20, JSWSTEEL 1240 CE −742.50, BAJFINANCE 990 PE −450.00,
ADANIENT 2900 PE −432.60, MFSL 1420 CE −160.00, BAJFINANCE 990 CE −112.50, JSWSTEEL 1240 PE
−101.25, HCLTECH 1260 PE −100.00, MFSL 1420 PE −60.00.

The same stale quotes explain the paper session's ₹1.65 lakh: paper fills against the book the
engine last saw, so a strike the exchange has abandoned fills perfectly on paper.

## Not yet proven

Whether the book is stale because Dhan's feed stops sending a strike's depth, or because the
engine's snapshot fails to copy an update, is not settled: no endpoint shows the engine's book
for one contract beside Dhan's quote. That comparison is the next diagnostic.

## What would stop it

1. A freshness bar for live entries: every leg's book must have updated within a set time.
   This reverses the "no age-based rejection" rule for live, so it is the operator's decision.
2. Unwinds that must get out: re-price each failed IOC attempt deeper, a tick or more at a time,
   or cross the book, and never resend the same stale limit.
3. Retries that re-price from a book that has changed since the last attempt, or stop.
4. Aggressive limit as the order type, if ticks are wanted; with plain LIMIT they are ignored.
