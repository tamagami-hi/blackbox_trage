# Box execution, live controls, and recovery

Execution modes, legging outcomes, failure reasons, and live entry submission guards checked against backend `803ffe5` on 2026-09-20; other sections retain the 2026-09-07 review. This describes implemented behavior and configured defaults, not a certification of live readiness.

## Current status

The backend supports `paper_touch`, `paper_latency` (default), `paper_legging`, and `live`. Live orders use the active authenticated broker, Zerodha or Dhan. A paper deployment does not construct a mutation-capable broker adapter.

The `/box` page now exposes an Execution panel with the real mode/broker, deployment capability, separate arming permissions, session controls, risk limits, and pacing. It is no longer paper-only. It still lacks action buttons for backend reconciliation, cancel-working, and attributed flatten. Arming emergency flatten is distinct from invoking flatten. Execution-panel state is fetched on mount and after its own actions, so it should not be treated as continuously refreshed incident telemetry.

## Layers of permission

Live order placement requires both deployment gates:

```text
BOX_EXECUTION_MODE=live
BOX_LIVE_TRADING_ENABLED=true
```

The mode defaults to `paper_latency`; live enablement defaults false. An unknown mode fails configuration rather than silently falling back. Live startup also requires:

- a ready Box Mongo connection;
- a configured live adapter and authenticated session for the active broker (Kite credentials/session for Zerodha, Dhan credentials/session for Dhan);
- successful adoption of durable open-position projections.

The process can finish booting in a fail-closed recovery state when reconciliation fails, so monitoring remains available. Successful reconciliation is required before new live entry can be armed.

Crossing the paper/live boundary requires an environment change and process restart; the UI cannot create live capability. Full administrators can switch the paper profile (`standard`, `live_parity`, or `stress`) at runtime only while discovery is stopped and positions, residuals, recovery, pending intents, and executions are clear. This endpoint changes the profile, not the startup execution mode. Transition previews report blockers and restart requirements.

Three in-memory controls reset to `false` every time the process starts:

| Control | Meaning |
| --- | --- |
| Entry enabled | New Box exposure may be opened |
| Live order enabled | Live exits, cancellations, and attributed risk reduction may submit |
| Emergency flatten | The explicit attributed-flatten operation is additionally armed |

Entry arming requires authenticated broker state, completed healthy reconciliation, healthy warmed feed, a closed circuit, no recovery/unknown orders, and available reservation authority. Live-order arming requires authentication and completed reconciliation; emergency-flatten arming requires authentication. These lighter protective arming checks do not bypass the execution path’s attribution, quantity, and pricing checks.

RUN/STOP is separate. RUN enables candidate discovery; STOP prevents new discovery. STOP does not abandon monitoring, exits, reconciliation, or residual reduction. Likewise, a circuit trip closes entry while deliberately preserving safe cancellation and exposure reduction.

## What is authoritative

For live execution:

- broker orders determine order state and cumulative filled quantity;
- broker positions determine actual exposure;
- Mongo holds the durable strategy projection and stateful order-intent records with append-only audit history;
- in-memory state accelerates decisions but is not crash authority;
- Redis is only a cache and is not a write-ahead log.

Each intended mutation receives a stable identity such as:

```text
BOX:<trade-id>:ENTRY:k1_ce:attempt-1
```

That identity is persisted before broker submission. A timeout or transport error is therefore reconciled against the broker by identity instead of being submitted again on assumption.

A total Mongo outage fails closed. The system cannot safely create new order intent using only memory, Redis, or broker state. A pre-submit persistence failure marks persistence unhealthy, blocks entry, and contributes to the consecutive-failure breaker; it does not necessarily trip on its first occurrence. Losing persistence after a confirmed fill is more severe: the manager trips the circuit and moves affected state into recovery while retaining the owned execution for persistence retry.

## Startup reconciliation

Before live entry can be armed, the engine:

