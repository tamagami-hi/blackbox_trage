# Hedge-first entries, exits to the entry's standard, partial exits, and open-box tracking — plan, 2026-09-29

**Status: decided by the operator on 2026-09-29 (§1), with five questions left (§8).** Plan §0a
rows 26, 36 and 50 to 55. This builds on:
- [margin-checks-and-selector-interval-plan.md](margin-checks-and-selector-interval-plan.md);
- [partial-entry-retry-and-loss-failsafe-plan.md](partial-entry-retry-and-loss-failsafe-plan.md).

Both were decided the same day.

**Evidence:**
- [reports/2026-09-25/live-boxes-legged-on-dead-strikes.md](../../reports/2026-09-25/live-boxes-legged-on-dead-strikes.md);
- [reports/2026-09-28/quote-429s-and-margin-refusal-loop.md](../../reports/2026-09-28/quote-429s-and-margin-refusal-loop.md);
- Dhan's documentation, read 2026-09-29 (§6).

## 1. The operator's decisions of 2026-09-29

| topic | decision |
| --- | --- |
| Entry order | **Hedge-first.** Both buys go first, and the sells go only once the buys are confirmed filled. Dhan's quote is the gate that lets a box in, at real prices. |
| Exits | Every exit and unwind is quoted on Dhan before it is sent. Every check that gates an entry, liquidity at the held quantity included, applies to the exit. No margin check is needed to close. |
| The minimum hold | The operator's 2000 ms `exits.minimum_hold_ms` stays; it exists because some boxes lasted 50 ms to 1 s. A new control sits just below it: quote the box on Dhan at **70% of the hold** (1,400 ms of 2,000). |
| Partial exits | Design a recovery (§4). |
| Open-box tracking | Track open boxes on REST polling as well as the websocket; find Dhan's REST limits and choose (§5, §6). **Also open a 20-level depth websocket for the open boxes' legs, to track them tick by tick** (operator, later the same day). |
| Floors | Use the floor basis and the convergence floor with quantity-aware depth, as entries do (§3.3). |
| Order type | **Every order is a limit order**, drains on index options included. |
| Aggressive limits | Not wanted now (§7, row 25). |
| Lots | One lot, as configured; sizing up to the depth is not wanted (row 19). |
| A late fill after an abort | **Close it at once**; no flag (row 15). |
| Order 429s | Keep treating `DH-904` as a retry; do not pause orders (row 41). |
| Broker updates | **Build the bypass** so order-stream updates never queue behind the pre-trade stage (row 44). |
| A dead unwind | Never stop unwinding; alert on Telegram after 5 failed attempts (row 21). |
| Housekeeping | **Yes:** paper fills stop sharing resting units across boxes (row 14); keep finished attempts' order rows (row 17); carry readiness in the stream frame (row 18); drop the four empty tables (row 10). **Keep as is:** rows 7, 8, 9 and 11. |

## 2. Hedge-first entries (rows 26 and 36)

**Why.** On 2026-09-25 every legged live box filled the call and the put **at one strike** and
never the other strike:
- the long box's lower call bought with its lower put sold is a **synthetic long future** at that
  strike;
- the short box's pair is the mirror image, a synthetic short future.

A future moves rupee for rupee with the underlying, which is where the operator saw about ₹1,000
lost in one to two seconds. Today "buy first" only orders dispatch, with a 0–20 ms gap, and no
leg waits for another to fill.

**The rule.** The legs go in two stages, and the position is bounded at every point in between.

| stage | long box | short box | what is held if it stops here |
| --- | --- | --- | --- |
| 1. buys | buy the lower call and the upper put | buy the upper call and the lower put | long options only: the most that can be lost is the premium paid |
| 2. sells, only once both buys are confirmed filled | sell the upper call and the lower put | sell the lower call and the upper put | with one sell filled: a vertical spread and a long option, both bounded |

No state in either stage can be a synthetic future, because a strike's short leg never goes
before its hedge has filled.

**Confirmation.**
- **Live:** a buy is confirmed by the order stream or a postback reporting it filled, or by a REST
  read-back.
