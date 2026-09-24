# Box arbitrage: entry and exit conditions across GAR and Cal Spread

Rechecked against source on **2026-09-24**. This is a **single-file, standalone handoff**: formulas, decision order, settings, exceptions and numerical examples are included below. Repository access is not required to read or use it. Source identifiers at the end are audit provenance only.

The four local working trees were clean at these revisions:

| Pair | Repository | Commit |
| --- | --- | --- |
| GAR | `GAR_B` | `e6b17f35492753759eab793024c2fb26ff11738a` |
| GAR | `GAR_F` | `3f255034e1cf5609392290dde5e8607cff311881` |
| Cal | `Cal_Spread_Backend` | `803ffe58a25d5ad5d42023d8c063d419b058da56` |
| Cal | `Cal_Spread` | `3ac5abe07a9e580a0ecc0c8c173aff7dff346184` |

**Finding: the core box-pricing, entry-profit equation, exit-profit equation and normal exit-reason priority align. The complete trading conditions do not.** GAR adds optional lot-scaled economics, different expiry selection, stronger execution admission checks, wider live reduction limits and more permissive per-leg live exit handling. With all GAR per-unit rates at their default zero, the economic equations reduce to Cal's flat-rupee equations. That does not make their actual trade selection or execution identical.

This is a source-code comparison of the named TypeScript systems, not a specification change for this Rust repository. Defaults below are values in source; private environment values, persisted operator settings, running services and current broker tariffs were not inspected. Backend control flow takes precedence over comments and frontend help text.

For a receiving AI: select **Cal behavior**, **GAR behavior**, or a deliberately changed design before implementing anything. Do not silently combine their gates. The word **qualifies** means an economic test passed; **admitted** means operational checks allow an attempt; **filled** means actual/simulated quantities executed; **closed** means all attributed remaining quantities are zero and the close has been persisted. These are different events. This document specifies strategy arithmetic and the material admission/closure behavior checked here; it is not a complete broker API or persistence implementation.

### Reading map and terminology

Sections 1–2 define the position and entry economics; section 3 covers admission; sections 4–5 define closing, execution limits and accounting; section 6 explains fees; section 7 supplies numerical examples; section 8 records UI differences; later sections give standalone decision pseudocode, edge cases and verification limits. `CE` means call, `PE` put, `LTP` last traded price, `ITM` in the money, and `IST` UTC+05:30. A **touch** is the best executable ask for a buy or best executable bid for a sell. A **role** identifies one of the four strike/type legs, not a broker order ID. One role may require multiple order attempts and fills.

## 1. Contracts, signs and units

Both engines build a same-underlying, same-expiry four-option box with `K1 < K2`, width `W = K2 - K1`, and exactly **one exchange lot Q on each leg**. Lot metadata must be valid and equal across all four instruments. The engine defaults enable both directions.

| Leg | Long box entry | Short box entry | Long box close | Short box close |
| --- | --- | --- | --- | --- |
| K1 call | BUY at ask | SELL at bid | SELL at bid | BUY at ask |
| K2 call | SELL at bid | BUY at ask | BUY at ask | SELL at bid |
| K2 put | BUY at ask | SELL at bid | SELL at bid | BUY at ask |
| K1 put | SELL at bid | BUY at ask | BUY at ask | SELL at bid |

Use `s = +1` for long and `s = -1` for short. The undiscounted expiry payoff is `s × W` per unit. Neither entry equation discounts this payoff for time, nor deducts a separate financing charge or margin opportunity cost.

`D` is signed entry debit per unit: purchases positive, sales negative. `X` is signed closing credit per unit: closing sales positive, closing purchases negative. Thus a short box normally has negative `D` and negative `X`. Fees, buffers, thresholds, edges and P&L below are rupees for the complete one-lot box, unless marked per unit.

Source arithmetic uses `r2(x) = Math.round(x × 100) / 100`. Debit/credit per unit, edge per unit and monetary totals are rounded at their respective calculation stages. Captured fraction is also rounded to two decimal places **as a fraction**, before comparison; e.g. a raw `0.746` becomes `0.75`.

### Minimum data needed to reproduce a decision

| Input | Required interpretation |
| --- | --- |
| Candidate identity | Underlying, expiry, lower strike, upper strike, direction; changing direction changes identity |
| Instruments | Four roles with positive, matching, safe-integer lot sizes; a valid instrument/contract identifier per role |
| Quotes | Bid/ask price and quantity, receive timestamp, quote source/version and optional exchange timestamp; depth levels for independent execution |
| Decision time | Same clock basis as quote timestamps; future receive timestamps produce negative age and fail the touch freshness test |
| Current configuration | Effective values after applicable environment, persisted and runtime rules; preserve which system's rules apply |
| Charge calculator | Broker-specific card and rounding policy; missing charges are `null`, not zero |
| Entry record for exit | Filled per-unit debit `D`, original lot `Q`, width `W`, direction, actual entry fees, stored `G0` and stored `N0` |
| Exposure record | Remaining quantity per role, confirmed fill slices/average prices, incurred exit fees, prior attempts, position state |
| Operational state | Market/feed status, discovery, entry permission, session state, reservations/capacity and broker reconciliation/readiness |