1. restores open trade projections and unresolved entry residuals;
2. seeds the day's realised P&L, reject count, and consecutive-failure count from durable records;
3. compares nonterminal intent/ownership records with broker orders and positions;
4. identifies missing, duplicate, ambiguous, orphan-looking, or position-mismatched state;
5. starts the monitor and periodic reconciliation loop.

Periodic reconciliation defaults to 60 seconds. Orders are adopted only through durable client/broker identity or a unique validated Box tag. The engine does not treat unrelated positions in the shared broker account as Box exposure, and cancel/flatten operations are limited to safely attributed Box state.

Known implementation gap: unresolved execution-attempt restoration is capped at 200 records, and its repository helper currently converts a Mongo query error into an empty result. Boot also continues after that residual-restore step fails. A zero restored-residual count therefore does not prove that no durable residual exists; operators should verify database health and inspect the attempt ledger before arming live entry.

## Live order pricing

All live entry, exit, and emergency-reduction orders are:

```text
variety = regular
product = NRML (Zerodha) / MARGIN (Dhan carry-forward)
validity = DAY
order type = LIMIT
```

Market orders are not supported. For a reference touch `R`, tick size `T`, and chase bound `N`:

```text
BUY limit  = R + N × T
SELL limit = R - N × T
```

The default live/entry chase is two ticks. Before a new entry or ordinary exit, the engine walks visible depth only inside that limit, applies the configured queue haircut, and requires the whole requested quantity to be executable. This is a safety pre-check, not a promise of fill. Protective unwinds and residual reduction remain bounded-limit operations but may submit without a full-quantity depth pre-check so that partial risk reduction is possible. Only broker-reported cumulative fills update live exposure.

The current manager does not repeatedly modify/chase a working order even though configuration contains a modification ceiling. General calls/status polling use `BOX_LIVE_BROKER_MIN_INTERVAL_MS` (250 ms default). Mutations use a separate broker-aware policy: the implemented defaults are 110 ms for Zerodha and 120 ms for Dhan, with configured floors of 100/120 ms. `BOX_LIVE_BROKER_ORDER_MIN_INTERVAL_MS=0` selects those defaults; positive overrides cannot undercut the floor. These are repository pacing settings, not a claim that they enforce every account-wide broker limit.

Base concurrency defaults to one. `BOX_LIVE_ENTRY_SUBMIT_CONCURRENCY` defaults to 1 and allows up to 4 submissions from the **same Box entry attempt** to overlap. It does not allow a second Box entry pipeline to overlap that attempt or grant burst capacity to exits/cancels. Protective work wins the next available slot; already in-flight broker calls are not interrupted. Live execution never sleeps for the paper model’s simulated decision/send latency.

### Live entry ordering and ownership checks

Entry permission is re-evaluated at five checkpoints: `pre_build`, `pre_enqueue`, `dequeue`, `post_persist`, and `pre_post` (inside the adapter immediately before HTTP submission). The first two check the composed ownership/scanner predicate; the order manager's last three additionally check entry/live-order arming, circuit state, admission, and sibling-leg failure. A throwing ownership predicate refuses entry. The durable `local_pre_submit_refusal` records a locally prevented submission when an intent exists; a gateway refusal before enqueue creates no order intent. These are distinct from a broker rejection or an ambiguous transport outcome.

Live requests submit BUY hedges before dependent SELLs:

| Direction | BUY group | SELL group |
| --- | --- | --- |
| Long Box | `k1_ce`, `k2_pe` | `k2_ce`, `k1_pe` |
| Short Box | `k2_ce`, `k1_pe` | `k1_ce`, `k2_pe` |

Both BUY submissions may overlap within configured concurrency, but SELLs wait for both BUY POST round trips to resolve. Refused, rejected, or uncertain hedge submissions block dependent SELLs. This barrier establishes submission outcomes, **not completed hedge fills**; accepted working BUY orders can still leave fill/legging risk. The four accounting role identities remain unchanged.

