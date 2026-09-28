# Order prices: LIMIT, AVERAGE, and whose price an order uses — as built, 2026-09-28

The execution view shows two prices per leg: **LIMIT** and **AVERAGE**. This explains both, and
answers whether an order goes out at Dhan's REST quote or at the websocket's price. Read from
the source at `1e4ba98`; algo_engine runs `0.1.1-dev.329`, which has the same logic.

## Whose price

**Dhan's REST quote sets the price of every order; the websocket only finds the box.**

1. The watcher evaluates every box on the websocket feed's book and proposes the best one.
2. The pre-trade stage (`margin/exact.rs`, `margin/confirm.rs`) reads `/v2/marketfeed/quote`
   for the box's four legs and re-prices the box with the evaluator's own maths:
   - each leg is walked on Dhan's book for the box's quantity, with the profile's depth pad;
   - each leg's **limit** is set from that walk, plus any aggressive ticks;
   - each leg's reference turnover and the box's expected net are recomputed;
   - each leg carries Dhan's book, which a paper fill uses;
   - a box that misses its gate at Dhan's prices is refused and never reaches the executioner.
3. The executioner journals those limits and sends them (live) or fills against Dhan's book (paper).

Retries, unwinds and exits are re-priced the same way. If Dhan's quote cannot be read, an entry,
a retry or a merit exit is refused or rewound; a forced exit or an unwind still goes, on the
feed's prices.

## LIMIT

The worst price the leg accepts: the price of the deepest level the walk needed on Dhan's book,
after the depth pad thinned each level, plus any aggressive ticks for aggressive-limit orders.
Live, this is the `price` sent to Dhan; the exchange fills at the best available price up to it.

## AVERAGE

What the leg actually filled at:
- **live:** Dhan's traded average for the order;
- **paper:** the paper fill walks Dhan's quoted book from the best level and takes only prices
  within the limit (`execution/paper.rs:70`), so the average can only equal the limit or be
  better. It walks the book **without** the pad, so it usually fills at the first level.

So LIMIT and AVERAGE differ when the padded walk needed a deeper level than the real book did.
MIDCPNIFTY `2026-09-28-000001` (120 units):

| leg | side | limit | average | why |
| --- | --- | --- | --- | --- |
| K1 CE | sell | 96.85 | 96.90 | the padded walk reached 96.85; the first bid, 96.90, covered 120 |
| K2 CE | buy | 71.35 | 70.95 | the padded walk reached 71.35; the first ask, 70.95, covered 120 |
| K2 PE | sell | 68.15 | 68.15 | one level was enough either way |
| K1 PE | buy | 57.05 | 57.05 | one level was enough either way |

The expected net at entry is priced on the padded walk, and the realised net on the averages.
That is one reason a box can realise more than it expected.
