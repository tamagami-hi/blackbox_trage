# Box arbitrage

Universe selection, opportunity publication, entry economics, and exit decisions checked on 2026-09-20 against backend `803ffe5`; unrelated sections retain their earlier review scope.

## What the engine does

The Box engine scans same-expiry options for a four-leg basket whose executable price differs enough from its fixed strike-width payoff to leave a positive expected net after charges, modeled slippage, and a safety buffer. It can execute through three deterministic paper models or a fail-closed live broker path. It then monitors the resulting quantities on the backend and attempts to capture convergence.

The default execution mode is `paper_latency`. One active broker (Zerodha or Dhan) supplies the selected market data and execution context; paper orders remain simulated. Live operation is documented in [Box live execution and safety](./box-live-execution.md).

## Four-leg construction

For `K1 < K2`:

```text
width W = K2 - K1
```

| Role | Long Box | Short Box |
| --- | --- | --- |
| K1 call | Buy | Sell |
| K2 call | Sell | Buy |
| K2 put | Buy | Sell |
| K1 put | Sell | Buy |

The Long Box receives `W` per unit at expiry; the Short Box has the opposite fixed obligation. The implementation aims to exit on convergence rather than model all operational consequences of expiry settlement.

## Universe and data quality

### What the Box “Watching” list means

The engine builds its own shared universe. It does not pick stocks from a user's favourites or from the currently visible rows of the calendar page. The Box page's **Watching** counter means `underlyings` with a selected strike window and `candidates` built from those windows; it is not a manually curated buy list.

The starting list comes from `deriveFnoBoard()` in [index.ts](../Cal_Spread_Backend/src/index.ts): take underlyings named by NFO futures instruments and match each to an NSE equity spot instrument or a recognised index spot instrument. An underlying without that spot mapping is omitted. `refreshUniverse()` then intersects that board with the option-chain index from the active broker's instrument data. This includes eligible indices as well as stocks. There is no volume, momentum, sector, or profitability ranking at this universe-selection stage.

Selection prioritises underlyings with open Box positions, then the remaining indices alphabetically, then remaining stocks alphabetically. `BOX_MAX_UNDERLYINGS=0` means no explicit underlying-count cap; a positive value limits new selections. Available market-data capacity can also exclude new underlyings. Open-position underlyings are retained for management even when these limits bind. An underlying needs a usable spot to create its first window; without a buildable window it supplies no candidates.

For each selected underlying, the backend:

1. keeps NFO `CE` and `PE` instruments whose expiry has not passed;
2. selects the nearest option expiry;
3. keeps strikes having both a call and put;
4. selects the strike closest to spot as ATM, resolving an equal-distance tie lower;
5. uses ATM ±1, ±2, or ±3, capped at seven strikes;
6. constructs every two-strike pair for each enabled direction.

Seven strikes produce `C(7,2) = 21` pairs, or 42 candidates when Long and Short are both enabled (the default). ATM ±1 gives up to six candidates with both directions; ATM ±2 gives up to twenty. Near a chain boundary the engine uses fewer strikes rather than filling the short side with extra distant strikes. Every candidate must have all four instruments and matching valid one-lot metadata. The nearest expiry is selected first; an unusable nearest chain is not replaced with a later expiry merely to produce a trade.

### When the selection changes

- **RUN:** immediately refresh the universe, then repeat every `BOX_UNIVERSE_REFRESH_MS` (60 seconds by default). Starting discovery requires an authenticated broker context and configured Box persistence.
- **Regular refresh:** rebuild a window if missing, if its nearest expiry changed, or if the latest spot crosses the recentering threshold. The threshold is `abs(spot - currentATM) > strikeStep × (0.5 + 0.15)` by default, with at least 15 seconds since the previous build. That 15-second value is a minimum interval, not a refresh timer: the test runs during the universe refresh, not on every spot update.
- **ATM ±1/±2/±3 control:** force a rebuild immediately when authenticated and reprice the new candidate set. Open positions retain their original legs.
- **Entry Gate / Safety Buffer tuning:** reevaluate existing candidates immediately during market hours; this changes economics/status, not which stocks qualify for the universe.
- **STOP:** turn off new entry discovery, remove windows not needed by open positions, and clear the published opportunity map. Existing-position monitoring continues.

