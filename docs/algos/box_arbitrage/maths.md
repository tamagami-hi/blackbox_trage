# Box arbitrage: the exact mathematical contract

**Moved on 2026-10-08 from §7 of [the engine's plan](../../plans/depth-aware-watcher-executioner-and-live-console.md)** (ALG-6, ALG-10): it is box arbitrage's arithmetic, not the engine's. **The section numbers are kept, so "plan §7.2" is §7.2 here,** and the plan keeps a stub at §7. The text is unchanged. Decisions EVAL-1 to EVAL-5 and EXT-1 point at it ([decisions.md](decisions.md)).

This section is the implementation authority for the new engine's arithmetic.
It follows the reference entry/exit logic while generalizing touch pricing to depth
and obeying the user's expected-net-only entry instruction.

## 7.1 Roles, quantity, depth totals

Let K1 < K2, W = K2 − K1, direction d = +1 long or −1 short. All four contracts must
share underlying, expiry, and compatible lot/multiplier/settlement metadata.
Q = checked(lot multiplier × contract lot size) units for each leg.

| Role | Long entry | Short entry |
| --- | --- | --- |
| K1 call | Buy asks | Sell bids |
| K2 call | Sell bids | Buy asks |
| K2 put | Buy asks | Sell bids |
| K1 put | Sell bids | Buy asks |

Do not label roles permanently ITM/OTM; spot may move relative to either strike.
For a side with ordered prices p[l] and available quantities q[l], consume
`a[l] = min(q[l], Q − sum(previous a))` for l=1..5. Total T = sum(a[l] × p[l]).
Success requires sum(a)=Q; no extrapolation beyond L5. Skip explicitly unavailable
levels; malformed ordering/invalid prices must be handled explicitly, not trusted.
Buys use ascending asks, sells descending bids. Order count is not quantity.

**LANDED (`5f1b416`), at the decoder rather than here.** A Full packet whose present bids
stop descending or present asks stop ascending is refused before it reaches retained state
and counted as `depth_unordered`; absent levels carry the previous present price forward and
never read as a violation. The walk may therefore assume ordering, and a contract with a
corrupt book keeps its prior one and ages out of liveness rather than being priced wrongly.
Invalid prices were already `None` rather than a sentinel zero.

Compute and cache for each contract/Q: buy total, sell total, sufficiency, level
allocations, last consumed price, and quantity headroom inside proposed limits.
Calculate each side once per snapshot or keyed book-revision/Q combination.

Each leg may use a different number of levels. Limit price is not VWAP: buy maximum
and sell minimum are derived from the worst permitted consumed price, with valid
tick rounding. A policy may authorize extra chase ticks, but no hidden allowance.

## 7.2 Entry gate — expected net only

All monetary symbols below are total box amounts, not per-unit values:

```text
D = sum(entry BUY depth totals) − sum(entry SELL depth totals)
G = d × W × Q − D

N_detected = G − F_entry_est − F_exit_est
               − S_entry_extra − S_exit_extra − B

profitability_pass = N_detected >= EntryGate
```

G is gross edge; N_detected is expected net edge. **A large G never authorizes an
entry when N_detected is below EntryGate. Equality at the expected-net gate passes.**
Missing fees or incomplete prices produce unavailable economics, not zero costs.
Validity, margin, permissions, and duplicate controls are additional requirements.
Do not port the old independent ₹1,200 gross prefilter or legacy second net threshold.

That prohibition is not because the prefilter is sloppy. The reference defends it as a
safe lower bound, and its own comment is convincing: the real gate needs
`requiredNetProfit + charges + executionCost + buffer` of gross, which is strictly more
than the prefilter, so the prefilter cannot discard a box that would have qualified. The
argument holds only while `minGrossEdge <= requiredNetProfit`, and nothing enforces that.
Both default to ₹1,200, so it sits exactly on the boundary. Raise the prefilter above the
net gate and it begins discarding boxes that would have passed, leaving
`reject: "below_gross_prefilter"` as the only trace. A derived bound is safe; a configured
constant that happens to sit below the gate is safe only by convention, and conventions
are not checked at three in the afternoon. That is the distinction §8 draws between a
proven optimistic bound and an arbitrary threshold, and it is why this gate is dropped
rather than tuned.

F_entry_est prices proposed entry orders locally. For reference-compatible initial
F_exit_est, reverse transaction sides at the same proposed entry prices/quantities;
this is an estimate, not a claim about future exit prices. Retain its model/version.
Walking depth is already in D. S_entry_extra/S_exit_extra budget deterioration beyond
the priced observation. Never charge depth impact again as the same slippage.

Reference arithmetic fixture (not recommended settings): G=₹2,362.50, entry fees=₹176,
exit estimate=₹248, entry allowance=₹250, exit allowance=₹250, buffer=₹150:
N_detected=₹1,288.50; gate ₹1,200 passes. Change fees/budgets so net falls below
₹1,200 and it must fail despite unchanged positive gross edge.

After confirmed full entry:

```text
D_filled = sum(actual BUY entry totals) − sum(actual SELL entry totals)
G_entry = d × W × Q − D_filled
N_entry = G_entry − F_entry_incurred − F_exit_est_after_fill − S_exit_extra − B
```

Remove S_entry_extra because actual entry deterioration is already in D_filled.
Keep N_detected and N_entry separately; store G_entry separately as well. Executioner
performs the same net test during admission/repricing and calculates post-fill net.
If fills invalidate the policy, retain the actual exposure and enter explicit
recovery/unwind; never retroactively claim an executed order did not happen.

## 7.3 Exit logic — preserve exact reference conditions and priority

For a fully established equal-Q box, walk opposite sides at current depth:

```text
X = sum(closing SELL totals) − sum(closing BUY totals)
P_gross = X − D_filled
P_net = P_gross − F_entry_incurred − F_exit_current_est
P_realisable = P_net − S_exit_extra

R = d × W × Q − X                         (remaining gross edge)
C = G_entry − R = P_gross                 (captured gross edge)
capture_ratio = C / abs(G_entry)          (undefined if G_entry = 0)
T = max(convergence_floor, convergence_fraction × N_entry)
P_target = profit_capture_fraction × N_entry
floorNet = P_realisable by default; P_net only if explicit policy selects it
```

Use the stored fill-based N_entry for T and P_target; never substitute G_entry or
the latest changing hypothetical entry result. Snapshot the applicable current exit
policy revision for each evaluation. Entry economics remain immutable.

| Priority | Reason | Conditions |
| --- | --- | --- |
| 1 | EDGE_CONVERGED | P_net > 0 AND floorNet >= minimum_exit_net AND R <= T. |
| 2 | PROFIT_CAPTURE | P_net > 0 AND floorNet >= minimum_exit_net AND (floorNet >= P_target OR capture_ratio >= minimum_capture_fraction). |
| 3 | EXPIRY_SAFETY | No normal rule fires and configured expiry safety window is active. Profit may be negative. |
| Explicit command | MANUAL / KILL / scheduled mandatory close | Bypass normal profit rules; preserve quantity, identity, and executable-price/recovery checks. |

The capture alternatives are **OR**, not AND. A passing profit floor alone is not
an exit. Convergence alone with negative net is not a stop-loss rule. Do not clamp
capture ratio to [0,1]. Compare rational ratios via checked cross multiplication
without display rounding; this intentionally avoids the historical rounded-ratio
decision boundary and must have boundary tests.

Regression examples from the reference: G_entry=₹2,000, N_entry=₹1,200,
round-trip estimated charges=₹300, exit allowance=₹250, T=₹240, P_target=₹900,
minimum_exit_net=₹600, minimum_capture=75%.
R=₹800 => C=₹1,200, P_net=₹900, P_realisable=₹650: HOLD.
R=₹500 => C=₹1,500, P_net=₹1,200, P_realisable=₹950: PROFIT_CAPTURE.
R=₹200 => C=₹1,800, P_net=₹1,500, P_realisable=₹1,250: EDGE_CONVERGED.
Expiry fallback can act when the normal floor fails; an existing normal reason
retains priority. Manual/risk exit is not blocked merely for expected loss.

Actual completed exit P&L is actual closing cashflow − actual entry cashflow − all
incurred entry/exit fees. Do not deduct safety buffer or hypothetical slippage again.
Each partial exit tracks its exact remaining quantities and prior realised cashflow.
Closed legs contribute no future mark/fee estimate. Unequal residuals use a residual
position calculation and recovery policy, not the complete-box convergence formulas.
Unknown marks remain unknown, not zero P&L. Aggregate day results include aborts and
all unwind attempts; do not reproduce the historical omission from headline P&L.

W is the expiry payoff reference for compatible contracts, not guaranteed immediate
profit. The normal monitor closes against actual reverse-side depth. Financing,
holding period, settlement/exercise costs, and product constraints require explicit
policy if holding beyond the intraday window. Do not silently discount W or substitute
a different valuation model into the user's entry formula; model changes need approval.

## 7.4 Local charges

Implement a synchronous, versioned Dhan rate card using rational integer rates and
explicit rounding. Fee heads: brokerage, sell-side STT, exchange/IPFT, SEBI, buy-side
stamp duty, GST on the appropriate charge base. Pin the charge version on each decision.
Verify current rates and rounding with Dhan/NSE evidence before live enablement;
historical Dhan 0.1% versus Zerodha 0.15% STT defaults are not current tariff authority.

**Rates are operator-editable and live in the profile. Built 2026-09-23.**

The note above about "Dhan 0.1% versus Zerodha 0.15%" read as a dispute between two
brokers and was in fact a dispute between two dates. STT on an option sale was 0.0625%
to 2024-09-30, 0.10% to 2026-03-31, and **0.15% from 2026-04-01** under the Finance Act
2026, charged on premium turnover and payable by the seller. The card carried 0.10% while
its own version string read `2026-04-01` — correctly labelled, wrongly valued, which is
the hardest kind of error to see. The corrected rate moves the walkthrough's realised
result from ₹1,723.01 to ₹1,676.01 on identical fills: forty-seven rupees that were never
ours, on one box.

That is why these rates no longer live in the binary. They move by government circular,
not by anything this engine does, so they sit in the profile as `Tariffs` and change by
edit and Apply rather than by deploy. They are stored as **micro-percent** — percent x
1,000,000 — because every source prints a percentage and an operator transcribing a
circular should type what the page says.

**The version is now derived, not written.** A hand-written label was honest while the
rates were a constant and became a lie the moment they could be edited: it would have gone
on every trade regardless of what was charged. `RateCardVersion` is a fingerprint of the
values, so changing any rate changes the version, and no journal record can claim a card
it was not priced with. `RateCard::of` is the only constructor, so the two cannot drift.

**Phase 0's tariff row is not closed.** These are the *published* rates, which is a
stronger source than the guesses they replace and still not a priced fill. A contract note
is the only thing that catches a head nobody modelled, and the console says which of the
two it is holding rather than letting the reader assume.

Charge per actual order boundary. Multiple fills of one order do not each incur a
new flat brokerage; additional replacement/unwind orders may. Slicing changes order
count and fees: never price a sliced order as one order without a documented rule.
Cache entry and reverse-side estimated exit fees for each leg plan where valid;
reversed-side exit estimate is not automatically equal to entry fees.

Live fee reconciliation belongs outside Watcher. Preserve the original estimate and
append actual/reconciled values without rewriting the decision evidence.
