# Margin Sense: rotation, approximation, and where authority lives

Date: 2026-09-23. Repository baseline: `085a912`.
Status: **the rotation, the width key, the published table and the pad are built** (`51fd6e3`,
2026-09-24, on the operator's instruction, on the documented answers and labelled unverified).
§8.1's pass-when-unmeasured and §8.4's exact pre-dispatch call are not: an unmeasured key still
blocks until the exact call exists. §9's Phase 0 questions are all still open. Not authorization
to place live orders.

**This document supersedes §9 of `depth-aware-watcher-executioner-and-live-console.md`**
wherever the two disagree. §9 remains correct that margin is a capital requirement rather
than a deduction from edge, that unknown is never zero, and that the Watcher never waits on
a margin call. It is wrong about the cache key, and it is silent about the distinction in §3
below, which is the whole point of this document.

## 1. Why this exists

§9 instructs Margin Sense to cache "by actual instruments, direction, Q, product, relevant
prices, account, universe, and request flags". That was implemented faithfully as
`MarginKey { contract_ids, direction, quantity, product, limit_units, universe_version }`,
and the result cannot work:

- `limit_units` changes whenever the book moves, which is every snapshot.
- `quantity` is the output of the depth walk, so it changes whenever available depth changes.

The key therefore churns on roughly every evaluation. A pass over the candidate space costs
about 7.5 minutes at the assumed rate limit, and every answer it returns is keyed to a state
that no longer exists. The cache cannot hit. Under the fail-closed gate every candidate is
`margin_unknown` and nothing is ever admitted.

Three further defects compound it, each independently sufficient to stop the engine trading:

| Defect | Effect |
| --- | --- |
| `/fundlimit` is never called; `Budget::account_available` is plumbed but never populated | `MarginSource::AccountMargin` yields `None`, so `authoritative()` is `None`, so every entry is `no_authoritative_budget` |
| The multi-order response is parsed as `f64` but Dhan documents it as JSON **strings** | `read_total` fails on every response, so every box is `margin_unknown` |
| Reservations are committed for every admissible candidate, before ranking, and never released | The budget is consumed by boxes that were only priced; `entries_stopped` latches and never clears |

The third is being fixed separately. The first two are covered in §8 here.

## 2. What the Dhan documentation actually says

Verified against DhanHQ v2, Funds & Margin, on 2026-09-23.

| Endpoint | Method | Purpose |
| --- | --- | --- |
| `/v2/margincalculator` | POST | Single order. Returns `totalMargin`, `spanMargin`, `exposureMargin`, `availableBalance`, `variableMargin`, `insufficientBalance`, `brokerage`, `leverage` as **floats**. |
| `/v2/margincalculator/multi` | POST | Multiple scrips in one request. Returns `total_margin`, `span_margin`, `exposure_margin`, `equity_margin`, `fo_margin`, `commodity_margin`, `currency`, `hedge_benefit` as **strings**. |
| `/v2/fundlimit` | GET | Account budget. Returns `availabelBalance`, `sodLimit`, `collateralAmount`, `receiveableAmount`, `utilizedAmount`, `blockedPayoutAmount`, `withdrawableBalance`. |

`/margincalculator/multi` is the correct endpoint for a four-leg box and stays.

Two traps carried by the vendor, both load-bearing:

- The multi response is **string-typed**. `"total_margin": "150000.00"`, not `150000.00`.
  Serde raises a hard type error on a string where `f64` is expected; it does not fall
  through to `None`. The single-order endpoint returns genuine floats. The two endpoints
  are typed differently and the parser was written for the wrong one.
- `/fundlimit` spells the field **`availabelBalance`**. Dhan's own typo. The same concept
  is spelled `availableBalance`, correctly, in the single-order margin response. Binding
  the correct spelling silently yields `None`, which under a fail-closed gate means
  permanent `no_authoritative_budget`.

The documentation also contradicts itself on the multi request. The cURL sample sends
`includePosition` and `scripList`; the request structure below it sends `includePosition`,
`includeOrders` and `scripts`. The current code sends `includePositions` — plural, matching
neither — and omits the orders flag. `orderType` is sent but is not a documented parameter
of either margin endpoint. None of this is resolvable by reading; see §9.

### Settled 2026-09-23, from the vendor's own docs, NSE and real payloads

Three of §9's five rows are closed. The evidence is NSE's and the Income Tax Department's
published material plus `GET /orders` payloads published by Dhan users, cross-checked
against the instrument master this engine actually downloads. **Not one of them needed a
live token**, which is why they could close before Phase 6 finishes.

| Question | Answer | What it changed |
| --- | --- | --- |
| Are the multi response fields genuinely strings? | **Yes**, and only on multi. `/margincalculator` returns real JSON numbers; `/margincalculator/multi` returns strings. | Nothing. `read_total` already walks a `Value` and accepts either, so it reads both endpoints. The parser was made general before the reason was known, and the reason turned out to be real. |
| Is `averageTradedPrice` really an integer? | **No.** Dhan's Live Order Update doc types the same field as a float, and real payloads carry `1917.45`, `106.49`, `11.03`. Unexecuted orders return `0`, which is probably how the schema came to say integer. | Nothing to fix: `reads.rs` carries it as the text it arrived as and never coerces. It does close a Phase 6 blocker — fill accounting may parse it as a decimal. |
| What unit is `TICK_SIZE`? | **Paise, in the file Dhan ships** — and rupees in Dhan's documentation and in NSE's contract specification. Both are true of different artifacts. | Nothing, and that is the point. See below. |

**The tick-size contradiction, written down because it reads like an error and is not.**

NSE specifies an index-option tick as `0.05`, meaning ₹0.05. Dhan's instrument-list
documentation describes `TICK_SIZE` the same way. The detailed master CSV this engine
downloads does not agree with either:

```
NSE option rows, 2026-09-22 master, TICK_SIZE column
  71258  5.0000
   9044  1.0000
```

Those are paise. ₹5.00 is not a NIFTY option tick; 5 paise is. The same row carries
`STRIKE_PRICE=18950.00000` in rupees, so **one file encodes two money columns in two
different units**, and `parse_strike` and `parse_tick_size` differ for that reason.

`parse_tick_size` therefore multiplies by `PAISE_TO_PRICE_UNITS` and is **correct**.
"Correcting" it to rupees on the strength of the documentation would make every option
tick ₹5.00 — and `MAX_TICK_UNITS` would pass it, because ₹5 is a plausible tick for
something. Every limit price on every leg would round to the nearest five rupees,
silently. The opposite mistake fails loudly: a file carrying `0.05` yields 50 units,
below `MIN_TICK_UNITS`, and the contract is dropped and counted. That asymmetry is luck
rather than design and should not be relied on a second time.

**Rate-limit bucket, decided 2026-09-24 by the operator:** `margincalculator` is paced as a
Non-Trading API (20 a second, no daily cap, Margin Sense at background priority with 8 of
them). Dhan's support summary puts it there. The documentation page itself was unreachable
from the build container, so the startup label still ends `-unverified`. It was metered in
the Order bucket before, where a sweep spent the 7,000 orders a day that execution needs.

**Per box, and on a configurable interval, decided 2026-09-24 by the operator:**

- **Per box, still.** Margin Sense always asked per box: one `/margincalculator/multi`
  carrying all four legs, so Dhan can net the hedge. Asking per leg would price four naked
  legs.
- **The writer now matches the funds page's documented form:** `includePosition` and
  `includeOrder`, both false, and no `orderType` on a leg. Before this it sent
  `includePositions`, which matched neither of Dhan's samples, as handoff §6 recorded.
- **The cache is keyed by the box, not by its prices:** contracts, direction, quantity,
  product and universe. A moving book no longer turns one box into a request per tick. A box
  is asked once, and asked again only after `margin.refresh_seconds`, set on Trade Controls.
  `0` means once per session, which was the behaviour before.
- **While a refresh is out,** the last answer stays in use and no second question is sent.
- **A failed ask is retried after the interval** rather than never.

This is an interim step, not §4's design. The width-keyed rotating table and the exact call
before dispatch remain the plan.

**Still open, and still needing a live token:** whether `totalMargin` includes premium payable, which of the contradictory
request field names Dhan accepts, and whether margin is linear in strike width.

The docs carry one constraint that shapes the whole design:
**"Margin values returned are indicative and valid only for the current trading session."**
Nothing may be cached across a session boundary.

### Rate limit

| | Order APIs | Data APIs | Quote APIs | Non Trading APIs |
| --- | --- | --- | --- | --- |
| per second | 10 | 5 | 1 | 20 |
| per minute | 250 | — | Unlimited | Unlimited |
| per hour | 1000 | — | Unlimited | Unlimited |
| per day | 7000 | 100000 | Unlimited | Unlimited |

**The documentation never states which bucket `margincalculator` occupies.** It places no
order, returns no market data and is not a quote, so by elimination it is a Non Trading API
at 20/s with no daily cap. That is inference, not documentation, and the entire budget in §5
rests on it. It is a Phase 0 item (§9) and must be confirmed with Dhan before this is built.
If `margincalculator` is instead metered as an Order API, 7,000/day permits well under one
full pass per session and the width-collapsed key in §4 becomes mandatory rather than held
in reserve.

## 3. Margin has two jobs; give it two mechanisms

The single largest correction to §9. Margin currently does one job badly because it is asked
to be exact and universal at scan rate, which the rate limit forbids.

**Filter — approximate, rotating, stale-tolerant.** Answers "is this box structurally too
expensive to be worth proposing." It may be meaningfully wrong. It is padded upward so that
its errors exclude affordable boxes rather than admit unaffordable ones. It never blocks the
hot path, never causes an await inside an evaluation, and is read from a table that is
already in memory.

**Authority — exact, on demand, once per trade.** Before the Executioner sends the four
orders, it calls `/margincalculator/multi` for that one box, at the real quantity and the
real limit prices. One request, at a point where 50–100 ms is irrelevant because orders are
about to be placed anyway. This is where a 45,000 requirement against a 50,000 budget is
enforced, and it is the only place a reservation is taken.

This preserves §9's rule that margin blocks admission rather than ranking it. It moves the
blocking to the one point where the number is exact and the call is affordable. It also
makes §9's reservation rules implementable: nothing is committed on the strength of an
estimate.

## 4. The cache key

**Current, 2026-09-25 (operator; live-order-cycle §5.4):** one key per **exact box inside the
selector's band**, and never one per width:

```
BoxKey {
    symbol, expiry,
    lower_strike_units, upper_strike_units,
    direction, product,
}
```

- **Measurement.**
  - Each key is measured at one lot.
  - Its four legs are priced at the **touch** (ask for a buy, bid for a sell) and never
    deeper in the book.
  - Every leg names the box's own contracts.
- **Admission.** A box passes Margin Sense only on its own measured, fresh, affordable key.
  - A box one strike over is a different key, even at the same width.
  - Its margin is never scaled, interpolated or borrowed.
  - An unmeasured key is pending and blocks.
- **Count.** It follows the band, all pairs in both directions: ±1 gives 3 strikes and 6
  boxes per underlying, 1,290 for 215; ±2 gives 20 (4,300); ±3 gives 42 (9,030).
  - At the inferred Non-Trading 20 a second, a ±1 pass takes about 65 s.
  - A ±3 pass takes about 7.5 minutes.
  - That is why the band is the operator's lever.

Built in `src/margin/table.rs` (`BoxKey`, `key_space`) and `src/margin/filter.rs`. They
replace the per-width representative pair (`width_in_steps`, `representatives`), which was
removed.

What follows is the earlier width-keyed design, kept for its arithmetic and its reasoning
about batching. Its keying is superseded twice: first by "no linearity", then by the per-box
key above.

Measure at **one lot**, keyed by **strike width** rather than by exact strikes. Scale by
lots at read time.

```
MarginKey {
    underlying: UnderlyingId,
    expiry:     ExpiryId,
    width:      u8,          // strike steps between K1 and K2, 1..=6
    direction:  Direction,
    product:    Product,
    session:    SessionId,
}
```

Every candidate sits within ±3 of ATM, so all of them are near the money and a box's SPAN
and exposure follow the width — the risk being margined is bounded by W × lot size — far
more closely than they follow the absolute strike level. That collapses the space from
9,030 keys to 6 widths × 2 directions × 215 underlyings = **2,580**, and if margin proves
linear in width it collapses again to two measured points per underlying and direction,
**860**, with the middle four interpolated.

| keying | keys | full pass at 20/s | share of a 7,000/day order budget |
| --- | --- | --- | --- |
| per box, exact strikes | 9,030 | 7.5 min | **cannot complete** |
| per (underlying, width, direction) | 2,580 | 2.2 min | 37% |
| two widths, four interpolated | **860** | **43 s** | 12% |

**Superseded 2026-09-25 by the operator: no margin linearity, ever.** Margin is non-linear and
state-dependent — hedge offsets, premium, SPAN and exposure, existing positions and the market
all move it — so the engine may never infer one width's margin from another by scaling or
interpolation, however proportional nearby widths look. Every width is measured and cached on
its own; the first two rows are the only admissible keyings, and the code has always measured
every width. The rest of this paragraph is the original argument, kept for its arithmetic.

The last row is the target. It matters beyond elegance: until §9's bucket question is
answered, `margincalculator` is metered as the order bucket at 7,000/day, and under that
assumption the per-box keying **cannot complete a single pass in a trading day**. Width
keying survives the pessimistic answer; per-box keying does not.

### Do not batch several boxes into one request

`/margincalculator/multi` computes a **portfolio**, not a list of independent scrips. It
returns one `total_margin` for the whole `scripList` with SPAN offsets applied across
everything sent, and the response carries `hedge_benefit` saying so. Boxes on a shared
strike ladder hedge each other heavily, so a batched total is far below the sum of its
parts — and **it cannot be decomposed back**, because the offsets are not attributable to
any single box.

Sending an underlying's whole candidate set in one call therefore answers "what would it
cost to hold all of these at once", which is not a question admission ever asks. The saving
that idea is reaching for is real, and §4's width keying is where it actually comes from.

The multi endpoint stays in use for the one thing it is right for: the exact pre-trade
check in §3, where one box's four legs with `includePosition: true` return the marginal
requirement against what is already held.

Removed from the current key, and why:

- **`limit_units`** — the dominant source of churn. The SPAN and exposure components of a
  hedged four-leg box are structural: they follow underlying, expiry, the two strikes,
  quantity and product. The premium component does move with price, but a tick of drift
  changes the total by roughly tick × quantity, which is small against the box. §6's pad
  absorbs it. Whether Dhan folds premium payable into `totalMargin` is unresolved; see §9.
- **`quantity`** — SPAN is linear in position size for a single-underlying portfolio, so
  `margin(Q) ≈ margin(one lot) × lots` is sound to within the pad. Keeping quantity in the
  key would reintroduce churn from the depth walk for no accuracy gain.
- **`universe_version`** — replaced by `session`. The binding constraint is the vendor's
  "current trading session only", which is a stricter and better-defined boundary. A
  universe change within a session still invalidates, because a changed universe changes
  `contract_ids`.

The key is then **stable for the whole trading day**, which is the property the current
design lacks and the only reason a 7.5-minute pass is acceptable.

**The interpolation is conditional on a measurement.** Price width 1, width 3 and width 6
on one underlying at one lot and check whether the middle point falls on the line through
the outer two. If it does, measure two and interpolate four. If it does not, measure all
six and take 2,580. Do not assume linearity — it is cheap to test and load-bearing for a
third of the call budget.

## 5. Rotation and budget

| | |
| --- | --- |
| Key space | 9,030 — 4,515 strike pairs × 2 directions, at one lot |
| Full pass at 20/s | ~7.5 minutes |
| Pre-open warm | 08:45–09:15, at the full permitted rate; nothing else competes for the bucket |
| Passes before the bell | two complete passes, from a 30-minute window |
| In-session | continuous round-robin, throttled below the cap |
| Session boundary | table cleared at the 15:45 reset; never carried across days |

Rotation order is never-measured first, then oldest-first. Nothing cleverer — no biasing
toward underlyings that recently produced near-gate candidates — until a measurement asks
for it.

Pacing is an **explicit token bucket at a configured rate**, not an accident of request
latency. The current worker is a single sequential loop awaiting one request at a time,
which lands near 20/s only because the round trip happens to be around 50 ms; a faster
response breaches the cap with nothing to stop it. The in-session rate is configured
conservatively below the permitted ceiling, because order placement, `/fundlimit` polling
and the pre-trade exact calls may share the same bucket.

`/fundlimit` is polled on its own slow timer — a few seconds is ample — and is the sole
source of `Budget::account_available`.

A failed request backs off that key alone. It does not stall the rotation, and it does not
discard the previous value: the entry keeps its last known figure and its age, and ages out
by the staleness rule in §7.

## 6. The pad

The filter must be conservative, not merely close. An estimate of 40,000 against a truth of
55,000 produces a proposal that reaches the Executioner, fails the exact check and aborts —
burning the opportunity and the latency that was spent reaching it.

So the filter compares `estimate × pad` against remaining headroom, with `pad > 1`, set in
the profile. The abort rate at the exact check is the tuning signal: it is recorded as a
metric, and a rising rate means the pad is too tight.

## 7. Ownership, and why the Watcher cannot block

The current shape has the hot path sending hints for candidates it is evaluating, through a
64-slot channel, against 9,030 candidates. It drops nearly everything and requests work that
arrives too late to be used.

Invert it. **Margin Sense owns its own rotation and knows nothing about the Watcher.** It
sweeps its key space on its own schedule, and publishes the whole table as an immutable
snapshot. The Watcher reads whatever is current, with no coordination.

This is the pattern already working for market data: `watch::Sender<Arc<…>>` with a buffer
pool, as in `market_data::snapshot`. Reuse it rather than inventing a second mechanism. The
Watcher clones one `Arc` at scan start and every margin read is a map lookup against it —
no awaits, no channels, no backpressure anywhere in the hot path. The hint channel is
deleted.

Each entry carries `observed_at_ms`. The console shows table coverage and entry age through
the existing `Metric<T>` capability contract, so an unmeasured entry reads as "not yet
measured" and can never render as a zero.

## 8. Admission and reservation, superseding §9

1. **At scan time**, a missing entry means *not yet measured*, not *unaffordable*. It
   **passes** the filter. If unknown blocked the scan, every warm-up period would show
   nothing, and the comparison this engine exists to make — depth-aware versus depth-blind
   opportunity counts — would never collect data. Unknowns are counted and surfaced as a
   coverage percentage so the operator can see when the table is warm.
2. **A known entry** blocks when `estimate × pad > remaining headroom`. It blocks; it never
   ranks. §9 is correct and unchanged here.
3. **No reservation is taken at scan time.** Not for evaluated candidates, not for the
   winning proposal. The scan reserves nothing.
4. **At execution**, the Executioner calls `/margincalculator/multi` once for the box it is
   about to send, at real quantity and real prices. If the exact figure exceeds remaining
   headroom the box is abandoned and the abort is counted.
5. **The reservation is taken against that exact figure**, at dispatch, keyed by box
   identity. §9's release rule is unchanged: release happens only on an Executioner-confirmed
   close. A dispatched order, an ACK, a timeout or a missing postback all leave it committed.
6. **`includePosition` stays false** for the rotating filter: a standalone figure is
   conservative, stable and cacheable. It should be reconsidered for the exact pre-trade
   call, where `hedge_benefit` against positions already held is real and the answer is not
   being cached. Holding it false everywhere means the engine under-uses margin once it
   holds boxes — the safe error, but a deliberate one, recorded here rather than defaulted.

## 9. Phase 0: settle before building

None of this is worth implementing until these are answered, and two of them cannot be
answered by reading.

| Question | How | Consequence if it goes the other way |
| --- | --- | --- |
| Which rate-limit bucket does `margincalculator` occupy? | Ask Dhan support | Order-API metering caps the day at 7,000, below one full pass; §4's width-collapsed key becomes mandatory |
| ~~Is box margin linear in strike width?~~ **Decided 2026-09-25: never assumed, whatever a measurement shows.** | — | Every exact box is measured on its own (§4, current): 1,290 keys at ±1, 4,300 at ±2, 9,030 at ±3 for 215 underlyings |
| Does `totalMargin` include premium payable? | One live call, long box, compare against known premium | Premium moves with price, so the one-lot measurement needs a materially wider pad |
| `scripList` or `scripts`? `includePosition` or `includePositions`? Is `includeOrders` accepted? Is `orderType` tolerated? | One live call per variant against a real token | A wrong key may return a margin for an empty list rather than an error, which would look like a working integration |
| Are the multi response fields genuinely strings? | The same live call | Determines whether the parser needs string coercion or the docs are stale |

Record the answers in this document's §2 as verified, dated, with the raw response, in the
same way the tariff evidence is to be recorded for §7.4 of the main plan.

**2026-09-25 (handoff §6g):** the keys are `scripList`, `includePosition` and `includeOrder`,
with no `orderType`, per Dhan's official client; one live call still confirms. The bucket stays
Non-Trading, labelled inferred. Premium and linearity still need live calls. After execution,
margin is reconciled from `GET /v2/fundlimit`, never from order updates, which carry no margin
field.

**2026-09-25, later:** the table is keyed per exact box at the touch (§4, current). Two further
changes, both still to be confirmed against a live call:
- The exact pre-trade stage sends `includePosition: true` and `includeOrder: true` for the one
  box about to be placed.
- `GET /v2/fundlimit` rebases the authoritative figure after every terminal box.

## 10. Acceptance gates

- A full rotation completes within the pre-open window and the table reports ≥ 99% coverage
  by 09:15, on a real session.
- The Watcher's scan contains no await on, and no channel send to, Margin Sense. Verified by
  reading `evaluate`, not by timing.
- p99 scan time is unchanged from the §16 baseline once the margin table is wired in.
- The pacer is proven not to exceed its configured rate under an artificially fast provider.
- A margin entry older than the staleness bound is treated as unknown, and the console
  distinguishes measured, stale and unmeasured without inventing a number for any of them.
- The exact pre-trade call is on the execution path and its abort rate is a recorded metric.
- No reservation exists anywhere in `evaluate`.
- The table is empty after a 15:45 reset and refuses to serve values from a prior session.
