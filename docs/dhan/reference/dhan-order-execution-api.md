# Dhan order execution: what the API actually allows

Date: 2026-09-22
Source: DhanHQ v2 documentation, read on the date above. No order was placed, so nothing
here is confirmed against a live response.
Status: reference for a later execution phase. This document is not an authorization to
build order placement.

## 1. Why this document exists

A box spread is four option legs that must all fill or all be unwound. Before any of that
can be designed, the exact set of order primitives the broker exposes has to be written
down, because the design is shaped by what is missing as much as by what is offered. The
short version: Dhan gives four order types, no basket endpoint, and one margin call that
understands hedges.

Nothing in this repository constructs orders today. `src/execution/` holds the postback
journal only. The `docs/algos/box_arbitrage/reference/arbitrage-engine/` files describe a different, earlier TypeScript
system and are not a description of Dhan's API.

## 2. The `orderType` enum

Four values, and that is the whole set. They appear on `POST /orders`,
`PUT /orders/{order-id}` and `POST /orders/slicing`.

| `orderType` | Required price fields | Common name |
| --- | --- | --- |
| `LIMIT` | `price` | limit |
| `MARKET` | none | market |
| `STOP_LOSS` | `price` and `triggerPrice` | SL-L, stop limit |
| `STOP_LOSS_MARKET` | `triggerPrice` | SL-M, stop market |

Everything else people call an order type in Indian broking is either a different field on
the same request or a different endpoint. Both are covered below.

## 3. The other axes on the same request

`POST /orders` body, from the v2 orders page:

| Field | Values | Notes |
| --- | --- | --- |
| `transactionType` | `BUY`, `SELL` | |
| `exchangeSegment` | `NSE_EQ`, `NSE_FNO`, `NSE_CURRENCY`, `BSE_EQ`, `BSE_FNO`, `BSE_CURRENCY`, `MCX_COMM` | index values 0,1,2,3,7,5,4 in the annexure |
| `productType` | `CNC`, `INTRADAY`, `MARGIN`, `MTF`, `CO`, `BO` | see the table below |
| `validity` | `DAY`, `IOC` | no GTC on this endpoint |
| `quantity` | int | in units, not lots |
| `disclosedQuantity` | int | docs ask for more than 30% of quantity |
| `price` | float | required by the schema even for `MARKET` |
| `triggerPrice` | float | conditionally required, for SL-M and SL-L |
| `afterMarketOrder` | bool | |
| `amoTime` | `PRE_OPEN`, `OPEN`, `OPEN_30`, `OPEN_60` | conditionally required when AMO is set |
| `boProfitValue` | float | bracket order target, as a price change |
| `boStopLossValue` | float | bracket order stop, as a price change |
| `correlationId` | string, max 30 chars | our own tag; see §6 |
| `dhanClientId` | string | required on every request |

Product types, from the annexure:

| `productType` | Meaning | Applies to a box on `NSE_FNO`? |
| --- | --- | --- |
| `CNC` | cash and carry, equity delivery | no |
| `INTRADAY` | intraday for equity, futures and options | yes |
| `MARGIN` | carry forward in futures and options | yes |
| `MTF` | margin trading facility, equity | no |
| `CO` | cover order | intraday only |
| `BO` | bracket order | intraday only |

The annexure states plainly that CO and BO are valid only for intraday.

Response to a successful placement is `{ "orderId": "112111182198", "orderStatus": "PENDING" }`,
with `orderId` documented as a **string**. The status set on the placement, modify and
cancel replies is six values, not three: `TRANSIT` (Dhan holds it, the exchange has not seen
it), `PENDING`, `REJECTED`, `CANCELLED`, `TRADED` and `EXPIRED`. The order book and
`GET /orders/{order-id}` add `PART_TRADED`, making seven there.

**Correction, on a re-read of the orders page on 2026-09-23.** An earlier revision of this
section recorded only `TRANSIT`, `PENDING` and `REJECTED`. That was an incomplete reading of
the same page, not a change by the vendor. A reply carrying a status outside the documented
set must therefore not be treated as an error — the set has already been mis-read once.

