# Box calculations, fees, and margin

Box trading calculations, charges, and margin checked on 2026-09-20 against frontend `3ac5abe` and backend `803ffe5`. Rates describe executable repository defaults, not independently verified broker tariffs. General market-data fields, calendar calculations and NIFTY OI analytics are preserved in [Non-Box product and technical reference](./non-box-reference.md).

For candidate selection, entry gates and exit-reason priority, see [Box arbitrage](./box-arbitrage.md). For page labels, see [Box page reference](./box-page-reference.md).

## Box entry calculations

Let `K1 < K2`, `W = K2 - K1`, and `Q = lot size`.

### Entry sides

| Role | Long Box | Short Box |
| --- | --- | --- |
| K1 call | Buy at ask | Sell at bid |
| K2 call | Sell at bid | Buy at ask |
| K2 put | Buy at ask | Sell at bid |
| K1 put | Sell at bid | Buy at ask |

The common signed representation is:

```text
net debit per unit = sum(+price for each BUY, -price for each SELL)
direction sign     = +1 for Long Box, -1 for Short Box
gross edge/unit    = direction sign × W - net debit per unit
gross edge         = gross edge/unit × Q
```

Expanded:

```text
long debit = ask(K1 CE) - bid(K2 CE) + ask(K2 PE) - bid(K1 PE)
long gross edge = (W - long debit) × Q

short credit = bid(K1 CE) - ask(K2 CE) + bid(K2 PE) - ask(K1 PE)
short gross edge = (short credit - W) × Q
```

The initial candidate evaluator requires the entire lot at the exact best touch on every role. This conservative scanner gate applies in all modes—even when deeper levels inside the later limit would sum to a lot. After qualification, execution depends on mode:

- `paper_touch` fills the qualified snapshot at its touch;
- `paper_latency` revalidates a fresh touch after simulated delay;
- `paper_legging` and `live` derive a bounded marketable limit from the touch and may walk multiple eligible depth levels;
- depth-aware modes apply a queue model before treating displayed quantity as available.

With the default two-tick chase and ₹0.05 fallback tick size, a buy limit is up to ₹0.10 above its reference and a sell limit up to ₹0.10 below it. The baseline queue haircut removes 30% of displayed quantity; the paper profile and queue calibration can further affect modeled availability, so this is not a universal realized fill fraction. A whole requested lot must still be executable inside the bound before an entry or ordinary exit; deeper eligible levels may make up quantity removed from the touch by the haircut or a changed book. For live orders this is only a pre-check: broker cumulative fills, not depth, decide what actually filled. Protective unwinds and residual reduction retain bounded prices but do not require full-quantity depth in advance, because reducing whatever can fill is safer than refusing the attempt.

### Pre-execution expected net

The initial decision uses:

```text
expected net = detected gross edge
             - local entry charges
             - estimated local exit charges
             - expected entry slippage
             - expected exit slippage
             - safety buffer
```

Current code defaults are:

| Input | Default |
| --- | ---: |
| Gross prefilter | ₹1,200 |
| Minimum expected-net gate | ₹1,200 |
| Expected entry slippage allowance | ₹250 per whole box |
| Expected exit slippage allowance | ₹250 per whole box |
| Safety buffer | ₹150 |

The gross threshold is only a cheap prefilter. The final gate is expected net. A legacy positive `min_net_edge` can raise the effective gate, which is the maximum of the two configured net thresholds.

After execution, the engine recalculates using simulated fills or broker-confirmed live fills. The entry slippage is already embedded in executed gross edge, so the fixed entry-slippage allowance is set to zero at this stage. Measured entry slippage is recorded but is not subtracted a second time. The future exit allowance and safety buffer remain.

Direction-normalized measured slippage per unit is:

```text
BUY:  executed price - detected price
SELL: detected price - executed price
```

It is multiplied by the lot size and summed; a negative number means price improvement.

## Box charges

Box decisions use a synchronous local NSE-options rate card so a broker network call is not part of the hot path. The Zerodha calculator’s executable defaults are:

| Charge | Current code behavior |
| --- | --- |
| Brokerage | `min(₹20 per order, optional percentage cap)`; cap defaults off |
| STT | 0.15% of sell-side option premium, rounded to nearest rupee |
| Exchange transaction | 0.03503% of turnover |
| IPFT | ₹50 per crore of turnover |
| SEBI | 0.0001% of turnover |
| Stamp duty | 0.003% of buy-side turnover |
| GST | 18% of brokerage + exchange transaction (including IPFT) + SEBI |

Each leg's value is `quantity × price`. Charge heads other than STT follow the calculator's paise rounding, then the rounded heads are summed. The rate card is stored as `zerodha-nse-options-2026-04-01` so old trades remain interpretable after rate changes.

At construction, `src/index.ts` injects either `LocalChargeCalculator` or `DhanChargeCalculator` based on the active broker. Dhan records are labelled `dhan_estimate`, with version `dhan-nse-options-2026-04-01` by default and `DHAN_*` overrides. Its current sell-STT default is **0.1%**, whereas Zerodha’s is **0.15%**; the remaining listed numerical defaults match. Do not infer identical rates from comments claiming the statutory defaults match.

After a confirmed fill, the reconciler can compare local charges with Kite’s virtual contract-note calculation and store the verdict alongside the original decision. This remains Kite-wired, so it is not independent Dhan contract-note verification. The injected local calculator is selected at construction, which also leaves runtime broker-switch charge consistency as a limitation; feed/order routing support alone does not establish charge parity.

STT is rounded per executed sell leg/order before summing the group. The backend review records an evidence gap around actual broker contract-note rounding boundaries. No tariff or rounding change is implied by these documentation updates.

One source comment lists exchange transaction charges as 0.035530%, but the executable default and environment template use 0.03503%. These docs follow the code that actually runs.

### Entry fees, estimated exit fees, and final exit fees

The same local calculator is used at different prices and quantities during the trade:

| Stage | Orders being charged | How the number is used |
| --- | --- | --- |
| Candidate / ENTRY GATE | Four proposed entry sides at detection touches, one lot each; then the same prices with sides reversed for the exit estimate | Subtract both groups, both slippage allowances, and the safety buffer from detected gross edge |
| All entry legs filled | Four actual entry sides at their simulated or broker-confirmed fill prices; reverse those sides at the same prices to estimate exit fees | Persist entry fees and the entry-time exit estimate; recompute expected net without the entry-slippage allowance |
| Open Box | Closing sides at current executable touches | Recompute estimated exit fees and current net / realisable net; use the stored exit estimate if a complete priceable group is unavailable |
| Confirmed exit | Actual closing quantities and fill prices | Deduct incurred exit fees from realised gross P&L |
| Partial exit | Each attempt's positive confirmed quantities, plus a separate estimate for the quantities still open | Accumulate incurred fees without charging already-flat quantities again |
| Aborted entry and unwind | Only quantities that entered, and separately only quantities that were reversed | Record entry and unwind fees in the execution-attempt ledger, even though no normal Box trade opened |

An estimated exit fee is **not necessarily equal to the entry fee**: reversing sides changes which premiums attract STT and stamp duty. Reusing entry prices is the implementation's projection, not a guarantee that future exit fees cannot be higher. Actual slippage changes fill prices and therefore turnover-based fees too.

Four fully executed entry orders and four fully executed exit orders have ₹160 flat brokerage in total at the default ₹20/order, before taxes and other fees. That is not a fixed round-trip fee: quantities, prices, a configured brokerage cap, and additional exit/unwind attempts change the result. Fill slices of one modeled order are combined into its quantity and average price; they are not each charged a separate ₹20. Further exit attempts can incur further brokerage on the new charged order lines.

For a partial position whose remaining exit prices cannot all be estimated, the monitor falls back to the entry-time full exit-fee estimate multiplied by the fraction of total quantity still open. This is only a fee fallback; it does not supply missing execution prices or authorize a close.

### Per-order arithmetic and rounding

For the Zerodha calculator, let `r2(x) = Math.round(x × 100) / 100` and `V = r2(quantity × fill price)`. With default rates:

```text
brokerage = r2(20)                     # or r2(min(20, V × configured cap% / 100))
STT       = SELL ? Math.round(V × 0.0015) : 0
IPFT      = r2(V × 50 / 10,000,000)     # add legacy BOX_IPFT_PCT if configured
exchange  = r2(V × 0.0003503 + IPFT)
SEBI      = r2(V × 0.000001)
stamp     = BUY ? r2(V × 0.00003) : 0
GST       = r2((brokerage + exchange + SEBI) × 0.18)
leg fee   = r2(brokerage + STT + exchange + SEBI + stamp + GST)
group fee = r2(sum(each charged leg's fee))
```

Dhan uses `STT = Math.round(V × 0.001)` for sells at its current default. It calculates heads from unrounded `quantity × price` and combines unrounded IPFT with exchange transaction charges before rounding that combined head; Zerodha rounds turnover and IPFT first. Thus equal configured rates do not guarantee paise-for-paise equality between the two implementations. Both round STT per sell order before adding the group; disabling their respective `*_STT_ROUND_NEAREST_RUPEE` flag changes that head to paise rounding.

For a Zerodha order of 100 options at ₹100 (`V = ₹10,000`):

| Head | BUY | SELL |
| --- | ---: | ---: |
| Brokerage | ₹20.00 | ₹20.00 |
| STT | ₹0.00 | ₹15.00 |
| Exchange including IPFT | ₹3.55 | ₹3.55 |
| SEBI | ₹0.01 | ₹0.01 |
| Stamp duty | ₹0.30 | ₹0.00 |
| GST | ₹4.24 | ₹4.24 |
| Total | **₹28.10** | **₹42.80** |

This is an arithmetic example using repository defaults, not a broker bill. `BOX_*` / `DHAN_*` rate overrides can change it. `computed_by`, broker identity, and `charge_rate_version` explain provenance; the legacy `source: "kite"` or `"kite_estimate"` label alone does not mean the broker verified a local value. A reconciliation result is stored alongside the local decision rather than replacing the fees that authorized entry.

## How margin is calculated

### The key distinction

Calspread does **not** contain a local broker-margin formula. Box uses the active broker’s margin provider. For Zerodha, the proposed basket is sent with `consider_positions=true`:

```text
POST /margins/basket?consider_positions=true
```

It reads the response's `initial.total` and `final.total`, then selects:

```text
stored total = final.total || initial.total
```

This means margin is Zerodha's point-in-time net basket estimate, including hedge/spread benefit and the effect of existing positions in the connected account. It is not guaranteed to equal a standalone theoretical margin for only those legs. The JavaScript `||` also means an exact zero `final.total` falls back to `initial.total`.

Application users do not get isolated brokerage contexts. Zerodha requests use the shared Kite session; Box margin requests route through the active-broker provider.

### Box margin request

The Box margin-calculator basket contains the four direction-specific entry orders for one lot with `regular / NRML / MARKET / price=0` fields, plus each role's recorded entry price as `reference_price` when available. The broker provider removes that extra hint for Zerodha and uses it for Dhan. This request is hypothetical even when live execution itself used bounded LIMIT orders. Margin is fetched after the trade projection has been stored, so it is enrichment rather than an affordability gate. There is no local SPAN/exposure formula and no deduction of margin from expected net or P&L.

The engine:

1. tries up to four times;
2. waits 1.5 seconds, 3 seconds, then 4.5 seconds between retries;
3. accepts a finite zero or small result;
4. stores `max(0, round(total))`;
5. later performs up to five bounded backfill rounds for an open position still missing margin.

If all attempts throw/fail, margin remains `null` and is counted as unknown. Broker margin itself never gates Box entry or exit.

For Dhan, the registry resolves instrument security IDs and prefers `POST /margincalculator/multi` with all four real entry sides and carry-forward `MARGIN` product. The request puts the legs in `scripList`, with `dhanClientId` only at the top level. It explicitly sets `includePosition=false` and `includeOrder=false`: this estimates the basket on its own, unlike Zerodha's account-position-aware request.

Dhan leg prices follow this order: positive finite `reference_price` (normally the recorded entry fill), then positive finite order `price`, then ₹0.05 as a last resort. It no longer substitutes ₹0.05 for every zero-price hypothetical MARKET order. The last resort lacks the actual premium information and must not be treated as an accurate price estimate.

