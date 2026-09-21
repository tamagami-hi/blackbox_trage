# Box page reference

Trading labels and decision formulas checked on 2026-09-20 against frontend `3ac5abe` and backend `803ffe5`; unrelated page sections retain their earlier review scope.

## What `/box` actually is

The page is a React control and observation surface for the backend-owned Box engine. The browser does not calculate candidates, submit individual legs itself, or monitor positions while closed. It receives snapshots, renders backend calculations, and sends scanner, tuning, strike-window, execution/session-control, manual-close and paper-record deletion requests.

Both application roles—full admin and restricted trade—can access the page. That application token is separate from the backend active-broker session, so page access does not prove the data feed or broker session is healthy.

## Execution controls and access

The frontend now recognizes `live` alongside `paper_touch`, `paper_latency`, and `paper_legging`. The header, help introduction, execution panel, and footer distinguish real broker orders from paper fills. The execution panel reports the active broker, deployment capability, entry and live-order permissions, circuit, reconciliation/feed readiness, open/residual exposure, queue occupancy, and backend-provided blockers.

Full admins can independently toggle:

- `box_live_order_enabled`: permission to manage existing live exposure;
- `box_emergency_flatten`: permission for emergency flattening;
- `box_entry_enabled`: permission to create new exposure, with a UI confirmation before enabling.

Arming emergency flatten is only a permission change. This page still has no action to execute an attributed emergency flatten, reconcile broker state, or cancel working orders. Use the backend operations described in [Box live execution and safety](./box-live-execution.md).

Execution mode is a startup boundary. LIVE and PAPER LATENCY are displayed as inert mode choices; moving to them requires the appropriate environment and restart. Full admins can request a backend preview and switch between standard and live-parity paper-legging profiles when the backend permits it. `stress` exists in the API contract but has no selector here. A paper deployment cannot become live through these controls.

Both full-admin and restricted trade roles can access the page. Full-admin checks protect live arming, profile changes, session controls, and paper-trade deletion server-side. Trade-role users can still RUN/STOP, change the strike level and persisted thresholds, and request a manual close; these requests follow the configured backend execution path.

The page's token authenticates application access, not a personal broker account. Box data/execution use the backend's active broker (Zerodha or Dhan), and missing broker tags on older trade records display as Zerodha. Browser streaming uses an authenticated SSE URL; application access alone does not prove broker/feed readiness.

## Trading session and risk panels

The session panel exposes full-admin arm-one-shot, arm-unlimited, custom integer budget (0–10,000), and disarm actions. It reports session state, consumed and completed cycles, remaining budget, current trade, aborted attempts, arming identity/time, and arm count. A full established Box consumes a cycle; reaching FLAT completes it. Failed entries that never establish a Box do not consume a cycle. Budget exhaustion blocks new entry while monitoring and exposure reduction continue. Backend re-arm refusals and durable-read/write failures are surfaced; an unenforced budget is explicitly labelled.

The read-only risk panel reports:

- the live per-Box gross entry-order notional cap, calculated from bounded LIMIT requests as `sum(abs(limit_price × quantity))`, and last admission evidence;
- a configured paper capital mirror as advisory, not enforced;
- one-active-Box-per-underlying policy, activity reasons, and durable lock indicators;
- maximum open Boxes and the separate session limit;
- per-Box entry submission concurrency, base execution concurrency, and observed burst occupancy;
- daily loss limit and backend-reported realised P&L.

These risk limits are environment configured; the panel does not edit them. The gross-notional cap is distinct from basket margin.

**Freshness limitation:** execution/session/risk panels load through `GET /api/box/execution-control` on mount and after local execution/session changes. They are not refreshed by SSE snapshots, entry/exit events, or a timer. Their circuit, queue, session counters and risk evidence can become stale while prices remain live. A failed control read has a separate warning and retains the last loaded control state.

## Header controls

### RUN / STOP

