# The live order cycle: decisions, design and build plan

Written 2026-09-25. It gathers in one place what the operator decided for live execution
(item 10 of the sixteen, handoff §6e) and the plan for building it. Where this document
and the handoff disagree, the handoff wins; §6e, §6f and §6g there are the record this
document condenses. The vendor facts come from the operator's answers, which were checked
against Dhan's v2 pages and its official Python client (handoff §6g).

**Nothing here places a live order.** `Environment.live_execution_built` stays `false`
until §7's unlock gate is met, and enabling live trading is a separate operator action.

## 1. Where it stands

| phase | scope | state |
| --- | --- | --- |
| 1 | wire values and the multi-margin request shape | built: `2f32733`, `be1c929` |
| 2 | position policy: all or none, thresholds in the profile, carry overnight never past expiry, expired held legs | built: `49850f2`, `d264650`, `9a9fff2`, `1dc0cc7` |
| 3 | order updates: readers, fill identity, the order WebSocket | not built |
| 4 | the live lifecycle behind a paper/live seam | not built |
| 5 | margin truth: exact pre-trade margin, `/fundlimit`, per-box margin keys | not built |

## 2. The flow

```
Selector ── strike windows on its own timer (selector.refresh_ms)
   │
Margin Sense ── one cached figure per exact box, touch prices only (§5.4)
   │           a box passes only on its own measured, fresh, affordable key
Watcher ── prices what passed; reserves the cached margin at the signal;
   │       moves the box to tracking, where only its exit is evaluated
Exact margin stage ── /margincalculator/multi, includePosition + includeOrder
   │                   true; aborts the box if the exact figure exceeds headroom
Executioner ── places the legs one at a time, buys first, with the leg gap;
   │           never blocks on a confirmation
   ├─ Live Order Update WebSocket ─┐
   ├─ Postback (/dhan/order-updates) ┼─ race: first newer cumulative state wins
   └─ REST GET /orders/{id} ────────┘  fallback, triggered by the poll threshold
   │
Fund-state reconciliation ── GET /v2/fundlimit once every leg is terminal;
                             the broker's figure wins
```

The Executioner alone releases margin and applies realised P&L to the authoritative
margin, and only after the broker has confirmed the box.

## 3. Execution decisions (settled)

- **Wire values.** `quantity` and `price` are JSON numbers, as Dhan's client sends them.
  A MARKET order sends `price: 0.0`; market price protection may still bound it. Entries
  use limit or aggressive-limit orders; a market order is a drain exit only.
- **Cancel.** `DELETE /orders/{id}` returns 202 `{orderId, orderStatus: "CANCELLED"}`. It
  cancels only the remainder: filled quantity has to be reversed by its own order.
- **Fill identity.** A fill is a monotonic rise in an order's cumulative filled quantity.
  Its identity is `order_id:cumulative_qty`. Its price is
  `(new_avg × new_qty − old_avg × old_qty) / (new_qty − old_qty)`, in exact integer money.
  A quantity that moves backwards or conflicts stops derivation, and the order is
  reconciled over REST. `exchangeTradeId` is not depended on.
- **Update fields.**
  - WebSocket: `OrderNo`, `CorrelationId`, `Status`, `ExchOrderNo` are strings;
    `Quantity`, `RemainingQuantity`, `TradedQty` are integers; `Price`, `TradedPrice`,
    `AvgTradedPrice` are read as decimals.
  - Postback: `orderId`, `correlationId`, `orderStatus` and `filled_qty`; it carries no
    average price.
  - GET: `filledQty`, `remainingQuantity`, and `averageTradedPrice` read as a decimal.
  - None of the three carries any margin field.
- **The order WebSocket's lifetime.** It opens with an execution cycle and stays open
  while any tracked order is in flight. When the last one is terminal, a configurable tail
  starts, and a relevant late update resets it. The socket closes only when the tail
  expires with nothing active. Another box in flight keeps the same socket. The tail is a
  profile setting with no invented default.
- **All or none, with two thresholds and no timers.** While any leg of a box has no
  broker update, its live P&L is recomputed: the expected net from confirmed fills plus
  the current touch for unconfirmed legs. That figure is compared as a share of the
  expected net at the signal.
  - At `execution.confirmation_poll_percent` of that net left, the legs are read over
    REST. With ₹1,000 expected, 80% reads at ₹800.
  - At `execution.rewind_percent`, the box is rewound: working remainders are cancelled
    and filled legs reversed. 10% rewinds at ₹100.
  - The rewind share sits below the poll share.
  - A leg the broker rejects rewinds the box at once, with no threshold.
  - Margin stays reserved until the Executioner confirms the box is flat.
  - The closing race uses the same three sources, with the thresholds off.
- **Rate limits.** Orders are paced at 10/s, 250/min, 1,000/h and 7,000/day. A slicing
  call is metered as one request, and each child order counts against daily capacity.
  Freeze quantity comes from the instrument master.

## 4. Position decisions (built in Phase 2)

- One lot per box, whose size differs by underlying. A per-unit threshold multiplies that
  lot size.
- A box passes overnight, never over expiry. At the session's end the active profile's
  `carry_overnight` holds open boxes or drains them. A box expiring that day is always
  closed, from the close-by time onwards. A kill or a manual stop closes everything.