`null` means unavailable and must not be replaced by zero to make a trade pass. Conversely, zero fees are a valid numerical test input when deliberately supplied. The pure helpers are not comprehensive schema validators: their missing-value branches generally test `null`; callers must validate finite prices, quantities and settings before using them.

JavaScript `Math.round` rounds half ties toward positive infinity, not banker’s rounding; negative half-ties and binary floating-point representation matter. Replicating these exact snapshots requires the stated rounding sequence, not merely rounding a final high-precision result. A different decimal/integer-money implementation should explicitly record any intended rounding change.

## 2. Entry mathematics

### 2.1 Executable gross edge — same in both

```text
Long debit D_long = ask(K1CE) - bid(K2CE) + ask(K2PE) - bid(K1PE)
Long gross G     = (W - D_long) × Q

Short credit C   = bid(K1CE) - ask(K2CE) + bid(K2PE) - ask(K1PE)
Short debit D    = -C
Short gross G    = (C - W) × Q

Unified: D = Σ(BUY price) - Σ(SELL price)
         G = (s × W - D) × Q
```

Detection evaluation rounds `D`, then `sW - D`, then its product with `Q`. Live reconstruction from average fills has different intermediate rounding, so compare amounts at the same evaluation stage. Entry uses executable asks/bids, not LTP, midpoint or theoretical option values. After-hours last-price opportunities are indicative and never authorize an entry.

### 2.2 Detection qualification — same equation, different threshold capabilities

Define:

| Symbol | Meaning |
| --- | --- |
| `Ce` | Locally calculated entry charges |
| `Cx_est` | Estimated exit charges: reverse entry sides at the same entry prices |
| `Se`, `Sx` | Expected entry and future exit slippage allowances |
| `B` | Safety buffer |
| `Hentry` | Required expected net profit |
| `Hgross` | Gross prefilter |

```text
N_detected = r2(G - Ce - Cx_est - Se - Sx - B)

Economic qualification = G >= Hgross AND N_detected >= Hentry
```

Equality passes both thresholds. Missing gross price returns `no_quote`; missing either fee estimate returns `unpriced_charges`; then low gross returns `below_gross_prefilter`; then insufficient net returns `below_expected_net_profit`. A positive gross edge, or even a displayed opportunity, is insufficient to enter. The scanner also enforces the operational conditions in section 3.

Cal uses flat amounts:

```text
Hentry = max(minExpectedNetProfit, max(minNetEdge, 0))
Hgross = minGrossEdge
B      = safetyBuffer
Se     = expectedEntrySlippage
Sx     = expectedExitSlippage
```

GAR resolves six flat/per-unit pairs, including the exit floor:

```text
resolve(flat, rate, Q) = max(flat, r2(rate × Q))  when rate > 0 and Q is valid
                      = flat                    otherwise

Hentry = resolve(max(minExpectedNetProfit, max(minNetEdge, 0)),
                 minExpectedNetProfitPerUnit, Q)
Hgross = max(0, resolve(minGrossEdge, minGrossEdgePerUnit, Q))
B      = resolve(safetyBuffer, safetyBufferPerUnit, Q)
Se     = resolve(expectedEntrySlippage, expectedEntrySlippagePerUnit, Q)
Sx     = resolve(expectedExitSlippage, expectedExitSlippagePerUnit, Q)
Hexit  = resolve(minExitNetPnl, minExitNetPnlPerUnit, Q)
```

GAR's per-unit fields all default to zero. The multiplier is the exchange lot size, not four times the lot, and not the number of boxes. Its configuration loader clamps the gross per-unit rate to no more than the net per-unit rate. Both engines' tuning paths can lower the effective flat gross prefilter to the net gate; use the effective configuration rather than treating an environment setting as the final runtime value.

More precisely, GAR loads `grossRate = min(requestedGrossRate, configuredNetRate)`: a positive gross rate configured alone with net rate zero becomes zero. When the legacy tuning path runs, flat `minGrossEdge = min(originalGrossBaseline, requiredFlatNet)`. That flat clamp is not an unconditional startup normalization: no persisted/runtime tuning means the original loaded flat setting may remain. Example: configured gross ₹3,000 with net ₹1,200 can still reject a ₹2,500 gross candidate before net qualification until a relevant tuning path changes the effective gross value.

The explicit allowance interface also matters. If either `entrySlippageAllowance` or `futureExitSlippageAllowance` is provided, the helper rounds those explicit values individually, treats an omitted partner as zero and ignores legacy `executionCost`. If neither explicit allowance is provided, it treats legacy `executionCost` as the entire entry allowance and sets future exit allowance to zero. Normal scanner calls provide both explicit values. Measured entry slippage never participates in this deduction.

### 2.3 Qualification after fills — same accounting principle

After the four entry legs fill, both recalculate debit, gross edge and local charges from execution prices:

```text
N_filled = r2(G_filled - Ce_filled - Cx_est_from_fills - Sx - B)
```

The expected **entry** slippage allowance becomes zero because deterioration is already in `G_filled`. Measured entry slippage is retained as analytics, not deducted again. Future exit slippage and safety buffer remain. The gross and net thresholds must still pass. Accepted `G_filled` is stored as `entry_gross_edge`; accepted `N_filled` as `entry_net_edge`.