- **RUN** enables candidate discovery and automatic entry attempts.
- **STOP** prevents new discovery.
- Existing positions, partial exits, and residual exposure remain backend-owned and can continue to be monitored or reduced.

In live mode RUN alone is not enough: independent live permissions, session budget and backend readiness checks must also permit entry. The execution and session panels expose the corresponding operator controls.

### ATM strike level

`ATM ±1`, `ATM ±2`, and `ATM ±3` request 3, 5, or 7 discovery strikes. That yields 3, 10, or 21 pairs per enabled direction. Existing positions are unchanged.

### Entry tuning

The editor exposes exactly:

- minimum expected-net profit;
- safety buffer.

Values are rounded to nonnegative integers and checked against backend-provided bounds. The frontend asks for confirmation below a ₹100 gate, but the backend accepts a valid zero without a confirmation field. Saved values persist server-side and apply from the next candidate evaluation, not retroactively to open positions. The safety buffer is deducted inside expected net; older copy implying it sits outside the gate is wrong.

### Entry gate and safety buffer in the decision

**ENTRY GATE** is `max(minExpectedNetProfit, positive legacy minNetEdge or 0)`. Both the gross prefilter (`grossEdge >= minGrossEdge`) and `expectedNet >= entryGate` must pass; equality passes. A high-looking gross edge alone is insufficient. Missing charge estimates reject the entry rather than treating fees as zero.

```text
At detection:
expectedNet = grossEdge − entryFees − estimatedExitFees
              − expectedEntrySlippage − expectedExitSlippage − safetyBuffer

At the final entry-price check:
expectedNet = grossEdgeAtEntryPrices − entryFeesAtEntryPrices
              − estimatedExitFees − expectedExitSlippage − safetyBuffer
```

Entry slippage is already reflected in final entry prices, so measured entry slippage is recorded for analysis and is not deducted twice. **SAFETY BUFFER** is a rupee deduction inside this entry calculation. It is neither a broker charge nor a stop-loss or a second deduction from realised P&L. For example, gross ₹2,500 minus entry/exit fees ₹100/₹100, entry/exit allowances ₹250/₹250 and buffer ₹150 leaves expected net ₹1,650; that passes a ₹1,200 gate before the later execution checks.

These values are whole-Box rupees, not per-leg amounts or percentages. Source defaults are entry gate ₹1,200, gross prefilter ₹1,200, safety buffer ₹150 and entry/exit slippage allowances ₹250 each. Environment and persisted tuning can override them; read the page's current settings for the running engine. See [`evaluateEntryDecision`](../Cal_Spread_Backend/src/box/math.ts), [`requiredNetProfit`](../Cal_Spread_Backend/src/box/config.ts), and [Box entry/execution flow](./box-arbitrage.md).

## Status strip

The rendered strip summarizes scanner/market state, required expected net, direction enablement, safety buffer, F&O universe, price source, strike window, execution mode, one-lot design, book trust window, feed age, approximate exchange lag, watched underlyings, candidate count, and open count.

**BOOK TRUSTED FOR** is `quote_max_age_ms`, default 15,000 ms, displayed in seconds. A leg is fresh only if its book age satisfies `0 <= now − quote.at <= quoteMaxAgeMs`. This is a maximum age accepted for a trading decision, not a promise to fill within that period and not the time a position may be held. Freshness and available quantity are separate checks: the initial scanner needs a full lot on each required side at the exact best price. Later depth-aware execution has its own quantity and bounded-price checks. See [`evaluateLeg` / `evaluateCandidate`](../Cal_Spread_Backend/src/box/math.ts).

Feed age and exchange lag differ. Feed age is time since the newest book anywhere in the Box universe. Exchange lag compares server receive time with the feed's exchange timestamp and can include clock skew; Kite timestamps have second resolution.

The separate execution panel adds circuit, readiness and exposure reports, but is not a continuously refreshed or complete broker-order/recovery console. Absence of an alert is not evidence that every backend safety check currently passes.

## Closed-market view and limits