- **Paper:** it fills at once against Dhan's book.
- **No word within the wait:** if neither buy reports within a set time, both are read back from
  Dhan before anything else is decided (§8, question 2). Never infer.

**When stage 1 falls short.**
- **One buy filled, the other not:** retry the missing buy while the box still clears the entry
  gate at Dhan's quote, up to `retry_attempts` (the fail-safe plan's decisions 1 and 4). Otherwise
  sell the filled buy back. Only premium is at risk meanwhile.
- **Neither filled:** the entry ends with nothing held; the box is refuted as today.

**When stage 2 falls short.** The partial-entry rules apply, with the fail-safe (row 37). The
position is bounded throughout, so the loss limit (1× the expected net, measured as the cost of
unwinding now) governs, not the risk of a naked future.

**Stage 2's prices.** Send the sells at the limits set by the entry's Dhan quote as soon as the
buys confirm. If they miss, the retry path re-quotes them on Dhan. Re-quoting before stage 2
would add up to 1.2 s (§8, question 3).

**Paper and live alike;** paper confirms at once, so stage 2 follows immediately.

**Replaces:** `buy_first_dispatch` and `leg_gap_ms` become the two-stage rule. Row 26 is
answered yes, and row 36's hedge-first item yes. Row 36's freshness bar stays out: Dhan's quote
confirmation covers it without an age rule.

## 3. Exits held to the entry's standard

### 3.1 What exits already do

- **Every exit and every unwind is re-priced on Dhan's REST quote** before it is sent, in the
  pre-trade stage, in paper and live alike (since `0.1.1-dev.320`).
  - A merit exit that no longer holds at Dhan's quote is refused, and its legs are held back until
    they move.
  - A forced exit (drain, kill, expiry safety, manual) always goes.
  - An unwind walks Dhan's book, one tick deeper per attempt.
- **The exit is quantity-aware.** `exit_math::plan_exit` walks each leg's book for the held
  quantity, on the feed in the watcher and on Dhan's book in the stage. The closing credit, the
  remaining edge and every threshold are computed from that walk.
- **No margin is measured to close,** and none is needed: closing releases margin.

### 3.2 What changes

1. **The 70% pre-quote.**
   - A new setting, `exits.prequote_percent`, sits below the minimum hold in Trade Controls' exit
     panel. The operator's value is 70.
   - At that share of the hold (1,400 ms of 2,000) the box's four legs are quoted on Dhan, riding
     the next quote call (§5).
   - When the hold ends, the watcher decides the exit on that quote rather than the feed, so a
     box that qualifies can be sent at once, on a Dhan price about 600 ms old, without waiting for
     another quote.
   - After the hold, exits are decided on the freshest Dhan quote of the box, which is at most
     1.2 s old (§5), and confirmed as today.
2. **The same depth pad as entries.**
   - Entries walk a book thinned by `watcher.depth_pad_percent`; exits walk the book as it stands.
   - Exits take the same pad, so a closing credit is as cautious as the entry debit it closes.
   - This is our reading of "every check the same" (§8, question 4).
3. **Every order is a limit order.**
   - A drain of an index option sends a market order today (`execution/plan.rs:85`). It becomes a
     limit, priced like an unwind: Dhan's book walked for the quantity, one tick deeper per
     attempt.
   - Validation keeps refusing MARKET in a profile.
4. **Hedge-first exits.** An exit buys back the short legs first and sells the long legs only once
   the buy-backs are confirmed filled. That is the mirror of §2: until then the position is long
   options plus spreads, bounded. Selling a long leg first could leave a naked short.

### 3.3 The floor basis and the convergence floor with depth

They already act on the depth-walked closing credit:
- **Floor basis:**
  - `realisable_net` is net P&L less the exit slippage allowance; `net` is net P&L alone.
  - The operator uses `realisable_net`.
  - A merit exit needs a positive net P&L and the floor basis at or above `minimum_exit_net`
    (₹200).