The entry guard does not apply to exits, protective cancellation, or emergency residual reduction. Their own permission, attribution, quantity, and pricing checks still apply. See [entry guard](../Cal_Spread_Backend/src/box/liveEntryGuard.ts), [submission order](../Cal_Spread_Backend/src/box/entrySubmissionOrder.ts), and [order manager](../Cal_Spread_Backend/src/box/orderManager.ts).

## Timeouts and ambiguous outcomes

Default deadlines are:

| Stage | Deadline |
| --- | ---: |
| HTTP call | 5 seconds |
| Acknowledgement | 3 seconds |
| Working order | 30 seconds |
| Continued partial fill | 10 seconds |
| Cancel/terminal confirmation | 5 seconds |

A working or partial timeout causes protective cancellation followed by a check of terminal cumulative quantity. If quantity cannot be proved, state becomes `RECONCILIATION_REQUIRED`; the engine does not blindly retry.

Risk-reducing work has priority over new risk:

```text
emergency residual reduction
  -> protective cancellation
  -> exit
  -> entry
```

## Partial fills and exact quantity

Every trade stores exact outstanding quantity for the four roles:

```text
k1_ce, k2_ce, k2_pe, k1_pe
```

An exit submits only roles with nonzero remainder, in exactly that quantity. A 75-unit role with 40 confirmed closed retries 35, never 75. Cumulative charges and gross results are appended across partial exit attempts.

| Position state | Meaning |
| --- | --- |
| `BOX` | All four roles have the same positive remainder |
| `PARTIALLY_EXITED` | Known terminal fills leave unequal or zero role remainders |
| `RECOVERY` | Quantity/ownership is uncertain, an invariant failed, or a confirmed result could not be persisted |
| `FLAT` | Every role is zero |

Over-closing is not hidden by clamping to zero. It records an invariant failure and enters recovery. Ordinary auto/manual close pauses for uncertain recovery until broker truth is established; an explicit safely attributed flatten can then continue reduction.

An incomplete entry stops unsent legs, cancels working legs, and re-plans from confirmed terminal cumulative fills before choosing unwind quantities. Unknown quantity is quarantined rather than guessed; only a complete four-role fill qualifies for Box economic acceptance. A cancel acknowledgement alone is not proof of the final fill count.

Failed entry or post-fill economic rejection can leave residual legs. These live in the execution-attempt ledger rather than pretending to be a complete Box. A headless reduction loop resumes unresolved residuals after restart, works one attempt at a time while market/feed health permits, persists each reduced remainder, and marks the attempt resolved only at zero.

## Feed health

Live entry requires a current healthy feed. Feed loss blocks entries and automatic exits. After reconnect, the engine waits five seconds by default and requires every requested candidate leg to have a usable executable-depth book in the new feed generation. Socket boundaries invalidate old books. LTP-only packets can restore global feed liveness but cannot warm executable depth; depth provenance and freshness still govern each leg.

## Circuit breaker and limits

Conservative defaults are:

| Limit | Default |
| --- | ---: |
| Open Boxes | 1 |
| Concurrent executions | 1 |
| Residual legs | 1 |
| Quantity per open leg | 100 |
| Gross open-leg quantity | 400 |
| Realised daily loss | ₹5,000; zero disables |
| Broker rejects | 3 |
| Consecutive failures | 3 |

The loss breaker uses durable realised trade and initial abort/unwind P&L, with residual-flatten charges attributed to their trading day; unrealised open-position loss does not trigger it, and partial-exit economics do not reach realised trade P&L until the position becomes fully flat. Residual price P&L is not recomputed as a lifetime abort result, so this is not a complete mark-to-market loss limit. Incomplete bounded daily-risk reconstruction fails the seed closed. The circuit also trips on quantity ambiguity, invariant failure, reconciliation/attribution failure, persistence loss after confirmed fills, or another configured risk limit. It is sticky: repairing the symptom, changing the day, or toggling entry does not re-arm it. Operators must reconcile, reduce safely attributed exposure as needed, fix the cause, and restart the process.

## Incident sequence

Emergency flatten is best-effort bounded-limit reduction, not proof that the account is flat. It can refuse an unhealthy/closed market, partially fill, or enter recovery. The operational intent is:

1. disable new entry while leaving live-order permission enabled if risk still needs reduction;
2. reconcile and inspect ownership/quantity blockers;
3. cancel durable nonterminal Box orders if required;
4. arm emergency flatten only after attribution is safe, then flatten attributed exposure;
5. confirm broker and Box state are flat, remediate the cause, and restart only when ready to re-arm.

This sequence intentionally does not flatten arbitrary positions in the connected account.

## Contract ownership and entry admission

The execution coordinator defaults on. It reserves exact option contracts, including opposite-side overlaps; internal netting is disabled by default. A conflicting candidate can wait up to 250 ms, then must be re-priced and retain the configured edge fraction (default 0.8) as well as pass the ordinary entry gates. A per-underlying concurrent-execution cap defaults to 2. The separate `BOX_ONE_ACTIVE_BOX_PER_UNDERLYING` policy defaults off and, when enabled, holds exclusion through the full position/residual/recovery lifecycle.

Reservations combine an in-process tier with Mongo durability by default (`BOX_DURABLE_RESERVATIONS_ENABLED=true`). Durable initialization verifies indexes and authority-clock health. If the configured durable tier is unavailable, new live entry fails closed while monitoring, reconciliation, and reductions remain available; paper reports degraded local-only protection. Explicitly disabling the tier removes cross-process exclusion; `BOX_RESERVATION_REQUIRE_DURABLE` is a separate deployment requirement. Use a consistent explicit `CALSPREAD_DEPLOYMENT_ID` for workers belonging to the same deployment.

Default leases last 5 seconds, renew around every 1.67 seconds while held, use a 250 ms clock-skew grace, and stop further entry submissions within the 1.5-second ownership margin. Uncertain outcomes retain renewable protection for up to 60 seconds before expiry rather than actively releasing as if exposure were absent. Ownership loss blocks new legs and allows protective cleanup. Reservations do not prove broker order ownership; reconciliation still does that.

## Durable trading sessions

`BOX_SESSION_MAX_COMPLETED_TRADES` is 0 for unlimited, 1 for one-shot, or N for bounded cycles. A full established Box consumes a cycle immediately; becoming fully flat completes it. Rejected or incomplete/unwound entries do not consume a cycle. A one-shot session therefore blocks a second entry while its first Box is still open, while continuing monitoring, exits, and recovery.

Session state/counters are durable and restored at boot. Explicit arm/disarm is separate from RUN/STOP and the three live permissions. Re-arming cannot reset away existing exposure; disarming preserves counters. Pending persistence failures keep entry closed until retried. With an unlimited configuration and no armed positive budget, the session gate preserves legacy unlimited entry behavior. A bounded session requires arming when durable persistence is available; the session layer alone does not enforce budgets without persistence (live entry has separate database gates).

## Paper simulation and calibration

`paper_touch` is the detection-touch comparison baseline. `paper_latency` waits until simulated arrival, then reads the latest current book for each leg. An unchanged resting book remains eligible if it passes freshness, depth, and quantity checks; a new post-arrival tick is not required. Updates during latency affect the arrival book, while a missing or stale book fails execution. Default simulated decision/send delays are 40/250 ms. `paper_legging` models independent bounded-limit legs, partial fills, timeout/cancel races, and unwind.

`BOX_PAPER_EXECUTION_PROFILE=live_parity` on `paper_legging` adds a shared liquidity-consumption ledger and the shared live scheduling policy, including broker pacing and entry burst admission. Its default concurrency follows the live cap (1), not standard paper’s configured pipeline cap (8). It records separate scheduler, persistence, transport, acknowledgement, terminal, and cancellation timing so a simulator delay or event-loop stall is not mislabeled as broker latency.