**The page's own samples contradict its own schema on types.** `quantity` is documented
`int` and `price` `float`, while the modify sample sends `"quantity":"40"` and
`"price":"3345.8"` as JSON strings, and the slicing sample sends `"price":""` and
`"triggerPrice":""` as empty strings for fields it is not using. This is the same
string-or-number trap already found on `/margincalculator/multi`, on the request side this
time. This repository sends numbers as numbers per the schema, and `--order-wire` (removed 2026-09-25, handoff §6h) printed the
exact bytes so a live call can settle it.

Errors come back as `{ "errorType": "", "errorCode": "", "errorMessage": "" }` — the sample
on the v2 index page is literally all-empty, so the shape is documented and the contents are
not. On the order book, a rejection reason appears instead as `omsErrorCode` and
`omsErrorDescription`, which is the pair reconciliation has to read.

## 4. The order families, by endpoint

These are separate APIs, not values of `orderType`. Each has its own constraints, and
three of the four cannot express a box.

### 4.1 Plain orders — `/orders`

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/orders` | place |
| PUT | `/orders/{order-id}` | modify a pending order |
| DELETE | `/orders/{order-id}` | cancel a pending order |
| POST | `/orders/slicing` | split an over-freeze-limit F&O quantity into several orders |
| GET | `/orders` | the day's order book |
| GET | `/orders/{order-id}` | one order's status |
| GET | `/orders/external/{correlation-id}` | one order's status by our own tag |
| GET | `/trades` | the day's trade book |
| GET | `/trades/{order-id}` | fills for one order |

Placement, modification and cancellation require static IP whitelisting. The read
endpoints do not carry that note.

Modify accepts `orderType`, `quantity`, `price`, `triggerPrice`, `disclosedQuantity`,
`validity`, and a `legName` of `ENTRY_LEG`, `TARGET_LEG` or `STOP_LOSS_LEG` when the order
is a CO or BO.

`/orders/slicing` takes the same body as placement. It exists because the exchange sets a
per-contract freeze quantity; one request above that limit is rejected, and this endpoint
turns it into several compliant orders instead.

### 4.2 Super orders — `/super/orders`

Entry leg, target leg, stop loss leg and a trailing stop in one request:
`targetPrice`, `stopLossPrice`, `trailingJump`. Legs are addressed by
`ENTRY_LEG`, `TARGET_LEG`, `STOP_LOSS_LEG`; cancellation is per leg.

Tighter than plain orders: `orderType` is only `LIMIT` or `MARKET`, and `productType` is
only `CNC`, `INTRADAY`, `MARGIN`, `MTF` — no CO or BO. Once the entry is `TRADED`, only
the target and stop legs' prices and trail jump can be modified. Requires static IP
whitelisting.

Two extra order statuses exist for this family: `CLOSED` once both entry and exit are
placed, and `TRIGGERED` when a target or stop leg fires.

**Not usable for a box.** A super order describes one instrument with its own exit legs.
Four legs of a box are not an entry with a target.

### 4.3 Forever orders (GTT) — `/forever/orders`

`orderFlag` is `SINGLE` for a plain standing order or `OCO` for one-cancels-other, in
which case `price1`, `triggerPrice1` and `quantity1` carry the second leg.

**Not usable for options.** On create, `productType` is documented as `CNC` or `MTF` only.
Note the docs are internally inconsistent here: the create request lists `orderType` as
`LIMIT` or `MARKET` while modify also accepts `STOP_LOSS` and `STOP_LOSS_MARKET`, and the
list response describes `orderType` as `SINGLE`/`OCO` and `productType` as
`CNC | INTRADAY | MARGIN | CO | BO`. Treat the create-request table as authoritative and
verify before relying on any of it.

### 4.4 Conditional triggers — `/alerts/orders`

Price or technical-indicator conditions (`comparisonType`, `indicatorName`, `operator`,
`timeFrame`, `frequency`) that fire an array of orders when met. Each order in the array
carries the same `orderType` set as a plain order.

**Not usable for options.** The page states support is limited to equities and indices.

## 5. What survives for a four-leg index box

Only `/orders`, and `/orders/slicing` when a leg exceeds its freeze quantity.

The usable envelope:

```text
exchangeSegment = NSE_FNO
productType     = MARGIN for carry forward, or INTRADAY
orderType       = LIMIT
validity        = DAY or IOC
```

`MARKET` is available but a box is priced off the touch; a market order on an option leg
surrenders the only thing the strategy earns. `IOC` is worth evaluating for legging: it
removes the resting-order risk that leaves two legs of a box filled and two open, at the
cost of a higher rejection rate. That is a strategy decision, not an API limit, and it is
out of scope here.

## 6. The gap that matters most: no basket placement

There is no multi-leg or basket order endpoint in v2. The order API is place, modify,
cancel, slice, and the read endpoints. A box is **four independent `POST /orders`**, each
returning its own `orderId`, each able to fill, partially fill, or be rejected on its own.

Consequences for a later execution design, listed so they are not rediscovered:

- Leg atomicity does not exist at the broker. Partial establishment is the normal failure
  mode and must be handled in our code.
- `correlationId` (max 30 chars, and note the docs give the allowed set as
  `[^a-zA-Z0-9 _-]`, which reads like an inverted character class and should be treated as
  "alphanumeric, space, underscore, hyphen" until tested) plus
  `GET /orders/external/{correlation-id}` is the documented way to recover a leg whose
  `orderId` we lost. That is the recovery path for a crash between placing and recording.
- Four placements are four requests against the rate limit. The limit is on a separate
  docs page and is not recorded here; check it before designing the submission path.
- Static IP whitelisting is a deployment prerequisite, not a code concern, but it gates
  the whole execution phase on the VPS.

## 7. Margin before placing

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/margincalculator` | margin for one order |
| POST | `/margincalculator/multi` | margin for several orders in one request |
| GET | `/fundlimit` | available funds |