If complete fills fail final economic qualification, the execution path attempts to unwind them instead of accepting a normal open box. An attempted unwind does not prove flatness; residual quantities remain subject to recovery. GAR explicitly distinguishes an economic rejection from a thrown qualification error, retaining exposure for reconciliation in the latter case.

### 2.4 Code defaults

| Setting | Cal | GAR |
| --- | ---: | ---: |
| Minimum expected net | ₹1,200 | ₹1,200 |
| Gross prefilter | ₹1,200 | ₹1,200 |
| Legacy minimum net edge | ₹0 | ₹0 |
| Safety buffer | ₹150 | ₹150 |
| Expected entry slippage | ₹250 | ₹250 |
| Expected exit slippage | ₹250 | ₹250 |
| Minimum exit net | ₹600 | ₹600 |
| Convergence floor | ₹200 | ₹200 |
| Convergence fraction | 0.20 | 0.20 |
| Profit capture fraction | 0.75 | 0.75 |
| Minimum captured fraction | 0.75 | 0.75 |
| Judge exit using realisable net | true | true |
| Expiry safety before 15:30 IST | 45 minutes | 45 minutes |
| Per-unit versions of gate, gross, buffer, two slippages and exit floor | Absent | Each ₹0/unit |

Environment names for the economic policy are `BOX_MIN_EXPECTED_NET_PROFIT`, `MIN_BOX_GROSS_EDGE`, `MIN_BOX_NET_EDGE`, `BOX_SAFETY_BUFFER`, `BOX_EXPECTED_ENTRY_SLIPPAGE`, `BOX_EXPECTED_EXIT_SLIPPAGE`, `BOX_MIN_EXIT_NET_PNL`, `BOX_CONVERGENCE_FLOOR`, `BOX_CONVERGENCE_PCT`, `BOX_PROFIT_CAPTURE_PCT`, `BOX_MIN_CAPTURED_PCT`, `BOX_EXIT_USE_REALISABLE_NET` and `BOX_EXPIRY_SAFETY_MINUTES`. GAR’s six rate names append `_PER_UNIT` to the corresponding flat name. Fractions such as `0.75` are not percentages such as `75`; charge-card rates such as `0.15` are percentages and are divided by 100.

## 3. Conditions required to enter

Both follow this broad pipeline:

1. Build an eligible four-contract candidate with matching one-lot metadata and enabled direction.
2. Require discovery running, market open and a healthy executable market-data feed. For each leg require a positive direction-specific touch, receive age `0 <= age <= quoteMaxAgeMs`, and at least `Q` quantity at that exact touch. The default quote age limit is 15 seconds; worse price levels cannot rescue initial entry qualification.
3. Pass the gross prefilter and locally calculated expected-net gate.
4. Reject duplicate open/in-flight candidates; enforce execution concurrency, contract reservations, optional underlying exclusion/ownership and configured session limits. Waiting for a reservation requires revalidation; a prior qualifying quote is not permanent permission.
5. In live mode, additionally pass live enablement/arming, breaker and risk limits, broker/API readiness, persistence, ownership and reconciliation checks. Unknown broker outcomes or unmanaged exposure can block new orders.
6. Revalidate current books, executable order prices and economics during execution, then check final filled economics before recording a normal open position.

Discovery STOP is an entry control. Both backends continue managing open positions independently of the browser and discovery switch. Entry permissions do not substitute for the separate conditions required to reduce existing exposure.

Material differences:

| Condition | Cal | GAR | Alignment |
| --- | --- | --- | --- |
| Expiry selection | Nearest non-expired option expiry; no trading-day-distance minimum | Nearest expiry meeting minimum trading-day distance: 2 for indices; if stocks enabled, `max(index minimum, stock minimum)` with stock default 5 | Different candidates even with identical quotes |
| Stock underlyings | Eligible alongside indices | Disabled by default through `BOX_ALLOW_STOCK_UNDERLYINGS` | Different universe |
| Economic scaling | Flat rupees | Optional `max(flat, rate × Q)` | Same only when effective amounts agree |
| Cross-leg timing | Exchange dispersion default 250 ms; skipped if timestamps are incomplete | Exchange dispersion default 1,000 ms plus receive dispersion default 500 ms; additional live coherence/evidence validation | Different admission evidence |
| All-mode inventory ceiling | No GAR-style `maxOpenBoxes` field | Adds `BOX_MAX_OPEN_BOXES`; zero disables this particular ceiling | Additional GAR gate; distinct from live-only ceiling |
| Live funding | Optional gross order-notional cap; broker margin is reported separately and does not govern that admission check | Adds funds/margin evidence checks; when funds-cover proof is required, needs usable broker margin or binding funding-stage evidence | Different capital admission |
| Live readiness | Existing broker reconciliation/feed/risk controls | Adds further ownership, economic evidence, order-stream and funding controls | Same broad purpose, not interchangeable gate implementations |
| Market-hours predicate | Weekdays, IST minute-of-day from 09:15 through 15:40 inclusive; no holiday calendar in that predicate | Calendar-based session, normally 09:15 inclusive to 15:30 exclusive, with configured holidays/special sessions | Different entry and exit-attempt availability |