Measured calibration is broker-scoped and checks provenance, freshness, and sample sufficiency. Defaults require 30 fresh samples for pooled calibration, 60 for an OPEN/NORMAL/CLOSE bucket, and exclude active samples older than three days. Without qualifying evidence the model exposes its unmeasured fallback; choosing live parity does not itself mean the deployment is calibrated. Fallback cancellation latency is 150 ms; fallback persistence latency is explicitly optimistic at 0 ms. Queue-haircut recommendations are advisory.

`BOX_LIVE_TIMING_PERSIST_ENABLED` defaults false. Enabling it buffers measured observations for durable storage and rehydrates them after restart (default flush: 50 samples or 15 seconds). Calibration failure degrades diagnostics/calibration, not live order safety. `GET /api/box/execution-diagnostics` reports calibration, effective paper timing, environment pressure, reservation health, outcomes, and queue recommendations. Shadow mode cannot coexist with live; the explicit stress profile injects synthetic faults and is also rejected with live execution.

### What paper legging simulates

`paper_touch` and `paper_latency` produce a complete simulated four-leg fill only after their snapshot passes qualification. `paper_legging` instead runs four independent order lifecycles. Each leg arrives after modeled latency, uses a fixed bounded limit, consumes eligible depth, and records its quantity-weighted average fill. A partial remainder can rest until timeout and can still fill while cancellation is in flight. A cancel request alone does not erase fills.

These are simulated marketable **LIMIT** orders, not unrestricted MARKET orders. An order that becomes non-marketable relative to the observed book can be classified `PASSIVE_LIMIT` for diagnostics. Classification describes that order's observed pricing; it does not change the strategy into a separate passive-order mode. Paper creates no broker orders.

Relevant standard-paper defaults are:

| Setting | Default |
| --- | --- |
| `BOX_LEG_EXECUTION_MODE` | `parallel`; `sequential` is available |
| `BOX_LEG_TIMEOUT_MS` | 500 ms, measured relative to leg arrival |
| `BOX_LEG_MAX_CHASE_TICKS` | 2 ticks for entry |
| `BOX_UNWIND_MAX_CHASE_TICKS` | 5 ticks for emergency unwind |
| `BOX_LEG_UNWIND_LATENCY_MS` | 150 ms |
| `BOX_QUEUE_LIQUIDITY_HAIRCUT_PCT` | 30% with the default `haircut` queue model |
| `BOX_MAX_CROSS_LEG_EXCHANGE_DISPERSION_MS` | 250 ms; 0 disables the coherence gate |

The coherence gate requires all four exchange timestamps before comparing their dispersion; missing timestamps leave receive-time freshness checks in place. Queue haircuts are deterministic approximations, not observations of exchange queue position. `live_parity` adds the timing/scheduling and liquidity accounting described above; `stress` permits explicit synthetic faults. Ordinary forward paper does not invent broker-rejection rates. See [simulator](../Cal_Spread_Backend/src/box/executionSimulator.ts), [leg executor](../Cal_Spread_Backend/src/box/legExecutor.ts), [configuration](../Cal_Spread_Backend/src/box/config.ts), and [outcome/reject diagnostics](../Cal_Spread_Backend/src/box/executionOutcomes.ts).

### Rejections, aborted attempts, and closed trades

These describe different stages. A candidate rejection explains why entry did not proceed. An aborted execution attempt records orders/fills that failed to establish an accepted Box, including any unwind and remaining exposure. An established trade later receives a close reason: `EDGE_CONVERGED`, `PROFIT_CAPTURE`, `MANUAL`, or `EXPIRY_SAFETY`. A rejection or abort is not a closed trade with one of those reasons.

The entry outcome vocabulary is:

| Outcome class | Meaning |
| --- | --- |
| `REFUSED_BEFORE_SUBMIT` | Proven local refusal before submission; no fill cost |
| `NO_FILL` | Submitted orders produced no fills |
| `PARTIAL_ENTRY_UNWOUND` | Incomplete entry acquired quantity and reversed it |
| `PARTIAL_ENTRY_RESIDUAL` | Incomplete entry still has outstanding quantity after reduction |
| `FILLED_THEN_ECONOMICS_ABORT` | All four roles filled, but executed economics failed; immediate reversal was attempted |
| `QUARANTINED_UNKNOWN` | Quantity or broker outcome needs reconciliation before opening/unwinding |
| `OPENED` | Complete four-leg entry passed final acceptance |

