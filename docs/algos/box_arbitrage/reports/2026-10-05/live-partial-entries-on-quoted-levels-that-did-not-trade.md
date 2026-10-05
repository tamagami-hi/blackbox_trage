# Two live partial entries on quoted levels that did not trade — algo_engine_2, 2026-10-05

**Session:** live trading on from 14:24:55 to 14:26:51 IST on `0.1.1-dev.544` (`b0d952e`),
profile `box_profile_1` r2: LIMIT with no aggressive ticks, IOC, retry 2 attempts at 85%, poll
80%, rewind 50%, quantity aware with a 15% depth pad, entry gate ₹700, safety buffer ₹150, entry
slippage ₹75, every per-unit rate ₹0.
**Result:** two live entries, neither established, both unwound: **−₹1,522.75**. No position is
open; the engine's book and Dhan's order updates agree. Read from the engine's execution journal,
Dhan's order-update stream and postbacks for the day, and the activity log, on the server.
`algo_engine` traded nothing that day.

## What happened

| box | expected net | filled | never filled, at these limits | unwound | realised |
| --- | --- | --- | --- | --- | --- |
| `000009` RBLBANK 415/420 long, 3,175 | ₹1,038.96 | buy 420 PE at 12.85 (after a re-quote) | buy 415 CE 14.40 ×6; sell 415 PE 10.70 ×4 | sold 420 PE at 12.65, first attempt | −₹777.47 |
| `000010` NYKAA 340/350 long, 3,125 | ₹785.85 | buy 340 CE at 10.05, first attempt | buy 350 PE 14.15 ×3; sell 350 CE 5.90 ×3 | sold 340 CE at 9.85, second attempt (9.90 missed) | −₹745.28 |

- **Every miss is the exchange's IOC cancel,** `EXCH:16388 : Order Cancelled By System`, with
  nothing filled. No order filled in part, so at the moment each order arrived the exchange had
  **nothing at all** at or better than its limit.
- **The limits were Dhan's quote.** Each limit was the quote's walk for the lot plus the 15% pad
  (no aggressive ticks), so the quote showed at least 3,651 units at or better than 14.40 on the
  RBLBANK call. After two retries the box was re-quoted, and Dhan's quote still showed the call at
  14.40 (it moved the put to 12.85, which then filled). Six IOC buys at 14.40 over 2.5 s found
  nothing.
- Dhan's last traded prices in the order updates sit on the wrong side of several limits: the
  RBLBANK call last traded at 14.30 against a 14.40 ask that would not fill; the NYKAA 350 CE
  last traded at 5.65 while the quote showed a 5.90 bid for the sale; the NYKAA 350 PE at 13.65
  against a 14.15 buy.

**Retry tally (live):** first attempts 1 of 6 filled; repeats at the same price **0 of 14**; the
one re-priced attempt filled; unwinds 2 of 3 attempts filled.

## Why the money was lost

Each box qualified on quoted levels at one strike pair that the exchange did not trade at. One
buy filled on a real level, the levels the box depended on did not, and the fail-safe rewound it
(RBLBANK at Dhan's quote, finishing at −₹1,659.79; NYKAA on the rewind share, finishing at
−₹1,714.15). The loss is the crossing of one leg plus charges:

- RBLBANK: bought 3,175 at 12.85, sold at 12.65: ₹635.00, plus ₹142.47 charges.
- NYKAA: bought 3,125 at 10.05, sold at 9.85: ₹625.00, plus ₹120.28 charges.

**This is the failure of 2026-09-25** (`docs/algos/box_arbitrage/reports/2026-09-25/live-boxes-legged-on-dead-strikes.md`)
with one change: then the limits came from the 5-level feed, today from Dhan's REST quote, which
was made the authority before every order (PRE-6, FEED-19) partly to stop it. **On these stock
options the quote shows the same unexecutable levels as the feed:** both legs' feed and quote
turnovers in each entry's journal record are identical, leg for leg.

**Paper cannot see it.** The same session's eight paper boxes (OIL ×2, PAYTM, MIDCPNIFTY, UPL ×3,
ITC) all filled at once and settled +₹12,357.97, because paper fills against the quote the engine
read. Paper's profit is not evidence that the live boxes would fill.

## What the engine did right

- Hedge-first and the cover rule held: no sale went before the long covering it filled, and two
  legs of one strike were never in flight together.
- The fail-safe rewound each box within 3.0 s (RBLBANK) and 1.3 s (NYKAA), so each loss stayed
  at one leg's crossing.
- The NYKAA unwind went one tick deeper after a miss and filled.
- 24 live orders in the day, no 429, no `DH-904`.

## Noted along the way

- **A misleading activity line:** "the executioner could not finish a command: … the cancel of
  `000010-e2r4` was not confirmed: … DH-906 Order Status Is Changed". The rewind tried to cancel
  an IOC order the exchange had already cancelled; the engine read it back and carried on. It
  was not a failure (`failures` is 0), but it reads as one.
- Profile r2, applied at 14:16, changed only `depth_pad_percent` 10 → 15 and `duplication`
  `multiple_per_underlying` → `highest_expected_net`.

## What would stop it (the operator's decisions)

1. **Thresholds per unit for stock options.** Every per-unit rate is ₹0, so the ₹75 entry slippage
   is 0.02 a unit on a 3,175-unit lot; one tick (0.05) on one leg is ₹159. The two live boxes
   expected ₹786 and ₹1,039, about 1.2 to 1.6 ticks a leg. A per-unit gate or slippage would make
   a box clear a set number of ticks a leg whatever the lot.
2. **No same-price retries in live.** 0 of 14 filled today, as on 2026-09-25. With
   `retry_attempts` 0, a missed leg goes straight to a fresh quote. (This reverses my advice of
   2026-10-02 to keep 2; the live evidence is against it.)
3. **Proof that a level trades before entering on it,** for example the quoted touch within a few
   ticks of the leg's last trade and a trade in the last N seconds. It is a freshness rule, which
   the "no age-based rejection" rule forbids today (rule 6), so it is the operator's to decide.
4. **Stock options out of live** until one of the above is in place, or index options only. The
   paper session shows edges on stock options that live did not deliver twice now.
5. **Journal the quoted levels.** The entry record keeps each leg's turnover but not the quoted
   price, quantity and quote time, so this report cannot say whether Dhan's quote was a second
   old or showed orders that never trade.
