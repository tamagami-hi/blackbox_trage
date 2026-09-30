# The day's close and Dhan's charges — plan, 2026-09-29

**Status: decided by the operator on 2026-09-29. §2, the close, built on 2026-09-30 (`b79a892`, handoff §6au); §3, the charge check, built the same day (`3ab1d1d`, handoff §6aw).** Plan §0a rows 1, 33, 67, 68 and 69;
handoff §6ad. It replaces the 15:00 close recorded earlier the same day.

## 1. Decisions

| # | decision | by |
| --- | --- | --- |
| 1 | **No new entries after 15:10.** | operator (row 68) |
| 2 | **Every box closed by 15:20:** the profile's close-by at 15:20 starts the drain, five minutes before Dhan's 15:25 square-off. | operator (rows 33, 67) |
| 3 | **The engine's own stop stays at 15:30.** NSE's 15:40 close needs no change, because trading ends by 15:20. The console's market label shows NSE's hours. | build (row 67) |
| 4 | **`DHAN_INTRADAY_SQUARE_OFF_MINUTE` becomes 15:25,** Dhan's documented time, so an intraday close-by of 15:20 passes validation. | build |
| 5 | **Charges are checked against what Dhan actually charged.** Dhan's API publishes no rate table, so the engine keeps pricing on the card of published rates, and reconciles it against the charges Dhan reports on each live trade. | operator's instruction; the design is the build's (row 69) |

## 2. The close

**The day's clock:**

| time (IST) | what happens | set by |
| --- | --- | --- |
| 15:10 | no new box is proposed | profile, new setting (operator's value) |
| 15:20 | every box still open is drained | profile's close-by (operator's value) |
| 15:20 | auto start's own entry stop | engine (unchanged) |
| 15:25 | Dhan squares off intraday derivatives | Dhan |
| 15:30 | the engine stops, with its last-resort drain | engine (unchanged) |
| 15:40 | NSE's derivatives market closes, since 2026-08-03 | NSE |
| 15:43 | the feed closes | engine (unchanged) |

**The entry stop, new:**
- A profile setting (named by the build, for example `execution.entries_stop_ist_minute`). From
  that minute no new box is proposed. The operator's value is 15:10.
- **Validation:** inside the session, and at or before the close-by.
- **Saved profiles without it** load with it equal to their close-by, which is today's behaviour.
  That is the profile's own value carried over, not an invented default.
- **It stops new boxes only.** A box already entered keeps its retries, rewinds, fail-safe and
  unwinds, and exits on merit until the close-by.

**The close-by, unchanged in meaning:**
- `execution.close_by_ist_minute`: from that minute every box still open is closed as a drain,
  unless overnight carry keeps it. The operator's value is 15:20.
- "All closes by 15:20" is read as the drain starting at 15:20. A drain takes seconds, which
  leaves five minutes before Dhan's 15:25. If the operator wants every box already closed at
  15:20, the close-by moves earlier.

**The square-off constant:**
- 15:18 becomes 15:25, Dhan's support page's time for intraday index and stock derivatives since
  NSE's closing auction session.
- The validation keeps its 5-minute lead (`MIN_ENTRY_STOP_LEAD_MINUTES`), so an intraday close-by
  may be as late as 15:20.

**The console:**
- Trade Controls shows both minutes in the execution group.
- The market label reads NSE's 09:15–15:40, and the engine's own stop stays labelled 15:30.

**Until it is built:**
- Setting the close-by to 15:10 stops entries and closes every box from 15:10: earlier than
  decided, never later.
- Today's validation allows an intraday close-by up to 15:13.

## 3. Dhan's charges

**What Dhan offers** (DhanHQ v2 documentation, read 2026-09-29):
- **No endpoint returns a table of charge rates.**
- The single-order margin calculator returns an estimated `brokerage` for that one order. The
  multi-order one, which the engine uses, does not.
- **Trade History,** `GET /v2/trades/{from-date}/{to-date}/{page}`, returns each executed trade
  with what Dhan charged on it:

  | field | head |
  | --- | --- |
  | `brokerageCharges` | brokerage |
  | `stt` | STT |
  | `exchangeTransactionCharges` | exchange transaction charge; IPFT has no field of its own and is taken to be inside it |
  | `sebiTax` | SEBI's fee |
  | `stampDuty` | stamp duty |
  | `serviceTax` | GST |

  It carries `orderId`, `tradedQuantity` and `tradedPrice` too, so each trade can be matched to
  a leg and repriced on the card.

**Decided:**
- **Pricing stays on the card,** the published rates (0.15% STT on sales, 0.03503% NSE
  transaction charge, 0.0005% IPFT, 0.0001% SEBI, 0.003% stamp duty on buys, ₹20 an order, GST
  at 18%). A charge that exists only after a trade cannot price the decision to make it.
- **Reconciliation:**
  - After each live box closes, and once after the 15:30 stop, the engine reads the day's trade
    history. It is a Non-trading call on the background runtime.
  - It matches the trades to the box's legs by `orderId`, and compares each head with the card's
    charges on the same fills.
  - A head matches when the difference is within rounding: STT to the rupee, the rest to the
    paise.
- **On Trade Controls:** the "Statutory charges" panel's line "published rates, not yet
  reconciled against a contract note" becomes the result:
  - the orders compared, and since when;
  - each head's engine and Dhan totals, and the difference;
  - the rate Dhan's charges imply.
- **The card stays the operator's.** The engine never rewrites it. When a head differs beyond
  rounding, the panel shows the implied rate, and the operator updates the card.
- **Paper boxes** have nothing to reconcile.

**Unknown until the first live day:**
- whether Trade History includes today's trades before the day ends. A trade not yet reported is
  shown as waiting, and read again at the next read;
- whether brokerage is booked on one trade of an order or spread across its fills, so heads are
  compared per order, summed over its trades.

## 4. Build order and tests

**Order:** both join step 2 of the combined order
([twenty-level-sockets-metrics-and-trust-plan.md](../../plans/next/twenty-level-sockets-metrics-and-trust-plan.md)
§8), with the hedge-first safety items. The reconciliation comes before the small live test
(row 65), so the test's first trades close row 1.

**Guards,** each watched failing with its fix undone:
- no proposal from the entry stop onwards, while a box already open still exits on merit;
- a saved profile without the entry stop loads it equal to its close-by;
- an entry stop after the close-by is refused;
- an intraday close-by of 15:20 passes and 15:21 is refused;
- trades are matched to legs by order id and summed per order;
- a head within rounding matches, and one beyond it shows the implied rate;
- a trade Dhan has not reported yet waits;
- the panel's line in each state.