An authenticated page can request an indicative `last_close` rebuild even with the scanner STOPPED. It distinguishes the latest observed session, non-executable rows, and stale/missing legs. These rows cannot trade.

Two different caps are surfaced:

- the live WebSocket token budget, 2,200 by default;
- the after-hours indicative preview cap, 150 underlyings by default.

They should not be interpreted as the same capacity limit.

## Day P&L and margin strip

The displayed trade total is:

```text
open positions' current net + trades closed today at realised net
```

For a partially exited position, the backend combines frozen realised gross from completed exit fills with current marks on remaining quantities only. It deducts entry charges, incurred exit charges and estimated charges for the remaining exit. Already-flat legs no longer move running P&L. The frontend renders these corrected totals even though its cards do not expose the full quantity breakdown.

It also shows stored margin estimates for open trades, today's closed trades, their arithmetic sum as **Cumulative trade margin** (falling back to legacy `total_margin_used`), and the unknown-margin count. **Peak concurrent margin** is shown separately when returned. The backend normally updates this from sampled sums of open stored margins; paper deletion can recompute it by replaying remaining trade intervals. It is still based on stored basket estimates, not a broker capital ledger, despite the tooltip calling it a real measurement.

Some current tooltips call these amounts “blocked” and describe the sum as an upper bound. That wording is stale. In paper modes no capital is blocked. In live mode real positions may consume capital, but the displayed values are still estimates captured at different account states; their sum is not actual deployed capital, peak concurrent margin, or reliably an upper bound.

Initial abort/immediate-unwind losses are not part of the displayed trade-day P&L. They appear in the execution-attempt ledger and can feed live circuit-risk seeding. Later headless residual reductions track remaining quantity but do not fully add their fills/charges to that abort P&L.

## Opportunities tab

### Watching versus visible opportunities