The single-order call returns `totalMargin`, `spanMargin`, `exposureMargin`,
`variableMargin`, `availableBalance`, `insufficientBalance`, `brokerage` and `leverage`.

`/margincalculator/multi` takes a `scripList` with `includePosition` and `includeOrder`
flags. This is the one that matters: a box is hedged, so four gross single-leg margins
badly overstate the requirement. The docs mark the returned values indicative and valid
only for the current trading session, so the number cannot be cached across days.

The Python client release notes describe this as a multi-leg margin calculator with hedge
benefits, which supports that reading, but the hedge benefit has not been verified against
a real four-leg box response.

## 8. Open questions that need a live one-lot trial

**2026-09-25:** the operator answered from Dhan's pages and its official Python client (handoff
§6g). Items 3 and 7 are settled: a market order sends `price` `0.0`, and `quantity` and
`price` are JSON numbers. Item 6 is settled for the windows (10/s, 250/min, 1,000/h,
7,000/day); how slicing is metered stays conservative. Items 1, 4, 5 and 8 still need the
capture.

None of these could be settled from the documentation when written:

1. Whether `MARKET` and `IOC` are accepted on illiquid far-OTM option strikes. Broker and
   exchange rejections are not expressed in the `orderType` enum.
2. The per-contract freeze quantity, which decides when `/orders/slicing` stops being
   optional. This comes from the instrument master, not the order API.
3. Whether `price` must be present and non-zero for a `MARKET` order, given the schema
   marks it required.
4. Whether `/margincalculator/multi` actually returns the hedged requirement for four
   option legs, and how it treats `includePosition` when a partial box is already open.
5. The exact acknowledgement boundary for latency measurement: whether the `POST /orders`
   response means the exchange accepted the order or only that Dhan queued it. The
   `TRANSIT` status implies the latter is possible.
6. The rate limit that applies to `/orders`, and whether slicing counts as one request or
   many.
7. Whether the placement request is accepted with `quantity` and `price` as JSON numbers, as
   the schema says, or wants them as strings, as every sample on the page sends them.
8. What an actual rejection body looks like: whether it is the three-field `errorType` /
   `errorCode` / `errorMessage` envelope, whether it carries an `orderId` alongside, and
   which HTTP status accompanies it. `--order-wire` (removed 2026-09-25) printed what this build would make of
   each shape; only a capture settles which shape arrives.

## 8a. Rate limits, order types and price protection: research of 2026-09-24

Found by web search. `dhanhq.co`, `docs.dhanhq.co` and `dhan.co` are blocked by the build
container's egress proxy, so what follows comes from search summaries, not pages read
directly. Each item is to be confirmed where it can be. The pages to read, and what
changes if they disagree, are listed in §6d of the handoff under "Pages for the operator's
local agent to read first".

- **Order APIs:** 10 requests a second and 7,000 orders a day, per Dhan's support pages
  and release notes; each leg is one order. The pacer's minute and hour windows (250 and
  1,000) are from the repository's earlier reading. `execution::throttle` enforces all
  four per leg.