The normalizer reads `totalMargin`, `totalMarginRequired`, or `total_margin`, optionally under `data`, and requires a positive total. A readable result is rounded and tagged `dhan_multi`. Failed/unreadable multi-margin, including a zero/negative total, falls back to summing individual margin requests tagged `dhan_per_leg_fallback`. That sum loses the basket hedge benefit and is explicitly warned about in logs. Registry status exposes `last_margin_source`; the engine persists only the rounded numeric trade margin, not complete per-trade source/hedge metadata.

**Current limitation:** the fallback can sum only resolved/successfully priced legs, so it is not a guaranteed upper bound. If no leg is resolved or priced, the provider returns `total: 0, source: "unavailable"`. The engine checks only whether `total` is finite and can store this zero instead of counting it unknown. Read zero and fallback figures with this implementation gap in mind.

### Per-Box order-notional admission cap

`BOX_LIVE_MAX_BOX_CAPITAL_RUPEES` and `BOX_PAPER_MAX_BOX_CAPITAL_RUPEES` control a separate entry gate (default `0`, disabled):

```text
gross entry order notional = sum(abs(bounded LIMIT price × leg quantity))
```

The four prices come from the actual bounded entry requests; BUY/SELL amounts are not netted. Comparison uses integer paise; exactly at the cap passes, one paise above fails. An enabled cap refuses an incomplete priced basket. This measures gross order premium, not broker margin or maximum loss; in particular, a SELL limit is a minimum permitted fill price, so the metric should not be presented as a mathematical upper bound on actual total transacted premium. Admission is checked before submission and again after waiting/repricing as applicable; exits and residual reduction are exempt.

### What “margin used today” means

```text
open margin shown   = sum(stored margin estimates for currently open boxes)
closed margin shown = sum(stored estimates for boxes closed today)
total margin shown  = open margin shown + closed margin shown
```

The explicit field is now `cumulative_trade_margin`; `total_margin_used` remains a deprecated alias. Both are the arithmetic sum of estimates captured at different times. In paper modes no capital is blocked; in live mode the connected account can have real positions, yet this summed field is still **not actual deployed capital, peak concurrent margin, or necessarily an upper bound**, because each component can reflect a different account state.

`peak_concurrent_margin` separately tracks the largest sampled sum of open stored margins and can be recomputed by replaying surviving trade intervals after deletion. Replay uses half-open `[opened_at, closed_at)` intervals and excludes unknown/invalid margin. It remains a peak of stored estimates, not broker-reported account capital. `margin_unknown_count` counts missing figures, subject to the Dhan zero-handling caveat above.

## Box exit and P&L calculations

Closing sides reverse the entry. For the four closing fills:

```text
exit credit/unit = sum(+price for closing SELL, -price for closing BUY)

gross P&L = (exit credit/unit - entry net debit/unit) × Q
round-trip charges = entry charges + current exit charges
current net P&L = gross P&L - round-trip charges
realisable net P&L = current net P&L - expected exit-slippage allowance
```

Convergence measures are:

```text
remaining edge = (direction sign × W - exit credit/unit) × Q
captured edge  = gross edge at entry - remaining edge
captured %     = captured edge / abs(gross edge at entry)
```

Defaults include:

```text
convergence threshold = max(₹200, 20% × entry expected-net edge)
profit-capture target = 75% × entry expected-net edge
minimum normal-exit realisable net = ₹600
minimum captured percentage = 75%
expiry-safety activation = 14:45 IST on expiry day
```

A normal automatic exit needs a positive current net, the profit floor, and either convergence or capture. `EDGE_CONVERGED` takes priority when both normal rules pass; `PROFIT_CAPTURE` is considered next. Expiry safety may override profitability, but it still requires usable prices and execution readiness for the outstanding roles. The Box monitor derives 14:45 by subtracting 45 minutes from a hardcoded 15:30 reference, while the backend's current general market-hours check runs through 15:40; the effective safety period can therefore be about 55 minutes. See [Monitoring and exit decision](./box-arbitrage.md#monitoring-and-exit-decision) for the exact comparisons, configuration switches, reason priority, manual close, and hold conditions.

For normal automatic `paper_touch` / `paper_latency` exits, the monitor checks the rule again at simulated fill prices, without a future exit-slippage allowance. Manual close and an active expiry-safety window bypass that profitability recheck, including when expiry is active but the original trigger had a normal reason. `paper_legging` and `live` must retain actual partial or complete fills even if final profit falls below the target; those fills cannot be rejected after the fact. Final realised net subtracts incurred fees from executed gross P&L, without subtracting safety buffer or hypothetical slippage again.