The premium/order-notional cap is distinct from expected profit and broker margin: it sums positive leg order notionals, `Σ(Q × entry limit price)`, across both buys and sells. Passing the profit equation does not imply passing capital admission.

### 3.1 Universe and quote selection in enough detail to reproduce it

Start with the engine’s F&O board and option instrument index, not the front-end table or a user’s visible favorites. Keep eligible NFO calls/puts with positive strikes and nonexpired dates. Choose the series according to the pair-specific expiry rule above, keep strikes that have both call and put, choose the strike nearest to spot as ATM (equal-distance tie goes lower), then retain up to the configured number of listed strikes on each side. The default is ATM ±3: at most seven strikes, `7×6/2 = 21` strike pairs and 42 candidates with both directions. Chain boundaries can produce fewer strikes. Each pair must contain all four instruments with a common valid lot size.

GAR's expiry distance counts trading days after the current date through the expiry date, honoring its calendar. Zero disables that minimum. When enabled, an unknown distance cannot establish eligibility. If the nearest series is too close, GAR can choose a later eligible one; if no series qualifies it omits the underlying. Cal selects the nearest nonexpired series, including today's expiry, without this distance filter. In both, retention of existing-position instruments is separate from permission to create a new candidate.

For each entry role, choose the lowest positive ask or highest positive bid from available depth and aggregate quantity at that exact price; the quote helper supports its scalar touch fields when depth is not available. A valid touch price without enough size is priceable but not executable. Freshness checks each receive age independently; feed-wide heartbeat and live reconnect/coherence checks are separate. Default individual age is 15 seconds, feed liveness 5 seconds and underlying freshness 10 seconds. A live feed does not prove all four legs have current executable depth.

An opportunity row can be published before discovery, market, feed, duplicate and capacity gates run. `ELIGIBLE` describes the local quote/economic verdict, not operational admission. Indicative closed-market rows never enter the executable branch. Opportunity sorting/display caps do not turn the scanner into a strategy that always trades the top displayed row first.

### 3.2 Admission and execution states

The economic test is repeated because every asynchronous step can outlive the quote that triggered it. A candidate may qualify, wait for reservation/capacity, then fail revalidation without opening. Contract reservations prevent independent pipelines from spending the same contracts simultaneously; optional per-underlying ownership is a separate, broader restriction. A candidate key includes direction, so long and short are different keys even when their contracts overlap.

An armed trading session is separate from the discovery RUN switch and live order arming. Session capacity is tracked against consumed lifecycles and, where configured in GAR, entry-attempt ceilings. A cycle taking exposure and then unwinding is not automatically a free attempt. Finite budgets must allow the next claim; zero means unlimited only for settings explicitly defined that way. For example, GAR's all-mode `maxOpenBoxes = 0` disables that cap, while a live order-manager open-box limit of zero admits no new box. Re-arming is not an authorization to erase unresolved exposure.

| Mode | Entry fill interpretation | Exit fill interpretation |
| --- | --- | --- |
| `paper_touch` | Qualified four-leg snapshot at touch, atomic simulated result | Four current reversed touches, with prospective economics recheck |
| `paper_latency` | Wait decision/network delay, evaluate current valid book at simulated arrival; a new post-arrival tick is not inherently required | Same arrival-book concept, then recheck current exit economics |
| `paper_legging` | Independent bounded orders can consume depth, partially fill or time out; final box qualification uses fill averages | Independent remaining-role reductions; actual simulated slices determine P&L |
| `live` | Bounded broker requests; confirmed broker cumulative quantities/averages are authoritative | Broker-confirmed reductions; a timeout or accepted request alone is not a close |

Cal source defaults include decision delay 40 ms, simulated latency 250 ms, leg timeout 500 ms and unwind latency 150 ms. Profiles and runtime configuration can change scheduling; these are not broker latency measurements. Quote-time whole-lot entry qualification still applies before the independent modes attempt depth-based execution.

### 3.3 GAR-specific live book and coherence checks

These supplement the common entry gates; they must not be silently applied to a reproduction of Cal. The GAR candidate checks require shared transport readiness, each token in current subscription intent, warmed/current-generation depth, a current positive execution-side touch with at least Q quantity, valid tick alignment and a single exchange across legs. A positive two-sided book must satisfy `bid < ask`; locked/crossed books fail. Instrument lot size must divide requested quantity, and expiry must parse and not predate the current IST day. These checks can refuse a candidate even when the economic equations pass.

| Clock/coherence test | Default GAR bound | Exact comparison |
| --- | ---: | --- |
| Local quote age | 15,000 ms | Finite and `0 <= now - receive <= bound` |
| Source age when exchange timestamp exists | 15,000 ms old; 1,500 ms ahead | `-1500 <= now - exchange <= 15000` |
| Exchange time ahead of receive | 1,500 ms | Reject larger lead |
| Receive minus exchange time | 5,000 ms | Reject larger delay |
| Cross-leg receive dispersion | 500 ms | `max(receive) - min(receive) <= bound` |
| Cross-leg exchange dispersion | 1,000 ms | Checked only when every leg has exchange time and bound is positive |

