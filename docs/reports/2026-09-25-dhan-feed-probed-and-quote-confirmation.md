# Dhan's feed probed, and every order confirmed on Dhan's quote — algo_engine_2, 2026-09-25

**Question:** the live boxes of the afternoon (see
[live-boxes-legged-on-dead-strikes](2026-09-25-live-boxes-legged-on-dead-strikes.md)) legged
because one strike's quotes were not executable. Is Dhan's websocket stale, is the engine, and
should validity be DAY instead of IOC?

## What was measured (read-only, no order placed)

| probe | time (IST) | result |
| --- | --- | --- |
| Engine counters | 15:07 | 4,945 subscribed, all seen at least once; 790 contracts and 1,275 packets updated per second; oldest book 78 minutes; 0 unrouted, 0 malformed, 12 length mismatches still parsed; 18% CPU on two cores |
| Own socket, 12 contracts, 75 s, REST quote every 1.5 s | 15:08 | 600 REST samples; the socket's top of book matched every one; depth-only packets (no new trade) arrive |
| Own socket, 4,730 contracts (the engine's load), 90 s | 15:11 | 102,254 packets (1,136 a second, the engine's rate); 712 of 720 REST samples matched; the other 8 were shown by the socket moments later, none never |
| Seven boxes the engine listed as profitable, priced at Dhan's REST quote | 14:32 | every one negative at the touch (−₹42 to −₹1,105 a lot). **Not decisive:** they had been detected up to 40 s earlier |
| Same-second check of a box the engine had just detected | 15:15 | none detected: the profile's 15:00 close-by had stopped entries |

## What it shows

- **Dhan's websocket is not stale**, at 12 contracts or at 4,730 on one connection. The 800–900
  contracts a second is how many change each second, not a subscription fault.
- **The engine's path was read again and holds:** routes by segment and id, Full packets replace
  the book, the snapshot copy (dirty list for the latest buffer, change stamps for a recycled
  one), the evaluator's leg order, the unwind and retry pricing from the current snapshot.
- **Not settled:** whether the engine's book ever differs from Dhan's in the same second, or
  whether Dhan's data (socket and REST alike) lags the exchange on thin strikes. The unwind that
  sold 57100 at 6.55 seventy-two times says one of them held a bid the exchange did not have for
  49 seconds. A same-second comparison of a box as the engine detects it settles it; it needs
  the market open and entries allowed.

## DAY or IOC

Keep IOC. The dead strike does not fill at those prices under either; under DAY the legs rest
at the exchange while the filled legs sit unhedged, the failed-leg retry never runs (a DAY leg
never ends), the rewind share reads the same book that showed the phantom, and a resting order
survives an engine restart. IOC answered within a second every time, which is what let the
engine get flat.

## What changed

1. **Dhan's quote before every order** (`src/margin/confirm.rs`, `src/dhan_api/quotes.rs`): the
   pre-trade stage reads `/v2/marketfeed/quote` for the box's four legs (Quote pacer, 1 a second)
   and re-prices with the evaluator's own maths:
   - an entry that misses its gate at Dhan's book is refused (`entries_refused_quote`); one that
     passes goes out at Dhan's prices, and paper fills against Dhan's book;
   - a retry that no longer holds its share becomes a rewind;
   - an unwind is priced on Dhan's bid, crossing to its deepest level when the book is thin;
   - an exit re-runs the exit decision on Dhan's book: a merit exit that no longer holds stays
     open (`exits_refused_quote`); a drain, kill or expiry exit always goes.
2. **Refuted boxes are held back** until a disputed leg's book moves: the refusal names the legs
   whose touch Dhan disagreed on, the executioner publishes it, and the watcher skips the box
   (`duplicate_refuted`, `exits_refuted`) and proposes the next best.
3. **The exchange refutes too:** a box that aborts with legs the exchange would not fill is held
   back the same way, so ADANIENT's second entry on the same dead strike cannot recur.
4. **Unwinds escalate:** each unwind attempt prices one tick deeper than the last
   (`plan::escalated`); the twelfth reaches the 6.00 that finally filled 57100.
5. **Paper and live apart:** the engine publishes a tally per mode from the journal (sent,
   established, settled, aborted, unwound, open, realised) and the trade page's day, all-time and
   per-day totals per mode; no figure adds the two. The console shows them in LIVE (red, "real
   money") and PAPER (teal, dashed, "simulated") blocks, and the close notice on Telegram splits
   them too.

## Tradeoffs

- One quote call a second is shared by entries, retries, unwinds and exits; draining ten boxes
  takes about ten seconds. A forced exit whose quote cannot be read still goes on the feed's book.
- If Dhan's data itself lags the exchange, the quote confirms the phantom; the unwind escalation
  and the exchange refutation are what still protect the account.
