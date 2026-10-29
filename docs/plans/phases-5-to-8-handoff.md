# Handoff: what is built, what is open, and the traps

**The source of truth for what is built.** Restructured on 2026-09-29: what is **decided** now
lives in [decisions.md](decisions.md), locked; this file keeps the build log of the step in progress (closed steps are in `docs/completed/build-log/`),
what is open (§10), the traps (§11) and how work is reported (§7–§9, §12). Everything before is in
[the archived handoff](../completed/history/handoff-to-2026-09-29.md), word for word, with its
section numbers unchanged.

**Split by group on 2026-10-08 (ALG-6):** this file is the build log of **the engine and of box
arbitrage up to that date**, and the engine's from then on. The Dhan library's entries are in
[docs/dhan/build-log.md](../dhan/build-log.md), an algorithm's in `docs/algos/<algo>/build-log.md`
(box arbitrage's new entries too). The section numbers here are cited by commit bodies and the
archive, so they stay; §10 and §11 below still cover the whole project.

**Read at the start of every session,** after `README.md`, `CLAUDE.md` and
[decisions.md](decisions.md): §6 (the step in progress, if any), §10 and §11; the build log of a
closed step only when your task touches it (§6's table).

## Where the old sections went

| looking for | now in |
| --- | --- |
| §0, §0b, §1: the working agreement and what to read | `README.md` governs; the old text is in the archive |
| §2–§4: the starting point, the constraint, the phases | the archive; the gates are the plan's §18 |
| §5: decisions that override the plan text | [decisions.md](decisions.md), with the reasoning in the archive |
| §5a: why a zero-residual paper abort releases margin | the archive, §5a (decision MRG-7) |
| §5d: the run state, drains and the switches | the archive, §5d (decisions RUN-1 to RUN-6); read it before touching run state |
| §5e: what Dhan's own types have cost | the archive, §5e |
| §6: margin, and §6a–§6ad, the dated log to 2026-09-29 | the archive, same numbers |
| closed §10 entries | the archive's §10 |
| any decision in any of them | [decisions.md](decisions.md), with its source |

## 6. The build log

Each change that lands gets a dated section here, newest last (README, "Updating the docs"). **When
a build step closes, its sections move to `docs/completed/build-log/`,** word for word with their
numbers unchanged, so this file stays short. A reference like "handoff §6ap" resolves through this
table:

| sections | what | where |
| --- | --- | --- |
| §6a–§6ad | everything to 2026-09-29 | [the archived handoff](../completed/history/handoff-to-2026-09-29.md) |
| §6ae–§6an | step 1 and the decisions of 2026-09-29 | [build-log/step-1-2026-09-29.md](../completed/build-log/step-1-2026-09-29.md) |
| §6ao–§6az | step 2 | [build-log/step-2-2026-09-30.md](../completed/build-log/step-2-2026-09-30.md) |
| §6ba–§6be | step 3 and the Telegram notices | [build-log/step-3-2026-09-30.md](../completed/build-log/step-3-2026-09-30.md) |
| §6bf–§6bv | steps 4a, 4, 5, 6, 7 and 8, and Margin Sense back to 8 | [build-log/steps-4a-to-8-2026-10-01.md](../completed/build-log/steps-4a-to-8-2026-10-01.md) |
| §6bw–§6cd | step 4b and the operator's console revisions | [build-log/step-4b-2026-10-01.md](../completed/build-log/step-4b-2026-10-01.md) |

Later sections follow, from §6ce (2026-10-01).

## 6ce. The 20-level websocket switch and an engine flow that follows the applied profile (FEED-18), 2026-10-01

**The operator:** with the 20-level stage off on `algo_engine`, Stage 2 said waiting while the
diagram routed every trade through it. Let stage 1 and Dhan's quote alone decide entries and exits
when the 20-level websocket is off, keep the qualifying table's rule, and make the flow show what
the backend runs. Started by a build agent that hit its limit; finished, tested and committed here.

- **`watcher.twenty_level_feed`** (loaded on). Off: the depth pool's ceiling and demand are zero, so
  it opens nothing and closes what it holds (`dhan/depth_ws.rs`, one watch channel the apply flips);
  `promote()` returns nothing and clears the watchlist; open boxes ride the shared quote poll and
  `monitor_quoted` marks and exits them on Dhan's quote only (`quote_only`), a forced exit falling
  back to the 5-level book. Validation refuses confirmation, decides or the 20-level exit walk with it
  off, so `quote_before_orders` stays on. The Stage 2 panel's first toggle is the switch.
- **Turning confirmation off alone** (what `algo_engine` runs at r11) already bypasses stage 2:
  stage 1's proposals go straight to the pre-trade quote and exact margin. Only the sockets keep
  running, and an open box is still marked on four live 20-level books when it has them.
- **The flow's routes come from the applied profile** (`state/runtime/routes.rs`): every edge carries
  `enabled`; stage 2 and the depth node can be `bypassed`; `Watcher → Quote + margin` carries the
  entries when stage 2 does not; the stopped, draining and kill-switch states disable what they stop.
  A disabled route is dotted and never pulses; a mode change drops a pulse left from the old path.
  Two lines were re-routed so nothing crosses or overlaps (stage 1 to the quote, the quote's
  refusals back, and the broker updates' label).
- **Checked:** 9 route guards (the websocket-off guard watched failing with the gate undone), the
  monitor's quote-only marks and the switch's validation; in the sandbox engine with the operator's
  r11 profile and the switch off, the flow drawn at full resolution, with every route and as
  published. 1,323 Rust tests, 313 console tests, e2e 33 of 33.

## 6cf. A day's budget, and the account margin in paper (MRG-11), 2026-10-01

**The operator:** realised profit and loss should move only that day's budget; the next day starts
from the set budget unless Trade Controls changes it. The account margin could not be chosen; with
it, the day's results simply add on, with no cap, and the next day the account decides again.

- **Found on `algo_engine`:** r11's `budget_since_ms` was 2026-09-28 09:07, so every paper result
  since then was counted (`realised_before_today` read the earlier journals).
- The watcher now counts `realised_log` from the later of the budget's baseline and IST midnight
  (`clock::ist_day_began_ms`); the earlier-day read (`launch::realised_before_today`,
  `totals::realised_before`, `realised_since`, `Ledgers`) is removed with its notice topic.
- **Account margin** (`budget::account_figure`): live takes Dhan's `/fundlimit` plus what the engine
  held at reconciliation, as before; paper takes the broker's available figure plus today's paper
  net. In paper an entered budget is still never capped by the broker. The console offers the
  account margin in both modes and greys the two realised switches while it decides.
- Tests: today only and since the baseline; a baseline from an earlier day starts fresh; the account
  margin in paper with today's result; both guards watched failing with their change undone.

## 6cg. The 20-level depth feed retired; every exit on Dhan's quote; Stage 1 is the Watcher again (FEED-19), 2026-10-01

**The operator:** "leave the lvl 20 ws and drop its code"; the main feed stays as it is. Stage 1 is
the watcher, so it carries that name again. A manual exit is decided on the quote poll too.

- **Removed** (about 5,000 lines with their tests): `dhan/depth_{ws,packets,slots,waiting,probe,
  findings}.rs`, `server/engine/depth_feed.rs`, `watcher/{deep_stage,promotion,watchlist}.rs`,
  `margin/{twenty,agreement}.rs`, `market_data/{deep,state/deep,state/touches}.rs`,
  `server/state/{depth,depth_cells,trust}.rs`, `metrics/rates.rs`, `--depth-probe`, the profile's
  `twenty_level_*`, `quote_before_depth`, `quote_before_orders` and `near_linger_ms` (serde skips
  them, so the r11 revision on `algo_engine` loads and applies; a guard checks it). `nearness` moved
  to `watcher/near.rs`, the margin gap to `state/gaps.rs`; the price ladder is `Ladder`, Dhan's five.
- **Kept:** the main feed, the watcher's touch and depth arms (the 5-level depth arm and its pad),
  `near_percent` (the qualifying table's near rows), the exit depth cover within Dhan's five.
- **Exits:** `monitor_quoted` always takes the quote poll (`Prequote` is no longer optional); a box
  with no quote since `prequote_percent` of its hold is unpriced and waits, except a drain, the
  close-by or the expiry guard, which fall back to the 5-level book. **A manual exit waits for the
  quote**, in the monitor and at the pre-trade stage (an unread quote refuses it until the next poll).
- **Sockets:** the budget counts the main feed and the order-update socket; with two sockets Dhan's
  five cannot be reached, so the admission wait and the depth socket's giving way are gone.
- **The flow** draws twelve nodes: the Watcher sends entries and exits straight to Quote + margin.
  Live evaluation loses the Stage 2, 20-level real time and 20-level-vs-quote cards; Engine Master
  Control loses the 20-level depth panel; Trade Controls loses the Stage 2 panel and the quote and
  20-level exit switches.
- **Found:** `tests/box_arbitrage/watcher/monitor_prequote.rs` had been unmounted since `13c830c`, so
  its six guards never ran; it is mounted now and passes.
- Checked: 1,197 Rust tests, clippy clean, 272 console tests, e2e 33 of 33, the flow drawn in the
  sandbox engine with the operator's r11 profile; the manual-exit guards watched failing.

## 6ch. The helper account (ACC-1), and the engine flow drawn as the backend runs, 2026-10-01

**The operator:** a second Dhan account to fetch quotes faster; no trade from it; both log in
automatically one after the other in the 08:00-08:30 window; the API calls go from the accounts
in turn, except order placing and closing, from the main account only; a dedicated helper card on
Master Control's pipeline; on the engine flow, Order updates below Dhan orders beside the
Executioner. Asked whether the flow shows the real data path.

- **Accounts** (`dhan_oauth::Account`): `Config::of`, `totp::current_code_of`,
  `browser::drive(.., account)` and `session::path_of` read `DHAN_*` or `HELPER_DHAN_*`; the
  helper's token lives in `data/sessions/helper_dhan_oauth.json`.
- **Login** (`dhan_oauth/helper.rs`, a background task): reuses a valid session from disk;
  otherwise in the window it waits for the trading account's login of the day (at most until ten
  minutes before the window closes), then up to five attempts 20 s apart. `LOGIN_TURN`, a mutex
  both logins take, keeps them from overlapping on the shared callback route. Sidecar only.
  `POST /api/dhan/helper/login` (the Login panel's button) logs it in at any hour; live trading
  does not block it, because the trading token is untouched.
- **Turns** (`dhan/accounts.rs`): `next_turn(Lane::Quote | Lane::MarginEstimate)` alternates the
  accounts while the helper holds a token and is not refused, and names the bucket to wait on
  (`Quote`/`HelperQuote`, `NonTrading`/`HelperNonTrading`, each Dhan's window for one account). A
  429 pauses only that account's bucket. A helper quote Dhan refuses (no Data API, for example)
  stops the helper for the day with one alert. The poll runs every 1.2 s per account in use;
  Margin Sense's batch is 8 per account. Orders, exact margins, fund reads, order reads, the charge
  check and the morning spot poll stay on the trading account.
- **The engine flow, checked against the code:** the watcher, the selector and Margin Sense all
  read the feed's snapshot, and the watcher takes the selector's windows itself. Added Main feed to
  Margin Sense (touch prices) and Selector to Watcher (strike windows). Order updates sits below
  Dhan orders and feeds the Executioner; outcomes move to a fifth row.
- **The Live pipeline** draws a helper account card above the token cache, reached from
  Authenticate, with its state in words; the Login panel carries its button and state.
- Checked: 1,202 Rust tests, clippy clean, 274 console tests, e2e 33 of 33, both diagrams drawn in
  the sandbox. Not checked: a real helper login and quote, which need the helper's keys.

## 6ci. Special holidays and special trading days from Master Control (CLK-9), 2026-10-01

**The operator:** the Limits row is wider than it needs; half of it for Limits, and the other half
for a panel adding special holidays (a date and Add) and one adding special market-open days with
their own open and close times.

- `market::calendar`: `Holidays` holds the file's holidays and the console's `Special` holidays and
  sessions; `install`/`current` publish it to every clock reader; `is_trading_day` opens a session
  day, a weekend included. `Special::add_holiday` refuses a weekend and a session day;
  `add_session` refuses a holiday day, an open before 09:00, a close after 23:40 and less than 15
  minutes. Saved to `data/market/calendar.json` (written beside and renamed into place).
- `market::session::Day`: each clock function reads that day's open and close. The feed opens a
  minute before the open; entries close, the feed window and the reset keep their distance from
  the close; `session_minute` (the watcher's `SessionClock` and the executioner's close-by check)
  reads the minute shifted by that day's close against 15:30, so the profile's 15:10 and 15:20 stop
  entries 20 and close boxes 10 minutes before any session's close.
- `EngineState::change_calendar` validates, saves, installs, republishes the authority and wakes
  the schedule. Routes: `POST /api/calendar/holidays`, `POST /api/calendar/sessions`,
  `DELETE /api/calendar/{day}`; a past day is refused.
- Console: Limits is half the row (span 6), Special holidays and Special trading days a quarter
  each, with native date and time pickers, a list with remove, and the engine's refusal in words.
- Checked: guards for a Saturday session and a weekday holiday, the refusals, the shifted close
  (18:55 on an 18:15-19:15 session reads 15:10), the panels' add, remove and refusal; the routes in
  the sandbox; the row at 1600 and 375 px. 1,205 Rust tests, 277 console tests, e2e 33 of 33.

## 6cj. The two accounts share each category by the pacer's choice, and only a denial withdraws the helper (ACC-1), 2026-10-01

**The operator:** the helper's six variables are set; make sure the code that shares the REST limits
per category between the two accounts is solid, since it doubles the polling capacity.

- **What was weak:** `next_turn` alternated the accounts blindly, then waited on the bucket it had
  picked. With one account paused by a 429 (5 s), every other call waited on the paused one while
  the other sat free: a pre-trade quote gave up after 2 s and its entry was held, and a Margin Sense
  batch stalled on half its keys. And any non-429 answer on a helper quote (a 5xx, a size breach,
  an unreadable body) withdrew the helper for the day.
- **The pacer chooses** (`pacing::Choice`, `Pacer::permit_any`, `permit_any_within`): a ticket
  names one bucket or two, and the scheduler grants it from whichever is free now, the one granted
  less recently first, and answers with that bucket. A Background ticket drops any bucket that
  reserves no background share. `accounts::take_turn(pacer, lane, priority, within)` offers the
  lane's bucket on each account holding a session and returns the credentials of the account whose
  window the grant spent, so a call is always metered on its own account. `next_turn`, the turn
  counters and `account_for` are gone.
- **Denial** (`rate_limit::denies_account`): HTTP 401 or 403, or DH-901, DH-902 or DH-903 in the
  reply, as `Refusal::Denied` and `Unread::Denied`; the margin calculator's refusal now carries
  160 characters of Dhan's reply so the code can be read. The pre-trade quote, the selector's spot
  call and Margin Sense each withdraw the helper on a denial (`accounts::denied`); any other
  failure fails that call alone.
- Checked: guards that a paused account is routed around at once, that six quotes alternate and
  take 2.4 s with neither account inside its own 1.2 s, that Margin Sense reaches 8 a second per
  account and 16 together, that a paused helper leaves it at 8 on the trading account, and that
  only a denial withdraws; the first three and the denial guards fail with the second bucket
  ignored or the codes unread. 1,212 Rust tests, clippy clean. Not checked against Dhan.

## 6ck. Cover-led rounds for entries, exits and unwinds (ENT-11, ENT-15, EXT-8), 2026-10-02

**The operator:** hedging is not "buys first, then sells": any two legs may go at once, never two
of one strike, and a sell never before the leg that covers it; when a leg fails, try the other
legs. Read with the playbook the operator prepared ([cover-led plan](../algos/box_arbitrage/completed/execution/cover-led-legging-and-requote-plan.md)).

- **`execution/rounds.rs`** (pure): `LegView` per leg (the phase's side, units held, units still
  needed, working, sendable, just failed, units the book offers within the limit);
  `covered(legs, at, phase)`, the cover rule per option type (calls `0`/`1`, puts `2`/`3`); and
  `round(legs, phase)`: at most one leg per strike (K1 `{0, 3}`, K2 `{1, 2}`), a strike with a
  working leg taking none; a strike takes a leg that has not just failed first, then a sell, then
  the harder leg; the picked legs go harder first. `within_limit(depth, side, limit)`.
- **`driver/advance.rs`** replaces `driver/hedge.rs`: a `Plan` (attempt, legs with limits and
  quantities, quotes, units already taken from those quotes) is turned into views from the book,
  and `work()` places a round: paper loops rounds until none is left, live places one and the
  next comes from the broker update that ends it. A leg is sendable once per attempt (its
  correlation), so no order is ever sent twice. `stage_two`, `held_back`, `dispatch_order` and
  the `buy_first`/`leg_gap` plumbing are gone; entry intents still journal `buy_first: true` and a
  0 ms gap for replay (ENT-10).
- **Exits and unwinds** run the same rounds on the attempt's own legs; a closing attempt never
  re-sends a leg, and what it leaves goes to the unwind as before (EXT-0, EXT-4).
- Checked: the module's ten guards, the live and paper entry, exit and unwind tests rewritten to
  the rule (a failed buy-back now sells the other type's long; an unwind of a vertical is one
  buy-back then one sale). Mutations: the cover rule made always true fails 27 tests; the strike
  rule removed fails 8.

## 6cl. Retries at the cycle's quote, and the re-quote (ENT-12, ENT-13), 2026-10-02

**The operator:** keep the prices of the quote taken before entry until the box completes;
retry each leg up to `retry_attempts` at them; then quote again and try again only while the
gate holds; with the gate gone, the playbook's stuck-state rule.

- **`executioner/cycle.rs`**: a `Cycle` per entry holds the limits and depths it trades at (the
  pre-trade quote's at first), each leg's retries and fills when it began, its re-quote count and
  whether it is finishing. `settle` is a loop: a progress round (legs never sent), then, with
  nothing working, `next_step`: a **retry round** at the cycle's prices for legs whose budget in
  the cycle is left (`retry_attempts`, plus one in a re-quote cycle for its own try), a
  **re-quote** (`awaiting`, which the watcher turns into a request) while `requote_attempts`
  allows, or finish (rewind with `RetriesSpent` or `RequotesSpent`). No retry waits for the
  watcher, and none is priced on the feed.
- **The watcher** asks for a re-quote with no prices (`RetryBasis::Asked`), carrying
  `retry_percent` and `rewind_percent` as the floor. **`margin/retry.rs` decides at the quote**:
  the finishing net clears the gate and `retry_percent` → `GateHolds`; else finishing at least
  `rewind_percent` of the expected net and at least what unwinding at the quote leaves →
  `Finishing`; else `FailSafe` (loss past the expected net) or `Disappeared`; a leg the quote
  cannot price → `Unpriced`. A finishing cycle's box is established below the gate (EVAL-10's
  exemption); `finish_entry` takes `finishing`.
- **`execution.requote_attempts`** (0 to 10, unset = 0) on Trade Controls as "re-quotes"; the
  retry share and attempts hints rewritten. Counters `requotes` and `requotes_finishing` on the
  execution page. `UnconfirmedBox` carries `tick_units` and `opened_at_ms`.
- Checked: 1,223 Rust tests and 277 console tests; clippy clean. Mutations: the cycle's price
  offset fails 5 tests, the re-quote cap 11, the per-leg budget 6, the finishing exemption 1,
  the gate at the re-quote 4, the finishing floor 1. The fail-safe and the shares still read the
  feed until §6cm.

## 6cm. The in-flight checks on Dhan's quote (ENT-14), 2026-10-02

**The operator:** from placing to exiting, decisions come from the quote, not the feed.

- **The ride list** (`scheduler/positions.rs` `ride`) now carries every entering box's four legs
  beside the open boxes', so the pre-trade stage's quote poll keeps their quotes in
  `QuotedLegs`.
- **`Unconfirmed::assess`** takes `QuotedLegs` instead of the feed snapshot: a box's legs count
  only with a quote taken at or after the entry began (`opened_at_ms`); with any leg missing,
  nothing is decided that pass. The fail-safe and the poll and rewind shares read the quote's
  touch. **The fail-safe yields** while finishing the box at the quote (`margin::retry::
  finishing_at`) still clears the entry gate and `retry_percent`: completing a box locks its edge
  whatever its filled legs are worth alone. `PricedOn::Feed` is gone; no rewind is priced on the
  feed.
- Tests moved to quoted legs (`watcher::support::quoted_legs`); the fail-safe fixtures now move a
  leg still needed as well, since a fall in a filled leg alone no longer rewinds a finishable box.
  New guards: an entering box rides the poll; a quote older than the entry decides nothing; the
  fail-safe yields to a finishable box. Each fails with its line removed.
- Checked: 1,225 Rust tests, clippy clean.

## 6cn. The underlying guard for boxes mid-way (EVAL-13), 2026-10-02

**The operator:** entries stay allowed on expiry day and the playbook's other no-entry days, but
no new entry on an underlying while a box on it is mid-way; a complete, locked box does not block
(its answer, 2026-10-02).

- `BoxState::mid_way`: `Establishing`, `Closing`, `Unwinding`, `NeedsIntervention`. The
  executioner refuses an entry whose symbol has a box mid-way or pending
  (`entries_refused_unsettled`, on the execution page and in the flow's entry count) and publishes
  the set as `Exposure::unsettled`.
- The watcher's `multiple_per_underlying` mode skips such an underlying's whole window before
  anything is priced, counting `underlying_held`, for an unsettled box or an entry still in the
  line; one box per underlying already holds any exposed underlying. EVAL-12's test now checks an
  open box holds back only its pair.
- Checked: three executioner guards (refused while legging in, admitted beside a locked box,
  another underlying goes) and one watcher guard, each failing with its line mutated; 1,229 Rust
  tests, 277 console tests, clippy clean.

## 6co. The executioner bug hunt: accounts, order limits, the new loops (ORD-8), 2026-10-02

**The operator:** hunt for bugs in the executioner stage, and for any way these actions could hit
Dhan's order limits; every order goes through the main account, never the helper.

- **Accounts:** orders, cancels and order reads (`dhan/orders/venue.rs`) build their desk from
  `cached_credentials()`, which reads only the trading session (`data/sessions/dhan_oauth.json`,
  `DHAN_*`); the exact margin, fund reads, trade history and the order-update socket also use it.
  The helper's token is reachable only through `accounts::take_turn`, whose lanes are the quote and
  Margin Sense's estimate. No order path can reach it.
- **Order limits:** every placement passes the session's `OrderMeter` (10 a second, 250 a minute,
  1,000 an hour, 7,000 a day, sliding windows) and the pacer's order bucket, which also meters
  cancels and reads; no order is modified. **Found:** with retries now immediate, a placement Dhan
  refuses with `DH-904` was sent again inside the same second, spending the leg's retries for
  nothing. **Fixed (ORD-8):** `OrderMeter::throttled` holds the next placement until that second
  has passed; the live test fails without it.
- **The loops are finite:** a retry round re-sends only legs with budget left in the cycle, and a
  leg's `retries` counts each re-send; a progress round sends only legs never sent; re-quotes stop
  at `requote_attempts`. A late fill while a box awaits its re-quote may let a cover go at the
  cycle's price, which can only complete the box at or better than the entry's edge.
- **Open (§0a row 106):** a failing unwind is re-sent as each attempt ends, paced only by the
  quote calls; stuck for minutes it could fill the order windows and slow every other box's
  orders. Left to the operator (EXT-4, EXT-5).
- Checked: 1,230 Rust tests, 277 console tests, e2e 33 of 33, clippy clean.

## 6cp. A re-quote after every cycle, bounded by the order windows (ENT-13, ORD-9), 2026-10-02

**The operator:** "after every 2 retries with the combination the next should use a price polled
from quote and then try again such that the price remains fixed": the re-quote is the flow, after
every cycle, not a count that defaults to none.

- `execution.requote_attempts`, its validation and the "re-quotes" control are removed; the retry
  attempts hint describes the cycle. `next_step` asks for a re-quote whenever a cycle's retries are
  spent, so a box goes entry quote → try and retries → fresh quote → try and retries → ... while it
  clears the gate (or the finishing floor). `RetriesSpent` and `RequotesSpent` are gone.
- **ORD-9, the order windows:** `OrderMeter::room` is the least of what the minute, hour and day
  windows still hold. `Executioner::window_allows(needed, mode)` passes in paper, and in live only
  while that room covers `needed` plus four orders for every live box holding exposure. A new
  cycle needs its legs short times `1 + retry_attempts`; a retry round its legs; a fresh entry
  eight (`entries_refused_order_window`). A cycle that would not fit rewinds the box
  (`RewindReason::OrderWindow`), so no stuck entry can starve the exits.
- Tests: a thin entry now waits for its next quote, so the tests that built a residual from one
  send the rewind the watcher would send after a fresh quote (`rewound_at_the_quote`). New guards:
  the box asks for a fresh quote after every cycle and completes at the second; an entry waits when
  the windows cannot fit it; a new cycle rewinds when they would not keep the closing orders. Each
  fails with its line mutated. 1,229 Rust tests, 277 console tests, e2e 33 of 33, clippy clean.

## 6cq. Fund reads from a settled book, and a failed read tried again (MRG-12), 2026-10-02

**The operator** asked whether the account margin behaves right in live trading. The check found two
faults in the fund read (MRG-6):

- **A failed read was never tried again.** `funds::run` marked the box count as read before Dhan
  answered, so a 429, a timeout or a network error left the figure as it was until another box
  finished. With the account margin chosen and the launch read failed, nothing was admitted, so no
  box could finish, and entries stayed stopped until the watcher was launched again; paper on the
  account margin too. A failed read is now tried again every 5 s (`RETRY_AFTER`, the pacer's pause
  after a 429) until one lands.
- **A read could land while another live box was mid-way.** A box holds its whole margin in the book
  from its first order (`margin_at_dispatch`), while Dhan's figure carries only the legs filled so
  far, so the rebase was off by the difference, either way, until the next box finished; too high,
  and the engine could admit a box the account cannot fund. The read now waits until no live box is
  mid-way (`Exposure.live_mid_way`), and a read Dhan answered while `resolved`, `live_held`,
  `live_mid_way` or `matched_updates` moved is taken again. A live box stuck mid-way holds the
  figure where it was.
- **Corrected:** I had proposed refusing a live entry when Dhan's margin reply shows
  `insufficientBalance`. `/margincalculator/multi` returns no balance fields (Dhan's docs list them
  for the single-order call only), so it is not built; §0a row 107 asks about a `/fundlimit` read
  beside each live entry instead.
- **The operator confirmed** that Dhan's balance carries a box's result as soon as its trade is over.
- `run` takes a `ReadFunds` reader, so the tests drive it on a scripted Dhan in paused time: a failed
  read tried again at 5 s until one lands, and not after; no read while a live box is mid-way, at
  launch or after a box finishes; a read answered while a box opened is taken again. Each fails with
  its guard undone. 1,232 Rust tests, 277 console tests, clippy clean.

## 6cr. The account margin in paper adds the whole day's result (MRG-11), 2026-10-02

Found in the same check: in paper the account margin added only the paper results since the entered
budget's baseline (`budget_since_ms`), which a profile apply resets whenever the entered budget or
the source changes. Editing the entered budget, which the account margin ignores, or switching to
the account margin at midday dropped the morning's results from the figure, where MRG-11 adds the
whole day's.

- The watcher passes `account_figure` the day's ledger from IST midnight; the entered budget keeps
  its own count from the later of the baseline and midnight. The source's hint on Trade Controls
  says so, and says when the figure is read (§6cq).
- Test: with the entered budget changed after a ₹5,000 result, the account margin still reads
  ₹3,03,000, the broker's ₹3,00,000 plus the day's ₹3,000; with the fix undone it reads ₹2,98,000.
  1,232 Rust tests, 277 console tests, clippy clean.

## 6cs. The box-versus-broker switch removed; the delta decided live only (UPD-7), 2026-10-02

**The operator:** "remove the delta but remember this is a live only feature, because that is where
the actual delta is going to be, not in the box." Dhan updates the balance as soon as a trade is
over, so the delta is the balance's change across a box against the box's own result.

- `execution.box_versus_broker_delta` was saved with every profile and switched on Trade Controls,
  but no code read it; Trade Telemetry said "not built" for live. The cover-led plan (§2's table)
  listed it as built reconciliation, which was wrong, and is corrected.
- Removed: the profile field (a saved profile still loads, since serde ignores the unknown key), the
  switch, the "Box versus broker" group on the Profit and loss panel and the row in a box's detail,
  with the console types, the starter profile and the fixtures. UPD-7 records the delta for when it
  is built.
- The telemetry tests that asserted the "not built" lines now assert that no box-versus-broker text
  is shown at all; both fail with the old lines put back. The removed-settings profile test now also
  loads a profile saved with the key. 1,232 Rust tests, 277 console tests, 6 sidecar tests, e2e 33
  of 33, clippy clean.

## 6ct. The fund read as a background check: every minute and after every box (MRG-13), 2026-10-02

**The operator**, answering row 107: "make the margin check a background task and happen
periodically like after every 1 minute, after 1 2 trades, etc. like that. decide on your own". No
read joins the entry path; the fund reader, already a background task, now reads `/fundlimit`:

- **every minute** while the book stands still (`REFRESH_EVERY`), so a change from outside the
  engine (a manual trade, a transfer, charges) reaches the headroom within a minute;
- **after every live box opens and every box finishes**, once it settles: a read is due whenever
  the book's standing (`resolved`, `live_held`, `matched_updates`) differs from the last read's, so
  every trade is checked against Dhan's figure rather than every second one, and for an opened box
  Dhan's actual block replaces the exact margin the book reserved for it at once;
- always from a settled book, and tried again every 5 s after a failure (MRG-12).

One Non-trading call a minute plus one a box event, at background priority, beside Margin Sense's 8
a second. Tests: the account read again after a minute with nothing moving; a box that opened read
once it settles. Both fail against §6cq's loop. A first attempt at undoing the minute made the loop
wake at once forever, which hung the paused-time test instead of failing it: the loop only ever
sleeps until a future instant. 1,234 Rust tests, 277 console tests, 6 sidecar tests, e2e 33 of 33,
clippy clean.

## 6cu. `algo_engine_2` prepared, with a path contract of its own, 2026-10-05

**The operator** asked for a fresh VPS prepared for the first deployment, and for the scripts to
use `rahul` on `algo_engine_2` only.

- **The box** (`ssh algo_engine_2`): Ubuntu 24.04 on Azure Central India, 4 cores, 15 GiB, 29 GiB
  disk, user `rahul` with passwordless sudo. Updated and rebooted onto kernel 7.0.0-1017; Docker
  29.8.2 and Compose 5.6.0 from Docker's repository; `rsync`, `jq`, `htop` and `chrony`; timezone
  Asia/Kolkata as on `algo_engine`; `rahul` in the `docker` group. Security is left to the operator
  once it is tested. It is not in AWS Mumbai (containers manual); Dhan answered in 33 to 43 ms.
- **The scripts:** `paths.json` hard-codes `/home/ubuntu`. Creating an `ubuntu` user on the box was
  declined, so `lib/hosts.sh` gains a `paths` attribute, `stack_paths_file` returns the selected
  host's contract, and `paths.centrum2.json` is `paths.json` with `/home/rahul`. `--centrum` is
  unchanged. Verified: both validate, `provision.sh --engine --centrum2` made the tree and staged
  `.env.example`, and `status.sh` reads the box (nothing deployed, no `.env`).
- **Open for the operator:** place `.env` and `origin.pem` / `origin.key` under
  `/home/rahul/blackbox_trage/algo_engine/`; open Azure's network rules for the edge's ports;
  export a fresh `--centrum2` bundle (the old one carries the `/home/ubuntu` contract and
  `deploy.sh` refuses it). The ship ledger is not per host.

## 6cv. A login from the console no longer leaves the engine "not ready" all day, 2026-10-05

**The operator:** on `algo_engine_2` the engine flow read "frozen" and greyed out. The feed was
streaming (2.3 million frames) and the console's stream arrived through Caddy at 24 frames in 6 s,
but every frame said `ready: false` for one reason, "waiting for the next automatic Dhan login
window", and the console shows any engine that is not ready as frozen.

- **Cause:** the engine started outside the 08:00 to 08:30 window, so `scheduled_login` published
  the wait (18 h 17 m) and waited. A login from the console wakes the engine loop, which drops the
  running cycle mid-wait and starts a new one, so the line that cleared the wait never ran. The new
  cycle logged in and traded, and the stale wait kept readiness false until the day's reset.
- **Fix, for the class:** the wait is cleared by a guard when its wait ends however it ends
  (`dhan_oauth::waited`), and a login's in-progress flag the same way (`LoginInFlight`), since a
  kill switch, the day's reset or another console login can drop a cycle mid-login too.
- Tests: a wait dropped by a console login is not left on show; a login dropped midway leaves no
  login in progress. Both fail with the old set-then-clear.
- `algo_engine` was not ready for its own reasons on 2026-10-05: the kill switch engaged, no login
  that day and no feed.

## 6cw. The Limits panel shows the helper account's pools, 2026-10-05

**The operator:** the Limits panel did not reflect the two accounts' call pools. The table's quote
and non-trading rows read only the trading account's pacer buckets; the helper's appeared only in
the category table below. With a helper configured, those rows now name the trading account and a
row for the helper account's own window follows each (`helper_quotes_per_second`,
`helper_non_trading_per_second`), so the doubled pool is visible. With no helper the table is
unchanged.

- **Checked on `algo_engine_2` at 14:11 IST:** the helper was logged in (its first automated
  attempt had Dhan reject the TOTP, the second passed), and the pacer had granted quotes 248 on the
  trading account and 183 on the helper, Non-trading calls 4,235 and 4,185, with no 429 on either.
  `algo_engine` has no helper configured.
- Test: the helper rows follow the trading rows and read the helper's buckets; none appear without
  a helper. It fails with the rows undone. 1,237 Rust tests, 277 console tests, clippy clean.

## 6cx. A proposed profile for `algo_engine_2` after the live partial entries, 2026-10-05

**The operator** asked for the Trade Controls changed as the report
(`docs/algos/box_arbitrage/reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md`) suggests,
to review and apply. `box_profile_1` **r3 is saved on `algo_engine_2` and not applied**; r2 stays
active until the operator applies it. Only these change from r2:

| field | r2 | r3 | why |
| --- | --- | --- | --- |
| `entry_slippage_per_unit_paise` | 0 | 10 (₹0.10) | two ticks a unit across the box; the flat ₹75 was 0.02 a unit on a 3,175 lot |
| `exit_slippage_per_unit_paise` | 0 | 10 (₹0.10) | the same for the exit |
| `safety_buffer_per_unit_paise` | 0 | 5 (₹0.05) | one tick a unit |
| `entry_gate_per_unit_paise` | 0 | 25 (₹0.25) | a large lot must clear a quarter rupee a unit, not ₹700 spread over it |
| `retry_attempts` | 2 | 0 | same-price repeats filled 0 of 14 live; a miss goes straight to a fresh quote |

Replayed on the day's ten boxes from their journalled gross edge and charges: the two live losers
(RBLBANK 0.17 and NYKAA 0.10 a unit after allowances) are refused, and all eight paper boxes still
enter (ITC the closest, ₹764.86 against ₹700). Ten boxes is a small sample. Stock options cannot be
kept out of live by any profile field; that and a trade-proof rule would need code (report items
3 and 4).

The validator's message for `retry_attempts` still said 0 "rewinds a box the first time a leg
cannot fill", which stopped being true on 2026-10-02 (ENT-13); it now says 0 sends the leg straight
to a fresh quote.

## 6cy. The trade proof, stock options out of live, and the quote journalled (PRE-10, PRE-11, EVAL-14), 2026-10-05

**The operator** asked for the code changes from the report
(`docs/algos/box_arbitrage/reports/2026-10-05/live-partial-entries-on-quoted-levels-that-did-not-trade.md`, items 3 to
5) after two live partial entries lost ₹1,522.75 on levels Dhan's quote showed and the exchange
never filled.

- **Dhan's quote's trade facts are read** (`dhan/quotes.rs`): each contract's `last_price`,
  `last_trade_time` (`DD/MM/YYYY HH:MM:SS`, IST; Dhan's 1980 placeholder reads as never traded)
  and `volume` go into `Quotes.traded`, and each call keeps its own time (`Quotes.at_ms`).
- **The trade proof (PRE-10)**, `margin/proof.rs`, runs in the pre-trade stage after Dhan's quote
  re-prices an entry and before it goes on: every leg must have traded within
  `execution.trade_proof_seconds`, and every leg's limit must sit within
  `execution.trade_proof_ticks` of its last trade, either side. A box that fails is refused at the
  quote (counted as one), named with the leg and why, and held for the window so its quote is not
  asked for again at once; with only the tick half set it waits for a leg's book to move. Both
  halves are off while unset, so nothing changes until the operator sets them. Paper and live
  alike. It is the one exception to rule 6, now written into README and SAF-5.
- **Stock options out of live (EVAL-14):** `execution.stock_options_live`, off for any profile
  that never chose. In live the watcher skips every stock-option underlying before pricing
  (`stock_options_out_of_live` on the Watcher card) and the executioner refuses one that arrives
  anyway (`entries_refused_stock_option` on the Executioner book). Paper is unchanged.
- **The quote is journalled (PRE-11):** each leg's resting side of Dhan's quote (five levels,
  price and quantity), last price, last trade time and volume, and the quote's time, in the entry
  intent's `sources`, so PostgreSQL has them too. A journal written before reads unchanged, and a
  record with no quote evidence is written as before.
- **Trade Controls:** "Before an entry is sent" in Entries and orders holds the trade proof window
  (seconds), the trade proof distance (ticks), 0 leaving either off, and "stock options in live".
- **Deploying this changes the live profile at once:** `box_profile_1` on `algo_engine_2` has no
  `stock_options_live`, so stock options leave live the moment this build starts. Its r3 (saved,
  not applied, §6cx) carries no trade proof; the operator sets the window and distance, or asks
  for a revision with them.
- **Not done:** whether the trade proof would have refused RBLBANK and NYKAA is unknown, since the
  journal did not keep their last trades; PRE-11 is there so the next one can be judged. Retries
  and re-quotes still journal only their limits through Dhan's order updates, not their quotes.
- Tests: the trade time parsed, and the 1980 placeholder and malformed times rejected; the proof
  off when unset, a stale or never-traded leg refused and named, a limit four ticks either side
  of the last trade refused at three; the refusal held for the window; through the stage, an
  unproven entry refused and held, a proven one carrying every leg's quoted book; the journal
  round trip and an older record reading; the watcher keeping stock options out of live but not
  paper, and letting them in with the switch; the executioner refusing a live stock-option entry
  and accepting a paper one; the profile defaults and bounds; the console's 0-means-off. Each
  guard failed with its fix undone. 1,250 Rust tests, 278 console tests, 6 sidecar tests, e2e 33
  of 33, clippy clean. The batch tests passed 800 lines, so they are a folder now
  (`tests/box_arbitrage/margin/batch/`, the proof's stage tests in `proof.rs`).
- **A flaky test, not this change:** `the_loop_proposes_nothing_until_the_engine_switch_lets_it`
  runs a real 50 ms watcher loop and failed once in five full runs, passing alone every time.

## 6cz. Margin Sense measures index boxes only while stock options are out of live (EVAL-14), 2026-10-05

**The operator:** "when the stock option is off then the margin sense should only prepare the
boxes for index and not the entire option chain for all the stocks."

- The rotation now reads the executioner's mode and the profile's `stock_options_live`: while the
  engine is live and the switch is off, `rotation::for_live` drops every stock-option underlying's
  boxes from the key space before anything is due, so the Non-trading calls (8 a second on each
  account, §6bv) go to index boxes only, and a sweep is shorter.
- In paper, or with the switch on, it measures every box as before, because paper still evaluates
  stock options and an unmeasured box admits nothing (MRG-1). The table keeps measurements outside
  the band, so a stock-option box measured in paper is not lost when live narrows the band.
- The switch's hint on Trade Controls says so.
- Test: with two of four underlyings stock options, the live key space holds only the index
  boxes, and the full one otherwise; it fails with the filter undone. 1,251 Rust tests, clippy
  clean.

The operator also asked why Margin Sense shows 16 calls a second rather than 32: it shares both
accounts, 8 a second on each (box 2 at 14:5x: 4,491 and 4,478 calls, busiest second 8 on each,
no 429). 16 on each drew 21 429s on 2026-10-01 (§6bv); raising it waits on row 100.

## 6da. The algorithm collection decided and documented; the docs grouped per algorithm (ALG-1 to ALG-6), 2026-10-05

**Documentation only; no code changed.** The operator: the project "is going to be a collection of
various algos. all related to dhan"; Master Control's empty space beside the Latency panel gets "a
panel with switches to on and off various algos", and "these switches are the one that's going to
make the trade control and trade telemetry pages"; "dhan is going to be our custom made library";
the subscription list is "prepared per algo", the library keeping the downloading; the old
`fintech_kalinga_v2` "is going to get a major change and will be integrated in the current repo" as
IV blast; "group the docs per algo and keep dhan seperately"; "just document everything now and we
will start working later."

- **Recorded:** ALG-1 to ALG-6, decisions.md §0, with CON-1 marked to be replaced by ALG-4 when
  built. **Written:** the [collection plan](next/algorithm-collection-plan.md) (the three layers,
  the Dhan library's cut file by file, the panel and the pages, what is shared and how it is split,
  a proposed build order A to F); the [old project's reading](../algos/iv_blast/origin-fintech-kalinga-v2.md);
  the front pages of [the Dhan library](../dhan/README.md), [the algorithms](../algos/README.md),
  [box arbitrage](../algos/box_arbitrage/README.md) and [IV blast](../algos/iv_blast/README.md);
  [Dhan's Option Chain API](../dhan/reference/option-chain-api.md), read from Dhan's v2 docs (one
  unique request every 3 s). Open questions: §0a rows 108 to 118.
- **Measured for the library's cut,** on `da77943`: `src/dhan/` is 6,916 of 41,450 lines and reaches
  up in eight places (into `box_arbitrage` from `dhan_ws.rs`, `order_stream.rs`,
  `margin_calculator.rs`, `orders/request.rs` and `orders/venue.rs`; into `server::state` from six
  files; into `telegram`, `control`, `pipeline` and `metrics::limits`). `src/box_arbitrage/` is
  16,127 lines.
- **Moved with `git mv`** (17 paths): `docs/reference/dhan/`, `docs/manual/authentication.md` and
  `docs/completed/pacing/` to `docs/dhan/`; the five built topics (depth, execution, margin,
  pipeline, telemetry), the earlier TypeScript system's reference, five plans from `plans/next/` and
  the reports of 2026-09-25, 2026-09-28 and 2026-10-05 to `docs/algos/box_arbitrage/`. The living
  authorities, `manual/`, the build record and the two engine-wide release checks stay (row 118).
- **Links:** 95 relative links in 27 files rewritten by resolving each against the old layout, and
  every repository-root path in prose (`docs/completed/execution/…`) replaced, everywhere but
  `docs/completed/history/`, which is never rewritten; `docs/README.md` maps its old paths. Checked
  by resolving every relative link in every tracked document: outside the history, the broken
  links are the 31 the earlier TypeScript system's reference already had (links into that system's
  own repositories); the history's grew from 5 to 36.
- **Corrected:** §0a rows 96 to 106 sat at the foot of §12a's switch table, so they read as switch
  rows; they are back in §0a. Two built plans, the cover-led plan and the stage-one quote plan, were
  never in the docs index; box arbitrage's front page lists them.

## 6db. The operator's answers: the kill switch fixed, the authorities split (ALG-7 to ALG-11), 2026-10-08

**The operator answered rows 108 to 118** (the six answers are quoted in the
[collection plan](next/algorithm-collection-plan.md) §1):

1. **Switches (ALG-7):** off means deactivated, decided before the universe is prepared, locked
   while the market is open; they govern the two pages, not Master Control, whose login and
   instrument download stay the engine's; one switch per algorithm.
2. **Kill and live (ALG-8):** both stay on top; kill governs both logins and every call to Dhan,
   and "even after the kill switch is engaged i was noticing rest polls and api calls to the
   broker, which should't happen. investigate and then fix". **Built, `d5b8913`**, entry D1 in
   [docs/dhan/build-log.md](../dhan/build-log.md): the pacer's stand, its follower, the logins
   refused, the console's buttons; 1,266 Rust tests (15 new), 280 console (2 new), e2e 33/33,
   clippy clean, each guard failed with its fix undone.
3. **IV blast (ALG-9)** is a plan only. 4. **Each algorithm has its own rules and risk
   (ALG-10).** 5. **Machine learning (ALG-11)** is a separate topic, later. 6. **Split and
   categorize (ALG-6 amended).**

- **Docs, done:** `decisions.md` split by group (161 rows: 42 stay, 23 to the Dhan library, 96 to
  box arbitrage, none lost or altered, every id and section number kept; PACE-4, AUTH-1 and ALG-7
  to ALG-11 added); the plan's §0a split into a `questions.md` per group (47 rows: 11 stay, 7, 24
  and 3 moved, 4 answered; rows 119 to 121 new); a `build-log.md` per group from now on; the README's
  rules scoped (5 and 6 are box arbitrage's, the kill switch above all); the docs index maps every
  old location. **Corrected:** my earlier IV blast and collection-plan text let box arbitrage's
  cover rule stand over IV blast and tied machine learning to it; both are removed.
- **Open, new:** row 119 (may more than one algorithm be on), 120 (the lock window: 08:45 to 15:45
  IST until told), 121 (an algorithm holding a box cannot be switched off).
- **Not changed:** the order-update websocket stays connected under kill (no REST poll; a late fill
  is never inferred away).

## 6dc. The algorithm panel designed: a live switch per algorithm (ALG-12 to ALG-15), 2026-10-08

**Documentation only; no code.** The operator answered rows 119 to 121 ("yes only one algo per
switch ... i would like to have a dedicated switch for the paper and live as well per algo ...
you are required to see through it and decide how the layout and all is going to be"; "2. default,
3. default. i agree with your proposal"). **Recorded:** ALG-12 (one on switch and one live switch
per algorithm, paper and live together, an index algorithm to come), ALG-13 (locked 08:45 to 15:45
IST), ALG-14 (not off while it holds exposure), ALG-15 (the layout is the planning agent's design,
standing until overruled). Rows 119 to 121 left the plan's §0a; the next free row is 122.

- **Designed** (collection plan §4): an **Algorithms** panel, `span-3` after the Latency panel; a
  card per algorithm with an **on** switch and a **live orders** switch, the state, holds and P&L
  per mode and the page links; every refusal has its exact text; an algorithm is live only when
  kill is off, Live Trading is on and its own switch is on (five levels, kill first); navigation
  is one tab per algorithm that is on, with controls and telemetry inside it; per-algorithm
  `Authority`, settings, snapshot field and two routes.
- **Found in the code while designing:** Live Trading **persists** across restarts
  (`data/settings.json`), so the first start after step A would leave box arbitrage's new live
  switch off whatever the old value was; box arbitrage then trades on paper until the operator
  turns it on. Safe, stated in §4.3, to be said again when it is deployed.
- **Not decided for the operator:** whether "a dedicated switch for the paper and live" means one
  live switch (off is paper), as designed, or two independent switches, paper and live. One live
  switch matches the Live Trading switch and the venue-per-box rule (ORD-6); say so if two were
  meant.

## 6dd. The mode becomes a paper | live pair; step A planned (ALG-12 refined), 2026-10-08

**Documentation only; no code.** The operator: "dedicated switches per algo, and mutually exclusive
subswitches for live v/s paper", which settles §6dc's open point: **an on switch and a paper | live
pair per algorithm**, exactly one selected, not a second independent switch. The design is updated
(collection plan §4: the pair is a `role="radiogroup"`, `live` drawn dangerous, paper never refused,
the settings store `mode`, the route is `/mode`). **Step A is planned** in
[algorithm-panel-step-a-plan.md](../completed/algorithms/algorithm-panel-step-a-plan.md): eight commits in order, the
authority change alone and first, each guard to be watched failing. **New row 122:** Telegram's
`/live on <code>` arms only the Live Trading permit, so an algorithm goes live only from the
console until the operator decides otherwise.

## 6de. A non-trading day runs nothing but the login (CLK-10), 2026-10-08

**The operator:** "weekends are weekends nothing runs at the weekend, except login to the account ...
currently during weekends i also see websocket subscriptions which is not going to provide any data
... default weekends are Saturday and Sunday unless a special market open is set for that day from the
master control panel. and special holiday configured at the master control page should also govern the
weekend behaviour." Weekend tasks are a future plan.

- **Cause:** `feed_window_open()` in `market/session.rs` asked only whether it was before 15:43, never
  whether the day was a trading day. `state_at` and the schedule's edges did ask the calendar, so the
  console said "closed, weekend" while the cycle, logged in and past that test, downloaded the
  instrument master, polled spots and subscribed the feed.
- **Fixed:** `feed_window_open_with(now, holidays)` is false on a non-trading day (a special session
  makes a weekend a trading day, a special holiday makes a weekday a non-trading one). The cycle
  parks after the login with a reason that names the day, and **wakes on a calendar change**, so a
  special session set that morning starts the engine without a restart. The daily login, both
  accounts, is unchanged.
- **Verified:** 1,275 Rust tests (9 new: the window on weekends, holidays, special sessions and the
  cut; the park's wording; its wake on a calendar change and on its own), clippy clean; each guard
  failed with its fix undone (the window ignoring the calendar, no wake on a change, the wrong
  wording). No console change. **Not run on a real weekend:** today is a Thursday; the first Saturday
  after the deploy is the check: no subscription in the activity log, the pipeline reading "today is
  not a trading day".
- **Also decided:** the algorithm switches' lock window (ALG-13) is for trading days only; on a
  non-trading day they are free all day.
- **Then, at the operator's yes: the missed-login alert is a trading-day concept.** After a restart
  on a non-trading day past 08:30 with no session from that day, the login code reported "no login
  ran today, so the engine has no token" as a problem, though nothing that day needs a token.
  `login_window_missed(now, holidays)` is `login_window_passed` **and** a trading day; the scheduled
  login uses it, so on a weekend or a holiday it waits quietly for the next window ("no session for
  today; the next automatic login window is ... away"). 1,278 Rust tests (3 new), clippy clean;
  the guard failed with the calendar test removed. Readiness (`/ready`) reads not-ready while
  parked, as it does every evening: unchanged.

## 6df. The docs audited: the maths moved to box arbitrage, 2026-10-08

**Documentation only.** The operator asked whether the docs are properly arranged and categorized.
**Checked mechanically:** every document is linked from somewhere and named in an index; each group
(Dhan, box arbitrage, IV blast) has its README, decisions, questions and build log; every relative
link and heading anchor resolves outside the frozen history and the old TypeScript reference (which
links into repositories this one does not hold).

- **Moved:** the engine's plan §7, box arbitrage's whole mathematical contract (§7.1 to §7.4), to
  [docs/algos/box_arbitrage/maths.md](../algos/box_arbitrage/maths.md), verified identical but for
  the heading level and relative links. Numbers kept, a stub left at §7, so "plan §7.2" still reads.
  The plan is now the engine's (193 lines: its open questions, switch authority, the gates).
- **Added:** `docs/algos/iv_blast/build-log.md`, empty, so the three groups look alike.
- **Mixed on purpose, and why** (said to the operator): this handoff is one 1,700-line log for the
  engine, the Dhan library and box arbitrage up to 2026-10-08, because commit bodies and the archive
  cite its section numbers (new entries go to each group's own build log); the manual's three
  operating documents describe one running process, so box arbitrage's diagnostics and trade routes sit
  beside the engine's; `completed/build-log/` and `completed/handovers/` are the build record of the
  steps in decisions §20, which is the engine's; the websocket-budget plan sits under box arbitrage
  because its 20-level half is, and the Dhan README points at it.

## 6dg. Step A built: the algorithm panel, box arbitrage's on switch and paper | live pair (ALG-4, ALG-7, ALG-12 to ALG-15), 2026-10-22

**The operator:** "go ahead with step A". Built from the
[step A plan](../completed/algorithms/algorithm-panel-step-a-plan.md) in five commits rather than
eight, because a field with no reader fails clippy (rule 13); its §7 has the mapping.

- **`5c661ef`, the settings and the authority.** `data/settings.json` gains
  `algorithms.box_arbitrage { on, mode }`. A file from before loads on and on **paper, whatever
  Live Trading held**. `Authority::of(settings, algorithm, ..)`: `live_permitted` is Live Trading AND
  on AND mode live; **kill stays its own term**, so a kill drain still closes a live box on Dhan;
  `running` needs the algorithm on. With no algorithm on, the cycle logs in and **parks** (no
  master, no feed, no subscription) and wakes on the authority's next change. The start-up line,
  the activity log and the start notice name each algorithm's state; the Live Trading hint, its
  notices ("BOX ARBITRAGE IS LIVE", "box arbitrage is on paper", or "live trading on, but no
  algorithm's mode is live") and the flowchart's Dhan node read Live Trading as the permit.
- **`b73f800`, the routes.** `POST /api/algorithms/{key}/on` and `/mode`; 404, 400, 409 with the
  refusal's text, 423 in spectator (the existing guard), 200. Refusals per collection plan §4.2:
  kill moves nothing; on is locked 08:45 to the day's reset on a trading day
  (`session::algorithms_locked`); off is refused while a box is held; the mode needs the algorithm
  on; live needs a built path and no other live algorithm. Off returns the mode to paper.
  **A trap found and fixed:** a mutation run (the kill check removed) had a route test persist
  `data/settings.json`, the operator's file, and later tests loaded kill on. The file did not exist
  before this session and was removed; under `cfg(test)` the settings path is now a per-process
  temp file, pinned by a test.
- **`90dfd0a`, the panel.** The snapshot's `algorithms` (key, label, on, mode, effective, the state
  word, holds and P&L per mode, pages, `on_refusal`, `mode_refusal`) is built in `derive` on the
  background runtime. The Algorithms panel, `span-3`, sits beside Latency: a card per algorithm,
  the on switch on the switch row, the mode as a radiogroup of exactly one with live drawn as
  dangerous, each refusal disabling its control with the engine's text.
- **`5a7febc`, the navigation.** Engine master control, then a tab per algorithm that is on, its
  Trade controls and Trade telemetry beside it while open; the header names the algorithm, the
  page and its effective mode. A frame without `algorithms` keeps today's pages.
- **`a8b99f2`, found in review:** Telegram's `/status` now names box arbitrage's mode and whether
  it trades live.
- **Verified:** 1,305 Rust tests (27 new), 291 console tests (11 new), e2e 36/36 (3 new: the panel
  beside Latency at 1600 px; live then paper round-tripped through the route into the temporary
  home's settings, armed while Live Trading is off), sidecar 6, clippy and fmt clean; every guard
  was watched failing with its fix undone. **Not run:** a real trading day. The lock window and
  "holds a box" were tested by unit only.
- **What the operator will see after deploying it:** box arbitrage on paper, whatever Live Trading
  holds, until `live` is selected on its card; the switches locked 08:45 to 15:45 IST on a trading
  day; `/live on` from Telegram arms the permit only (row 122's default, still open).
- **Open:** row 122; the one-live-at-a-time refusal is exercised only when a second algorithm
  exists; the wordmark "Blackbox · Arbitrage Engine" waits for the collection's name.

## 6dh. The end-to-end check stops every engine and removes its home on any failure, 2026-10-27

**Found in the 2026-10-27 audit.** `ui/scripts/e2e.mjs` booted the engine and launched Chromium
before its `try`, so a launch failure skipped the `finally`.

- **Seen before the fix:** with `chromium_headless_shell-1243` missing (only 1246 was installed),
  `npm run e2e` died on `browserType.launch: Executable doesn't exist` with no summary line, and
  left the debug engine running (pid 191847, listening on 127.0.0.1:18264) and its home
  `/tmp/blackbox-e2e-Qyc0wX`. Both were removed by hand (`kill` by pid, never `pkill -f`).
- **The second shape:** `reconnect()` booted a second engine and returned it only at its end, so a
  failure in between left `main` stopping the first, already dead, engine. And `stop()` waited for
  an `exit` that had already fired when SIGTERM had ended the child (`exitCode` null,
  `signalCode` set), since the engine has no signal handler.
- **Fixed:** every booted engine goes on one list, with an `error` listener that records a failed
  check; `stop()` returns at once for a child that never started or has ended by code or signal;
  everything after `mkdtempSync` is inside the `try`; the `finally` closes the browser if it
  launched and, in an inner `finally`, stops every engine and removes the home.
- **Verified:** after the fix the same run printed `0 passed, 1 failed`, exited 1 and left no engine
  and no home; a throw forced after the restart in `reconnect()` printed `8 passed, 1 failed` and
  left nothing either. Then the matching browser was installed with the linked Playwright's own CLI
  (`npx` finds no `playwright` in `ui/node_modules/.bin`):
  `(cd ui && PLAYWRIGHT_SKIP_BROWSER_GC=1 node node_modules/playwright/cli.js install --no-remove chromium-headless-shell)`,
  Playwright 1.63.0, Chrome Headless Shell 153.0.8010.12 into
  `~/.cache/ms-playwright/chromium_headless_shell-1243`, the 1246 builds untouched. The e2e:
  36 passed, 0 failed. 1,261 Rust tests and 281 console tests in 38 files, unchanged.

## 6di. The operator's prompts untracked; prompts and agent artifacts ignored, 2026-10-27

**Found in the 2026-10-27 audit.** The rules call `docs/prompts/` untracked, yet
`docs/prompts/RUST_AUDIT.md` was in git, and the agents' run folder `.agents/` showed as untracked.

- **Done:** `git rm --cached docs/prompts/RUST_AUDIT.md`, the only file there, and `.gitignore`
  gains `/docs/prompts/` and `/.agents/` after the `/data/` block.
- **Verified:** the file stays on disk, sha256 `8eb85ef5…0c4c70` (23,948 bytes) before and after;
  `git check-ignore -v` names both new rules; `git status` no longer lists `.agents/`.
- **For other clones:** the commit records a deletion, so a clone that pulls it loses its working
  copy of `RUST_AUDIT.md`; keep a copy first if one is wanted there.

## 6dj. `@testing-library/user-event` pinned to 14.6.1, 2026-10-27

The one dependency with a range (`^14.6.1`) is pinned in `ui/package.json` and the lockfile's root
entry, by hand; the resolved and installed copy was already 14.6.1. `npm ls` lists 14.6.1; 281
console tests in 38 files and e2e 36/36, unchanged.

## 6dk. `console.css` split in three by concern, 2026-10-27

`ui/src/styles/console.css` had grown to 891 lines, past the 800 of rule 12. It was cut at the
blank lines between rules, the order and bytes kept, and `styles.css` imports the two new files
straight after it, so the cascade is unchanged.

- **`console.css`, 378 lines:** the grid and its spans and breakpoints, panels and tones, actions,
  panel heads, groups, facts and pairs, lead and values, pills, switches and toggles.
- **`tables.css`, 197 lines:** the limits, tariffs and measurements tables, bars, the measurement
  columns, and the activity log's day list, table and log types.
- **`controls.css`, 314 lines:** the muted, error, reasons, row and engine-note rules, trio and
  money, the hint bubble and its keyframes, the statutory charges' rate inputs with their banner,
  panel buttons, the trade-controls banner, nav buttons, fields, segmented controls, and the
  reduced-motion and 900 px queries.
- **Verified:** the three files joined with the blank lines between them equal the old file
  (`diff` prints nothing), and the built asset is byte-identical to the one before the split,
  `index-zOP21FTO.css`, 37,439 bytes, sha256 `a7690dac…0a707c`. 281 console tests in 38 files and
  e2e 36/36, unchanged.

## 6dl. The published fields nobody read, cut (row 91, CON-7), 2026-10-27

**Found in the 2026-10-27 audit; the operator: "Fix all these".** The audit named the latency rows'
`p95` and `max` and `evaluation.sequence` (row 91) as published with no reader, and a sweep for the
same shape found 18 more. Rule 13 and CON-6 keep a published figure only for a reader, with CON-7's
cuts as the precedent, so each went from the Rust view, the console's types and the test factories
together.

- **The sweep:** every field of the types the stream's `Snapshot` reaches (`ui/src/types/`,
  `ui/src/box_arbitrage/types/`) with no whole-word use in `ui/src` outside them, then no Rust
  reader besides its definition, its builder and its writes (`git grep -w`), and none named in the
  decisions, the manual, `ui/scripts` or `release_manager/`. No console code renders a view by
  iterating its keys.
- **Cut:**
  - the latency `Measurement`'s `p95` and `max`; the panel shows last, p50, p99 and samples, and
    `Ring::percentile` and `Ring::largest` stay for `--box-scan`'s own printout;
  - `evaluation.sequence`: the watcher's `last_sequence` says the same a pass later, and
    `FeedCells::capture_sequence` stays for `Wire::activity()`;
  - the snapshot's `updated_at_ms` and `as_of`;
  - `catalog.spot_index` and `spot_equity`; the catalog's own report keeps both, for the day's
    master list and the catalog lines the engine prints;
  - `watcher.proposals`, the count (`proposals_detail` stays), and `watcher.budget_since_ms`;
  - each `proposals_detail` row's `contract_ids`;
  - `profiles_view.saved_revision` and `applied_at_ms`;
  - the tariff card's `brokerage_per_order` string; `brokerage_per_order_paise` stays;
  - `token.requested_at_ms`, `completed_at_ms` and `cached.expires_at_ms`;
  - `market.tradeable`, `token_fetch_at`, `engine_stops_at`, `next_trading_day` and
    `holidays_configured`. `engine_stops_at` (CLK-5, `b79a892`) lost its reader when the Engine page
    was regrouped by stage (`41d1166`); the 15:30 stop and its label stay.
- **Kept:** `feed.sockets.held_millis` and `held_evidence`, which publish the `-unverified` 40 s
  label that rule 7 requires printed; and the fields read in Rust rather than by the console: by
  the runtime's nodes (`evaluations`, `last_sequence`, `last_scan_us`, `margin_measured`,
  `margin_stale`, `margin_failed`, `margin_last_failure`, `recentres`, `eligible_underlyings`,
  `incomplete_windows`, `orders_today`, `awaiting_unwind`, `rows_written`, `notices_sent`,
  `feed_closes_at`, `resets_at`, `until_next_session`), by its edges (`selector_rebuilds`,
  `unwinds_accepted`, `feed.frames`), by the schedule (`awaiting_unwind`) and by the envelope
  (`feed.last_frame_at_ms` for `feed_age_ms`).
- **Out of scope,** REST answers rather than the stream: `Liveness.alive`,
  `Readiness.catalog_loaded`, `TelegramEnrolment.uri`, `TradeOrder.fills`, `TradeCycle.box_key`.
- **Cascades:** `Profiles::saved_revision`, read only by the view, and `WatcherStats.proposals` and
  `budget_since_ms` with their writes. The scheduler's own `budget_since_ms`, which the budget
  counts from, stays. No cut reached execution, margin or the evaluator.
- **Nothing persisted reads a cut field:** migrations 0001 to 0004, the collector, `src/storage`
  and the execution journal's records hold none of them, and no view in `server/state` or
  `metrics` derives `Deserialize`.
- **Tests rewritten to assert the same fact through what remains:** the selector row's two samples
  give p50 40 and p99 900 in place of `max`; the lock-free capture reads the wire's
  `capture_sequence()`, 7; the first save reads `latest("intraday")`'s revision, 1; the runtime
  edge's control is five `proposals_detail` rows in place of the count, and the edge still counts
  7. Each failed with a planted fault and passed with it removed.
- **Verified:** 1,261 Rust tests, 281 console tests in 38 files and e2e 36/36, unchanged in number,
  since only assertions changed; clippy and the typecheck clean.

## 6dm. The disconnect notice no longer promises 20-level books (FEED-19), 2026-10-27

The Telegram problem sent at the day's fifth feed disconnect while the market is open still said
"an open box keeps its 20-level books meanwhile", from FEED-14 (`4de65ec`), though FEED-19 retired
the depth feed on 2026-10-01 (`4ffb35c`). The clause is dropped, and the notice keeps "the engine
reconnects at once after a loss, and waits only after an attempt that failed to open". No test or
document quoted it, and no other text in `src/` or `ui/src/` names the depth feed. 1,261 Rust
tests, 281 console tests in 38 files and e2e 36/36, unchanged.

## 6dn. The docs brought in line with the code (FEED-19, statuses, plans and build log moved), 2026-10-27

**Found in the 2026-10-27 audit; the operator: "Fix all these and properly update the docs".**
FEED-19 retired the 20-level depth feed on 2026-10-01 (`4ffb35c`, §6cg) and its code is gone, yet
the decisions, `CLAUDE.md`, three manual files and `tests/README.md` still described it as in
force. Every claim changed here was checked against the code or `git log`.

- **FEED-19 carried through:**
  - **Decisions:** FEED-2 to FEED-13, EVAL-9 and PRE-7 left the group files for decisions §21,
    one row per id beside FEED-18, the retired parts of EVAL-7, PRE-6, PRE-8, PRE-9 and EXT-7,
    §19's four 20-level settings and §22's two 20-level facts, each dated 2026-10-01, `4ffb35c`.
    EVAL-7, PRE-6, PRE-8, PRE-9, EXT-7, CON-9, FEED-14 and FEED-15 are amended in place to say
    what went; SAF-3 drops `--depth-probe`; §20's steps 1, 4, 5 and 7 say what was retired; CON-7
    gains `ae7c2ef`. The Dhan library's file holds 20 rows (27 before), box arbitrage's 89 (96)
    and §19 11 settings (14); §21 holds 54 rows (29) and §22 six facts (eight). **Missed, and
    fixed after the review:** CON-7 still surfaced `deep_packets`, the 20-level packet count
    `4ffb35c` deleted (its console row went in `41d1166`), and CON-6 counted three diagnostics;
    CON-7 now surfaces 11, CON-6 says two remain, and §21 gains CON-7's diagnostic.
  - **Questions:** rows 57, 58 and 66 (the Dhan library's) and 92 went moot with FEED-19; row 101
    was answered by FEED-19 (its first half) and ACC-1 (its second, retired on 2026-10-24); row
    105 by ENT-13 on 2026-10-02. Each is cited where it was settled; the lists hold 3 and 21 rows.
  - **`CLAUDE.md`, the manuals and `tests/README.md`:** the 20-level feed, the depth pool,
    `--depth-probe` and the probe instruction are gone. The socket paragraph and the stream's
    fields are written from `dhan/sockets.rs`, `server/state/sockets.rs`, `dhan/order_stream.rs`
    and the views; the layout tree from `git ls-files` (17 files gone; the newer `dhan`,
    `metrics`, `server/state` and `styles` files added; 12 nodes), and its file check finds only
    the two illustrative paths; `tests/README.md` from the tests tree (the token tests in place of
    `dhan_oauth`, no sidecar).
  - **§10 closed:** "The websocket budget is built" (FEED-7's five with the depth pool giving way
    and the 805 rule as the backstop, rows 58 and 66 left to the probe): FEED-19 retired the depth
    sockets, and two sockets cannot reach five. "The 20-level depth feed has never met a real
    socket" (rows 57 and 66): it was retired before it met one. §8 drops `--depth-probe`.
  - **Found:** `tests/support/dhan_socket_mock.rs`, the probe's mock Dhan websocket (`aac0ea7`),
    lost its only mount, `tests/dhan/depth_probe.rs`, in `4ffb35c`, so no test compiles it; it is
    left for a code commit. The selector's pace moved from the "selector refresh" field to Live
    evaluation's "Universe and selector" card in `7dc3c08`, and the manual now says so.
  - **Checked:** every relative link and anchor resolves (0 broken) and `git diff --check` is
    clean.
- **Statuses corrected, and rows 125 to 128:**
  - **Decisions:** SAF-2 lists the builds deployed since 2026-10-01, from the record; CON-5 is built
    but for rows 126 and 127, with each commit of the redesign plan's §8 and the operator's
    revisions; CON-11 is amended for the 15-row telemetry tables (`6953781`) and the latency table
    (`bf72aa8`); §20's 4b is built, step 6 records the cut to 8 (`286abc6`), step A has a row, and a
    note keeps B to E a proposal (row 125). EXT-0 moved to §21, its mechanism kept (`finish_exit`
    settles only on full fills), so §21 holds 55 rows (56 with CON-7's diagnostic); UNI-4 says the code divides by 8 and its
    decided ÷16 stands, since no operator decision changed it; UPD-7 is unplaced (row 127); PRE-9's
    remainder is row 126; MRG-8 notes the one account. Box arbitrage's file holds 88 rows (89).
  - **Rules:** README rule 16 and `CLAUDE.md`'s send a question to the group's `questions.md`, as
    ALG-6 split them on 2026-10-08; no rule changed.
  - **`CLAUDE.md` and the front pages:** steps 4a to 8 built, review pending; "decided, not built"
    points at rows 97, 98 and 125 to 127, CLK-10's weekend tasks and AUD-2; step A deployed on
    `algo_engine` as `0.1.1-dev.562` (`5f850ba`'s record, so the step A plan's status too); D4;
    CLK-3 built; `algo_engine_2` from the record, its state since unverified. PRE-10, PRE-11 and
    EVAL-14 are in `0.1.1-dev.562` (`4c947ce` and `da77943` are ancestors of `dbc3fec`); the Dhan
    library reaches into the engine from 14 files.
  - **The manual:** the route table gains the two Telegram enrolment routes and the three calendar
    routes, their bodies and codes read from `server/http/telegram.rs`, `calendar.rs` and
    `telegram/inbound/seed.rs`; every other row was checked against `server/http/mod.rs` (the
    cached-token, activity and postback rows filled in), and a line records the spectator guard's
    423.
  - **§10 closed:** "`algo_engine` has had no feed since the morning of 2026-09-30": on 2026-10-01
    it ran `0.1.1-dev.505`, which carries FEED-16 and FEED-17, with all 1,294 boxes of its band
    measured (§6bv), and later builds since (SAF-2). "A fresh box, a new IP or a new device may
    make Dhan ask for an SMS OTP": AUTH-3 removed the engine's login and the sidecar, and the
    broker login service logs in. **Amended:** live bodies were read on 2026-09-25 and 2026-10-05,
    never diffed with `--order-reads` (row 34 open); two live partial entries met step 3 on
    2026-10-05 (rows 82, 83 open); whether the charge check compared those trades is unrecorded;
    the unknowns and rows 78 and 80 point at the groups' questions. §8 names the console's
    `npm run coverage`.
  - **Questions:** rows 125 (the engine's §0a: the collection's build order), 126 and 127 (box
    arbitrage's: PRE-9's remaining scope, UPD-7's place) and 128 (the Dhan library's: the
    order-update socket under kill), each with what the code does meanwhile; the last used is 128.
    Rows 5, 32, 77, 96, 100 and 112 are annotated and stay open for the operator. The open lists
    hold 10 (the engine), 4 (the Dhan library), 23 (box arbitrage) and 3 (IV blast), 40 in all.
  - **Found while checking each claim against the code:** UNI-4 does not bound row 77's spot call,
    as its meanwhile expected: the minimum paces the selector's pass (`Pace::interval`), and the
    spot call ticks every `selector.refresh_ms`. The per-box deltas row 126 asks about were planned
    in the quote plan's §6. The library's "eight files" were the collection plan's eight table
    rows, which name 14 files. Step A's "not deployed" in `CLAUDE.md` and its plan had outlived
    `5f850ba`'s record of `0.1.1-dev.562`.
  - **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
    and no file says the last used row is 124.
- **Nine plans out of `next/`:**
  - **Moved with `git mv`,** each status line naming its commits, each checked with `git log`:
    to `docs/completed/`, the steps 4a to 7 handover (`handovers/`, as its own text asked), the
    retention plan (`records/`, `497704d` but for rows 97 and 98), the console redesign
    (`console/`, as CON-5) and the pre-deploy audit plan (`audits/`, closed at `130d4fe`; the
    tag `candidate-2026-10-01` resolves to `63db3dd`); to box arbitrage's `completed/`, the
    cover-led plan (`execution/`, `dbd91f9`, `fc73d55`, `6170b03`, `427f2e5`, `c823370`), the
    depth feed's health and the sockets plans (`depth/`, retired by FEED-19), the stage 1 quote
    path (`pipeline/`, `4dc5416`, superseded by FEED-19) and the quote plan (`pipeline/`, PRE-6 to
    PRE-9 each with its commit; its remainder is row 126). Box arbitrage's `next/` is empty.
  - **Stayed:** the collection plan, with step A in its status (B to E a proposal, row 125), and
    the roadmap, whose E is held (AUD-2): A to C built, D closed at the candidate.
  - **Links:** every markdown link to a moved file is rewritten for its new path, and the moved
    files' own links for their depth; the quote plan points at box arbitrage's decisions, where
    PRE-6 to PRE-9 have been since 2026-10-08. Backticked paths in handovers and build logs stay
    as written (the precedent of `bd25213`); `docs/README.md` maps the nine in a "Moved on
    2026-10-27" table, and the box arbitrage front page and the layout manual follow.
  - **One commit, `611b9a9`:** the nine renames with their status lines, links and indexes, so
    every link resolves at it. It landed as two commits and was folded into one at the
    operator's request on 2026-10-29 (§6do).
  - **Checked:** every relative link and anchor resolves (0 broken), and `git diff --check` is
    clean.
- **The build log of steps 4a to 8 and of step 4b moved:**
  - **Moved word for word,** numbers unchanged, as `f5fa6bd` did for steps 1 to 3: §6bf to §6bv
    (steps 4a, 4, 5, 6, 7 and 8, and Margin Sense back to 8) to
    `docs/completed/build-log/steps-4a-to-8-2026-10-01.md`, and §6bw to §6cd (step 4b and the
    operator's console revisions) to `step-4b-2026-10-01.md`. The 691 lines leave the handoff,
    whose §6 table maps both ranges, so "handoff §6bx" still resolves. The one relative link in
    them, to the depth feed's health plan, gains a `../` for the folder.
  - **Pointers:** `CLAUDE.md` (the log from §6ce, closed steps §6ae to §6cd), `docs/README.md`
    (the handoff row and the build-log table) and box arbitrage's build log.
  - **Checked:** each new file, past its four header lines and with that one link put back, is
    the removed text exactly (`diff` prints nothing for both); every relative link and anchor
    resolves (0 broken), and `git diff --check` is clean.
- **The retired terms swept, and `CLAUDE.md` dated 2026-10-27:**
  - **The sweep** (`depth-probe`, `depth_probe`, `20-level`, `twenty_level`, `twenty-level`,
    `stage 2`, `promotion`, `helper account`, `HELPER_DHAN`, `sidecar`, `dhan_oauth`, `TOTP`,
    `dev.329`, over `docs/`, `CLAUDE.md`, `README.md` and `tests/README.md`, without the archive,
    the superseded handoff and the reports) finds 493 lines: 429 historical (the build logs, the
    handovers, the built plans' bodies, the TypeScript reference, quotes, and §21's 18 replaced
    rows), 40 marked retired where they stand, and 24 current and true (Telegram's TOTP gate, the
    token API seed, "ACC-1 retired", "the sidecar was removed", file names such as the core-split
    plan's). `README.md` and `tests/README.md` have none.
  - **Fixed:** `telegram-control.md` §4, a contract kept in step with the code, still told the
    build to reuse `code_at` from `dhan_api/dhan_oauth/totp.rs`; it now says the maths has been in
    `src/otp.rs` since `9ccf7ad`, which Telegram and the token fetch read.
  - **`CLAUDE.md`:** "Where the project stands (2026-10-27)" gains one bullet for this task, each
    change with its commit and its build-log entry.
  - **Left for the operator:** `tests/support/dhan_socket_mock.rs`, which nothing mounts, waits for
    a code commit; rows 125 to 128 and the deploy of `main` are the operator's. The mock was
    removed in a commit of its own at the operator's request on 2026-10-29 (§6dr).
  - **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
    and the whole sweep is green.

## 6do. The plans' move folded into one commit; row 129, UNI-4's divisor, 2026-10-29

**The operator, after reviewing the 15 local commits of 2026-10-27:** fold the commit of the nine
renames and the one after it (the status lines, links and indexes) into one commit, at which
every link and anchor must resolve, so the move stands as one task's commit that passes on its
own (README rule 14). "Rewriting is allowed here because none of these commits is pushed, and
I'm asking for it"; it covers those two commits only. And a new question, on UNI-4's divisor.

- **The squash:**
  - **Done:** a local branch, `backup/pre-squash-2026-10-29`, was made at the old tip first. A
    rebase from `1e35489`, its todo written by a script rather than an editor and run with
    `--no-update-refs`, folded the two commits into `611b9a9`, "docs: built and superseded plans
    leave next/", whose new body covers the renames and the link fixes together. The four commits
    after them were replayed as `c342a25`, `97996b6`, `11bbc68` and `a9a04ca` with their messages,
    but for `11bbc68`'s three citations of the sweep commit, which now name `97996b6`. The nine
    commits from `20f9c90` to `a362d6b` keep their hashes.
  - **The map,** new hashes only: `611b9a9` is the plans' move, from the two commits; `c342a25`
    the build log's move; `97996b6` the retired-term sweep; `11bbc68` the two seams; `a9a04ca`
    CON-7's `deep_packets`. The old hashes are named once, in the body of the commit that adds
    this section, and the backup branch still points at the old tip.
  - **The proof:** each rewritten commit has the tree of the commit it replaces, `611b9a9` that
    of the later of its two (`2491457`, `0708b19`, `973037b`, `5abdec1`, `811a3ed`: five of
    five), so `git diff` from the backup to `a9a04ca` prints nothing. The rebase met no conflict
    and brought back no file; the authors and author dates are unchanged, all the operator's, and
    no commit carries a trailer. At `611b9a9` every relative link and anchor resolves (0 broken).
  - **The backup branch stays local:** never pushed, with no upstream. `origin/main` is still
    `5a7f70d`; nothing was pushed or deployed.
  - **Citations:** `CLAUDE.md` and §6dn cited the replaced hashes. `CLAUDE.md` now cites
    `611b9a9` and `c342a25`, and §6dn's bullet on the two commits describes the one, `611b9a9`.
    No other living document told of the split.
- **Row 129, box arbitrage's:** UNI-4 decides the selector's minimum interval as
  ⌈boxes a re-centre adds ÷ 16⌉ × 1.1 s, and since `286abc6` (§6bv) the code divides by Margin
  Sense's batch of 8. Should UNI-4 follow the batch, whatever it is, or go back to 16? Meanwhile
  the code stays at ÷8, the conservative side.
  - **Checked against the code:** `cover_time` (`margin/rotation.rs`) has divided by the batch
    since both were built, at 16 (`6632dc1`). From `f8530a8` to `decb3d3` (2026-10-01 to
    2026-10-24) the batch was 8 per account, so the cover divided by 16 while a second account
    held a token (ACC-1, retired by AUTH-3). UNI-4's status points at the row.
  - **The lists:** the last used is 129 in all four headers. The open lists hold 10 (the engine),
    4 (the Dhan library), 24 (box arbitrage) and 3 (IV blast), 41 in all; §6dn's counts are that
    day's.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
  no tracked file cites a replaced hash, the retired-term sweep finds the same 503 lines, and the
  layout check lists only its two illustrative paths.

## 6dp. The operator's answers to rows 125 to 128, and the review of 2026-10-27's commits, 2026-10-29

**The operator answered rows 125 to 128 and reviewed the 15 local commits of 2026-10-27.** Each
answer is recorded as a decision in its group's file, in the operator's words, and its row leaves
its list. Nothing in the code changes.

- **Row 125, the collection's build order (ALG-16, the engine's §0):** "B and C go into §20 as
  approved, in that order. Neither starts until the token fetch is deployed and a paper day
  passes. D and E stay a proposal, blocked by ALG-9 and rows 114, 115 and 117."
  - §20 gains B (the Dhan library's boundary with its guard test, then its own crate) and C (the
    engine's arbitration), each carrying the precondition. Whether it holds is the operator's to
    say; the last record (2026-10-24) has `algo_engine` on `0.1.1-dev.562` (`dbc3fec`), which
    predates the token fetch (`cddf211`).
  - The collection plan's status line, §7 (now "The build order: B and C approved, D and E
    proposed") and §8 follow, with ALG-2, ALG-3 and ALG-9, the docs index and the algorithms' and
    the Dhan library's front pages.
- **Row 126, what is left of PRE-9 (box arbitrage's):** per box, live only, on Trade Telemetry:
  each leg's price on Dhan's quote and on the 5-level feed; Dhan's fill; the deltas quote−fill and
  5-level−fill; realised net against each source's predicted net. "The 20-level source, the
  'winner' and the bias follow-up are dropped." PRE-9 is restated, and §21 gains a row for the
  winner, pointing at the 2026-10-01 text in `89ea08b`, as `e048d8f` moved its retired 20-level
  arm.
- **Row 127, where UPD-7 goes (box arbitrage's):** "UPD-7 and the PRE-9 remainder are built
  together as one step, '4c, telemetry deltas', after B. Add it to §20." The operator did not say
  whether 4c comes before or after C, so §20 holds 4c in a table of its own below B and C and says
  in words that its order against C is the operator's to set. UPD-7's and PRE-9's statuses name
  4c; so do CON-5, step 4b and the redesign plan's and the roadmap's status lines, in place of the
  two rows. Box arbitrage's build log B2 records both answers.
- **Row 128, the order-update socket under kill (the Dhan library's, UPD-8):** "it stays connected
  under kill, even with no box open. It makes no REST call, and closing it could hide a late fill
  (rule 4)." That is what `d5b8913` built, checked in the code (the Dhan library's D6, which
  answers D1's "say so"; D1 is unchanged). ALG-8 and the collection plan's §9 point at UPD-8.
- **The review:** the operator keeps `f649247` ("the starter profile's 15:10, 15:20 and 100% are
  my values") and `ae7c2ef`'s wider cut ("Nothing outside the repo reads `/api/state`"); and
  `RUST_AUDIT.md` needs nothing ("no other clone needs it. Nothing to do.").
- **The lists:** rows 125 to 128 leave them and each header notes the answer; the last used
  stays 129. They hold 9 (the engine), 3 (the Dhan library), 22 (box arbitrage) and 3 (IV
  blast), 37 in all, counted from the tables. Rows 5, 32, 77, 96 and 100 stay open: the operator asked for a
  proposed answer to each, given outside the repository, and will answer them in one pass. Row
  32's `-unverified` label goes only in a code commit after that answer.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
  the layout check lists only its two illustrative paths, and no test reads a document. The
  retired-term sweep finds 509 lines, 503 before: row 126's line went, and each of the seven new
  ones quotes the source the operator dropped, names a term as retired, or is the quote plan's
  file name.

## 6dq. The operator's removals recorded as standing decisions (AUTH-3, ACC-1, FEED-19), 2026-10-29

**The operator, on 2026-10-29:** "I removed these on purpose. No step of this task, and no later
one, brings any of them back, whether in code, tests, scripts, release files or docs written as
current." README asks for an operator's decision to be written down the day it is made, so a later
agent sees it. It is recorded in the rows that removed each thing, with the two checks that guard
it. No rule is added, and nothing in the code changes.

- **What it covers,** in the operator's terms:
  - **the engine's own login** (AUTH-3, 2026-10-24): the Playwright login sidecar (`sidecar/`,
    `tests/sidecar/`, its compose service and volume, its blocks in `release_manager/`),
    `src/dhan/dhan_oauth/` and the OAuth consent flow, the automated login switch, `--dhan-login`
    and `--totp`, and the helper account (`HELPER_DHAN_*`, ACC-1). The engine only fetches its
    token from the broker login service (`src/dhan/token/`);
  - **the 20-level depth feed** (FEED-19, 2026-10-01): the depth websockets and the depth pool,
    `--depth-probe`, stage 2, the promotion quote and the `twenty_level` switches. The main
    5-level feed and Dhan's quote are the only market sources;
  - **kept, as not part of the removal:** `src/otp.rs`, which the token fetch and Telegram read,
    and `src/dhan/sockets.rs`, which counts the main feed and the order-update socket;
  - **`algoengine-standalone`,** at `dbc3fec`: "Never merge, cherry-pick or copy from
    `algoengine-standalone`. It keeps the old login on purpose.";
  - **docs** name these only as removed or retired, with the decision that retired them, never as
    something to build, restore or switch back to.
- **Recorded:** in AUTH-3's and FEED-19's decision text, each "for good" since 2026-10-29, and in
  ACC-1's status, each pointing here for the checks; in `CLAUDE.md`, at its three mentions of
  `algoengine-standalone` (the bullet of 2026-10-23 and 24, the task map's token row and the
  servers) and in the bullet of 2026-10-29. `README.md` is unchanged.
- **The checks,** run from the repository's top level before every commit and at the end of a
  task. C1 lists the removed login's files that git still tracks; C2 looks for the removed names
  in the code, the tests, the release and the two manifests, less the five test lines the
  operator kept (narrowed on 2026-10-29, §6dt):
  ```sh
  git ls-files sidecar tests/sidecar src/dhan/dhan_oauth
  git grep -n -i -E 'depth_ws|depth_probe|depth-probe|twenty_level|dhan_oauth|HELPER_DHAN|--dhan-login|bb-login|blackbox_login_modules' -- src ui/src tests release_manager Cargo.toml ui/package.json | grep -v -E '^tests/control/profiles\.rs:[0-9]+:(fn a_profile_saved_with_the_retired_twenty_level_switches_still_loads\(\) \{|[[:space:]]+\("twenty_level_(feed|confirmation|decides|exits)", true\),)$'
  ```
  - **Both print nothing,** as the operator asked, and any line either prints is a
    reintroduction. C2 passes on what it prints, not on its exit status: `grep -v` exits 1 when
    it prints nothing.
  - **The filter drops only the five kept lines,** matched by file and by content, never by line
    number: another `twenty_level` line in that file, the same line in another file, or any other
    term anywhere still prints (§6dt has the proof).
  - **Before it was narrowed,** the search printed six lines, all older than the checks (the
    comment since `7981f5b`, the test since `4ffb35c`). The line numbers are those of 2026-10-29:
    ```text
    release_manager/lib/resources.sh:20:#    limit when one is set: bb-login reports 21.65% of its 512 MiB cap, which is
    tests/control/profiles.rs:461:fn a_profile_saved_with_the_retired_twenty_level_switches_still_loads() {
    tests/control/profiles.rs:467:        ("twenty_level_feed", true),
    tests/control/profiles.rs:468:        ("twenty_level_confirmation", true),
    tests/control/profiles.rs:469:        ("twenty_level_decides", true),
    tests/control/profiles.rs:470:        ("twenty_level_exits", true),
    ```
  - **What the operator decided for them** (2026-10-29, afternoon): "Keep the test lines that
    prove an old saved profile with the retired switches still loads. They guard
    `data/profiles.json`." `tests/control/profiles.rs:461` and `:467` to `:470` are the test
    `a_profile_saved_with_the_retired_twenty_level_switches_still_loads` (`4ffb35c`), which guards
    FEED-19's "saved profiles carrying the retired switches still load": profiles saved before
    FEED-19, such as the revision on `algo_engine` its message names, carry those four keys, and
    it is the only test that loads a profile holding them. It stays unchanged. The comment, in
    the deploy's memory report (`7981f5b`, 2026-09-20), gave bb-login, the container `b351bed`
    removed with the sidecar, as its present-tense example of why `{{.MemPerc}}` is not read; it
    is reworded to keep its point without naming it (§6dt), so the search no longer finds it.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean,
  C1 prints nothing, C2 printed the six lines above (before §6dt narrowed it), the layout check
  lists only its two illustrative paths, and no test reads a document. The retired-term sweep
  finds 525 lines, 509 before: each new one names a removed thing as removed or retired, or is
  one of the checks above.

## 6dr. The depth probe's unmounted socket mock removed (FEED-19), 2026-10-29

**The operator, on 2026-10-29:** "remove it in its own commit with `tests/README.md`, and run the
full check." `tests/support/dhan_socket_mock.rs` was the mock Dhan websocket written for the depth
probe (`aac0ea7`). FEED-19 deleted its only mount, `tests/dhan/depth_probe.rs`, with the probe
(`4ffb35c`), and §6dn found it and left it for a code commit.

- **Proved unmounted before it went:** no `mod dhan_socket_mock` and no `#[path]` names it in
  `src/` or `tests/`; the four `#[path]`s into `tests/support/` attach the other four fixtures;
  `Cargo.toml` has no `[[test]]`, and `tests/` has no top-level `.rs` file for Cargo to discover;
  `git grep dhan_socket_mock` found only docs. The compiler's dep-info agrees: both test builds
  read 186 of the 187 tracked `.rs` files under `tests/`, every one but the mock.
- **Done:** the file, 199 lines, is deleted with `git rm`, and `tests/README.md` drops its
  paragraph on it. §6dn's "Left for the operator" points here; its "Found", and the step 1 build
  log's account of the mock, stay as the records of their days. `docs/manual/layout-and-tests.md`
  never named the file.
- **Verified, the README sweep:** `cargo fmt --check` clean; 1,261 Rust tests passed, 0 failed and
  0 ignored, as at `a9a04ca`, and nothing was recompiled, since no build had read the file; clippy
  clean; the typecheck clean; 281 console tests in 38 files; the build, `index-zOP21FTO.css` and
  `index-DkR5bBh2.js`; e2e 36 passed, 0 failed, leaving no engine and no home behind.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean, C1
  prints nothing, C2 prints the six lines of §6dq, the layout check lists only its two
  illustrative paths, and the retired-term sweep finds 526 lines, 525 before: the new one names
  the probe's test file as deleted with FEED-19.

## 6ds. The build order: the token fetch deployed, a paper day, then B, 4c and C (ALG-16), 2026-10-29

**The operator, that afternoon:** "The order is: deploy the token fetch, then a paper day, then B,
then 4c, then C. Record it in §20. C is only needed before a second algorithm trades. 4c gives live
evidence (quote against fill) that box arbitrage needs now." It answers what §6dp left to the
operator, step 4c's place against C. Nothing in the code changes.

- **Recorded:** ALG-16 gains the full order in the operator's words, with the afternoon in its
  "since" column, as ALG-6 and ALG-12 record their amendments. B still comes before C, so the
  morning's text keeps its meaning and nothing moves to §21. In §20, step 4c leaves the table of
  its own it had held since §6dp and takes its place in the main table between B and C; the
  paragraph under the table carries the order and the reason.
- **Followed:** UPD-7's and PRE-9's statuses (box arbitrage's), `CLAUDE.md` ("Where the project
  stands", "Decided, not built" and the task map), the collection plan's status line and §7, and
  the docs index's row for that plan now say after B and before C. Box arbitrage's build log B3
  records it; B2 and §6dp stay as the morning's record.
- **Not declared:** the deploy and the paper day are the operator's preconditions (rule 8). The
  last record (2026-10-24) still has `algo_engine` on `0.1.1-dev.562` (`dbc3fec`), which predates
  the token fetch (`cddf211`); nothing was checked on a server.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean, C1
  prints nothing, C2 prints the six lines of §6dq, the layout check lists only its two
  illustrative paths, and the retired-term sweep finds 526 lines, as before.

## 6dt. The second removal check narrowed; the memory report's comment reworded (FEED-19, AUTH-3), 2026-10-29

**The operator, that afternoon:** "Keep the test lines that prove an old saved profile with the
retired switches still loads. They guard `data/profiles.json`. If the `release_manager/`
resources.sh comment describes the sidecar or the depth feed as current, reword it. Shell comments
are allowed there. Narrow the check to exclude exactly those kept test lines by file and pattern,
so it prints nothing. Write the narrowed check into handoff §6dq in place of the old one."

- **The comment:** the second of `release_manager/lib/resources.sh`'s measurement notes
  (`7981f5b`) explains why each container's share of memory is worked out from `{{.MemUsage}}`
  rather than read from `{{.MemPerc}}`, and its example was "bb-login reports 21.65% of its 512
  MiB cap", in the present tense, a container `b351bed` removed with the sidecar (AUTH-3). It now
  says the field overstates a capped container's share of the host by the ratio of host RAM to
  its cap, 1.8x for 512 MiB on 908 MiB: the same point and ratio, with no container named. Only
  comment lines changed (`git diff -U0` shows two `#` lines out and two in), `bash -n` parses the
  script, and nothing under `release_manager/` was run. Read whole, the header names no other
  removed thing as current; the swap note further down, which says swap "was added as the safety
  net for Chromium's login peak", and its warning text are left as they are (the warning is output,
  not a comment).
- **The test is unchanged,** and `data/` was not opened.
- **The narrowed C2,** in §6dq in place of the old one, pipes the old search through `grep -v -E`
  with a pattern that names the test's file and the five lines' content, anchored at both ends.
  The six lines the old search printed stay in §6dq as the record. Proved on synthetic lines piped
  through the filter, with no tracked file touched:
  - at this commit's tree the narrowed C2 prints nothing, and the unfiltered search prints only
    the five kept lines;
  - the five kept lines, fed verbatim, all drop;
  - ten near-misses all print: four other `twenty_level` lines in `tests/control/profiles.rs` (a
    `false` value, another key, a variable, the kept line with a trailing comment), the fixture's
    lines under `tests/control/profile_loads.rs`, `src/control/profiles.rs` and
    `ui/tests/control/profiles.rs`, two `depth_probe` lines in `src/`, and the old `resources.sh`
    line.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean, C1
  and the narrowed C2 print nothing, the layout check lists only its two illustrative paths, and
  the retired-term sweep finds 532 lines, 526 before: each new one quotes the operator, names the
  sidecar as removed, or describes the narrowed check and its proof.

## 6du. The operator's answers to rows 5, 32, 96, 100 and 129; row 77 kept open, 2026-10-29

**The operator, that afternoon, on the proposals given outside the repository (§6dp).** Each
answer is recorded as a decision in its group's file, in the operator's words and citing its row,
and the row leaves its list. Nothing in the code changes; row 32's label goes in a code commit of
its own.

- **Row 5, box arbitrage's (CON-13):** "accept your proposal. Reset is decided as built; close the
  row." Reset to saved restores the selected profile's last saved revision into the draft, never
  factory defaults or a live-state rollback, as `reset()` has since `25b2726`. No living copy of
  the §3 assumption table shows Reset as Proposed; the archive's stays as written.
- **Row 32, the Dhan library's (UPD-9):** "accept. Record the endpoint and its login message as
  verified by the live sessions of 2026-09-25 and 2026-10-05, and close the row." The endpoint,
  the login and the `order_alert` reading are recorded as built (`fadf9fb`, `412a546`), the label
  left for its commit; the Dhan library's D7 records it.
- **Row 96, box arbitrage's (on PRE-8):** "accept. The idle quote poll stays; close the row."
- **Rows 100 and 129 together, box arbitrage's (MRG-8, UNI-4):** "Margin Sense stays at 8 calls a
  second. It rises only after a measured session, by a figure I set." "UNI-4 is amended: the
  divisor is Margin Sense's batch, whatever it is, not a fixed 16." MRG-8's decided 16 of 20 and
  UNI-4's ÷16 move to decisions §21, each with its dates and reason, and §20's step 6 follows. The
  code already does both: `BATCH` and the Non-trading background share are 8 since `286abc6`, and
  `cover_time` divides by `BATCH`.
- **Row 77 stays open:** "keep it open for now. It changes behaviour on the selector's path, so
  I'll decide it after the token deploy and a paper day." Its meanwhile now says what the code
  does, read on 2026-10-29: the spot call ticks every `selector.refresh_ms` at `Priority::Spare`,
  while UNI-4's minimum paces only the selector's own pass (`Pace::interval()`). The proposal is
  not recorded as decided.
- **Built specs:** the margin plan and the hedge-first plan state Margin Sense's 16 a second, and
  the margin plan the ÷16; their status lines now point at the amended MRG-8 and UNI-4, and their
  bodies are unchanged. Box arbitrage's front page indexes the margin plan the same way.
- **Corrected:** the margin plan's status line still read "not built", though its own §7a and
  decisions §20 name `6632dc1`, `265bee6` and `5101c03`. `live-order-cycle.md` said one live
  session would settle the endpoint; it now says the two did.
- **The lists:** the five rows leave them and their headers note the answers; the last used stays
  129. They hold 9 (the engine), 2 (the Dhan library), 18 (box arbitrage) and 3 (IV blast), 32 in
  all, counted from the tables. `CLAUDE.md` and the Dhan library's and box arbitrage's front pages
  quote the new counts; `docs/README.md` and the collection plan's status line quote none of the
  five rows.
- **New ids:** CON-13 (box arbitrage's §17) and UPD-9 (the Dhan library's §11), each checked
  unused in all three decisions files with `git grep -n -w` first; box arbitrage's file holds 89
  rows and the Dhan library's 22.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean, C1
  and the narrowed C2 print nothing, the layout check lists only its two illustrative paths, and
  the retired-term sweep finds 535 lines, 532 before: rows 96 and 100, which named the promotions
  and the helper account, left; UNI-4's status, a rewrapped `CLAUDE.md` line and this note's
  three came in, each naming the helper account or the promotions as retired.

## 6dv. The small leftovers: the ALG range, the quote plan's status, the standalone branch's rule, 2026-10-29

**The operator, that afternoon:** "Fix these: 'ALG-1 to ALG-11' in README.md and decisions.md:
write the current range. The quote plan's status line. The 'never merged, cherry-picked or copied
from' line beside `algoengine-standalone` in token.md and README.md." And: "correct 58d1de5's
claim about stand_down.rs in this commit's body, and in handoff §6dp if it repeats it." Row 32's
label went in `017f6de` (the Dhan library's D8) between §6du and this entry.

- **The ALG range:** the docs index's row for the engine's decisions and IV blast's decisions file
  named ALG-1 to ALG-11. ALG-16 is the highest id in the engine's file, so both now say ALG-1 to
  ALG-16. The root `README.md` names no range. The collection plan's and the index's "ALG-1 to
  ALG-14 and ALG-16, and ALG-15 the planning agent's design" is true as written and stays; §6da's
  "ALG-1 to ALG-6" is that day's record.
- **The quote plan's status line** ended "Move it to `docs/algos/box_arbitrage/completed/pipeline/`
  once all of it is built", though `611b9a9` had moved it there. It now says what is built and in
  force (PRE-8's poll, PRE-9's journal record), what was built and then retired by FEED-19 (the
  promotion quote, the quote-before-orders switch, the 20-level source and its gap cards, EXT-7's
  20-level walk), the bias follow-up retired before it was built, and that PRE-9's remainder is
  step 4c, after B and before C (rows 126, 127; ALG-16).
- **`algoengine-standalone`:** `docs/dhan/token.md` and `docs/dhan/README.md` now say it is never
  merged, cherry-picked or copied from (AUTH-3). Every other mention says so already or is a dated
  record (the Dhan library's D2, §6dq).
- **UPD-9's status** names `017f6de`, the commit that removed the label, which could not name
  itself.
- **58d1de5's body** said "stand_down.rs, order_updates.rs and order_stream.rs never read the
  switch". `stand_down.rs` reads the kill switch to set the pacer's stand (`stand_of(killed,
  live_held)`); `order_updates.rs` and `order_stream.rs` never read it, as UPD-8 and D6 say. This
  entry's commit corrects it in its body, and 58d1de5 is not rewritten. §6dp, read whole, does not
  repeat the claim. `order_stream.rs` has changed once since, in `017f6de`, for the label only, and
  still never reads the switch.
- **Checked:** every relative link and anchor resolves (0 broken), `git diff --check` is clean, C1
  and the narrowed C2 print nothing, the layout check lists only its two illustrative paths, and
  the retired-term sweep finds 540 lines, 535 before: the quote plan's status line and this entry
  name what FEED-19 retired as retired.

## 7. Conventions

`README.md`'s rules govern (no comments in source, one commit per task with a 150–200-word body,
files of 200–400 lines and 800 at most, never deploy). What it does not say:

1. **Rust tests in `tests/` mirror `src/`**, attached with
   `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file, the `../`
   depth relative to that file's own nesting. Console tests are in `ui/tests/`. Shared fixtures
   are in `tests/support/` and `ui/tests/support/`; reuse them.
2. **Check that a new guard bites:** reinstate the bug it is meant to catch and watch it fail. A
   guard that compares too little passes vacuously; `Book::matches` did exactly that until it was
   made to compare the unwind attempt and the offsets.
3. **Split a file when your change touches it,** not later. Re-count sizes rather than quoting
   them. `ui/src/styles/console.css` was split on 2026-10-27 into `console.css`, `tables.css` and
   `controls.css` (§6dk); new rules still go in their own file under `styles/`.
   Test files have been allowed past 800 by precedent; do not add to that. The extractions to copy:
   `3900182`, `207272e`, `e049301`, `c1a376f`.

## 8. Verification

The sweep in `README.md` governs. Also, because they exercise paths no test reaches in the same
order, run the three credential-free diagnostics: `cargo run -- --box-math`,
`cargo run -- --paper-box`, `cargo run --release -- --box-scan`. `--order-reads` and
`--order-stream` need the operator's session; they are the operator's to run.

The end-to-end check boots its own engine in a temporary directory on a random port. Pass a
directory as its argument to keep full-page screenshots of each step.

**Coverage:** the console has `npm run coverage` (vitest with the v8 provider, configured in
`ui/vite.config.ts`); Rust has no coverage tooling. Report test counts, not a percentage. **Check
your own numbers before quoting them:** sizes and counts are checkable, and quoting them from memory
has been wrong here before.

## 9. Prohibitions

Breaking any of these fails the work, whatever the tests say. `README.md` and
[decisions.md](decisions.md) §1 hold the rest.

- **No gross-edge gate.** An entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics;
  generation liveness and data presence are not age rejections and are allowed.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the evaluator,**
  and no `await` in it. A test enforces this; keep it passing honestly rather than by renaming.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task panic.
  Unknown is unknown. History §5a explains the one narrow exception, and why it is not one.
- **A refused record must not mutate.** Every reducer arm validates fully before it writes.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This has caught real regressions, including a corrupt depth level reading as 4.29
  billion units.
- **Do not invent defaults.** Show unconfigured status instead. When a number must exist for the
  code to run at all, label it `-unverified` and print it.
- **Only the operator turns live trading on** (SAF-1). No build, test or script may place a live
  order.

## 10. Open, and honestly unresolved

Engineering unknowns and risks. Questions for the operator are each group's `questions.md` (the
engine's in the plan's §0a); decisions are each group's `decisions.md`, mapped in
[decisions.md](decisions.md). Closed entries were moved to the archive's §10 on 2026-09-29; later
ones are recorded in the build-log section that closed them.

**Risks until a decided fix is built:**
- **Commands that need no quote still queue behind the pre-trade stage:** `Verify`, `Rewind` and
  the operator's exit and unwind requests wait behind a batch's quote and margin calls, at most
  9 s, and a full line drops them (the watcher logs "the executioner queue is full"; the console
  says to ask again). Broker updates no longer do (§6aq). Whether these should bypass too is row
  78, box arbitrage's. Since step 3 the loss fail-safe's rewind is one of them (§6bc).
- **The feed loop's p99 is the snapshot capture's full copy** (§6bf): when the watcher still
  holds the pooled buffers, a capture takes a fresh one and copies every leg, about 380 µs for
  4,796 legs, one capture in 19 on the bench. The buffer is freed by its last holder instead of
  returning to the pool. Not changed in step 4a; a pool a reader hands back would remove it.
- **A fill reported after the book ended its order is lost in two shapes:** on an unwind attempt
  already closed, and on an entry order a retry replaced. Each matches no leg, so it only counts as
  an unmatched update, and the book reads less than Dhan holds. A fill after a flat abort, the third
  shape, is unwound since `4ba7762` (§6ar). Row 80, box arbitrage's.

**Found reviewing step 1's close (`1d92bc6` to `aac0ea7`), 2026-09-30.** Step 1 is accepted:
1,093 Rust tests pass at `fb0fb7d`, re-run by the planning agent. P1 to P4, W1 and N1 are fixed
(§6ao). The one note left, `plan_slots`'s quadratic lookup, is fixed in `4cac39d` (§6az).

**Never exercised live:**
- **No broker round trip has been timed.** The numbers on the wire today are the engine's own
  fsync overhead, not Dhan's latency.
- **Live bodies have been read, but not diffed with `--order-reads`.** The parsing rules in
  `src/dhan/orders/` were written from the documentation; the first live box (2026-09-25,
  `docs/algos/box_arbitrage/reports/2026-09-25/first-live-box-mfsl.md`) showed camel-case order
  alerts, postbacks without an average and `DH-906` refusals of cancels, and `412a546` was tested on
  that captured sequence. On 2026-10-05 the report on two live entries read the order-update stream
  and the postbacks, where every miss was the IOC cancel `EXCH:16388 : Order Cancelled By System`.
  No `--order-reads` diff against a real account is recorded, and the texts of row 34 stay open;
  history §5e is why two of the open questions block money rather than plumbing.
- **A drain has never run with a box open in a real session.** The 15:20 edge, the three alerts
  and the kill drain have only met fixtures.
- **Two live partial entries have met step 3** (§6ba to §6bd), on `algo_engine_2` on 2026-10-05,
  `0.1.1-dev.544`, which carries it (the 2026-10-05 report): hedge-first and the cover rule held,
  and each box was rewound within 3.0 s and 1.3 s, losing one leg's crossing and its charges,
  −₹1,522.75 in all. Two boxes and a day with no 429 settle neither question: how often real
  partial fills trip the fail-safe on the spread alone (row 82), and whether Quote 429s come in
  runs a retry would wait through (row 83); nor what the unwind that follows a trip costs against
  the loss measured at the touch, over many boxes.
- **The charge check has no recorded comparison with a live trade** (rows 1, 69). The check is
  built (CHG-4, `3ab1d1d`, §6aw): live trades are compared with Dhan's Trade History within a
  minute of their box resolving. `0.1.1-dev.544` carried it when it traded live on 2026-10-05, but
  whether it compared those trades, and what it found, is unrecorded. Unknown until one is:
  whether Trade History lists today's trades before the day ends (an unreported order waits),
  whether brokerage is booked on one trade or spread across an order's fills (compared per order,
  so either reads alike), and the endpoint's exact path (`TRADE_HISTORY_UNVERIFIED`).
- **No order has met a 429 yet.** `DH-904` stays a retry (ORD-5).
- **Telegram control has not met the real Bot API.** The first live check: `/status` from the
  operator; a message from another group member, which must be ignored and journalled; `/master`
  with a code, then `/live on` with a code in paper hours, then `/live off`.
- **The console:** a populated live evaluation, and a feed reconnect under a loaded page, have
  never been watched in a browser.

**Unknowns that need a live call** (the groups' `questions.md`): the margin calculator's bucket
(row 22, the Dhan library's), whether `total_margin` includes premium (row 4, box arbitrage's), why
Margin Sense's estimate ran 20% to 88% under the exact figure (row 42, answered by MRG-10's record
of both figures, the cause still unknown), and whether Dhan's data matches the exchange in the
second a box is detected (row 35, box arbitrage's).

**Accepted, and recorded so nobody "fixes" them unasked:**
- **Per-underlying evaluation reuse is not built,** deliberately. A full ±3 scan is p50 1,155 µs,
  p99 2,017 µs on a workstation against a 5 ms target on a two-core host; the operator asked
  that it not be retrofitted without a measurement that demands it.
- **Position resolution scans the contract vector once per pass** when any box is held; skipped
  when nothing is held. Not measured under load.
- **The capture floor is the plan's proposed 2 ms, not measured.** The frame arrival interval's
  percentiles (`metrics.latency.frame_interval`, on the Engine page's latency panel) are the
  evidence to set it from; the separate `frame_interval_p50_us`, sorted on every capture, was cut
  in step 4a (CON-7).
- **The 55-slot subscription ceiling** binds once roughly 13 concurrent boxes hold legs outside a
  re-centred band.
- **The journal is version 1** and refuses a newer file, not an older one. A binary downgrade
  mid-day would read a new record as malformed; not a supported scenario.
- **`UnpricedCharges` is unreachable with the shipped card;** its tests reach it through a
  pathological card, and the variant stays because §7.2 anticipates it.

## 11. Traps that cost me time

- **Serde's internally tagged enums cannot carry `i128`.** `#[serde(tag = "kind")]` buffers
  through a private `Content` type that has no i128 arm, so it fails at runtime, not at
  compile time. `Event` is externally tagged for exactly this reason. The same applies to
  `#[serde(flatten)]`.
- **`Instant::duration_since` saturates to zero for an earlier instant.** A window helper
  that filters on `at.duration_since(from) < span` therefore counts everything *before*
  `from` as well. This made a correct pacer look broken.
- **`tokio::test(start_paused = true)` needs the `test-util` feature**, which `features =
  ["full"]` does not include. It is a dev-dependency only, so the shipped binary is
  unaffected.
- **`git checkout <path>` cannot restore an untracked file.** If you break a new file
  deliberately to check a test bites, keep a copy; `git checkout` will silently do nothing and
  a weak grep can look like it worked. It will also throw away in-progress edits to a *tracked*
  file without asking, which is how one part's work was lost and redone.
- **A multi-line search-and-replace stops matching after `cargo fmt`.** fmt rewraps arguments
  and chains, so text copied from before the format run no longer exists verbatim and a script
  that replaces on failure-is-silent semantics does nothing. Assert the replacement happened —
  count occurrences before and after — rather than trusting an exit code.
- **`git add src/foo` does not stage the deletion of `src/foo.rs`.** Check
  `git ls-tree HEAD` after a file becomes a directory. This bites on every extraction.
- Tests attach with `#[path]` whose depth is relative to the source file's nesting:
  `../tests/…` from `src/x.rs`, `../../tests/…` from `src/a/b.rs`, `../../../` from
  `src/a/b/c.rs`. All three appear in the repo and all are correct. Splitting a file into a
  directory changes the depth of every attached test path in it.
- Test modules use `use super::*`, so they see the parent's private imports. Removing an
  import from a source file, or splitting the file, can break its test module and the error
  appears in the test file. `tests/server/http.rs` had to start naming `now_millis`,
  `Duration` and `FEED_SILENCE_LIMIT_MS` itself after the split.
- `cargo build` does not compile `#[cfg(test)]`, so a missing test file only fails under
  `cargo test` or `cargo clippy --all-targets`. Run clippy with `--all-targets`.
- clippy's `inconsistent_digit_grouping` rejects `100_000_00`; write paise as
  `10_000_000`. It caps functions at seven arguments, which is why admission state is
  bundled into `AdmissionState` and dispatch state into `Working`. It also rejects
  `drop(x)` where `x: Copy`, and a `for` loop that maintains its own counter.
- A `watch` receiver's borrow guard must be dropped before evaluation. Clone the `Arc` out in
  one statement; `latest()` in the scheduler exists for exactly that.
- **A pacer ticket whose caller timed out used to spend a token.** The grant is now recorded
  only when the permit is delivered. Any queue that hands out capacity has this shape.
- **An enum variant is exempt from the dead-code lint if serde can construct it.** `Mode::Live`
  is never constructed in `src/`, and clippy is silent only because `Deserialize` is derived.
  Do not read a quiet build as proof that a variant is reachable.
- **Clippy's seven-argument cap decides where state lives, and sometimes for the better.**
  `watcher::scheduler::run` hit eight when the authority was passed in beside everything else;
  moving it onto `Watcher` was both the fix and the right home, and it made the gate testable
  because `Watcher` is what tests construct. The alternative — bundling two unrelated
  parameters into a struct — would have left the gate reachable only through `run`, which no
  test drives.
- **A controlled React input bound to a parsed value cannot be typed into.** If the field
  rejects unparseable text, clearing it re-renders the old value and the next keystroke lands
  inside it. This is not a test artefact; it is what an operator would hit. `TypedInput` in
  `ui/src/components/Field.tsx` is the fix and its effect must not gain a `text` dependency.
- **A zustand selector that builds a value renders forever.** `(s) => s.x?.y ?? []` allocates
  a fresh array per call; the default reference comparison reads every render as a change.
  Select the field and default outside the selector. The symptom is React's "Maximum update
  depth exceeded", which points at the store rather than at the selector.
- **`git rm` is not implied by deleting a file in a script.** Retiring
  `ui/src/panels/Tariffs.tsx` needed `git add -A` to stage the deletion; a plain `git add` of
  the new path leaves the old file tracked.
- **A browser ignores an `@import` that follows any rule.** `styles.css` carried the
  link-status rules above its imports, so an appended `@import "./styles/trade.css"` depended
  on the bundler forgiving it. `styles.css` is imports only; put rules in a file under
  `styles/`.
- **A view field with no reader can be wrong for months.** `ExecutionView.open` was filled at
  recovery and never again, and nothing noticed until a panel read it. When you add the first
  reader of a published field, check who writes it after boot, not only at boot.
- **Re-projecting only today loses an outage.** The first Collector projected today on every
  run and the previous day once at boot; a boot-time outage meant that day never reached the
  database. Any projection that runs on a schedule needs a durable record of how far each unit
  of work got, not an assumption that only the newest unit can be behind.
- **A day-keyed file is not a day-keyed history.** Journals are per day and recovery replayed
  one file, so the reset silently ended every open box's life. If you add another per-day store,
  ask what happens to the rows still in flight at midnight.
- **Playwright is not a declared dependency.** `ui/scripts/shot.mjs` and `e2e.mjs` import a
  local install that `npm ls` reports as extraneous; `npm ci` would remove it. That was chosen
  over a lockfile change for scripts the operator runs by hand — reinstall it if it vanishes.
  Its headless shell must match the linked package's revision (1.63.0 wants
  `chromium_headless_shell-1243`); install it with the package's own `cli.js`, as the console
  manual shows, since `npx playwright` does not resolve from `ui/` (§6dh).
- **Raw control characters inside a JSON string are not valid JSON.** A fixture built with
  `format!` and a literal `\n` inside quotes tests the not-JSON branch, not the branch you
  meant. Build such bodies with `serde_json::json!` so they are escaped.

- **Two agents share one working tree, so commit by path.** On 2026-09-29 the planning agent ran
  `git add <docs> && git commit` while the build agent had its own work staged. The commit
  (`ccd91b8`, labelled docs) swept in 12 of the build agent's source, test and console files and
  was pushed. Commit with `git commit -- <paths>`, which records only those paths, and read
  `git diff --cached --name-only` before any commit.

Carried on 2026-09-24 from the retired `ARCHITECTURE_BUILT.md` §3.7 and §15 and
`SESSION_HANDOFF.md` §9, because nothing in the code or the tests holds them:

- **Dhan returns errors with HTTP 200.** `{"errorCode":"CONSENT_LIMIT_EXCEED",…}` arrives as a
  success status, so a decoder must look for the `{errorType, errorCode, errorMessage}`
  envelope before trusting the status, and must never interpolate the raw body, which can
  carry a token.
- **A Rust file at the top level of `tests/` is its own integration-test crate.** Cargo
  discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper.
- **`pkill -f` kills your own shell** when the pattern also appears in its command line. Use
  `[p]attern`, and measure a process by the pid from `$!`, not by a pattern.
- **`env -u DHAN_API_KEY` does not unset the variable for the engine.** It clears it from the
  inherited environment, which is exactly what lets dotenv fill it from `.env`.
- **Cloudflare Access's Same Site setting must be Lax, never Strict.** Strict locked the
  operator out: the return hop from the team domain is cross-site, so the browser withholds
  `CF_Authorization`. After any cookie change, clear cookies for the console domain and the
  team domain before retesting.
- **Cloudflare's Browser Cache TTL overrides the origin's `Cache-Control`.** At four hours a
  stale `style.css` looked exactly like a broken build. It must stay on Respect Existing
  Headers.
- **The Cloudflare dashboard makes programmatic clicks silent no-ops.** Use the API; where a
  click is unavoidable, dispatch `.click()` in page context.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan or in these documents you found wrong. The
plan has been corrected several times from implementation findings and that is the expected
direction of travel. State what you verified and what you could not. **Do not declare a gate
closed — the operator does that.**

Two habits the operator has asked for by name: when you fix a bug, ask whether it is an
instance or a class and sweep for the shape; and when you add a guard, reinstate the bug to
prove it bites before reporting it as covered.