The coherence layer also requires receive timestamps/depth and consistent current socket generation. It rejects missing or mixed generation evidence. At a recheck, if every comparable quote version is unchanged and all books have reached the age limit, a stalled-version condition can reject even the normally inclusive exact-age boundary.

Zero is asymmetric: zero exchange-dispersion limit disables that test. Zero receive-dispersion limit disables it in paper, but refuses multi-leg live admission unless `BOX_COHERENCE_ZERO_DISPERSION_DISABLES_IN_LIVE=true`. Do not interpret every zero as “unlimited.” Cal's older exchange-dispersion check defaults to 250 ms, runs only with all exchange timestamps present, and zero disables it; it does not contain this complete GAR evidence policy.

### 3.4 GAR-specific funds and margin admission

Keep three money concepts separate: expected trade profit, positive gross order-notional ceiling, and evidence that the account can finance the order sequence. The notional cap is calculated in paise as `Σ abs(round(limitPrice×100) × Q)`, compared inclusively with the configured rupee cap converted to paise. A disabled notional cap does not disable funding or profit gates.

Let `Ffund = liveRequireFundsCover`, `M = liveRequireMarginEvidence`, and `Sstage = liveRequireStageFunding`. Each defaults false in source, but the live order manager separately rejects entry when all three are false. Their meanings differ:

| Flag combination/condition | What must be proved |
| --- | --- |
| M enabled | Usable planned broker-margin evidence |
| Sstage enabled | Complete valid funding-stage model and usable binding requirement; also activates funds comparison |
| Ffund OR Sstage | Usable available funds at least the selected requirement |
| M alone | Margin evidence required, but no available-funds-versus-margin comparison in this evaluator |
| All three disabled | Live entry refused by a separate order-manager guard |

The entry transport sequence puts buys before sells: long box K1CE BUY → K2PE BUY → K2CE SELL → K1PE SELL; short box K2CE BUY → K1PE BUY → K1CE SELL → K2PE SELL. Transport order alone does not mean earlier legs have filled; hedge safety is independently enforced.

For stage `j` in that sequence, the implemented model is:

```text
buyPremium_j = cumulative sum(BUY bounded limit × quantity); ignore sale credits
margin_j = broker initial basket margin for stages 1, 2 and 3
         = broker final basket margin for stage 4
stageNeed_j = max(margin_j, buyPremium_j)
worstStage = max(stageNeed_1, stageNeed_2, stageNeed_3, stageNeed_4)
bindingNeed = worstStage + estimated ENTRY charges + recovery reserve
              + encumbrance only if not already netted from available funds
```

This model uses initial/final basket evidence, not four separately measured stage margins. Margin and premium are not added together. Missing/nonfinite/nonpositive required margins or unknown required components make the corresponding requirement unknown. Default recovery reserve is ₹0. If funds comparison applies, choose usable bindingNeed, otherwise usable planned broker margin, otherwise reject `metric_incomplete`; then require available funds `>= need`. Stage-funding mode separately rejects incomplete stage proof even if ordinary basket margin exists. There is no signed-debit or gross-premium substitute for missing margin evidence.

The selected available-funds basis defaults to `live_balance`; alternatives include `net` and `live_balance_plus_collateral`. Missing alternate components can fall back to the reported available/live amount with explanatory status. In the configured Zerodha interpretation, availability is already net of encumbrance and utilised amounts must not be deducted twice. In the configured Dhan interpretation, semantics are unverified and finite utilised amount is conservatively subtracted; encumbrance is then marked netted. Undeclared semantics leave spendable funds unknown. These describe this code's interpretation, not independent confirmation of a broker's funds API.

Funds/margin maximum evidence age defaults to 5,000 ms each, read timeout to 2,500 ms and tolerated source clock lead to 1,000 ms. Reads are serial by default. At admission, let `monoAge = evaluationMono - receiptMono`, `sourceLag = max(0, receiptWall - sourceObservedWall)` and `age = monoAge + (sourceLag if sourceLag > 1000 else 0)`. Identity mismatch, bad/inverted clocks, source lead beyond grace, unavailable evidence or age over the bound rejects the relevant proof.

The send-boundary recheck is narrower: it checks plan membership, identity and flagged evidence receipt-monotonic age, without carrying source lag into that age. Funds evidence is required there for Ffund OR Sstage; margin evidence for M OR Sstage. Consequently, Ffund-only admission can rely on margin without enabling its later margin-age recheck. A faithful reproduction must not claim identical freshness evaluation at every checkpoint.

## 4. Closing an intact open box

### 4.1 Exit prices and P&L — same in both

```text
Long X  = bid(K1CE) - ask(K2CE) + bid(K2PE) - ask(K1PE)
Short X = bid(K2CE) - ask(K1CE) + bid(K1PE) - ask(K2PE)

X = r2(Σ closing SELL price - Σ closing BUY price)
P_gross = r2((X - D_filled) × Q)
Charges_roundtrip = r2(Ce_filled + Cx_now)
P_net = r2(P_gross - Charges_roundtrip)
P_realisable = r2(P_net - Sx)
F = P_realisable if exitUseRealisableNet else P_net
```