For a four-leg economics abort, the record retains `abort_after_fill`, final versus required expected net, and the actual entry/unwind costs. `unwind_failed` can be its failure reason while the outcome class remains `FILLED_THEN_ECONOMICS_ABORT`; always inspect `residual_exposure` and `resolved` as well as the headline label. Mode-specific records do not necessarily populate every outcome class, so the label alone is not evidence of flatness.

Common reason codes should be read by stage:

| Code | Interpretation |
| --- | --- |
| `edge_disappeared` | Execution-time gross edge vanished or fell below the gross prefilter; also used when reservation-wait revalidation fails. Inspect detail for that revalidation cause. Touch-based exit qualification can use it when the proposed exit no longer nets a profit. |
| `below_expected_net_profit` | Recomputed expected net failed its configured threshold. |
| `missing_book`, `price_moved`, `insufficient_quantity` | Execution snapshot lacks usable prices, became non-tradable, or lacks required executable quantity. |
| `cross_leg_time_skew` | Four available exchange timestamps exceed the configured dispersion limit. |
| `discovery_stopped`, `market_closed`, `feed_unhealthy`, `duplicate` | Discovery, market/data readiness, or duplicate pipeline admission prevented continuation. These do not erase already acquired quantity. |
| `legging_incomplete` | The four independent legs did not all complete; inspect each leg's fills and unwind results. |
| `abort_after_fill` | All four legs filled but failed final economics; reversal was attempted. |
| `unwind_failed` | Reduction left exposure; exact residual quantities require continued handling. |
| `box_capital_limit`, `underlying_already_active`, `session_limit_reached` | Entry admission failed the order-notional cap, underlying ownership policy, or session budget. |
| `execution_simulator_error` | Internal execution-stage programming exception, such as a `TypeError`, `RangeError`, or `ReferenceError`, when no more specific classifier matches. This is a technical fault, not disappearing market edge. |

Live guard refusals additionally identify `not_still_wanted`, `entry_disarmed`, `live_orders_disarmed`, `circuit_open`, `entry_not_admissible`, `attempt_aborted`, or `hedge_leg_failed` at their checkpoint. Actual broker rejections have separate diagnostic classes such as `rms`, `margin`, `price_band`, `quantity_freeze`, `market_closed`, `instrument_unavailable`, `rate_limit`, and `auth`; transport uncertainty is not proof of broker rejection.

Other internal fault classes include `reservation_error`, `reservation_authority_unavailable`, `execution_gateway_error`, `execution_invariant_error`, `trade_persistence_error`, `position_book_error`, and `charge_calculation_error`/`broker_state_error`. The scanner stores bounded stage/error context and reports `ENTRY_REJECTED_EXECUTION`; do not interpret these as routine opportunity loss. See [failure types](../Cal_Spread_Backend/src/box/types.ts), [fault classifier](../Cal_Spread_Backend/src/box/executionFaults.ts), [scanner](../Cal_Spread_Backend/src/box/scanner.ts), and [execution gateway](../Cal_Spread_Backend/src/box/executionGateway.ts).

### Abort quantities and fees

The unwind path reverses the quantity actually filled on each role. For example, a 75-unit entry with 30 filled requires a 30-unit reversal, not a 75-unit order. If only 20 reverse, the residual is 10. Initial abort accounting records:

```text
gross_abort_pnl = price-move P&L on quantity actually unwound
net_abort_pnl   = gross_abort_pnl - partial_entry_charges - unwind_charges
```