- The day's universe retains the contracts of every box that holds exposure. A held leg
  past its expiry is a broker-settled box for the operator to reconcile. The engine never
  marks it flat by itself.

## 5. Margin decisions

1. **Truth comes from funds, never from order updates.** After a box is terminal, read
   `GET /v2/fundlimit` and rebase the authoritative available margin to `availabelBalance`
   (Dhan's spelling). Keep `utilizedAmount` beside it, along with `sodLimit`,
   `collateralAmount`, `receiveableAmount`, `blockedPayoutAmount` and
   `withdrawableBalance`. The broker wins a disagreement. `authoritative += cached − actual`
   has no documented input and is not used. A before/after delta may later be recorded as
   an *observed* account delta, never as a per-box figure Dhan supplied.
2. **Keep them apart.** Per box: cached, exact and reserved. Per account: broker
   available, broker utilised and last reconciliation.
3. **Exact pre-trade margin** runs as its own stage between the Watcher and the
   Executioner, never inside the Executioner, with `includePosition` and `includeOrder`
   true.
4. **The rotating table is keyed per exact box.** A key is (underlying, expiry, lower
   strike, upper strike, direction, product), inside the selector's band, priced at the
   touch only, with no depth. The count follows the band:

   | band | strikes | boxes per underlying | keys for 215 underlyings |
   | --- | --- | --- | --- |
   | ±1 | 3 | 6 | 1,290 |
   | ±2 | 5 | 20 | 4,300 |
   | ±3 | 7 | 42 | 9,030 |

5. **Margin is never linear.** One box's or width's margin is never scaled or interpolated
   from another's, whatever a measurement shows.
6. **The request shape** is `scripList`, `includePosition`, `includeOrder`, with no
   `orderType`. It is paced as Non-Trading at 20/s, labelled an inferred classification.
   A new profile starts at a 120% pad.

## 6. The build plan

Every phase lands as reviewed commits on `main`, pushed only when its checks pass (CLAUDE.md
lists them). Each guard is proven by reinstating its bug.

**Phase 3 — order updates**
- G3.1 A typed Live Order Update reader.
- G3.2 A typed Postback reader. It replaces the field picking in `collector/postbacks.rs`
  that serves `/dhan/order-updates`.
- G3.3 A typed GET order reader in `dhan_api/orders/reads.rs`.
- G3.4 Cumulative fill identity, with tests for partial fills, duplicates, out-of-order
  updates and backwards quantities.
- G3.5 The order WebSocket client and its tail. If the endpoint or auth cannot be confirmed
  from the repository, build it against a trait with a local test server, label it
  `-unverified`, and add an §0a row.

**Phase 4 — the live lifecycle, still locked**
- G4.1 Place and cancel through the pacer at `Critical`, tested against a local axum mock
  of Dhan.
- G4.2 A `Placer::{Paper, Live}` seam in `execution/driver`. The live arm journals
  `Dispatched`, places the order, then journals `Acknowledged` with the real reference or
  leaves the leg unknown. It returns without deciding the box; paper is unchanged.
- G4.3 `Command::BrokerUpdate`, fed by the WebSocket and the postback racing, and
  deduplicated by cumulative state.
- G4.4 Enforce the two thresholds and the rejection rewind (§3). Establishment, abort and
  rewind reuse `finish_entry` and `finish_exit`.
- G4.5 `live_execution_built` stays `false`.

**Phase 5 — margin truth**
- G5.1 The exact pre-trade margin stage.
- G5.2 The `/fundlimit` reader and fund-state reconciliation after every terminal box.
- G5.3 The per-box and per-account figures, shown in the console.
- G5.4 Per-box margin keys at the touch, replacing the per-width representative pair in
  `margin/table.rs` and `margin/filter.rs`. The margin document's §4 and §9 are updated
  with it.

## 7. What only live evidence settles, and the unlock gate

| # | question | how |
| --- | --- | --- |
| 10 | Does `exchangeTradeId` repeat the order id? | `cargo run -- --order-reads` |
| 11 | Ack boundary (`TRANSIT` versus exchange), rejection shape, update order, average against contract note, tariffs | one one-lot live order |
| 13 | MARKET/IOC on thin far strikes | only if those entry paths are ever enabled |
| 17 | The multi-margin keys against the live server | one authenticated call |
| 18 | Does `totalMargin` include premium? | one call on a long box |
| 14 | The whitelisted IPv4 is the trading box's egress IP | manual, on Dhan's dashboard |

`live_execution_built` becomes `true` only after all of these:
- 10 and 11, and 17 confirmed live;
- the three-way race and the WebSocket tail tested;
- a forced partial or rejection rewind that returns the book flat;
- 14 confirmed;
- one full paper session through the live state machine.

13 is needed only if MARKET/IOC entries are enabled. Enabling live trading is then the
operator's separate act.

## 8. Still open

- **Filled but below the gate** (plan §0a row 27): hold or unwind a box whose four legs
  filled but whose net from the fills misses the entry gate. The operator will define it.
- **The `/dhan` Bypass application** for `console.gtsalgoresearch.online` is the
  operator's to create in Cloudflare Access. Until it exists, Dhan's consent and postbacks
  to that box stop at the Access login.
- **algo_engine_2's `DATABASE_URL` is empty.** The operator authorised the fix for the
  06:30 run on 2026-09-25.