`Cx_now` prices the actual reversed-side exit orders at current exit prices. This differs from the same-entry-price exit estimate used when opening. `P_net` is the current touch-based net; `F` is the net used for the voluntary exit floor and monetary capture test.

If current exit charge orders cannot be formed because a price is missing/nonpositive, the monitor falls back to the stored full-lot exit-charge estimate. Missing prices still prevent calculation of executable closing credit and P&L; a fallback fee number cannot authorize a fictitious price. If no stored fee estimate exists, the fee remains null.

Neither the safety buffer nor expected entry slippage is subtracted again from current or realised P&L. After exit prices are actually known, the exit allowance is also zero: realised net is fill-based gross less incurred entry and exit charges.

### 4.2 Convergence and capture — same rule structure

Let `G0 = stored entry_gross_edge` and `N0 = stored entry_net_edge`:

```text
R = r2((s × W - X) × Q)                  remaining edge
C = r2(G0 - R)                           captured edge
f = r2(C / abs(G0))                      captured fraction; null if G0 = 0
T = r2(max(convergenceFloor, convergencePct × N0))
J = r2(profitCapturePct × N0)
```

For a complete box, captured edge corresponds to gross P&L, subject to staged rounding. **Convergence and monetary capture targets use stored entry NET edge `N0`; the captured fraction denominator uses entry GROSS edge `G0`.** Those values must not be interchanged.

```text
EDGE_CONVERGED:
    P_net > 0 AND F >= Hexit AND R <= T

PROFIT_CAPTURE (if EDGE_CONVERGED did not win):
    P_net > 0 AND F >= Hexit AND (F >= J OR f >= minCapturedPct)
```

Cal's `Hexit = minExitNetPnl`. GAR resolves the flat/per-unit exit floor from section 2.2. The minimum net floor applies to **both** normal exit reasons. Capturing 75% of the gross edge alone cannot bypass that floor. Comparisons at the floor, convergence threshold and capture targets are inclusive; the positive-net test is strictly `> 0`.

The original `G0` and `N0` remain the recorded entry values. The monitor uses current exit configuration for floor, fractions and future-exit allowance; changing those settings can change later exit decisions without rewriting entry history. A stored configuration snapshot is audit evidence, not proof every current exit knob is frozen to its entry value.

At default settings:

```text
T = max(₹200, 20% × N0)
J = 75% × N0
F = P_net - ₹250
Hexit = ₹600
```

The ordinary decision has no price stop-loss, maximum holding-time exit or daily end-of-session flatten rule. A converged box whose net is insufficient can remain open. Expiry safety, manual closure and residual reduction are separate paths.

### 4.3 A signal does not mean the box has closed

Both monitors first establish a desired exit reason, then check whether an exit can be attempted. The pure math helper's `should_exit` uses four fresh whole-lot touches, but the monitor consumes its `rule_reason` and applies execution-mode-specific liquidity checks:

| Mode | Cal | GAR |
| --- | --- | --- |
| `paper_touch`, `paper_latency` | All four reversed legs need fresh whole-lot touch liquidity | Same |
| `paper_legging` | Every outstanding role must be executable for its remaining quantity through permitted depth | Same |
| `live` | Every outstanding role must pass the depth estimate | At least one outstanding role must pass; execution independently withholds unsafe/unexecutable legs and applies hedge dependencies |

Thus GAR can start a partial live reduction where Cal waits for all outstanding roles. This does not mean GAR sends every liquid leg regardless of hedge safety, or claims the whole box is flat.

Atomic paper exits re-evaluate prospective fill prices and charges with exit slippage allowance zero. Unless expiry safety overrides, they require a still-valid normal rule and positive net. Independent legging/live orders can fill partially or at worse economics after the decision; a pre-execution profit floor is not a guarantee of realised profit.

Both prevent duplicate close attempts and defer further work while required persistence is pending. `RECOVERY` is managed through reconciliation, not ordinary convergence. A `PARTIALLY_EXITED` position retries reduction of remaining exposure without needing a fresh whole-box profit signal; retry cadence is at least `max(250 ms, legTimeoutMs)`. GAR also throttles repeated zero-fill live attempts on still-whole boxes, except during expiry safety.

### 4.4 Order-limit mathematics also differs

For reference touch `p`, tick size `t > 0`, and nonnegative integer chase count `n`, both construct a marketable limit from `p + n×t` for BUY or `p - n×t` for SELL, rounded to the nearest tick and then paise. GAR additionally floors the result at one tick; Cal does not. At SELL reference ₹0.10, tick ₹0.05 and chase 2, Cal's helper returns ₹0.00 while GAR returns ₹0.05. This difference can affect whether a low-premium leg can be submitted for reduction.

| Live phase | Cal chase count | GAR chase count |
| --- | --- | --- |
| Entry | `min(liveMaxChaseTicks, legMaxChaseTicks)` | Same; default 2 |
| Ordinary exit | `min(liveMaxChaseTicks, legMaxChaseTicks)`; default 2 | `liveMaxReductionChaseTicks`; default 10 |
| Protective unwind | `min(liveMaxChaseTicks, unwindMaxChaseTicks)`; default `min(2,5) = 2` | `liveMaxReductionChaseTicks`; default 10 |

