# Live entries cancelled by the engine — algo_engine_2, 2026-09-25

**Reported:** Dhan's dashboard showed the orders "cancelled by you".
**Cause:** the engine's all-or-none rewind, because entry legs did not fill at their limits.
**Accounts:** flat after both.

## The two boxes (IST)

**PNBHOUSING 1080/1100 long, 650 units** (`000112`, 13:34:14, expected net ₹4,497)

| offset | event |
| --- | --- |
| +0.00 to +0.22 s | four limit orders sent one after another, each after Dhan's reply to the last |
| +0.22 to +14.3 s | nothing filled |
| +14.3 s | the box's value at current prices fell to the 10% rewind share; all four cancelled |

**HCLTECH 1260/1270 short, 400 units** (`000113`, 13:36:01, expected net ₹1,089)

| offset | event |
| --- | --- |
| +0.00 to +0.24 s | four limit orders sent |
| +0.24 s | e3 filled, buy 108524 @ 10.00; e1, the first buy sent, did not |
| +1.2 s | rewind share tripped; e0, e1, e2 cancelled, 0 filled |
| +1.6 s | e3 sold back @ 9.75: about ₹100 down before charges |

Dhan's book matched the engine exactly; no conflicts, every fill priced.

## Why the legs did not fill

1. **No slack in the limit:** LIMIT at exactly the price seen, 0 aggressive ticks.
2. **DAY validity:** an unfilled leg never ends, so the failed-leg retry (95% share, 5
   attempts) never runs; only the rewind share acts. IOC would end it at once and retry it
   at the fresh book.
3. **One leg at a time:** each leg waited about 50 ms for Dhan's reply, so the last left about
   240 ms after the first.
4. **Possibly stale quotes:** no quote is rejected for its age, by the operator's rule. Four
   marketable limits on PNBHOUSING that never filled suggest a book older than it looked.

## What changed (`cbcfed9`)

On the operator's instruction, a live leg is journalled, paced and sent without waiting for
Dhan's reply, still buy-first, with the set gap after the last buy. Replies are settled once
every leg is out. Verified with 200 ms replies: all four legs left within 150 ms, the sells
at least the 20 ms gap after the buys, the entry in about 240 ms where waiting took 800.

## Still the operator's to decide

- Validity IOC, so an unfilled leg retries at once (a profile setting).
- Aggressive limit with one or two ticks (a profile setting).
- A quote-age limit for live entries, which would reverse "no age-based rejection" for live.
