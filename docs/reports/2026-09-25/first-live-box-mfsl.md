# The first live box: MFSL 1420/1440 — algo_engine_2, 2026-09-25

**Result at Dhan:** flat, about ₹220 down before charges (₹353.70 with them).
**Result in the engine:** stuck "unwinding", ₹58,300 held, until the fixes in `412a546`
read it back at the next restart.

## What happened (IST)

Box `2026-09-25-000108`: MFSL 1420/1440 long, 400 units, product INTRADAY.

| time | leg | Dhan's book |
| --- | --- | --- |
| 13:00:01 | e0, buy 94240 | TRADED 400 @ 31.55 |
| 13:00:01 | e3, sell 94241 | TRADED 400 @ 9.65 |
| 13:00:01 | e1, e2 | placed; later CANCELLED, 0 filled |
| 13:00:03 | rewind | cancels of e0 and e3 refused: "Order Has Traded" (DH-906) |
| 13:00:03 | u10, sell 94240 | TRADED 400 @ 31.15 |
| 13:00:03 | u13, buy 94241 | TRADED 400 @ 9.80 |

94240: bought 31.55, sold 31.15, −₹160. 94241: sold 9.65, bought 9.80, −₹60. Net position
zero on both. The operator's later close from the dashboard placed no order; the account was
already flat. Live Trading was switched off at 13:05.

## What went wrong in the engine

1. **Postbacks arrive out of order.** For e0 and for u13, Dhan sent TRADED 400 and then
   PENDING 0 within the same second. Phase 3 treated a backwards move within one push source
   as a conflict and stopped deriving the leg.
2. **A postback carries no average price** (`averageTradedPrice: 0.0`), so it can never price a
   fill. Only the rewind's refused cancels read e0 and e3 back; nothing read the unwind legs.
3. **The order socket speaks camel case:** `{"Data":{"orderNo":…,"txnType":…,"status":…},
   "Type":"order_alert"}`. The reader expected the documented capitals and dropped every alert.
4. **A restart forgot live boxes in flight;** the in-flight order that finishes a box lives in
   memory only.

## What changed (`412a546`)

- A push that goes backwards is stale; only a read's backwards move is a conflict.
- A fill a push cannot price is read back from Dhan at once, in every phase.
- The socket reader takes camel-case and capital keys.
- At execution open, every working leg of a live box is read back; an unwind whose legs are
  final finishes. `finish_unwind` now needs only the rate card.

Each was tested on the captured sequence and failed with its fix undone.

## Verified after the deploy

At the `0.1.1-dev.315` restart the engine made two reads, found u10 and u13 traded, and finished
the box flat: unresolved 0, unwinds flattened 1, the ₹58,300 released.
