# The live order cycle: decisions, design and build plan

Written 2026-09-25. It gathers in one place what the operator decided for live execution
(item 10 of the sixteen, handoff §6e) and the plan for building it. Where this document
and the handoff disagree, the handoff wins; §6e, §6f and §6g there are the record this
document condenses. The vendor facts come from the operator's answers, which were checked
against Dhan's v2 pages and its official Python client (handoff §6g).

**Live placement is unlocked (2026-09-25, on the operator's instruction).**
`Environment.live_execution_built` is `true`; the Live Trading switch alone decides each new
entry and starts off. Handoff §6h records what the operator waived and what stands.

## 1. Where it stands

| phase | scope | state |
| --- | --- | --- |
| 1 | wire values and the multi-margin request shape | built: `2f32733`, `be1c929` |
| 2 | position policy: all or none, thresholds in the profile, carry overnight never past expiry, expired held legs | built: `49850f2`, `d264650`, `9a9fff2`, `1dc0cc7` |
| 3 | order updates: readers, fill identity, the order WebSocket | built: `de31879`, `fadf9fb`; the socket's endpoint and login verified by the live sessions of 2026-09-25 and 2026-10-05 (UPD-9, row 32) |
| 4 | the live lifecycle behind a paper/live seam | built; unlocked 2026-09-25, the switch decides: `2388d22`, `b9e1d98`, `f4feaff` |
| 5 | margin truth: exact pre-trade margin, `/fundlimit`, per-box margin keys | built: `4d9fd17`, `e824ded`, `28210cd` |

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
- **Failed-leg retry during an entry** (operator, 2026-09-25). It is the one exception to
  "a rejected leg rewinds at once", and it is described in §3a.
- **Rate limits.** Orders are paced at 10/s, 250/min, 1,000/h and 7,000/day. A slicing
  call is metered as one request, and each child order counts against daily capacity.
  Freeze quantity comes from the instrument master.

## 3a. Retrying a leg that could not fill

**What Dhan documents** (read 2026-09-25 from dhanhq.co/docs/v2):
- Order statuses: `TRANSIT` (did not reach the exchange), `PENDING`, `REJECTED` (by
  broker or exchange), `CANCELLED` (by user), `PART_TRADED`, `TRADED` and `EXPIRED`.
- Order reads carry `omsErrorCode` and `omsErrorDescription` ("in case the order is
  rejected or failed"). The order WebSocket carries `ReasonDescription` ("order rejection
  reason"), and a leg's `TradedQty` and `RemainingQuantity`.
- The API's own error envelope uses codes `DH-901` to `DH-910`.
- Dhan does **not** list which `omsErrorCode` values mean "cannot be filled". Those are
  captured live (§7) before the classifier widens.

**When a leg counts as failed to fill.** While a box's entry is still open, a leg reaches
a terminal state with less than its full quantity filled:

| outcome | retryable? |
| --- | --- |
| `EXPIRED`, filled below quantity (an IOC or DAY order that ended unfilled) | yes |
| `CANCELLED` that the engine did not request | yes |
| `REJECTED` whose code or reason names an unfillable price or book (price band or range, circuit, DPR, LPP, price or market protection, liquidity, no counterparty) and no refusal | yes |
| `REJECTED` that names a refusal (margin, funds, account, ban or restriction, whitelist or static IP, invalid, freeze, lot or tick size, token, physical delivery), even beside a price phrase | no: rewind at once |
| `REJECTED` with no reason, or one on neither list | read the order back from Dhan first; still unexplained, rewind |
| `DH-906` at placement whose detail names an unfillable price, and no refusal | yes |
| `DH-901`, `DH-902`, `DH-903`, `DH-905`, `DH-906`, `DH-907` on placement | no: rewind at once |
| `DH-904` rate limit | yes, once the pacer grants again |
| `DH-908`, `DH-909`, a timeout, or `TRANSIT` with no later state | **never retried blind**: the first order may exist, so it is read over REST by correlation id first, and treated as unknown until it is |

**When the retry happens.** The box's net is recomputed from the confirmed fills of the
filled legs and the current book for the failed legs, priced at a fresh walked limit. If
that net is at least `execution.retry_percent` of the expected net at the signal, only the
failed legs' unfilled quantity is placed again. With ₹1,000 expected, a 90% retry share
retries while the box would still earn ₹900.

- The retry share sits above the poll share, which sits above the rewind share. With the
  operator's numbers that is 90 > 80 > 10.
- Each retry is a new order with its own correlation id (the attempt number is part of
  it). It is journaled like any leg, deduplicated by cumulative state, and paced at
  `Critical`.
- Retries are capped by `execution.retry_attempts` per leg, an operator-set profile
  setting with no invented default.
- If the recomputed net falls below the retry share, or the attempts run out, the box
  rewinds: working remainders are cancelled and filled legs reversed.
- Margin stays reserved throughout.
- The retry lives in the shared lifecycle, so paper exercises it too: a paper leg that
  cannot fill at its limit is retried at the new touch under the same rule.
- It applies to entries only. Exits keep today's rule: a processed attempt that is still
  open is signalled afresh.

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
   A new profile starts at a 120% pad (replaced on 2026-09-29: the pad at 100, decisions §21; the
   console's starter follows since 2026-10-27).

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
- G4.5 `live_execution_built` stayed `false` through the build; the operator set it `true`
  on 2026-09-25.
- G4.6 The failed-leg retry of §3a:
  - a classifier over status, `omsErrorCode` / `ReasonDescription` and the `DH-9xx` codes;
  - the recomputed-net check against `execution.retry_percent`;
  - the attempt cap `execution.retry_attempts`, validated so that retry > poll > rewind;
  - console fields for both settings;
  - tests for every row of §3a's table, including "a network error is never retried
    blind".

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
| 3a | The exact `omsErrorCode` / `ReasonDescription` values Dhan returns when a leg cannot fill (price band, no liquidity, IOC unfilled) | the one-lot capture, plus one deliberately unfillable IOC leg |
| 14 | The whitelisted IPv4 is the trading box's egress IP | manual, on Dhan's dashboard |

`live_execution_built` becomes `true` only after all of these:
- 10 and 11, and 17 confirmed live;
- the three-way race and the WebSocket tail tested;
- a forced partial or rejection rewind that returns the book flat;
- 14 confirmed;
- one full paper session through the live state machine.

13 is needed only if MARKET/IOC entries are enabled. Enabling live trading is then the
operator's separate act.

**The operator's rulings of 2026-09-25** (handoff §6h has the evidence):
- **11:** no hand-placed one-lot order; `--order-wire` is removed and the first live session
  is the capture.
- **17:** accepted on thousands of live rotation calls with none failing and 53 exact calls.
- **14:** the egress IP matches `DHAN_STATIC_IP`; the dashboard whitelist is the operator's.
- **The full paper session:** waived; earlier versions ran full sessions.
- **10:** no longer decides fill identity since Phase 3; `--order-reads` stays the operator's
  to run.

Still to settle in the first live session: the stream endpoint (`--order-stream` probes it
first), the three-way race and the tail, and a rejection rewind that returns the book flat.
The operator unlocked live on 2026-09-25 without waiting for them: `live_execution_built`
is `true`, and the Live Trading switch, off until the operator turns it on, decides.

## 8. Still open

- **Three things Phase 5 inferred, for a live call to confirm:**
  - Two buckets are inferred: the exact stage paces `margincalculator` at Critical in the
    Non-Trading bucket, and `/fundlimit` is paced as Non-Trading.
  - Whether `/margincalculator/multi` with `includePosition` and `includeOrder` true returns
    the marginal requirement for an account that already holds boxes is unconfirmed.
  - The exact call times out after 3 s. On a timeout the cached reservation stands.

- ~~**The order stream's endpoint and login**~~ (plan §0a row 32) came from Dhan's Python client,
  not a page in the repository: `wss://api-order-update.dhan.co` and `LoginReq` with
  `MsgCode` 42. The live sessions of 2026-09-25 and 2026-10-05 verified both (UPD-9, row 32, the
  operator, 2026-10-29), and the constant is `ORDER_STREAM_URL`, its `-unverified` label removed
  (the Dhan library's D8).
- **`execution.order_stream_tail_ms`** needs the operator's value on every saved profile;
  until then that profile evaluates nothing.

- ~~**Filled but below the gate**~~ (plan §0a row 27): decided 2026-09-25 and built in
  `b076d05`. It is missed and unwound at once.
- **A two-second minimum hold** (`899c0ea`, `exits.minimum_hold_ms`): no box closes on its
  merits sooner. Drains, kills and the expiry guard never wait.
- **Dhan's postbacks are blocked by Cloudflare** on algo_engine_2: Bot Fight Mode challenges
  them, and the `console` Access application covers `/dhan/*`. Handoff §6h has the two
  dashboard changes, and the unbuilt secret path the public endpoint needs before live.
- **The `/dhan` Bypass application** for `console.gtsalgoresearch.online` is the
  operator's to create in Cloudflare Access, together with turning Bot Fight Mode off
  (handoff §6h). The consent callback already completes through the sidecar.
- **The retry settings.** `execution.retry_percent` (90 in the operator's example) and
  `execution.retry_attempts` exist since `f4feaff` and need the operator's values on every
  saved profile. Neither gets a default.
- **An unknown leg after a restart.** Pending boxes live in the executioner's memory. A
  process that restarts while a live leg is working replays the box as establishing and
  unresolved; it is the operator's to reconcile, as any unresolved box is.
- ~~**algo_engine_2's `DATABASE_URL` is empty.**~~ Fixed on 2026-09-25; Postgres connected
  and the collector is current.