- **Other categories:** Data APIs are 5 a second and 100,000 a day, Quote APIs 1 a second,
  and Non-Trading APIs 20 a second. The margin calculator is listed among the Non-Trading
  APIs and is now paced there.
- **Market price protection (MPP):** Dhan converts a market order into a limit at a band
  around the last traded price (±5% generally, and 10% for index options in the first
  minutes after the open, per the summaries). Whatever doesn't fill inside the band rests
  as a limit. A market order is therefore not a guaranteed fill on Dhan.
- **Limit price protection (LPP):** a limit outside roughly ±40% of the last price is
  rejected when the premium is above ₹50, or outside ±₹20 below that.
- **Market orders on stock options** are blocked for illiquidity at Zerodha, per its
  documentation. Nothing Dhan-specific was found. The conservative reading, now built, is
  that a drain on a stock option never sends a market order.
- **Dhan's side, searched again the same day** (the support site, `knowledge.dhan.co` and
  the MadeForTrade forum are all blocked, so again from summaries only):
  - No Dhan page found says market orders are blocked on stock options. The one outright
    market-order block Dhan documents is for newly listed stocks in the cash segment.
  - Dhan's documented guard is MPP instead: in thin liquidity, or with no opposite side, a
    market order is converted to a limit at the protected price and the unfilled part
    rests as a pending order. The band is quoted inconsistently: ±5% in the page's worked
    index-option example, 10% on a buy in the knowledge base, and 10% for index options
    in the minutes after the open. No stock-option-specific band was found.
  - Stop-loss-market orders are refused on every option, index or stock. Bracket and
    cover orders are index-only. Neither is used here.
  - So on Dhan a market drain on an illiquid stock option is expected to become a pending
    limit at a band price the engine did not choose, rather than to be refused. The
    limit drain stays the right call either way: it rests at a price the engine chose.
- **"Aggressive limit"** is not a Dhan order type. It is a LIMIT priced to cross the
  spread. This engine's limits already cross: the Watcher prices each leg at the worst
  depth level its quantity needs, rounded outward to the tick. `aggressive_limit` adds an
  operator-set number of ticks of room past that. On the wire it is still `LIMIT`.
- **The margin calculator's multi request,** per the funds page summary, takes
  `dhanClientId`, `includePosition`, `includeOrder` and a `scripList` of
  `exchangeSegment`, `transactionType`, `quantity`, `productType`, `securityId`, `price`
  and `triggerPrice`. Margin Sense now sends that form, without `orderType`.

## 8b. How an order is tracked, and what a security id can and cannot do

Three identities, each enforced by the reducer before anything is journaled:

- **The contract: its security id.** A box names four different contracts. Every exit and
  unwind leg must name the contract its entry leg holds, in the same role, on the reversed
  side. A security id cannot identify an *order*. Adjacent boxes share strikes
  (25,000/25,100 and 25,100/25,200 both trade the 25,100 call and put), and every exit or
  unwind attempt re-trades the same four contracts. So it binds each order to its contract,
  and does not replace the order's id.
- **The order: the correlation id.** It is derived from the intent, phase, attempt and leg
  (`{day}-{seq}-e{leg}`, `-x{attempt}{leg}`, `-u{attempt}{leg}`), always under 30
  characters. The reducer refuses a dispatch whose id is not the one derived for its leg.
  That keeps `GET /orders/external/{correlation-id}` able to find a leg whose broker order
  id was lost.
- **The broker's order id**, from the acknowledgement. One order id may belong to one leg
  only; the same id heard again for the same leg is a duplicate.

**Phase 6 must keep one more rule,** because only a live postback carries it: a postback or
order read is matched by correlation id or broker order id, and its `securityId` must equal
the leg's contract. A mismatch is refused, never folded.

## 9. Sources

- [Orders](https://dhanhq.co/docs/v2/orders/)
- [Super order](https://dhanhq.co/docs/v2/super-order/)
- [Forever order](https://dhanhq.co/docs/v2/forever/)
- [Conditional trigger](https://dhanhq.co/docs/v2/conditional-trigger/)
- [Funds and margin](https://dhanhq.co/docs/v2/funds/)
- [Annexure](https://dhanhq.co/docs/v2/annexure/)

Content from these pages was paraphrased for compliance with licensing restrictions.