Depth walking accepts ask prices at or below the BUY limit and bid prices at or above the SELL limit. The shared queue model uses `floor(displayed quantity × (1 - haircutPercent/100))` when a haircut is enabled, or all displayed quantity with model `none`. A completed multi-price leg uses quantity-weighted average fills, `Σ(fill price × fill quantity) / Σ(fill quantity)`. These modeled quantities are not a substitute for broker-confirmed live fills.

## 5. Expiry safety, manual exits and partial-close accounting

### 5.1 Expiry and manual conditions

For both, the default expiry-day safety window starts when IST minutes reach `15 × 60 + 30 - 45 = 885`, i.e. **14:45 IST**. Expiry safety bypasses profitability, but executable prices, exposure attribution and the applicable execution controls remain necessary. Normal profitable reasons have priority: `EDGE_CONVERGED`, then `PROFIT_CAPTURE`, then fallback `EXPIRY_SAFETY`.

Cal checks the safety condition only for `position.expiry == today`; its event/flag update occurs after market/feed early returns. GAR also recognizes `position.expiry < today` as overdue, and emits the expiry alert before the market/feed returns. GAR can therefore flag an overdue or feed-blocked position that Cal's monitor would not flag through this path. The GAR monitor still returns without attempting an automatic exit when the feed is unhealthy; it now records the blocking reason. An alert alone does not supply a fill price.

Manual close does not wait for convergence or the minimum-profit floor. Both still check market/feed, position state and executable reduction conditions; they can report a partial close or failure. STOP or disabling entry alone does not close an existing box.

### 5.2 Actual quantities determine realised profit and closure

For every closed slice of quantity `q`:

```text
Originally BUY:  realised gross slice = (exit fill - entry fill) × q
Originally SELL: realised gross slice = (entry fill - exit fill) × q

Final gross = sum of realised gross across all closing attempts
Final net   = Final gross - entry charges - cumulative incurred exit charges
```

For an incompletely closed position:

```text
Running gross = frozen realised gross + current gross mark on remaining quantities
Running net   = Running gross - entry charges - incurred exit charges
                - estimated charges to close only remaining quantities
```

Already-flat legs are no longer marked. Remaining quantity decreases only by confirmed fills; ordinary full closure requires every role's remainder to reach zero, followed by successful persistence. The normal whole-box edge metrics are not rescaled into a new strategy for a partial box. These partial-P&L helpers are byte-identical between the repositories.

If a remaining leg's exit fee cannot be priced, the fallback is `r2(storedFullExitEstimate × clamp(sumRemaining / (4×originalQ), 0, 1))`; it remains null if the stored estimate is null. With all roles flat, remaining exit charges are zero. This scaling applies to the fallback **fees**, not the slippage allowance: partial realisable P&L still subtracts the full configured future-exit allowance (GAR resolves that amount against original lot Q). See section 10 for a shared timing defect in the immediate saved partial metrics.

### 5.3 Settlement helper is not an automatic settlement close

GAR adds `calculateSettlementCharges`: at settlement price `S`, intrinsic is `max(0, S-K)` for calls and `max(0, K-S)` for puts; for each originally BUY/long ITM leg it computes exercise STT on `intrinsic × quantity`, using the configured exercise rate and STT rounding. Its current total contains only exercise STT. Cal has no corresponding helper.

**No production caller of this helper was found in GAR's `src/`.** Its presence and tests do not establish integrated settlement booking, an automatic cash-settlement close, or a hold-versus-unwind optimizer. The overdue alert is not a settlement P&L record.

With GAR's helper default exercise-STT rate 0.15%, a long box with K1=100, K2=200, Q=100 and settlement S=150 has long intrinsics 50+50; separately rounded taxes are ₹8+₹8=₹16. The mirrored short box holds those two ITM legs short, so neither is taxed by this long-holder-only helper and its long OTM legs contribute zero. The fixed signed box payoff does not imply identical settlement fees for the two directions. Physical-delivery costs and other settlement heads are not modeled here.

## 6. Charges included in the equations

The ordinary local charge calculation matches between these versions; GAR's added settlement helper is separate. For each order with price `p` and quantity `q`:

```text
V = r2(q × p)
brokerage = r2(min(flat per-order brokerage, optional percentage cap))
STT = configured rounding(V × sellSTT% / 100) on SELL, otherwise 0
IPFT = r2(V × rupeesPerCrore / 10,000,000 + V × legacyIPFT% / 100)
exchange = r2(V × exchange% / 100 + IPFT)
SEBI = r2(V × SEBI% / 100)
stamp = r2(V × buyStamp% / 100) on BUY, otherwise 0
GST = r2((brokerage + exchange + SEBI) × GST% / 100)
order charges = r2(brokerage + STT + exchange + SEBI + stamp + GST)
box charges = sum of the order charges
```

Source Zerodha defaults are ₹20 brokerage/order, 0.15% sell STT rounded to nearest rupee, 0.03503% exchange transaction charge, ₹50/crore IPFT, 0.0001% SEBI, 0.003% buy stamp and 18% GST. These are code values, not a verification of current statutory or broker rates. Both also contain a separate Dhan calculator with a 0.1% default sell-STT rate; comparing runs requires the same calculator and effective rate card. The Dhan calculator files are byte-identical across these repositories.