- **Convergence:**
  - the threshold is the larger of `convergence_floor` (₹50) and `convergence_percent` (10%) of the
    expected net at entry;
  - `EDGE_CONVERGED` fires when the remaining edge (the box's payoff less the closing credit)
    falls to that threshold;
  - `PROFIT_CAPTURE` fires when the floor basis reaches `profit_capture_percent` (70%) of the
    expected net, or the captured edge reaches `minimum_capture_percent` (80%) of the gross edge.

With 3.2's pad and pre-quote, every one of these is computed on:
- **Dhan's book**, not the feed's;
- **at the held quantity**, walking as many levels as the quantity needs;
- **with the entry's pad**, so thin levels count for less.

Nothing new is needed in the thresholds themselves. `exit_slippage_per_unit` already scales the
allowance with quantity.

## 4. Partial exits

### 4.1 Today

- `finish_exit` settles a box only when every closing leg filled in full.
- Otherwise the executioner journals an `Intervention`: the closed units become an offset, and the
  box moves to `NeedsIntervention`.
- The watcher then **unwinds what is left without asking**, all or none. It is priced on Dhan's
  quote and goes one tick deeper per attempt.

So there is a recovery. It closes the remainder, but it ignores which legs remain and in what
order.

### 4.2 Proposed: complete the exit, hedge-first

An exit that has begun is completed, never reversed. Re-opening a closed leg to restore the box
would pay the spread twice.

1. **Buy-backs short:** only the missing buy-backs are retried, on a fresh Dhan quote, one tick
   deeper per attempt. No long leg is sold while a short leg is open.
2. **Sells short** (every buy-back filled, a long leg left): what is held is long options only,
   whose loss is capped at their premium. They are sold on the same escalation.
3. **No floor after the start:** once an exit has started, completing it is mandatory, and the
   merit floor no longer applies.
4. **An alert, never a stop:** after 5 failed attempts on any leg, Telegram alerts the operator,
   and the attempts continue (row 21's decision).
5. **Paper and live alike.** Paper legs end at once, so paper exercises only the retry path.

This replaces "partial exit → `NeedsIntervention` → an unordered unwind" with an ordered
completion. `NeedsIntervention` remains for what truly needs the operator, such as an
inconsistency the reducer refuses.

## 5. Tracking open boxes: the websocket and REST together

**The quote budget is shared.**
- Dhan's `/marketfeed/quote` is the only REST source of live prices: one request a second, up to
  1,000 contracts each, 5 depth levels, a **snapshot** (§6).
- The engine spends it at one call per 1.2 s, and every order confirmation needs it.

**Recommended:** use both, each for what it is good at.

| source | role | freshness |
| --- | --- | --- |
| **Live market feed** (websocket, tick-by-tick) | continuous marks, exit signals, the opportunity table | each tick |
| **Dhan's quote** (REST) | every quote call carries **every open box's legs** as well as the commands waiting: a Dhan mark for every open box, the 70% pre-quote, and the book an exit is decided on after the hold | at most 1.2 s |
| **Dhan's quote at order time** | confirmation before every entry, retry, exit and unwind (as today) | fresh |
| **20-level depth websocket** (decided) | the open boxes' legs, tick by tick on 20 levels: their marks, their exit signals, and the depth walk for quantities deeper than 5 levels | each tick |

**The unified poll.**
- One quote loop owns the Quote category. Each call asks for the union of the waiting commands'
  contracts and every open box's four legs. With eight open boxes that is 32 contracts, far below
  1,000.
- When nothing waits, it still polls the open boxes at the limit.
- This is the REST tracking the operator asked for, at no extra calls. The stage's current batch
  becomes this loop.

**REST is not "more real time" than the websocket.** A REST quote is a snapshot at most once per
1.2 s. The feed pushes every tick, and the 2026-09-25 probe found Dhan's socket matching its REST
quote at 4,730 contracts. REST's value is as a second, independent read taken just before acting.
The console should show both marks side by side, so a leg whose feed has gone stale stands out.

## 6. What Dhan's documentation says (read 2026-09-29)

**Rate limits** (dhanhq.co/docs/v2):

| category | per second | per day |
| --- | --- | --- |
| Order APIs | 10 (and 250 a minute, 1,000 an hour) | 7,000 |
| Data APIs | 5 | 100,000 |
| Quote APIs | 1 | unlimited |
| Non-trading APIs | 20 | unlimited |

Modifications are capped at 25 an order.

**The Data APIs, and what each is good for:**
- **Market Quote** (`/marketfeed/ltp`, `/ohlc`, `/quote`): "upto 1000 instruments in single API
  request with rate limit of 1 request per second". `/quote` returns 5 depth levels a side and is
  a snapshot. It is **the only REST source of live depth**, and the engine already uses it.
- **Option Chain:** "one unique request every 3 seconds". Per strike it gives only the top bid and
  ask with their quantities, plus LTP, OI, IV and greeks. It is **not suitable**: one level, and
  one request per underlying and expiry every 3 s.
- **Historical Data:** daily and 1 to 60-minute candles, "only 90 days of data can be polled at
  once". **Not live.** Useful only for backtesting or for studying which strikes go dead.
- **Expired Options Data:** historical. **Not live.**
- **Live Market Feed** (websocket): "upto five WebSocket connections per user with 5000
  instruments on each", "tick-by-tick event based". The engine uses one connection for its 4,945
  contracts.
- **Full Market Depth** (websocket): 20 levels for up to 50 instruments a connection, or 200
  levels for one; "only NSE Equity and Derivatives segments are enabled". **Useful** for open
  boxes' legs: eight boxes are 32 contracts.
  - The documentation's five-socket limit may be shared across feeds; this is unverified, and a
    live test must check it.

**The Data APIs' 5 a second,** as the engine uses them, would therefore buy nothing for tracking.
Live prices come from the two websockets and the 1-a-second quote.

## 7. Aggressive limits (row 25), and the 72 orders

- **An aggressive limit** is the walked limit plus a few ticks of room: it gives up a little edge
  for a better chance of filling if the book moves before the order arrives. It acts only when
  the order type is "aggressive limit".
- **The 72 orders were not aggressive limits.** On 2026-09-25 (`dev.318`) BAJFINANCE #117's
  *unwind* re-sent the same 6.55 limit 72 times in 49 seconds against a bid that no longer
  existed. That profile's one tick was ignored, because its type was plain LIMIT.
- **That churn is fixed:** since `dev.320`, every unwind attempt is re-priced on Dhan's quote,
  one tick deeper each time.
- **Decision:** plain LIMIT, 0 aggressive ticks. The option stays for later.

## 8. Questions left for the operator

1. **Margin Sense's share** (read from "keep it 16, and keep 1 free space"): 16 calls a second
   for Margin Sense, 3 reserved for exact margins, fund reads and login, and 1 left free, out of
   Dhan's 20. This supersedes the 18 accepted earlier. Correct?
2. **Hedge-first wait:** how long to wait for a buy's fill before reading it back from Dhan? It is
   a new required setting in milliseconds, with no default.
3. **Stage 2's prices:** send the sells at once at the entry quote's limits (recommended), or
   re-quote them first, which is up to 1.2 s slower?
4. **The exit depth pad:** walk exits on the entry's `depth_pad_percent`? This is our reading of
   "every check the same".
5. **The retry floor:** the entry gate at Dhan's quote now decides a retry (fail-safe decision 1).
   Remove the `retry_percent` share and its validation chain, or keep it as a second floor?

## 9. Build order proposed

1. **Safety first, small:**
   - broker updates bypass the pre-trade stage (row 44);
   - a late fill after an abort is closed at once (row 15);
   - index drains become limit orders;
   - a dead unwind alerts after 5 attempts (row 21).
2. **Hedge-first entries (§2) with the partial-entry fail-safe (row 37).** They interlock: stage 2
   is where the fail-safe acts.
3. **Exits to the entry's standard (§3), partial-exit completion (§4) and the unified quote poll
   with the 70% pre-quote (§5).**
4. **Margin Sense's batches and share, the selector's minimum** (margin plan §6), **the exact
   margin alongside the quote (F), and recording the estimate's gap (G a).**
5. **Housekeeping:** rows 14, 17, 18 and 10.
The 20-level depth websocket for open boxes' legs is part of step 3. Build it after the unified
quote poll, so each open box then has three reads: the main feed, its 20-level feed, and Dhan's
quote. It subscribes a box's four legs when the box opens and drops them when it closes. Its first
live run must check whether it counts against the market feed's five connections (row 55).