Each role persists its own remaining quantity. Known partial closes accumulate gross results and charges and retry only the exact remainder. Unequal remainders produce `PARTIALLY_EXITED`; uncertainty, an over-close, ownership mismatch, or persistence failure after a confirmed fill produces `RECOVERY`. A trade becomes `FLAT` only when every role reaches zero.

Partial-exit running P&L is now quantity-aware (`partialExitPnl.ts`):

```text
running gross = frozen realised gross from prior exit attempts
              + mark-to-market gross on remaining quantities only
running net   = running gross - entry charges
              - incurred cumulative exit charges
              - estimated exit charges on remaining quantities only
```

For aborted entry quantities, the initial attempt records:

```text
gross abort P&L = sum(unwound quantity × (unwind price - entry price)) for entry BUYs
               + sum(unwound quantity × (entry price - unwind price)) for entry SELLs
net abort P&L   = gross abort P&L - fees on entry fills - fees on unwind fills
```

The fields `legging_gross_loss` / `legging_net_loss` are signed P&L: negative means loss, positive means gain. An outstanding residual has not yet realised its future price P&L. Later reduction fees are recorded separately as `flatten_charges`; do not assume `net_abort_pnl` already includes the full lifetime outcome. See [Box execution](./box-live-execution.md) for the outcome/rejection codes.

A closed leg’s later price cannot change running P&L or add another exit-charge estimate. A missing usable mark on a remaining leg leaves the corresponding P&L unavailable. Whole-box edge/convergence figures remain reference metrics; a `PARTIALLY_EXITED` position goes directly to remainder flattening rather than waiting for the normal convergence decision.

## Day P&L

The displayed Box day P&L is:

```text
day net = sum(open positions' current touch-based net)
        + sum(trades closed today at realised net)
```

Initial aborted-entry and immediate-unwind results are stored separately in `box_execution_attempts`. The displayed trade day-P&L aggregation does **not** add those losses. The live daily-risk seed includes this durable initial abort/unwind P&L, so the UI total and circuit-breaker accounting answer different questions. Later residual-reduction charges are persisted separately in `flatten_charges`, with day-specific charge metadata, and deducted incrementally from live risk accounting (including restart seeding). They do not rewrite `net_abort_pnl`. Later residual price-move P&L still is not a complete lifetime P&L component of that initial-abort field.

Null/non-finite individual trade P&L contributes zero to day aggregation; the total therefore does not prove every exposure was markable. Aborted-attempt P&L remains a separate ledger. Deletion now uses durable fences, all-day cache eviction and archive proof reconciliation to prevent deleted rows from reappearing.

If an unwind leaves quantity, the attempt stores exact unresolved quantity. A headless residual-reduction loop owns it and shrinks only confirmed remainders; it does not convert the residual into a normal four-leg Box. Restart restoration is best-effort, capped at 200 records, and currently turns a Mongo query error into an empty result, so operators must not treat an empty restored set as proof of no exposure. Persistence failure or uncertain live quantity moves active handling into recovery rather than blindly replaying an order.

## Source map for Box calculations

- [Math](../Cal_Spread_Backend/src/box/math.ts), [configuration](../Cal_Spread_Backend/src/box/config.ts), and [order-notional gate](../Cal_Spread_Backend/src/box/boxCapital.ts).
- [Zerodha local charges](../Cal_Spread_Backend/src/box/localCharges.ts), [Dhan charges](../Cal_Spread_Backend/src/brokers/dhan/charges.ts), [broker margin provider](../Cal_Spread_Backend/src/brokers/registry.ts), and [application wiring](../Cal_Spread_Backend/src/index.ts).
- [Partial-exit marks](../Cal_Spread_Backend/src/box/partialExitPnl.ts), [position monitor](../Cal_Spread_Backend/src/box/positionMonitor.ts), [margin replay](../Cal_Spread_Backend/src/box/marginReplay.ts), and [day aggregation](../Cal_Spread_Backend/src/box/pnlSnapshot.ts).