`partial_entry_charges` covers acquired entry quantity, including complete four-leg entry in an economics abort; `unwind_charges` covers executed reversal quantity. Residual quantity is not assumed closed at an invented price. The attempt ledger stores these amounts separately from established trade history, and subsequent flatten charges are recorded separately. The displayed trade day P&L excludes the attempt ledger; live realised-risk seeding includes initial abort P&L and separately attributed flatten charges. See [abort persistence/accounting](../Cal_Spread_Backend/src/box/engine.ts) and [calculation reference](./market-data-calculations-and-margin.md#day-pl).

Current paper limitation: the simulator's zero-completed-leg branch tests the number of fully filled roles, rather than whether any role acquired quantity. If every filled role is only partial, that branch can return `legging_incomplete` without invoking immediate unwind/accounting; a run interrupted before any role completes has the same issue. Inspect per-leg `fill_qty` rather than treating a zero `filled_leg_count` as proof of no exposure. This documentation does not fix that implementation gap.

## Backend operator API

All routes require Box administrator authentication. The following mutations additionally require full administrator access:

| Route | Purpose |
| --- | --- |
| `POST /api/box/controls/box_entry_enabled` | Set new-entry permission with `{enabled: boolean}` |
| `POST /api/box/controls/box_live_order_enabled` | Set exposure-management permission |
| `POST /api/box/controls/box_emergency_flatten` | Arm/disarm explicit flatten permission |
| `POST /api/box/session/arm` / `session/disarm` | Manage durable cycle budget |
| `POST /api/box/execution-mode/paper-profile` | Set paper profile while quiescent |
| `POST /api/box/live/reconcile` | Reconcile attributed broker state |
| `POST /api/box/live/cancel-working` | Cancel attributed working Box orders |
| `POST /api/box/live/flatten` | Reduce safely attributed Box exposure |

`GET /api/box/execution-control` reports current controls and limits. `POST /api/box/execution-mode/preview` is a read-only transition assessment. The last three live actions above remain backend operations rather than current page buttons.

## Capital cap and margin reporting

`BOX_LIVE_MAX_BOX_CAPITAL_RUPEES` adds an optional pre-submit cap, default 0 (disabled). It measures `gross_entry_order_notional_rupees = Σ |bounded entry limit × quantity|` for all four actual order requests. The comparison uses integer paise; an incomplete pricing set cannot prove compliance when the cap is enabled. `BOX_PAPER_MAX_BOX_CAPITAL_RUPEES` is the paper live-parity counterpart. These limits restrict the calculated entry limit-order notional, not broker margin or buying power. A SELL may fill above its limit, so this calculation is not an upper bound on actual gross premium transacted.

Stored margin is separate reporting enrichment fetched after entry through the active broker’s margin path. Zerodha uses a position-aware basket request; Dhan has its own basket/single-leg fallback. Margin/RMS may still reject execution because the gross-notional gate is not a pre-submit broker affordability check. See the calculation document for margin fallback limitations and unknown-value handling.

For detailed formulas and retries, see [Market data, calculations, and margin](./market-data-calculations-and-margin.md#how-margin-is-calculated). For the strategy decision itself, see [Box arbitrage](./box-arbitrage.md).

## Source map and regression evidence

- Construction and runtime gates: `Cal_Spread_Backend/src/box/{config,engine,liveModeTransition,routes}.ts`.
- Execution authority and reduction: `{executionGateway,orderManager,partialEntryRecovery,residualFlatten,repository}.ts`.
- Coordination: `{executionCoordinator,executionSchedulingPolicy,brokerPacing,underlyingLock}.ts` and `reservations/`.
- Paper evidence: `{executionSimulator,paperScheduler,liquidityLedger,calibratedLatencySource,executionCalibration,calibrationPersistence}.ts`.
- Cycle/capital controls: `{tradingSession,tradingSessionStore,boxCapital}.ts`.
- Regression tests under `Cal_Spread_Backend/tests/box/` include `paperNeverReachesBroker`, `liveModeTransition`, `entryBurst`, `brokerPacing`, `partialEntryGateway`, `cancelFillRace`, `crashRecovery`, `durableInstrumentReservations`, `tradingSessionStore`, `boxCapital`, and `executionDiagnostics`. These identify the implementation contracts; this documentation update does not constitute a fresh live validation run.