**Watching** reports the backend's active underlying windows and total generated Box candidates, including each enabled direction. The **Opportunities** tab count is only the number of rows returned for display. The page has no manual stock watchlist or frontend ranking: it renders the backend's selected rows in their returned order. See [universe and data quality](./box-arbitrage.md#universe-and-data-quality) for how stocks, expiry and strike windows are selected.

For display, ordinary rows need strictly positive gross edge; they need not clear the entry gate or gross entry prefilter and may have stale or insufficient liquidity. `OPEN`, `PAPER_OPENED` and `LIVE_OPENED` rows can remain visible without positive gross edge. The backend sorts descending by `expected_net_profit`, falling back to `gross_edge` when expected net is unknown, then takes up to `BOX_MAX_PUBLISHED_OPPORTUNITIES` rows (default 60). This cap applies across all underlyings, with no per-stock quota. A watched stock can therefore have no visible row, while another has several strike-pair/direction rows.

`ELIGIBLE` is assigned from quote validity and economics before checks such as RUN state and execution capacity. A visible eligible row is not a promise that entry will start. Sources: [`getStatus` / `getOpportunities`](../Cal_Spread_Backend/src/box/engine.ts), [`publish` / `listOpportunities`](../Cal_Spread_Backend/src/box/scanner.ts), and the Opportunities renderer in [`Box.tsx`](../Cal_Spread/src/Box.tsx).

### LONG BOX and SHORT BOX

All four contracts share the underlying and expiry, with `K1 < K2`, width `W = K2 − K1` and quantity `Q = one contract lot` on every leg. Direction is part of the candidate, not an inference from whether today's P&L is positive.

| Contract | LONG_BOX entry | SHORT_BOX entry |
| --- | --- | --- |
| K1 CE | BUY | SELL |
| K2 CE | SELL | BUY |
| K2 PE | BUY | SELL |
| K1 PE | SELL | BUY |

Every exit reverses its entry side. At the quote stage BUY uses ask and SELL uses bid. Let signed entry debit per unit `D = sum(BUY prices) − sum(SELL prices)` and direction sign `s = +1` for long, `−1` for short. The gross **ENTRY EDGE** is `(s × W − D) × Q`. Thus long edge is `(width − debit) × Q`; short edge is `(credit − width) × Q`, with `D` negative for a normal short credit. Entry cost on the card remains signed, so a negative cost denotes money received.

The width describes the fixed expiry payoff/liability of a complete Box. The engine trades the change in the executable spread and normally exits before expiry; positive theoretical expiry edge does not guarantee a profitable immediate unwind. The selected-chain side helper currently always draws long roles, so use the actual position direction and stored entry sides for a short Box. Sources: [`BOX_ENTRY_SIDES_BY_DIRECTION`](../Cal_Spread_Backend/src/box/types.ts), [`evaluateCandidate`](../Cal_Spread_Backend/src/box/math.ts), and [`boxLegSide`](../Cal_Spread/src/Box.tsx).

### Candidate metrics

Each row is already calculated by the backend:

| Field | Meaning |
| --- | --- |
| Direction | Long or Short Box side map |
| K1, K2, width | Strike pair and fixed payoff per unit |
| Box value/cost | Signed four-leg quote-time debit or credit |
| Gross edge | Difference from strike width before costs |
| Entry/exit fees | Local charge estimates |
| Execution cost | Modeled slippage allowance at the decision stage |
| Safety buffer | Extra amount deducted before qualification |
| Expected net | Gross edge minus all modeled costs |
| Depth/liquidity | Whether every role supplies a full lot at its exact best touch for the initial scanner gate |
| Freshness | Age of required books, evaluated separately from depth |

`ELIGIBLE` means the data and economics passed at that evaluation. It does not prove a later paper fill and never proves a real exchange fill. In depth-aware modes the final fill may use multiple levels; in live mode only broker cumulative fills are truth.

Typical blocks include missing/stale books, missing side, insufficient bounded depth, queue haircut, cross-leg timestamp skew, stale underlying, unhealthy feed, closed market, weak gross/expected net, unpriced charges, duplicate candidate, execution failure, or live safety controls.

### Expanded chain

The expanded chain follows the active ATM window: 3, 5, or 7 strikes for ±1, ±2, or ±3. It shows CE/PE bids, asks, quantities, ages, and selected-role marks and polls approximately once a second. Some frontend comments/tooltips still describe it as fixed ±3; current backend data follows the selected level. The hot scanner acts on backend WebSocket books independently.

The current highlighting helper always uses Long Box role marks. A selected Short Box can therefore be visually marked incorrectly even though backend direction, opportunity math, and stored position are correct.

## Open positions

Each card renders:

- underlying, direction, strikes, expiry, lot size, and holding time;
- entry fills and current reverse-side touches;
- quantity, freshness, and estimated executability;
- entry edge/expected net and current/cumulative charges;
- gross, current net, realisable net, remaining/captured edge, and targets;
- stored broker margin estimate or unknown;
- automatic-exit reason and liquidity block.

### Open-card calculation dictionary

For a complete Box, let `X` be signed exit credit per unit: `sum(closing SELL prices) − sum(closing BUY prices)`. A short Box normally has a negative `X`, because buying it back costs money. All card amounts below are whole-Box rupees except the captured fraction. Money is rounded to paise in the backend; captured fraction is also rounded to two decimals before the UI converts it to a percentage.

| Page label | Calculation and decision use |
| --- | --- |
| **ENTRY EDGE** | Original gross edge `(s × W − D) × Q`, before fees or buffers. Stored at entry and used as the captured-edge reference. |
| **EXPECTED NET (ENTRY)** | Stored expected net at the final entry decision, including its safety buffer and future exit allowance. It is a forecast rather than realised P&L. The same recorded amount supplies `entry_net_edge`, the basis of the two rupee exit targets. |
| **Entry cost** | Signed `D × Q`; a credit Box can show a negative amount. |
| **Exit value now** | Signed `X × Q` using the reversed sides at current prices. |
| **Gross P&L** | `(X − D) × Q`. |
| **Entry fees** | Charges recorded for entry. |
| **Est. exit fees** | Current local estimate to unwind. For a partial exit it includes incurred exit charges plus the estimate for quantities still open. |
| **Total charges** | Entry fees + current/estimated exit fees. |
| **CURRENT NET P&L** | Gross P&L − total charges. Safety buffer is not subtracted again. |
| **REALISABLE NET** | Current net − expected future exit slippage. By default this more conservative amount is used for the minimum-profit and rupee profit-capture tests. After actual execution, no future allowance is deducted from those executed prices. |
| **REMAINING EDGE** | `(s × W − X) × Q`; discrepancy remaining at the current executable unwind, before costs. It can be negative if price moves beyond the fixed-payoff reference. |
| **CAPTURED EDGE** | Entry gross edge − remaining edge; equals gross P&L for a complete Box, not profit after fees. |
| **Captured %** | `capturedEdge / abs(entryEdge)`, or unknown when the denominator is zero. This is an independent capture trigger, tested against `minCapturedPct`. |
| **EXIT THRESHOLD** | `max(convergenceFloor, convergencePct × storedEntryNetEdge)`. Converged means remaining edge is at or below this amount. |
| **MIN EXIT PROFIT** | `minExitNetPnl`: the minimum decision net required for either ordinary profit exit. |
| **PROFIT CAPTURE AT** | `profitCapturePct × storedEntryNetEdge`: the rupee decision-net target; it is not calculated from gross entry edge or current remaining edge. |
| **Margin (all 4 legs)** | Stored broker basket estimate; not an extra fee subtracted from expected net or P&L. Unknown is shown as `unpriced`, not zero. See [margin and charge calculations](./market-data-calculations-and-margin.md). |

The exit test uses realisable net when `exitUseRealisableNet` is enabled, otherwise current net. It also requires strictly positive current net. Source defaults: convergence floor ₹200, convergence fraction 20%, minimum exit profit ₹600, rupee capture fraction 75%, gross captured fraction 75%, and realisable-net judging enabled. These are source defaults, not a statement of deployment overrides.

**Reason precedence:** with executable prices, `EDGE_CONVERGED` wins when remaining edge is at/below the threshold and decision net meets the minimum. Otherwise `PROFIT_CAPTURE` requires the same minimum and either decision net at/above **Profit capture at** or **Captured %** at/above `minCapturedPct`. Expiry safety is a fallback when ordinary profit rules do not qualify; it may exit at a loss. A requested close uses `MANUAL`. The detailed expiry, manual, revalidation, partial-exit and recovery paths are in [Box arbitrage](./box-arbitrage.md).

For example, with gross entry edge ₹2,000 and stored entry expected net ₹1,200, default exit threshold is ₹240 and profit capture target ₹900. With remaining edge ₹500, current net ₹1,200 and a ₹250 exit allowance, realisable net is ₹950. The Box has not converged, but it qualifies for `PROFIT_CAPTURE` if the exit can execute: ₹950 exceeds both the ₹600 minimum and ₹900 target. If remaining edge later becomes ₹200 and the profit floor still passes, `EDGE_CONVERGED` takes precedence.

Sources: [`computeExitMetrics` / `evaluateExitDecision`](../Cal_Spread_Backend/src/box/math.ts), [`BoxPositionMonitor.measure`](../Cal_Spread_Backend/src/box/positionMonitor.ts), entry recording in [`engine.ts`](../Cal_Spread_Backend/src/box/engine.ts), and labels in [`OpenBoxCard`](../Cal_Spread/src/Box.tsx).

The risk panel names partially exited, recovery and residual activity, but individual trade types/cards still do not model/render exact unequal remaining quantities or the full recovery state. The backend now uses exact remaining quantities for partial-position running P&L as well as exit orders and persistence. Edge/convergence fields remain whole-Box reference values; a partial position goes directly to flattening instead of using those thresholds to decide whether to exit. The local “why held” helper uses current net rather than the configured realisable decision net and omits the captured-percentage alternative. Its statement that a Box never closes below break-even also omits manual, expiry-safety and residual-flattening exceptions. Treat the backend reason, blocked reason and remaining exposure as authoritative.

“Close now” asks the backend to close. Its API wrapper keeps only the returned open list, and its success notice says “Box closed at the executable touch.” This notice does not itself guarantee four fills or a flat position. Touch/latency paper modes require their current modeled market; depth-aware paper or live modes can return a partial result with exact remainder, and uncertain live state can enter recovery.

## Closed trades and execution attempts

Page mount loads status, execution controls, opportunities and today's history independently, then loads full history after the today request settles. Full history requests up to 1,000 rows; on failure it retries 200. If both fail, today's rows remain visible with a warning that earlier days are unavailable.

Rows merge immutably by ID so a later lightweight cache row does not overwrite an already loaded rich record. History is grouped by IST opened/closed day, with today expanded and earlier days collapsed. Aggregates for older history reflect the rows actually loaded and are not guaranteed all-time totals after the 1,000→200 fallback.

Opening the history tab refreshes today's/full history and lazily requests at most 100 aborted execution attempts. An attempts-load failure is currently swallowed by the UI, so an empty table does not prove no attempts exist.

The rendered attempt table shows resolved time, filled-role count, failed roles, fees, gross/net loss, and reason. Backend audit records can contain more detailed fill, slice, residual, and recovery information than the current table displays.

**ABORTED LEGGING EXECUTIONS** are entry attempts that did not become accepted Box trades. They can include a partial entry followed by unwind or all four fills followed by an economics abort. The filled-role count counts completed roles, so `0/4` does not prove that every `fill_qty` is zero. Read residual quantities and resolution state as well as the reason. `edge_disappeared` reports lost execution-time qualification; `execution_simulator_error` reports an internal technical fault. Neither is a normal closed-trade reason. See [execution outcomes and reason codes](./box-live-execution.md#rejections-aborted-attempts-and-closed-trades) and [abort quantities and fees](./box-live-execution.md#abort-quantities-and-fees).

## Paper-trade deletion and broker history

Open cards and closed rows carry broker badges. The closed-history filter appears when both Zerodha and Dhan records exist; it filters loaded history locally, with missing broker tags treated as Zerodha. It does not switch the backend broker or filter the separate day-P&L strip.

Paper records offer a destructive confirmation modal with the exact trade, optional audit reason (up to 500 characters), and effects on monitoring/history/statistics. A successful `DELETE /api/box/trades/:id` applies the backend's corrected status, open positions and today's history immediately. The backend requires full admin, although the current page exposes paper Delete buttons to trade-role users too; they receive the server refusal.

Live open records have no Delete action and closed live records show “retained.” Real exposure must be managed by closing/flattening, and closed live records remain execution audit records.

## Execution-health panel

The panel now distinguishes parent strategy attempts from internal retries and displays successful, partial-recovered, partial-unresolved, failed, aborted and retry counts. It also renders success/failure rates, detection-to-fill p50/p95, decision deterioration p50/p95, arrival-book execution slippage p50/p95, exit slippage p50, and expected-versus-realised p50. Failure rate is labelled `(failed + partial unresolved) / completed`.

Up to eight rejection categories are shown by count. When legging outcomes exist, the panel shows 4/4 through 1/4 rates, abort count/loss, first-to-last-fill p95, and the most frequently failing role, independent of the displayed mode. The backend has further latency, fill, charge, throughput and order-manager detail that this summary does not render.

## Known misleading copy

Current source contains several contradictions worth treating as UI bugs:

- the paper footer still describes simultaneous touch fills even for latency/legging models; the live footer is now distinct;
- help's qualification formula omits expected entry slippage;
- the empty Opportunities message says it is scanning for at least the gross prefilter amount, although the display can include any positive-gross candidate below that entry threshold;
- attempts copy implies abort loss is included in strategy/day P&L when the displayed day total excludes it;
- margin tooltips say estimates are blocked capital/an upper bound;
- some status tooltips and opportunity badges remain paper-oriented (`ELIGIBLE` displays “AUTO PAPER TRADE”);
- help says paper profiles are not published even though the execution-control panel now reports/selects them;
- the peak-margin tooltip claims the value is never reconstructed, but paper deletion replays remaining intervals;
- the close success notice does not distinguish a partial result from a full close.

The help also describes the profit-capture fraction as a fraction of entry edge, while the rupee target actually uses stored entry **net** edge; the separate captured-percentage branch uses gross entry edge.

The formulas and behavior in [Box arbitrage](./box-arbitrage.md) and [Market data, calculations, and margin](./market-data-calculations-and-margin.md) follow executable backend source rather than those labels.

## Live-update behavior

```text
mount
  -> load status, execution controls and opportunities independently
  -> load today's history, then full history
  -> open authenticated Box SSE

SSE snapshot
  -> keep only newest pending snapshot
  -> render at most every 400 ms

expanded chain
  -> poll visualization about once per second
```

Sound controls persist a local browser preference and provide a test cue. New IDs in the live open snapshot trigger entry audio after the first baseline snapshot; deduplicated `exit` events trigger exit audio. Initial history and deletion do not replay trade sounds. Browser audio restrictions can still require a user gesture.

The browser cadence does not slow strategy decisions. The backend consumes changed books and manages exposure before publishing UI snapshots.

## Source map

- Frontend page: [`Box.tsx`](../Cal_Spread/src/Box.tsx)
- Frontend help/tuning: [`BoxHelp.tsx`](../Cal_Spread/src/BoxHelp.tsx) and [`BoxGates.tsx`](../Cal_Spread/src/BoxGates.tsx)
- Execution/session/risk UI: [`BoxExecutionControl.tsx`](../Cal_Spread/src/BoxExecutionControl.tsx), [`BoxSessionControl.tsx`](../Cal_Spread/src/BoxSessionControl.tsx), and [`BoxRiskControl.tsx`](../Cal_Spread/src/BoxRiskControl.tsx)
- History, P&L and deletion: [`BoxBroker.tsx`](../Cal_Spread/src/BoxBroker.tsx), [`BoxDayPnl.tsx`](../Cal_Spread/src/BoxDayPnl.tsx), and [`BoxDeleteModal.tsx`](../Cal_Spread/src/BoxDeleteModal.tsx)
- Execution metrics and sounds: [`BoxExecutionHealth.tsx`](../Cal_Spread/src/BoxExecutionHealth.tsx) and [`useBoxSounds.ts`](../Cal_Spread/src/useBoxSounds.ts)
- Frontend contracts: [`api.ts`](../Cal_Spread/src/api.ts)
- Engine lifecycle: [`engine.ts`](../Cal_Spread_Backend/src/box/engine.ts)
- Scanner/math: [`scanner.ts`](../Cal_Spread_Backend/src/box/scanner.ts) and [`math.ts`](../Cal_Spread_Backend/src/box/math.ts)
- Execution: [`executionGateway.ts`](../Cal_Spread_Backend/src/box/executionGateway.ts), [`executionSimulator.ts`](../Cal_Spread_Backend/src/box/executionSimulator.ts), and [`orderManager.ts`](../Cal_Spread_Backend/src/box/orderManager.ts)
- Live broker adapter: [`kiteBrokerAdapter.ts`](../Cal_Spread_Backend/src/box/kiteBrokerAdapter.ts)
- Exit/recovery: [`positionMonitor.ts`](../Cal_Spread_Backend/src/box/positionMonitor.ts) and [`partialExitPnl.ts`](../Cal_Spread_Backend/src/box/partialExitPnl.ts)
- Persistence: [`model.ts`](../Cal_Spread_Backend/src/box/model.ts) and [`repository.ts`](../Cal_Spread_Backend/src/box/repository.ts)

Endpoint enumeration is intentionally kept out of this page because the important subject is what the values and controls mean.