When a window is replaced, all old candidates and opportunity rows for that underlying are removed, then the new candidate set is registered. Registration alone does not create a priced opportunity row: a candidate must be evaluated next. During ordinary running, new option-book observations reevaluate only candidates using the changed option, once per affected candidate in that observation batch. A stock's spot update alone updates its stored spot; it does not directly recalculate every Box or immediately recenter the window.

### Candidate → opportunity row → entry attempt

These are three different stages:

1. **Candidate:** a same-underlying, same-expiry strike pair and direction with four valid instruments. No positive edge is needed to construct it.
2. **Evaluated opportunity:** price the candidate from its four current touches, calculate gross edge and local expected net, then save/update its row. This happens **before** checking whether discovery is running, the market is open, a new entry has capacity, or the candidate already has a position.
3. **Entry attempt:** only while discovery is running and the market/quote source are usable, with no duplicate/in-flight entry, adequate execution capacity, four tradable legs, the gross prefilter passed, and the expected-net gate passed. The subsequent reservation, execution and final-fill checks still apply; see [Entry economics](#entry-economics) and [Box execution](./box-live-execution.md).

The normal evaluated row status follows this order:

| Status | Why it is assigned |
| --- | --- |
| `OPEN` | An open position already owns the exact candidate key. |
| `PAPER_OPENED` / `LIVE_OPENED` | A previous successful-entry status can be retained until the row is rebuilt/cleared, even if the exact position is no longer open. |
| `INDICATIVE` | The row comes from the closed-market last-price preview. |
| `REJECTED` | Current legs are not tradable but gross edge passed the prefilter. |
| `ELIGIBLE` | Legs are tradable and local expected-net qualification passes. |
| `WATCHING` | Other evaluated candidates, including positive-gross rows that do not pass the net gate. |

`ELIGIBLE` describes the local quote/economics verdict, not a promise an order will be placed: session limits, exposure ownership, execution capacity and later revalidation can still block entry. A visible `REJECTED` row is diagnostic, not a trade recommendation.

**What reaches the Opportunities table:** `listOpportunities()` filters the saved rows, sorts by `expected_net_profit` when known (otherwise `gross_edge`) descending, and returns at most `BOX_MAX_PUBLISHED_OPPORTUNITIES` (60 by default). Ordinary rows must have strictly positive gross edge; this includes `WATCHING`/`REJECTED` rows with expected net below the ₹1,200 default gate, or even negative expected net. `OPEN`, `PAPER_OPENED`, and `LIVE_OPENED` rows bypass that positive-gross filter but still compete for the same display cap. The frontend renders the supplied order. The 60-row cap and this sorting govern display only: the scanner evaluates all registered candidates and starts qualifying attempts as observations arrive; it does not wait to choose the top-ranked displayed row.

For example, a four-leg candidate with ₹800 gross edge may be visible as `WATCHING` although it fails the ₹1,200 gross prefilter. One with ₹1,500 gross can remain `WATCHING` because fees, slippage and buffer reduce expected net below the entry gate. It becomes `ELIGIBLE` only when the current four-leg tradability and full local qualification pass.

There is no independent age-based deletion in `listOpportunities()`. On reevaluation, changed prices/freshness can change a status or remove a row from the positive-edge display. A stored row can otherwise remain until the next relevant evaluation, window replacement, STOP, or market-state clearing; its presence alone is not fresh execution permission.

### Closed-market preview

After hours, `BOX_INDICATIVE_DISCOVERY=true` permits read-only universe construction even with discovery stopped. The closed view refreshes every 60 seconds by default and is also rebuilt on the detected market-close transition; only indicative-only selections use the separate default 150-underlying cap. The engine uses legs whose latest trade belongs to the newest session seen across that quote set, then checks the direction-specific last-price edge is positive and smaller than the strike width per unit. Missing/stale-session/implausible combinations are suppressed. These rows have `last_close` prices, no executable depth, and no locally priced expected-net decision; they never authorize entry. On market reopening the preview is cleared; running discovery reevaluates candidates, while a stopped engine retains only position-management windows.

The selection and publication behavior above is implemented in [instruments.ts](../Cal_Spread_Backend/src/box/instruments.ts), [engine.ts](../Cal_Spread_Backend/src/box/engine.ts) (`refreshUniverse`, `start`, `setStrikeLevel`, `onTicks`, `refreshClosedMarketView`), [scanner.ts](../Cal_Spread_Backend/src/box/scanner.ts) (`setCandidatesForUnderlying`, `evaluateAndMaybeEnter`, `publish`, `listOpportunities`), and [math.ts](../Cal_Spread_Backend/src/box/math.ts). The Watching counter and supplied opportunity rows are rendered in [Box.tsx](../Cal_Spread/src/Box.tsx).

### Quote quality

By default, Box option subscriptions use a dedicated physical market-data connection on the active broker (`BOX_DEDICATED_MARKET_FEED=true`), with a separate budget from the calendar board. This is a separate feed lane, not a second active broker. The default Box WebSocket subscription budget is 2,200 tokens, with indices prioritized. Underlyings that do not fit are skipped and reported. At most 60 opportunities are published by default, even if more were evaluated internally.

Tradable decisions require WebSocket books. Default health limits are:

| Check | Default |
| --- | ---: |
| Individual unchanged book | 15 seconds |
| Global Box-feed liveness | 5 seconds |
| Underlying price | 10 seconds |
| Four-leg exchange-time dispersion | 250 ms |

The dispersion check runs only when all four books carry exchange timestamps; zero disables it. After a reconnect, live mode additionally waits five seconds and requires current-generation depth authority for every candidate leg. A depth-less tick can establish raw liveness but cannot authorize execution.

After hours the engine can build a non-tradable `last_close` preview from REST last prices. It keeps only legs traded in the latest observed session and suppresses implausible signed costs. This is indicative, never executable.

## Detection math

At detection, a buy references best ask and a sell references best bid. The scanner requires the full lot at that exact best price on all four roles in every mode. It does not sum worse levels to pass this initial candidate gate. Quantity `Q` is exactly one instrument lot per role; the backend validates the single-lot invariant before entry:

```text
long debit = ask(K1 CE) - bid(K2 CE) + ask(K2 PE) - bid(K1 PE)
long gross edge = (W - long debit) × Q

short credit = bid(K1 CE) - ask(K2 CE) + bid(K2 PE) - ask(K1 PE)
short gross edge = (short credit - W) × Q
```

The common signed form is:

```text
entry debit/unit = sum(+BUY price, -SELL price)
direction sign = +1 Long Box, -1 Short Box
gross edge/unit = direction sign × W - entry debit/unit
gross edge = gross edge/unit × Q
```

This is a quote-time opportunity measurement. It is not yet a fill.

## Entry economics

The scanner first uses a cheap gross prefilter, then calculates:

```text
expected net = gross edge
             - local entry charges
             - estimated local exit charges
             - expected entry slippage
             - expected exit slippage
             - safety buffer
```

Current configuration defaults are:

| Input | Default |
| --- | ---: |
| Gross prefilter | ₹1,200 |
| Minimum expected net | ₹1,200 |
| Expected entry slippage | ₹250 per complete Box |
| Expected exit slippage | ₹250 per complete Box |
| Safety buffer | ₹150 |

**Entry Gate** is the minimum expected net in rupees for the whole one-lot Box. Its required value is `max(min_expected_net_profit, max(min_net_edge, 0))`. Equality passes. The gross prefilter must also pass; it is not a substitute for the net gate. Missing gross price returns `no_quote`, missing either fee estimate returns `unpriced_charges`, low gross returns `below_gross_prefilter`, and insufficient after-cost economics returns `below_expected_net_profit` (in that evaluation order).

**Safety Buffer** is a fixed additional rupee deduction from entry expected profit, default ₹150 per Box. It is neither a broker fee nor cash blocked as margin. It is not subtracted again from running/realised P&L or from the exit floor. The two ₹250 slippage allowances are also modeled budgets, not separately charged fees. Tuning the entry gate/buffer affects subsequent qualification; the recorded economics of an already opened trade stay as stored.

After all four entry roles fill, the engine repeats the calculation with fill prices. Actual entry deterioration is already embedded in executed gross edge, so the fixed entry-slippage allowance is removed at this stage to avoid double subtraction. Exit allowance and safety buffer remain because the exit is still future risk. The accepted fill-based result is stored as `entry_net_edge` / **Expected Net (Entry)**, while fill-based gross mispricing becomes `entry_gross_edge` / **Entry Edge**. Measured entry slippage is retained for analysis, not deducted again. If executed economics no longer qualify, the engine attempts immediate reversal and records the attempt rather than opening a Box projection.

## Charges

The decision path uses a synchronous local NSE-options rate card. The following defaults are for Zerodha:

- brokerage ₹20 per order by default;
- STT 0.15% on option sells, rounded to the nearest rupee;
- exchange transaction 0.03503%;
- IPFT ₹50 per crore;
- SEBI 0.0001%;
- stamp duty 0.003% on buys;
- GST 18% of brokerage, exchange/IPFT, and SEBI.

The Dhan calculator currently defaults to 0.1% sell-STT rather than Zerodha’s 0.15%, and labels results `dhan_estimate`. The calculator is selected at engine construction and the asynchronous reconciler remains Kite-wired; runtime switching does not establish fee parity. See [Box charges](./market-data-calculations-and-margin.md#box-charges) for these provenance and rounding limitations.

The projected exit reverses all entry sides at the entry fill prices. Asynchronous Kite virtual-contract-note reconciliation can confirm or flag the local value; it does not rewrite the economics that authorized the trade.

## Execution modes

### `paper_touch`

All four roles fill atomically from the qualified detection snapshot at their touch. No delay is modeled. This is the optimistic benchmark.

### `paper_latency`

The simulator waits the configured decision and network delay, then reads the latest still-valid book at the simulated arrival time. It does not require a new post-arrival tick: an unchanged resting book can still fill. The four captured touch prices, freshness, quantity, and economics are revalidated before opening.

### `paper_legging`

Four independent deterministic orders are submitted in parallel by default, or sequentially by configuration. Each order:

- fixes a marketable limit from its detection/current reference;
- walks current depth only within that limit;
- applies the queue-liquidity model at each level;
- can fill partially and wait for later qualifying liquidity until timeout;
- records fill slices and quantity-weighted average price.

For reference price `R`, tick `T`, and chase ticks `N`:

```text
BUY limit  = R + N × T
SELL limit = R - N × T
effective level quantity = floor(displayed quantity × (1 - haircut %))
```

Defaults are two chase ticks for entry, five for risk-reducing unwind, a ₹0.05 fallback tick, and a 30% queue haircut. The standard simulation is reproducible and adds no random slippage. The default leg timeout is 500 ms and unwind latency is 150 ms.

If only some roles fill, the simulator attempts to reverse exactly the filled quantities with the wider unwind bound. If all roles fill but final economics fail, it attempts to reverse all four. Any remainder is stored in the execution-attempt ledger and handled by the headless residual-reduction loop until resolved or moved into recovery. Restart restoration is currently capped at 200 attempts and can miss records when its Mongo query fails, so it is not an exhaustive fail-closed guarantee.

One current paper exception matters: when no role completes its full quantity but some roles fill partially, the simulator can take its zero-completed-leg branch without immediate unwind/accounting. A `0/4` completed count therefore does not prove zero filled quantity. See [Abort quantities and fees](./box-live-execution.md#abort-quantities-and-fees).

### Paper profiles and execution evidence

`BOX_PAPER_EXECUTION_PROFILE` defaults to `standard`. The `live_parity` profile adds shared liquidity accounting, scheduling based on the live execution policy, and measured latency calibration to paper legging. Repeated polling cannot spend the same displayed liquidity repeatedly. Missing or insufficient calibration falls back to explicit constants and reports that the timing is unmeasured; it does not manufacture live evidence. Calibration defaults require 30 fresh samples, or 60 for a time-of-day bucket. The fallback cancel window is 150 ms; unmeasured persistence delay defaults to zero and is knowingly optimistic.

The separately selected `stress` profile injects faults for resilience testing and is rejected with live execution. Shadow mode also forbids broker submissions. These profiles do not change the strategy's entry or convergence formula.

### `live`

The central execution manager sends bounded LIMIT requests through the active broker adapter (regular NRML DAY for Zerodha, the corresponding adapter mapping for Dhan). Live submission does not sleep for paper decision/network latency. Visible depth and the queue haircut authorize only the pre-submit envelope; broker cumulative fills are authoritative. Durable intent is written before submission, uncertain outcomes require reconciliation, and orders are never blindly replayed.

The detailed deployment gates, timeouts, risk limits, circuit breaker, and incident workflow are in [Box live execution and safety](./box-live-execution.md).

## Duplicate and concurrency protection

The engine reserves a candidate key before asynchronous work. Mongo also enforces one open trade for an exact underlying, expiry, strike pair, and direction. Long and Short Boxes on the same strikes are distinct keys.

Exact-candidate deduplication is supplemented by an execution coordinator: overlapping option contracts are reserved across entry pipelines, including opposite-side overlaps. A conflict can wait up to 250 ms by default, then must revalidate current price/health/economics and retain at least 80% of its detected gross edge. Internal netting is disabled. Durable Mongo reservations are enabled by default, with ownership renewal and guarded expiry; `BOX_RESERVATION_REQUIRE_DURABLE` can additionally require durable protection for live operation.

Standard paper defaults to eight concurrent pipelines; live defaults to one open Box and one active execution. Entry submission concurrency is separately bounded (default one), while protective work has priority. A per-underlying execution budget defaults to two.

Additional entry-only controls default to disabled:

- `BOX_ONE_ACTIVE_BOX_PER_UNDERLYING=true` blocks another entry while that underlying has open, partial, recovery, residual, or unresolved-intent ownership. Durable exposure ownership survives the entry lease and restart.
- `BOX_SESSION_MAX_COMPLETED_TRADES=1` creates a one-cycle session; higher values allow that many cycles, and zero is unlimited. An established full Box consumes a cycle immediately; its later flat state completes it. Aborted/unwound entries do not consume cycles. Durable session state survives restart, and re-arming cannot reset an in-flight cycle.

These controls never block exits, protective cancellation, reconciliation, or residual reduction.

## Entry notional cap and margin

An optional per-Box entry cap uses `sum(abs(limit price × quantity))` over the four immutable bounded entry requests. `BOX_LIVE_MAX_BOX_CAPITAL_RUPEES` and `BOX_PAPER_MAX_BOX_CAPITAL_RUPEES` each default to zero (disabled). With a cap configured, incomplete pricing or a value above the cap refuses entry; equality is allowed, compared in integer paise. The authoritative gate runs before submission and is rechecked when dequeued. This is gross option-order notional, not broker margin or a balance check.

Broker margin does not participate in the expected-net formula. After a position projection exists, the backend asks the active broker's basket-margin provider about the direction-specific one-lot legs. Zerodha uses its account-aware calculator with `consider_positions=true`; Dhan uses its own provider.

The calculator request uses hypothetical market orders even though real live execution uses limits. A thrown failure leaves margin `null` and triggers bounded retries/backfill; Dhan can instead return a partial fallback sum or an unavailable zero that the engine currently stores as numeric margin; it does not invalidate known fills. In paper modes no capital is blocked. In live mode the broker can still reject an actual order for margin/RMS even if the later estimate looks sufficient.

See [Box charges](./market-data-calculations-and-margin.md#box-charges) and [How margin is calculated](./market-data-calculations-and-margin.md#how-margin-is-calculated) for the entry/exit fee calculations, broker request prices, margin response selection, and retry behavior.

## Monitoring and exit decision

RUN/STOP governs new discovery only. The backend monitor starts at boot, restores open projections, keeps required tokens subscribed, and evaluates exposure before new candidates on changed books. It remains active without a browser and with discovery stopped.

For a complete Box at reverse-side prices:

```text
exit credit/unit = sum(+closing SELL price, -closing BUY price)
gross P&L = (exit credit/unit - entry debit/unit) × Q
net P&L = gross P&L - entry charges - current estimated exit charges
realisable net = net P&L - expected exit slippage

remaining edge = (direction sign × W - exit credit/unit) × Q
captured edge = entry gross edge - remaining edge
captured % = captured edge / abs(entry gross edge)
```

Defaults derive:

```text
convergence threshold = max(₹200, 20% × entry expected net)
profit target = 75% × entry expected net
captured-percentage target = 75%
normal exit floor = ₹600 realisable net
```

The monitor uses the stored fill-based **Expected Net (Entry)** for these thresholds, and its current configuration for the percentage/floor settings. **Entry Edge** is gross; **Expected Net (Entry)** is after the entry budgets above. They are deliberately different denominators. Amounts are rounded to two decimals in the math helpers; `captured_pct` is a ratio rounded to two decimals before comparison (0.75 displays as 75%). Capture can be negative or greater than 100% and is not clamped.

**Exit Threshold** compares against remaining *gross* edge, despite being derived from entry *expected net*. **Profit Capture At** is the rupee target derived from that expected net. **Min Exit Profit** is an independent lower bound that both normal rules must satisfy. By default the rules use **Realisable Net** (`current_net_pnl - expectedExitSlippage`) for the floor and rupee capture target. `BOX_EXIT_USE_REALISABLE=false` makes them use touch net instead; the displayed realisable net still subtracts the allowance.

### Exact reason selection

For a complete position, define `floorNet` as realisable net by default, `T = max(convergenceFloor, convergencePct × entry_net_edge)`, and `P = profitCapturePct × entry_net_edge`. The normal rules also require touch net to be strictly positive.

| Priority / reason | Condition | Meaning |
| --- | --- | --- |
| 1. `EDGE_CONVERGED` | `remaining_edge <= T` **and** `floorNet >= minExitNetPnl` | Little gross mispricing remains and enough net profit can be taken. |
| 2. `PROFIT_CAPTURE` | Floor passes **and** (`floorNet >= P` **or** `captured_pct >= minCapturedPct`) | Capture enough profit/edge without waiting for convergence. This is an **OR**, not an AND. |
| 3. `EXPIRY_SAFETY` | No normal rule fired and the expiry safety window is active | Attempt an emergency close even at a loss. |
| Explicit `MANUAL` | User requests close and execution checks pass | Bypass the profit/convergence rules; a loss is allowed. |

These are all four members of `BoxExitReason`. When both normal rules pass, `EDGE_CONVERGED` wins. A normal reason also wins over the expiry fallback for a complete Box; entering the expiry window does not automatically relabel every exit `EXPIRY_SAFETY`. A reason describes the trigger, not a guarantee that the final realised amount equals the trigger-time estimate.

For example, with entry gross ₹2,000, expected net ₹1,200, and round-trip charges ₹300: the threshold is ₹240, capture target ₹900, and floor ₹600. Remaining edge ₹800 means captured gross ₹1,200, net ₹900 and realisable net ₹650; neither normal rule fires (only 60% captured and ₹650 < ₹900). Remaining edge ₹500 gives captured 75%, net ₹1,200 and realisable ₹950: `PROFIT_CAPTURE`. Remaining edge ₹200 qualifies as `EDGE_CONVERGED` and takes priority. These use illustrative charge totals, not a broker fee quote.

### Holds, liquidity, and execution-time changes

- No convergence/capture condition means hold, even if the trade is profitable. A low floor alone does not trigger an exit.
- `net_below_floor` means a normal convergence/capture condition was met without sufficient eligible profit, or convergence occurred into zero/negative net. The strategy does not turn convergence alone into a stop loss.
- `unpriced_charges` means net economics could not be computed; absent prices can also produce this math-level label. The expiry/manual paths can override profitability, but still need executable prices.
- `insufficient_exit_liquidity` means the rules want an exit but current usable quantity/freshness is insufficient. Atomic modes require the full lot at each reverse touch. Legging/live instead check depth within the bounded order limits after the queue model for every outstanding role.
- Closed market, unhealthy quote source, an in-flight close, or pending persistence prevents a new automatic attempt. `market_closed` and `feed_unhealthy` exist in the blocked-reason type, but the monitor currently returns early for these conditions rather than always setting those strings on the metrics.
- `RECOVERY` blocks ordinary automatic and manual closing until quantities/order attribution are reconciled. Known `PARTIALLY_EXITED` exposure follows the separate flattening path below.

Atomic `paper_touch` / `paper_latency` exits recalculate fees and the normal rules on their proposed executed prices. At that stage expected exit slippage is zero because price deterioration is already in the actual price. If the normal rule no longer passes, `edge_disappeared` rejects that simulated exit and leaves the position open. An active expiry safety window bypasses this profitability recheck even if the originally selected reason was a normal reason.

`paper_legging` and `live` exits are independent orders: once closing fills occur, the engine records them and their fees, even if the final result is below the target/floor. It does not reverse a completed close simply to make the entry-time profit estimate true. Partial fills trigger remaining-exposure flattening. This distinction matters when interpreting an exit reason beside a lower-than-expected realised result.

The detailed [execution guide](./box-live-execution.md) explains order types, paper legging, aborted legging, and failure codes. `edge_disappeared` is an execution outcome, not a fifth trade exit reason; `execution_simulator_error` is a technical fault, not an economic reason to exit.

Expiry safety currently begins at 14:45 IST because the code subtracts 45 minutes from a hardcoded 15:30 reference, while the general market-hours check remains open through 15:40. The effective safety period can therefore be about 55 minutes. It may override profitability but cannot invent a price or fill.

## Partial exits and recovery

The engine persists `remaining_qty_by_role` independently for `k1_ce`, `k2_ce`, `k2_pe`, and `k1_pe`. An exit submits only nonzero roles in their exact remaining quantity. Confirmed fills reduce only their own role, and partial exit charges/gross values accumulate across append-only attempts.

| State | Meaning |
| --- | --- |
| `BOX` | Four equal positive remainders |
| `PARTIALLY_EXITED` | Known unequal/zero role remainders; prioritized for further flattening |
| `RECOVERY` | Quantity, persistence, ownership, or reconciliation is uncertain |
| `FLAT` | All roles are zero |

An over-close is an invariant breach, not silently clamped. A known partial result retries only the exact remainder, without waiting for convergence or the profit floor. Automatic retries are throttled by `max(250 ms, legTimeoutMs)` (500 ms by default). They reuse the first exit attempt’s reason, falling back to `EDGE_CONVERGED` if absent; while expiry safety is active, the cleanup reason becomes `EXPIRY_SAFETY`. Thus an inherited reason on the final close need not indicate a fresh rule crossing. An uncertain recovery projection pauses normal closing until broker truth or safe attribution is established.

Partial-exit P&L now separates durable realised gross from the mark on the exact remaining quantity of each role:

```text
partial gross = sum(exit attempts’ realised gross) + remaining-quantity unrealised gross
partial net = partial gross - entry charges
              - incurred exit charges - estimated remaining exit charges
partial realisable net = partial net - expected exit slippage
```

A flat role is no longer marked, so later quote changes cannot alter its realised result. Missing prices on remaining roles produce an unknown mark. Edge/convergence reference figures remain whole-Box values, but a known partial position bypasses normal convergence decisions and goes straight to flattening.

## P&L and margin totals

The page's trade-day total is:

```text
open positions' current net + trades closed today at realised net
```

The initial abort and immediate-unwind result remains in `box_execution_attempts` and is not added to that displayed trade total. Later headless residual reduction persists exact quantity changes and cumulative `flatten_charges` through a versioned projection. These charges are tracked separately from `net_abort_pnl` and included in day-attributed live circuit risk. Complete residual price P&L is still not folded into the page's trade total, so the trade strip and circuit-risk accounting can differ.

The payload's `cumulative_trade_margin` sums stored estimates for open trades and trades closed today; `total_margin_used` remains its compatibility alias. `open_margin_used` and `closed_margin_used` expose the components. `peak_concurrent_margin` tracks the highest sampled sum of open estimates and is replayed from surviving trade intervals after deletion, and `margin_unknown_count` counts missing estimates excluded from the sums. These are estimates rather than actual broker-blocked capital; cumulative trade margin is not simultaneous capital.

Optional P&L caching (`BOX_PNL_CACHE_ENABLED`, default false) stores per-trade daily snapshots in Redis and archives them to Mongo. It preserves the same open-running plus closed-realised definition, with IST archive/verification scheduling and content checks; it does not redefine trading economics.

## Important limitations

- Visible depth and a queue haircut cannot prove queue priority or future liquidity.
- Paper modes do not reproduce every broker, exchange, freeze-limit, or RMS behavior.
- Basket margin is post-entry enrichment: Zerodha includes existing account positions, while Dhan requests a standalone basket estimate.
- Local statutory charges can drift; reconciliation warns but does not rewrite prior decisions.
- A four-option fixed expiry payoff does not remove execution, funding, settlement, assignment, or operational risk.
- See [Box page reference](./box-page-reference.md) for the current controls, field meanings, and display limitations.

## Source map

This document describes the checked-out implementation, not an independently verified current exchange rate card. Relevant backend sources are [scanner.ts](../Cal_Spread_Backend/src/box/scanner.ts), [math.ts](../Cal_Spread_Backend/src/box/math.ts), [config.ts](../Cal_Spread_Backend/src/box/config.ts), [localCharges.ts](../Cal_Spread_Backend/src/box/localCharges.ts), [positionMonitor.ts](../Cal_Spread_Backend/src/box/positionMonitor.ts), [partialExitPnl.ts](../Cal_Spread_Backend/src/box/partialExitPnl.ts), [boxCapital.ts](../Cal_Spread_Backend/src/box/boxCapital.ts), [tradingSession.ts](../Cal_Spread_Backend/src/box/tradingSession.ts), and [engine.ts](../Cal_Spread_Backend/src/box/engine.ts). Decision-focused regression coverage includes [entryDecision.test.mjs](../Cal_Spread_Backend/tests/box/entryDecision.test.mjs), [math.test.mjs](../Cal_Spread_Backend/tests/box/math.test.mjs), and [monitor.test.mjs](../Cal_Spread_Backend/tests/box/monitor.test.mjs). The exact exit-reason vocabulary is in [types.ts](../Cal_Spread_Backend/src/box/types.ts), and technical-fault classification is in [executionFaults.ts](../Cal_Spread_Backend/src/box/executionFaults.ts).