The equation block above describes the Zerodha local calculator. The Dhan implementation also differs in rounding: it computes fee heads from raw `q×p`, rounds turnover only for output, and includes unrounded `V×IPFTperCrore/10,000,000` inside its exchange-head rounding. It has no legacy IPFT percentage term. Thus matching all numeric rates does not by itself guarantee exact paise equality between the two **broker calculators**. The comparison finding is that each calculator matches its counterpart across GAR and Cal.

For Zerodha, an optional brokerage percentage cap applies only when positive; zero means uncapped flat brokerage, not zero brokerage. Its IPFT rupee-per-crore and legacy percentage terms are additive. Broker-level defaults, runtime choice of calculator and overrides must travel with a reproducible economic input; the words “charges included” alone do not identify a rate card. These local estimates are not a reconciled contract note.

The normal entry projection reverses sides at entry prices. Exit monitoring estimates the charges of closing at current prices, and fill accounting uses incurred quantities/prices. The safety buffer and slippage budgets are separate from these fee heads. Async charge reconciliation is not an additional entry profit deduction.

## 7. Worked alignment and divergence example

Illustrative inputs, not market quotes: `Q = 1,000`, `W = ₹100`, long entry debit `D = ₹97.50`, entry fees ₹175 and projected/current exit fees ₹175. Default allowances/buffer apply, with unchanged entry fills.

```text
G = (100 - 97.50) × 1,000 = ₹2,500
N_detected = 2,500 - 175 - 175 - 250 - 250 - 150 = ₹1,500
N_filled   = 2,500 - 175 - 175       - 250 - 150 = ₹1,750
```

Both pass the default ₹1,200 net gate. Now let executable closing credit `X = ₹99.50`:

```text
P_gross = (99.50 - 97.50) × 1,000 = ₹2,000
P_net = 2,000 - 175 - 175 = ₹1,650
F = 1,650 - 250 = ₹1,400
R = (100 - 99.50) × 1,000 = ₹500
C = 2,500 - 500 = ₹2,000; f = 0.80
T = max(200, 0.20 × 1,750) = ₹350
J = 0.75 × 1,750 = ₹1,312.50
```

Both choose `PROFIT_CAPTURE`: remaining edge ₹500 has not converged to ₹350, but realisable net ₹1,400 clears both the ₹600 floor and ₹1,312.50 capture target; the captured fraction also passes.

Two independent GAR configuration changes demonstrate non-equivalence:

| Change in GAR | GAR outcome | Cal outcome with its existing flat settings |
| --- | --- | --- |
| Set `minExpectedNetProfitPerUnit = ₹2` | Effective entry gate ₹2,000; rejects ₹1,500 detected net | Entry qualifies against ₹1,200 |
| For the existing position, set `minExitNetPnlPerUnit = ₹1.50` | Effective exit floor ₹1,500; holds because realisable net is ₹1,400, even though capture passes | `PROFIT_CAPTURE` against ₹600 floor |

These values were checked by directly calling each repository's transpiled `evaluateEntryDecision` and `evaluateExitDecision`, not only by hand calculation. Cal has no per-unit configuration feature; adding similarly named unused properties to a direct function input does not change its flat decision.

## 8. Frontend explanations versus backend decisions

Both frontends render backend economics and send threshold changes to the server. They are not independent order-entry engines. Their local `whyHeld` explanation functions simplify exit logic using touch net, convergence/capture targets and four-leg liquidity. They omit the realisable-net adjustment and the captured-fraction alternative, and do not accurately encode every global-floor/emergency/partial-execution case. GAR's explanation also does not reflect its newer per-leg live admission. Use the backend decision-field semantics and monitor sequence documented here when these explanations disagree.

Cal's help panel displays `gross - entry fees - estimated exit fees - expected exit slippage - buffer`, omitting expected **entry** slippage. That matches final fill qualification but is incomplete as an explanation of detection-time qualification. Wording such as “percentage of entry edge” is also ambiguous: backend convergence/currency-capture uses entry **net** edge, while the captured fraction uses **gross** edge.

## 9. Verification and limits

- Compared current source files and traced scanner → execution qualification → position monitor → final/partial accounting. The `math.ts` diff is primarily lot-resolved thresholds; `partialExitPnl.ts`, ordinary fee wrapper `charges.ts` and Dhan `charges.ts` are byte-identical.
- Neither backend had installed local dependencies. Transpiled the required pure source modules into an isolated temporary directory with the workspace's TypeScript compiler API, copied existing tests unchanged, and ran Node's built-in test runner there. No backend was started and no broker/database call was made.
- **Cal: 60/60 tests passed** across `math.test.mjs`, `entryDecision.test.mjs`, `localCharges.test.mjs`.
- **GAR: 72/72 tests passed** across those same files plus `expirySettlementDistance.test.mjs`.
- Direct calls verified the worked default-equivalence and per-unit divergence example, plus the low-premium SELL-limit difference. These are targeted arithmetic checks, not full project typechecks, execution integration tests, coverage measurements or proof of live fill behavior.
- No source repository was changed. This document records differences; it does not fix frontend wording, change either strategy or assert alignment with the Rust engine.
