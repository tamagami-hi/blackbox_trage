> **Archived 2026-09-29. History, never rewritten.** The master plan as it stood on 2026-09-29 at `c607b36`, word for word: the original design of 2026-09-22 (§1–§20), the question list §0a with every answered row, and the switch analysis §12b–§12c. Section and row numbers are unchanged, so "plan §9" or "row 27" resolves here.
> What is decided now is [decisions.md](../../plans/decisions.md); the living copy of this file is
> [depth-aware-watcher-executioner-and-live-console.md](../../plans/depth-aware-watcher-executioner-and-live-console.md). Where this archive and those differ, they win.

# Depth-aware Watcher, Executioner, and live trade console

Date: 2026-09-22. Repository baseline: `72887ba`. Implementation has since reached `5f1b416`.
Status: implementation plan, not implemented behavior or authorization to place live orders.

> **Status, 2026-09-24.** This is the master plan, and its maths (§7), switch authority
> (§12a–§12d) and phase gates (§18) still govern. It is **not** the record of what is built:
> Phases 1 to 8 are built apart from the Phase 6 adapter, and
> [the handoff](../../plans/phases-5-to-8-handoff.md) §2 and §4 say what exists. The handoff wins where
> the two disagree. §0 and §2 below describe the repository as it stood at Phase 1 and are
> kept as that history.

Sections below carry **LANDED** markers where implementation has overtaken the plan text.
Their absence no longer means unbuilt; the handoff is the authority on that.

## 0. Landed against this plan

| Plan item | State |
| --- | --- |
| §5 tick size and freeze quantity carried by contract state | **Done.** `TICK_SIZE` (paise) and `SM_FREEZE_QTY` (units) parsed, range-validated, carried as `ContractTerms` on every `ContractState`. |
| §5 lot size never silently substituted | **Done within a chain.** A ladder whose contracts disagree on lot or tick is refused rather than taking the first; a contract with an unusable lot or tick is dropped rather than sized at zero. |
| §5 wire prices validated before conversion | **Done on both paths.** The REST spot poll now validates through `to_price_units` as the feed already did, instead of accepting any positive float. |
| §7.1 malformed depth ordering handled explicitly, not trusted | **Done at the decoder.** A Full packet whose bids stop descending or asks stop ascending is refused and counted as `depth_unordered`; the contract keeps its previous book and ages out of liveness. |
| §6 catalog available for re-centring | **Prerequisite done.** The `Catalog` is retained for the trading day instead of dropped after the band, so the full ladder is in memory. Re-centring itself is not built. |
| §18 Phase 0 | **Partial, and materially further on (2026-09-23).** Four contract questions closed from published sources with no live token: the multi-margin string typing, `averageTradedPrice` being a decimal and not the documented integer, the `TICK_SIZE` unit, and the current STT rate. Statutory rates are now operator-editable and carry a derived version. Still open: the §3 assumption table, contract-note verification of the rate card, the contract multiplier, and four margin questions that need a live call. |

Verified on the real 207,159-row master: 118,884 option contracts, unchanged, so the new
strictness drops nothing on current data. 236 Rust tests, 96 console tests, clippy clean.

## 0a. How this plan is being worked, from 2026-09-23

**Questions are collected, not asked.** The operator has asked that open questions be
noted here and raised in one pass **after Phase 7 lands**, rather than interrupting the
build. So work continues past an unknown by taking the conservative reading, recording the
assumption in the section it belongs to, and adding a row to the list below. Nothing in
that list may silently become a default: an unanswered question either has a safe
behaviour that is written down, or it blocks the thing that depends on it.

This does not extend to anything that would place an order or move money. Live enablement
remains a separate explicit action, as §18 has always said.

### Held for the operator, to raise after Phase 7

| # | Question | Conservative behaviour taken meanwhile |
| --- | --- | --- |
| 1 | Is the rate card correct against a real contract note? **Partly checked against Dhan on 2026-09-29.** Dhan's pricing page confirms ₹20 per executed F&O order (charged too on options that expire, are exercised or are assigned), SEBI's 0.0001%, and GST at 18% on brokerage, transaction charges, SEBI's fee and IPFT, as the card has them. Its option-specific rows load behind a tab that is not in the page's source, so they could not be read. | Published rates are used and the console labels them unreconciled: 0.15% STT on sales, 0.03503% NSE transaction charge, 0.003% stamp duty on buys, 0.0005% IPFT. **Still open, with a way to close it:** Dhan's API has no rate table, but its Trade History returns what Dhan charged on each trade, head by head; the engine reconciles the card against it (row 69, docs/plans/next/session-close-and-charges-reconciliation-plan.md §3), so the first live trades close this row. |
| 2 | ~~Does Dhan state a contract multiplier separately from lot size?~~ **Answered 2026-09-29 from Dhan's documentation: no.** The detailed instrument list has `LOT_SIZE` ("Lot Size in multiples of which instrument is traded") and no multiplier column. | `Q = lot_size x lot_multiplier` with multiplier 1 is right. |
| 3 | ~~Must `price` be zero on a `MARKET` order?~~ **Answered 2026-09-25: send `0.0`**, per Dhan's F&O example and official client. | Sent since `2f32733`. |
| 4 | The four margin questions in §9 of the margin document. **Partly answered 2026-09-25:** the request keys are settled; the bucket stays an inferred Non-Trading; premium in `totalMargin` and linearity in width need live calls. | The rotating table runs on the answered keys, labelled unverified. |
| 5 | The §3 assumption table rows still marked Proposed. | Each stays a visible profile choice, never a hidden default. |
| 6 | ~~Is the nine-node runtime graph of §13 superseded by live evaluation, or only deferred?~~ **Answered 2026-09-24: wanted.** | Built in `fd72213` at the top of the right column. |
| 7 | ~~Should the console be able to create a first profile? A fresh box has no `data/profiles.json`, and the Header only lists saved names.~~ **Answered 2026-09-29:** keep as is: the first profile is posted through the API. | Stays. |
| 8 | ~~The blueprint's About page and Spectator/Master mode are in no `.md` document.~~ **Answered 2026-09-29:** keep as is: no About page. | Stays. |
| 9 | ~~Should paper outcomes be announced on Telegram, or only live ones?~~ **Answered 2026-09-29:** keep both, each prefixed with its mode. | Stays. |
| 10 | ~~`0001_init`'s `box_candidate`, `box_order`, `box_fill` and `pnl_day` are empty and superseded by `0002_execution`. Drop them?~~ **Answered 2026-09-29:** drop the four empty tables. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9). |
| 11 | ~~Is at-least-once acceptable for trade notifications? A crash between a send and its cursor write re-sends one notice.~~ **Answered 2026-09-29:** at-least-once stays. | Stays. |
| 12 | ~~`close_by_ist_minute`~~ **enforced 2026-09-24 on the operator's instruction:** entries stop at the profile's close-by or 15:20, whichever is earlier; open boxes keep being watched. `carry_overnight` is still not honoured. **Answered 2026-09-25:** a box passes overnight, never over expiry; at 15:30 the active profile's carry-overnight decides hold or drain, and a box expiring that day is always closed. | **Built in `d264650`:** a session-end drain holds all but the boxes expiring today when the profile carries; a kill or a manual stop closes everything; past close-by a box expiring today is always closed. |
| 13 | ~~`expiry_safety_minutes` is saved but no exit reads it.~~ **Wired 2026-09-24:** a held box inside its window — that many minutes before the 15:30 close on its expiry day, or any time after its expiry — is closed as `EXPIRY_SAFETY` when no profitable reason fired first. | Zero opens the window only at the close, which is the old behaviour. |
| 14 | ~~Paper `Liquidity` is created per box attempt, so two boxes can fill from the same resting units, although the handoff's module table says they cannot. Scope it to the Executioner, and reset it when a contract's book revision changes?~~ **Answered 2026-09-29:** yes: paper fills stop sharing resting units across boxes. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9). |
| 15 | ~~Entry legs accept a Fill in any box state, so a late fill after a zero-residual abort would sit on a box marked flat. Should such a fill move the box to `NeedsIntervention`?~~ **Answered 2026-09-29:** close it at once, with no flag. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9, item 1). |
| 16 | ~~A held or residual box whose contracts are not in today's snapshot is silently dropped from monitoring and unwinding.~~ **Fixed 2026-09-25:** the universe retains every leg of every box still holding exposure, outside the entry ladders. Still open: a held contract missing from the day's instrument master — a series already expired — cannot be subscribed at all. Should the engine refuse to start its day, or only alert? **Answered 2026-09-25:** Dhan squares off expiring positions itself, so a held contract past its expiry is a broker-closed box to reconcile, not an incident. | **Built in `9a9fff2`:** an expired leg raises a reconcile notice, a missing one a problem; neither marks a box flat. |
| 17 | ~~The projection and the telemetry page build order rows from the book's current exit and unwind attempt only. A finished unwind's legs, and an earlier exit attempt's, are lost from `execution_order`. Keep completed attempts, and add the attempt to the key?~~ **Answered 2026-09-29:** yes: keep the finished attempts' order rows. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9). |
| 18 | ~~After a reconnect the console asks `/ready` once, but every frame then sets the link to open, so "engine not ready" lasts about a second. Carry readiness and its reasons in the stream frame?~~ **Answered 2026-09-29:** yes: carry readiness and its reasons in the stream frame. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9). |
| 19 | ~~Quantity awareness prices a fixed `Q = lot size x lot multiplier` at every level; it never adds lots. Should a box be sized up to what the depth can absorb? That changes §7.1's fixed-Q contract. [Stage flow §3.6](../pipeline/stage-flow-pools-and-latency-universe.md)~~ **Answered 2026-09-29:** no: one lot, as configured, while the behaviour is unknown. | Stays: fixed Q. |
| 20 | "One box over the margin excludes its whole underlying": may it be the width form instead — the first width that does not fit excludes itself and every wider width of that underlying and direction, narrower ones stay? It needs margin to rise with width, which the margin document's linearity measurement settles. [Stage flow §3.2](../pipeline/stage-flow-pools-and-latency-universe.md) | Until the rotating table and that measurement exist, a box that does not fit skips only itself. |
| 21 | ~~A residual whose unwind fills nothing is retried after each processed attempt, one at a time, against fresh depth, with no interval between attempts. Pace retries, and after how many attempts should it stop and wait for the operator?~~ **Answered 2026-09-29:** never stop unwinding; alert on Telegram after 5 failed attempts. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9, item 1). |
| 22 | Is the margin calculator really a Non-Trading API (20 a second, no daily cap)? Dhan's support summary says so; the page was unreachable from the build container. | Paced as Non-Trading at background priority (8 a second), labelled `-unverified` at startup. |
| 23 | Are Telegram's limits 4,096 characters a message and 20 messages a minute to a group? The operator remembered "around 4,050". | 4,096 counted in UTF-16 units, 20 a minute, one a second; a burst is merged, long text split. [Telegram notices §5](../telegram/telegram-notices.md) lists the live checks. |
| 24 | ~~Does Dhan refuse market orders on stock options, as Zerodha documents for its own clients?~~ **Answered 2026-09-29:** moot: every order is a limit order, drains on index options included. | **Decided, not built:** index drains still send MARKET (`execution/plan.rs:85`); docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §3.2. |
| 25 | ~~How many ticks of room should an aggressive limit take, and is 100 the right ceiling? The ceiling only guards against a typo; Dhan's limit price protection rejects a limit outside roughly ±40% of the last price for premiums above ₹50.~~ **Answered 2026-09-29:** plain LIMIT, 0 aggressive ticks. The 72 orders of 2026-09-25 were an unwind resending a stale limit, not aggressive limits, and have been fixed since `dev.320`. | Stays; docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §7. |
| 26 | ~~Should the sells wait for the buys to *fill*, not just to be sent?~~ **Answered 2026-09-29:** yes: **hedge-first**. Both buys go first; the sells go only once the buys are confirmed filled. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §2); replaces buy-first dispatch and the leg gap. |
| 27 | ~~A box whose four legs fill but whose net from the fills misses the entry gate: hold it or unwind it?~~ **Answered 2026-09-25:** it is missed, and whatever the broker executed is unwound at once. | Built in `b076d05`: journalled as Aborted with every filled leg as residual and the detail "missed: …", then the watcher unwinds it at market. A net equal to the gate establishes. |
| 28 | ~~Does a per-unit rate multiply the lot or the whole box?~~ **Answered 2026-09-25:** the operator trades one lot, whose size differs by underlying, so the rate multiplies that lot size. | Rate × lot size × lots, with lots set to 1 and shown as "lots per box". |
| 31 | Retrying a leg that could not fill during an entry (operator, 2026-09-25; live-order-cycle §3a). How many attempts per leg, and which `omsErrorCode` / `ReasonDescription` values count as "could not fill"? Dhan does not document them. | Built as G4.6 in `f4feaff`: retry only while the recomputed net holds `execution.retry_percent` (90 in the operator's example) of the expected net, capped by `execution.retry_attempts`, with no default for either; only `EXPIRED`, unrequested `CANCELLED` and `DH-904` are retryable until a live capture lists the rejection codes; a network error or timeout is read over REST, never retried blind. |
| 30 | ~~A percentage of what?~~ **Answered 2026-09-25:** the share of the box's expected net at the signal that its live P&L still holds. With ₹1,000 expected, a poll at 80% reads the legs at ₹800 and a rewind at 10% reverses the box at ₹100; the rewind sits below the poll. A leg the broker rejects rewinds at once. | Validated and shown since `49850f2`; enforced since `b9e1d98`: the watcher prices a box with a working live leg each pass, sends one status read per crossing of the poll share and one rewind at the rewind share. |
| 32 | The Live Order Update socket's endpoint and login message. Nothing in the repository records them. | Built against `wss://api-order-update.dhan.co` with `{"LoginReq":{"MsgCode":42,"ClientId","Token"},"UserType":"SELF"}` and `Type: "order_alert"` messages, as Dhan's Python client uses them. The constant is `ORDER_STREAM_URL_UNVERIFIED`, and an open failure names it. Paper never opens the socket; postbacks and REST reads cover it until one live session confirms it. **Probed 2026-09-25 on algo_engine_2** with `--order-stream`: HTTP 101, the login sent, and the socket still open 15 s later with no message. The endpoint exists and did not refuse the session; the first live order's update is the proof. **Settled live 2026-09-25:** the first live box streamed `{"Data":{…},"Type":"order_alert"}` with camel-case keys (`orderNo`, `txnType`, `status`, …), not the documented capitals; the reader takes both. |
| 33 | ~~When does Dhan start squaring intraday F&O positions off?~~ **Answered 2026-09-29.** Dhan's support page: intraday index and stock derivatives at 15:25, equity cash at 15:10, since NSE's closing auction session began. **The operator's close, as finally decided that day:** no new entries after 15:10, every box closed by 15:20 (rows 67, 68). It replaced a 15:00 close recorded an hour earlier. | **Decided, not built** (docs/plans/next/session-close-and-charges-reconciliation-plan.md §2). `DHAN_INTRADAY_SQUARE_OFF_MINUTE` becomes 15:25, so an intraday close-by of 15:20 validates. Until then the operator can set the close-by to 15:10, which is earlier than decided and never later. |
| 34 | Which `omsErrorDescription` / `ReasonDescription` texts mean "could not fill" and which mean a refusal? Dhan lists none. | Built from common exchange and RMS wording as `COULD_NOT_FILL_UNVERIFIED` and `REFUSED_UNVERIFIED`; a refusal outranks a fill phrase, and an unrecognised reason is read back, then rewinds. Adjust from the first live rejections. |
| 35 | Does the engine's book, or Dhan's data itself, differ from the exchange at the moment a box is detected? Probes on 2026-09-25 found Dhan's socket matching its REST quote at 4,730 contracts, and the engine's path reads correctly, yet live IOC orders did not fill at prices both showed. | Built on the conservative reading: every order is confirmed on Dhan's quote, an aborted entry refutes its unfilled legs, and unwinds escalate a tick per attempt. Settle it with a same-second comparison of a freshly detected box while entries are allowed. |
| 36 | ~~A pasted checklist (2026-09-25) asks for hedge-first execution (both buys confirmed filled before either sell), a freshness and cross-leg timing check, and entry permission rechecked just before the broker POST. The first reverses the 2026-09-24 decision that buy-first means dispatch order; the second reverses "no age-based rejection".~~ **Answered 2026-09-29:** hedge-first **yes** (row 26); the freshness bar **no**, because Dhan's quote confirmation covers it; the permission recheck is already built. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §2). |
| 37 | ~~Partial entry (operator, 2026-09-28): retry the failed legs while the box still qualifies, rewind when it disappears, and rewind at once if the filled legs lose more than the expected net. Is "qualifies" the entry gate or breakeven; is the loss the cost of unwinding the filled legs now; is the limit 1× the expected net; does `retry_attempts` stay as an outer cap; does it act in paper and on a drain?~~ **Answered 2026-09-29:** all seven decisions, and the pause question, made. | **Decided, not built** (docs/plans/next/partial-entry-retry-and-loss-failsafe-plan.md §6). |
| 38 | ~~A live Trade Telemetry page: mark on the feed or Dhan's quote; show realised, unrealised and their sum; keep session history under the live opportunity table?~~ **Answered 2026-09-28:** mark on the feed's touch; show realised, unrealised and their sum per mode; **no** session history in the opportunity table (the completed trades table covers it); newest rows first in every time-ordered table. | **Built 2026-09-28** in `8d1a060`, `0b97a61`, `33ae443` and `a33808d`; handoff §6s. Two departures: a box short of headroom is filtered before it is priced, so it cannot be a row, and the empty reason names the block instead; a seventh status, entries stopped, was added. Spec moved to `docs/completed/telemetry/`. |
| 39 | ~~A manual exit per open trade: bypass the minimum hold; offer "exit all"; the profile's order type or MARKET?~~ **Answered 2026-09-28:** a forced `MANUAL` exit that skips the minimum hold, uses the profile's order type (never MARKET), and no "exit all" button. | **Built 2026-09-28** in `aea73ef`; handoff §6s. One departure: a merit reason still outranks a forced one, as for a drain, so a box that would have closed on `PROFIT_CAPTURE` journals that, not `MANUAL`. |
| 40 | ~~REST pacing and refusal fixes (operator, 2026-09-28, after five 429s from Dhan's quote): background permits count against the category's total; a guard on the Quote window; a pause after a 429; a box refused on exact margin held until headroom covers it; one quote per batch of waiting commands.~~ | **Built 2026-09-28** in `6296ce9` (A), `5432f17` (B), `7fc0788` (C), `e814cf5` (D) and `95bb4b9` (E); handoff §6u. The decided values all hold: a 200 ms Quote guard, a 5 s pause (`-unverified`), a 2 s bound on the stage's wait for a quote permit, 250 boxes per batch, a held exact figure lasting `margin.refresh_seconds`. Four departures: the total-cap guard needs a burst rather than sustained interleaving; the evaluator takes `now` on `AdmissionState` because clippy caps seven arguments; `quotes::parse` returns the books it could read instead of failing the whole call (row 46); only the pre-trade stage's 429 gets an activity note naming the pause, the rotation and fund reads keeping their own failure notes. Brief moved to `docs/completed/pacing/`. Evidence: `docs/reports/2026-09-28/quote-429s-and-margin-refusal-loop.md`. |
| 41 | ~~Should a 429 on the Order category (`DH-904`) pause order placement too, as part C pauses quotes and margin calls?~~ **Answered 2026-09-29:** no: keep treating `DH-904` as a retry; orders are not paused. | Stays. |
| 42 | ~~Margin Sense's one-lot estimate, measured alone, ran under the exact figure measured with positions and orders by at least 20% to 88% on 2026-09-28, the day before expiry. Why, and should an exact figure correct the table?~~ **Answered 2026-09-29:** first record Margin Sense's estimate and its age beside every exact figure; the pad option stays, at 100 (none) for now. | **Decided, not built** (docs/plans/next/margin-checks-and-selector-interval-plan.md §7). |
| 43 | ~~The selector's minimum interval (operator, 2026-09-28): derive it from how long Margin Sense takes to cover every box in the band. Margin calls are Non-trading, 20 a second; send 20, add a 100 ms gap before the next 20, and make the total the least interval the profile may set.~~ **Answered 2026-09-29:** the minimum counts only the boxes a re-centre adds; Margin Sense gets 16 of the 20 calls a second, with 3 reserved and 1 left free (the reading is confirmed in row 54); enforced when running and shown in Trade Controls; the 60 s maximum unchanged. | **Decided, not built** (docs/plans/next/margin-checks-and-selector-interval-plan.md §7). |
| 44 | ~~Broker updates pass through the one-at-a-time pre-trade stage and the same 32-slot command line as entries; a full line drops them. Should order-stream updates bypass the stage?~~ **Answered 2026-09-29:** yes: build the bypass. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §9, item 1). |
| 45 | ~~Two order-desk tests (`a_placement_that_never_reaches_the_broker_is_unknown_not_refused`, `a_cancel_withdraws_the_remainder_and_reports_it_cancelled`) failed together once in a full run on 2026-09-28. Is it a real race in the desk, or a test-harness one?~~ **Answered: the harness.** The first test bound `127.0.0.1:0` and **dropped** the listener, expecting the port dead; the cancel test's `mock_dhan` binds `:0` too and Linux hands out 32768–60999, so it can be given that port, accept the placement, and record a POST it never expected. | **Closed 2026-09-28** in `6d44bc9`; handoff §6x. Reproduced deterministically in a scratch test, which came back `Accepted { order_id: "112111182198", stated: Known(Pending) }` where `Unknown` was asserted, then fixed by holding the port open with a task that accepts and drops each connection. `cargo test --offline dhan::orders` ran 200 times clean. Nothing in the desk changed. Swept the class: the four other tests binding `:0` keep and serve their listener. |
| 46 | `quotes::parse` now returns the books it could read, absent the ones Dhan left out or that are unusable, so a bad id refuses only the commands needing it (row 40, part E). Is refusing per command the right contract everywhere, or should some caller still fail whole? | Open, and untested elsewhere because the pre-trade stage is the only caller of `quotes::depths` today. A second consumer — an order-read path, or a monitor marking on Dhan rather than the feed — has to decide whether an absent book is a refusal or an error. **Narrowed 2026-09-28** in `97d0d42`: `parse` now keeps **why** each contract was unusable, and `Quotes::why_not` tells a crossed or unusable book ("Dhan's book for 96649 is out of price order") from one Dhan left out, so whoever answers this has the cause to decide on rather than a single silent absence. |
| 47 | ~~Drop the per-entry exact margin check (operator, 2026-09-28)? Margin Sense caches every box, a re-centre would refresh it, the executioner would settle differences from postbacks, and the difference is expected to be small.~~ **Answered 2026-09-29:** keep the check. | Stays; row 49's hold depends on it. |
| 48 | ~~Measure the exact margin at the same time as the quote, at the feed's limits, instead of after it (proposal F, 2026-09-28)? And how is the buy legs' premium difference covered: a higher pad, or a re-measure beyond a set amount?~~ **Answered 2026-09-29:** yes. The premium difference: re-measure whenever Dhan's quoted buy limits raise the premium above the feed's (answered the same day). | **Decided, not built** (docs/plans/next/margin-checks-and-selector-interval-plan.md §7). |
| 49 | ~~An entry whose exact margin cannot be measured (a 429, a pause, a timeout, an error): send it on Margin Sense's estimate, as built since `0.1.1-dev.320`, or hold it back?~~ **Answered 2026-09-28: hold it back.** | **Built 2026-09-28** in `7886cf8`; handoff §6x. Refused and held in paper and live alike — until the pause ends after a 429 or no permit, and for `FAILED_RETRY_MS` (60 s) after any other failure — carried on `Refutation.until_ms`. `QuoteRefusal.unquoted: bool` became `Because { Price, Unquoted, MarginUnmeasured }`, and `entries_margin_unmeasured` is counted and shown apart. Two tests that asserted the old "enters on its cached margin" behaviour were changed with it. The estimate ran 20% to 88% under the exact figure on 2026-09-28 with the pad at 100, and row 47 kept the check for that reason. |
| 50 | ~~Hedge-first (row 26): how long to wait for a buy's fill before reading it back from Dhan?~~ **Answered 2026-09-29:** no separate timer. Stage 2 starts once both buys are confirmed, whatever the outcome; a buy that did not fill is the partial-fill case, retried; an unconfirmed buy stays governed by the poll and rewind shares. | **Decided, not built.** |
| 51 | ~~Hedge-first, stage 2: send the sells at once at the entry quote's limits, or re-quote them first (up to 1.2 s slower)?~~ **Answered 2026-09-29:** at once, at the entry quote's limits. | **Decided, not built.** |
| 52 | ~~Should exits walk the book on the entry's `depth_pad_percent`, as entries do?~~ **Answered 2026-09-29: the exit's own depth rule is approved, with `exit_depth_cover` at 2.** A merit exit is decided on Dhan's unpadded walk at the held quantity, and goes only when every closing leg's book holds twice the quantity within the levels walked; each limit sits at the level that twice the quantity reaches, with the floor re-checked there. Forced exits never wait. | **Decided, not built** (docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md §3.2, item 2; step 5 of the combined order, docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §8). The 2 is the operator's profile value, with no code default. |
| 53 | ~~With the entry gate at Dhan's quote as the retry floor (row 37), remove the `retry_percent` share and its validation chain, or keep it as a second floor?~~ **Answered 2026-09-29:** keep `retry_percent` as a second floor; a retry needs the entry gate and the retry share both to hold at Dhan's quote. | **Decided, not built.** |
| 54 | ~~Margin Sense's share, read from "keep it 16, and keep 1 free space": 16 of the 20 calls a second, 3 reserved for exact margins, fund reads and login, 1 left free. Correct?~~ **Answered 2026-09-29:** yes, that reading is right. | **Decided, not built.** |
| 55 | ~~Dhan's 20-level depth websocket (50 instruments a connection) for open boxes' legs, and whether its connection counts against the market feed's five.~~ **Answered 2026-09-29:** yes, open boxes' legs tracked tick by tick. | **Built 2026-09-29 in `43696c2`** (handoff §6aa): open boxes' legs on at most 3 depth connections; marks walked on 20 levels when all four legs have a live book. Whether the depth socket shares Dhan's five is row 58. |
| 56 | ~~Proposal: put the boxes nearest to qualifying on the 20-level feed, with a metric for "near".~~ **Answered 2026-09-29: build it**, with **two-stage evaluation**: a box qualifying on the 5-level feed is evaluated again on the 20-level book before it reaches Dhan's quote. | **Built 2026-09-29 in `a9ce7c5`** (handoff §6aa): stage 2 behind `twenty_level_confirmation` (row 59); near rows and the watchlist from `near_percent` and `near_linger_ms` (row 60). |
| 57 | Is the 20-level feed truly tick by tick? Dhan says "streamed real-time" and "sent … in real-time as the market moves", but not "tick-by-tick" as it does for the main feed. | Open. **Metric 1** answers it (decided 2026-09-29, row 64; docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §4.1): updates a second, touch changes, touches missed each way, and the depth feed's lead, per contract on both feeds. Dhan labels the depth header's sequence "to be ignored", so it cannot count gaps. |
| 58 | Does the order-update socket count toward Dhan's five websockets, alongside the main feed and the depth connections? | Open. The engine caps depth connections at 3 and sheds one on any 805 (docs/completed/depth/twenty-level-depth-and-core-split-plan.md §3). **Found 2026-09-29:** the order-update socket is open during live trading, so if it counts, live trading holds five sockets with no spare. Row 63 counts it (answered). The depth probe, approved on 2026-09-29 (row 66, docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §7), answers this with the engine stopped. |
| 59 | A box that passes stage 1 but has no 20-level book on its legs yet: wait for one, or go to the quote on the 5-level evaluation alone? | **Built behind a switch** (`a9ce7c5`): with `twenty_level_confirmation` on, a pass with no 20-level book waits; saved profiles load with it off, so a depth feed that turns out not to carry options cannot stop every entry. The operator turns it on after a live run. |
| 60 | ~~The "near" watchlist's values: `watcher.near_percent` (80% was the example) and `watcher.near_linger_ms`.~~ **Answered 2026-09-29: 80% and 3,000 ms.** | Operator-set in the profile, in Trade Controls' "20-level depth" group; no code defaults. The settings exist since `a9ce7c5`. The server's `0.1.1-dev.329` predates them, so they take effect once a build carrying them is deployed and the profile is saved with them. |
| 61 | ~~The core split: pin the trading runtime to cores 2–3 and the background to 0–1, and raise the trading threads' priority with `SYS_NICE`?~~ **Answered 2026-09-29 (operator): no pinning; set priority instead.** Two runtimes stay; the background runtime's threads run at nice +10, the trading runtime's at 0. Nothing is raised above normal, so `SYS_NICE` is not needed; no real-time scheduling. Container weights (compose `cpu_shares`) stay the operator's deploy setting. | **Built 2026-09-29** in `9d2b206`; handoff §6ac, plan §6 in `docs/completed/depth/`. One departure: the target is relative to the nice the process started at, so a container's 0 and 10 hold while a process started niced keeps the same 10-point gap instead of losing it to a raise that would need `SYS_NICE`. The startup line reads both values back from the threads. |
| 62 | ~~Blue/green depth sockets (operator's proposal): two sockets serve the 20-level data while two more are prepared with the next list and replace them, for no gap.~~ **Answered 2026-09-29: dropped.** A subscription change on an open socket leaves the other contracts streaming, so there is no gap to remove; a blue socket adds a handshake; four depth sockets and the main feed leave no spare before Dhan drops the main feed; capacity halves. Instead: warm sockets, contracts that stay on their socket, and failover of open boxes' legs. | **Decided, not built** (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §2, §3). |
| 63 | ~~Until row 58 is answered, count the order-update socket while it is open, so the engine never holds more than four websockets: two depth sockets during live trading, three otherwise?~~ **Answered 2026-09-29: count it, in a budget of one main feed, three depth sockets and one order-update socket**, Dhan's five. Three depth sockets are enough, because opportunities are scarce in the ATM ±1 band, which is not widening to ±2. | **Decided, not built** (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §3.3). The engine never opens a sixth. A socket lost without a clean close counts for 40 s, Dhan's ping timeout: a depth socket waits it out, and the main feed or order socket closes a depth socket before reconnecting inside it. If the probe shows the order socket does not count, the wait falls away. |
| 64 | ~~Measure whether the 20-level feed is real time, and whether it agrees with Dhan's quote?~~ **Answered 2026-09-29: yes, both, shown on Trade Controls "in appropriate places".** Metric 1 in the "20-level depth" group and on the engine report's Feed card; metric 2 in the same group and in Live evaluation, beside the quote's refutations. | **Decided, not built** (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §4, §5). |
| 65 | Trust the 20-level book in three steps: (1) turn on `twenty_level_confirmation` after a live session shows option books; (2) for a listed box with four live books, the 20-level evaluation decides alone, the quote still gating; (3) skip Dhan's quote for such boxes, with limits from the 20-level walk. | **Steps 1 and 2 decided 2026-09-29; step 3 open**, the operator's call on metrics 1 and 2, and not built until asked. Step 3 reverses "Dhan's REST quote prices every order" and "order limits come from Dhan's REST quote"; exits and unwinds keep their quote (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §6). **L1, agreed 2026-09-29:** the metrics come from a small live test that the operator runs and turns live trading on for; when is the operator's call. |
| 66 | Does Dhan close a depth socket that carries nothing, and does it send a contract's book at once on subscribe? ~~And should a credential-using `--depth-probe`, run by the operator with the engine stopped, answer these and row 58?~~ **The probe was approved on 2026-09-29.** | Open until the probe runs (docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md §7). It also checks that row 63's budget holds for a minute with no 805. Warm sockets keep one contract subscribed only if Dhan closes an empty socket. |
| 67 | ~~NSE has closed equity derivatives at **15:40** since 2026-08-03, alongside the cash market's new closing auction session. The engine's session still ends at 15:30. Move the session end to 15:40?~~ **Answered 2026-09-29: no need.** Trading ends by 15:20, anchored to Dhan's 15:25 square-off rather than the market's close. | **Decided, not built** (docs/plans/next/session-close-and-charges-reconciliation-plan.md §1, §2): the engine's own stop stays at 15:30; the console's market label shows NSE's 09:15–15:40. |
| 68 | ~~The close-by stops new entries and starts closing every box at the same minute. Stop new entries some minutes before the close-by?~~ **Answered 2026-09-29: yes.** No new entries after 15:10; every box closed by 15:20. | **Decided, not built** (docs/plans/next/session-close-and-charges-reconciliation-plan.md §2): a new profile setting for the entry stop, at or before the close-by; saved profiles load it equal to their close-by. A box already open keeps its retries, unwinds and merit exits until the close-by. |
| 69 | ~~Does Dhan provide the charges table through its API? If so, use Dhan's official rates (operator, 2026-09-29).~~ **Answered from DhanHQ's documentation:** no rate table. The single-order margin calculator estimates brokerage for one order; Trade History (`GET /v2/trades/{from-date}/{to-date}/{page}`) returns what Dhan charged on each trade: `brokerageCharges`, `stt`, `exchangeTransactionCharges`, `sebiTax`, `stampDuty`, `serviceTax`. | **Decided, not built** (docs/plans/next/session-close-and-charges-reconciliation-plan.md §3): pricing stays on the card of published rates; after each live box and after 15:30, the card is reconciled against Dhan's charges per order, shown on the "Statutory charges" panel with the rate Dhan's charges imply. The engine never rewrites the operator's card. |
| 29 | Arm counts, detections and missed boxes now cover only widths Margin Sense admits, because it filters before the Watcher prices. Is the lost comparison data on unaffordable widths acceptable? | Accepted as the operator's ordering; a filtered box is counted by reason instead. |

Decided and landed during the audit that produced `5f1b416`, **not present in this plan**:

- **A minimum days-to-expiry filter**, `MIN_DAYS_TO_EXPIRY = 1`: nothing may expire on the
  trading day itself. **Since 2026-09-25 it is the profile's `selector.min_days_to_expiry`,
  counted in trading days, 1 to 30, defaulting to 1 for profiles saved before it existed.** 210 of the 215 underlyings are physically settled stock options and
  the engine always holds the front expiry, so a box entered on a same-day expiry becomes a
  delivery obligation hours later. This plan treats settlement only as a holding-policy
  question in §7.3 and never as a universe filter. Raising the constant is the lever if the
  pre-expiry margin ramp also needs avoiding.
- **A timeout and retries on the instrument master download**, which had neither, so a hung
  connection would have blocked the trading day with no failure and no retry.
- **Telegram announcements** for the download, the built universe and the live feed.

Also landed in `3525d82`, again outside this plan: a 15 s keepalive ping and a park between
the 15:30 market close and the 15:43 feed close, replacing a reconnect loop that re-sent all
51 subscribe messages each time; 50 ms spacing between those messages against a rate limit
still listed as unverified; the option-subscribe stage now holding at sent and completing on
the **first routed packet** rather than on a successful send, with the Telegram notice moved
with it; security ids validated as `i32` so an id that cannot route is rejected where it is
counted; negative 32-bit wire quantities counted rather than silently zeroed, while 16-bit
quantities are read unsigned because reading them signed clamped a 40,000 unit trade to none.
`first_live_spot`/`first_live_book` are now gated on the coverage counters, which bounds a
scan that otherwise walked all 4,730 contracts on every frame when depth never arrived.

Still open and **not** addressed anywhere: the §3 assumption table, tariff verification, a
timed broker round trip, and the 55-slot subscription ceiling that binds once roughly 13
concurrent boxes hold legs outside a re-centred band.

`TICK_SIZE` is read as paise, a unit Dhan does not document. The range guard is what
protects that assumption, and it must be confirmed before any order is priced from it.

## 1. Objective and controlling decisions

Continue from the working Dhan WebSocket subscription, decoder, and retained option
state. Build a fast Rust box evaluator, separate asynchronous execution/recovery,
background margin intelligence, durable trade collection, and the two-column live
control/pipeline page supplied by the user.

User decisions that override older reference documents:

- Watcher evaluates a consistent immutable snapshot. Scheduling is **event-driven
  with a minimum interval floor and a heartbeat ceiling**, not a fixed period. A
  capture is requested when the feed applies relevant updates, coalesced until the
  floor elapses, and forced at the ceiling so time-dependent predicates still fire on
  quiet books. Floor and ceiling are configurable; proposed defaults 2 ms and 50 ms,
  to be set from measured `frame_interval` rather than chosen. Free-running (capture
  immediately after every evaluation) was considered and rejected: with the scan as
  the binding constraint it has the same latency profile as a tick equal to the scan
  duration, while pinning a core on a two-core burstable host. Feed ingestion
  continues independently.
- Retain latest values for instruments that do not update. Instrument inactivity or
  time since last update alone is **not** a rejection condition. About 950 instruments
  updating per second out of roughly 4,945 is not itself an integrity failure.
- Evaluate the requested quantity across all five depth levels, separately for each
  of the four legs. No level-one-only whole-lot requirement.
- **Entry profitability is authorized only by expected net edge meeting Entry Gate.**
  Gross edge is an intermediate calculation, never an alternative entry trigger or
  an independently configured entry threshold. Other validity/admission checks still apply.
- Watcher has **no HTTP, broker, database, filesystem, Telegram, or synchronous logging
  calls**. Box-versus-broker price/P&L delta belongs exclusively to Executioner.
- Fixed configured lot multiplier, initially 1. Do not silently resize a candidate.
- **Buy-first means dispatch order, not confirmed fills.** All four legs go out
  concurrently in one batch with the two buys sent first; nothing waits for an ACK or a
  fill before the sells leave. This overrides the earlier reading in §3 and §10. The
  accepted risk is explicit: if a buy leg is rejected or goes unfilled while the sells
  fill, the account holds naked short options and their margin, and §10's recovery path —
  which may reduce exposure at a loss and must not wait for a profitable exit — is what
  covers it.
- **Quantity awareness is the independent variable in a measurement, not only a control.**
  Every evaluation computes both arms over the same snapshot: touch-only, meaning level
  one with no quantity sufficiency, and depth-aware, meaning fixed Q walked across five
  levels. Both opportunity counts are recorded, so the comparison is free of the
  market-condition confounding that two separate sessions would carry. Only the configured
  arm may authorize an entry; the other arm is measurement and must never reach admission.
- **Authoritative margin is a hard block, not a filter.** When committed margin leaves less
  than a candidate needs, the Watcher stops proposing entries entirely; it continues to
  monitor open boxes and to signal exits. Margin is released only when Executioner confirms
  a close, never on dispatch and never on an unresolved outcome. At a budget that fits one
  box the duplication control is moot and at most one box is ever in flight, which is also
  why increasing the authoritative margin as realised profit accumulates exists.
- **The first live trades are the only round-trip measurement there will be.** At most one
  to five boxes, eight to forty order calls in total, so per-leg dispatch, ACK and fill
  timings must be instrumented before the first order is placed. There is no second chance
  to collect them, and the slippage allowances remain unconfirmed profile inputs until
  they do.
- Preserve long/short toggles, ±1/±2/±3 bands, quantity-awareness control, execution
  controls, profiles, and Save/Reset/Apply semantics from the latest drawing.
- Preserve planned latency placeholders until their real measurements are wired.
- Opportunity Sensor is excluded from this implementation.
- Optimize for measured performance without bypassing correct money arithmetic,
  coherent snapshots, order ownership, or recovery.

The requested UI reference is retained at
[Trade controls and runtime pipeline](../../plans/assets/trade-controls-runtime-pipeline.png).
The drawing is a functional layout, not a demand to reproduce tiny handwritten text.

**The drawing is stale in one place, confirmed by the operator.** Its Margin Sense node
says that component "also calculates the entry fee and exit fee for each box." It does
not and must not. Charges are local, synchronous and versioned, because they sit inside
the Watcher's expected-net gate, and they already exist in `src/strategy/fees.rs`. Margin
Sense owns the asynchronous margin and funds calls only. Read §7.4 and §9 over the
drawing wherever the two disagree.

## 2. Repository starting point and reconciliation with older material

*The repository as of the 2026-09-22 baseline. Several of the files named here have since
become directories; the layout in `README.md` is current.*

| Existing area | Verified starting point | Build on it |
| --- | --- | --- |
| `src/dhan_api/dhan_ws.rs` | Connects, subscribes Ticker spots/Full options, decodes, applies updates, records cadence. | Add bounded snapshot publication without putting evaluation in the receive loop. |
| `src/dhan_api/feed_packets.rs` | Typed quotes, five-level depth, explicit absent prices, partial supplemental payloads. Since `5f1b416` also refuses an out-of-order book. | Keep decoder and full retained fields. |
| `src/market_data.rs` | Underlyings, strike pairs, contract records, route map, generations, activity/book/spot aggregates. Since `5f1b416` each contract carries `ContractTerms` (lot, tick, freeze). | Extract coherent calculation snapshot and metadata versions. |
| `src/server/engine.rs` | Builds universe, runs/cancels feed cycles, resets daily. Since `5f1b416` retains the day's `Catalog` and announces stages over Telegram. | Add supervised runtime integration; do not put execution ownership inside its cancellable cycle. |
| `src/execution/` | Raw postback journal only. | New order planner, reducer, broker adapter, admission, replay, paper execution. |
| `src/control.rs` | Five persisted global booleans; no strategy profiles. | Extend with a separate versioned strategy-profile model and precise operational commands. |
| `src/server/state.rs` | Console snapshot and capabilities; `execution_built: false`. | Publish runtime summaries and enable capabilities only when genuinely implemented. |
| `src/storage/` | Activity journal, telemetry drain, PostgreSQL support. | Add recoverable execution evidence and idempotent trade projections. |
| `src/metrics/latency.rs` | Frame/sweep rings and future metrics. | Wire actual scan/execution measurements, retain distinct semantics. |
| `ui/src/pages/EngineMasterControl.tsx` | Operational grid with existing telemetry. | Add controls-left/runtime-graph-right workspace while retaining diagnostics. |
| `ui/src/panels/TradingEngine.tsx` | Placeholder fields, hardcoded paper, readiness from startup stages. | Replace with backend-owned mode, trading readiness, and actual runtime data. |
| `ui/src/flowchart/Flowchart.tsx` | Startup SVG pipeline. | Preserve startup view; add a separate continuous engine graph. |

Current dependencies already include Tokio 1.53.1, reqwest, serde, axum,
tokio-tungstenite, tokio-postgres, and mimalloc. Rust edition is 2024. Release enables
fat LTO, one codegen unit, stripping, and x86-64-v3. UI uses React 19, TypeScript,
Zustand, Vite, and plain CSS/SVG. Do not add duplicate infrastructure by default.

Current session times are 09:15–15:30 trading, 15:43 feed close, and 15:45 reset.
Login/universe/feed preparation already exists. The user drawing's “stops at 15:30”
must not mean deleting unresolved execution state or assuming positions are flat.

The older architecture, progress and session documents this paragraph once warned about
were removed on 2026-09-24; the handoff's §1 says where what was still true now lives.
`docs/reference/arbitrage-engine/` describes an earlier TypeScript
system, not working Rust modules. Its formulas are reference material; its MongoDB,
Kite endpoints, one-lot touch gate, update-driven scan preference, age cutoffs, and
historical gross prefilter are not automatically migration requirements.

Relevant references:

- [Retained market-state handoff](../../reference/dhan/websocket-market-data-and-option-state.md).
- [Dhan execution API reference](../../reference/dhan/dhan-order-execution-api.md).
- [Entry/exit strategy](../../reference/arbitrage-engine/box-arbitrage.md).
- [Calculation, fee, and margin reference](../../reference/arbitrage-engine/market-data-calculations-and-margin.md).
- [Worked mathematical explanation](../../reference/arbitrage-engine/ARBITRAGE_ALGO.md).

Before coding, reread current HEAD and relevant instructions. Preserve unrelated
work. Update conflicting architecture/progress descriptions only after implementation.

## 3. Requirements and explicit assumptions

The mathematical definitions below are fixed. Values not confirmed by the user must
remain visible profile choices or proposed defaults, not hidden guesses.

| Decision | Plan treatment |
| --- | --- |
| Entry Gate | Rupees of expected net for the complete configured-size box, matching reference semantics generalized beyond one lot. Confirm UI units before activation. |
| Safety buffer | Whole-box rupee deduction from entry expected net; not margin or a realised fee. |
| Slippage input | **Decided: both allowances are kept.** Entry and exit slippage are each deducted from `N_detected`, matching the reference, and each is separately configurable under one “Slippage” group. The drawing's single field is a layout choice, not a decision to apply one number twice; if one input drives both, the UI says so. The post-fill rule is unchanged and is a different question: `N_entry` drops the entry allowance because the actual deterioration is already inside `D_filled`, so keeping it there would be the double count the reference's own TASK 1 exists to remove. |
| Margin P&L adjustment | Proposed: realised net gains/losses since a recorded budget baseline, including abort/unwind costs; no unrealised compounding. |
| Duplication | Proposed: multiple distinct boxes per underlying versus one active/in-flight box per underlying. Repeated same-box entries remain blocked until resolved; pyramiding requires explicit agreement. |
| Reset | Proposed: restore selected profile's last saved values in the draft; not factory defaults or live-state rollback. |
| Quantity awareness OFF | **Decided:** OFF evaluates on the touch alone with no quantity sufficiency, which is the control arm of the comparison. Depth awareness is meaningless without it, so the one switch governs both. Both arms are computed every pass regardless of the switch; the switch selects which one may authorize an entry. Never invent available liquidity or quietly label a touch estimate depth-qualified. |
| Buy-first ON | **Decided, overriding the earlier proposal:** concurrent dispatch of all four legs with the buys sent first. Not confirmed fills, not sequential ACKs. Matched quantity/lot rules stay explicit, and the naked-short window this accepts is covered by recovery, not prevented. |
| Partial-unwind OFF | Bounded completion/reconciliation, not indefinite neglect. Set entry deadline, retry bounds, and eventual residual policy before live enablement. |
| Order validity | Add explicit DAY/IOC choice under order settings; neither guarantees complete box execution. |
| Live OFF | Preserve existing session lock initially; changing mode cannot convert existing live exposure to paper. Kill stops admission and initiates defined recovery. |
| Product | Explicit `MARGIN` versus `INTRADAY`, consistent across the four legs; holding policy cannot silently change it. |
| Normal exit controls | Add an expandable exit-policy group for exact reference rules; the drawing omits their values. |
| Market order selection | Preserve UI enum. Do not imply calculated leg price limits apply to MARKET. Confirm actual Dhan segment/product behavior and define separate permission/policy. |

Confirmed initial defaults: heartbeat ceiling 50 ms, lot multiplier 1, authoritative margin
source entered budget. Historical thresholds, tariffs, chase ticks, liquidity haircut,
timeouts, and exit times are not newly approved defaults. Show unconfigured/invalid
status until required settings are complete. Profile schema validates ranges and units.

## 4. Ownership and process architecture

```mermaid
flowchart LR
  Feed[Dhan feed + decoder] --> Owner[Market-state owner]
  Owner --> Snap[Immutable 50 ms snapshot]
  Selector[Selector + universe metadata] --> Snap
  Margin[Margin Sense: asynchronous cache] --> Snap
  Config[Applied profile revision] --> Snap
  Exec[Executioner + authoritative positions] --> Snap
  Snap --> Watch[Watcher: pure local evaluation]
  Watch --> Proposals[Bounded proposals]
  Proposals --> Exec
  Exec <--> Broker[Dhan orders and reconciliation]
  Exec --> Durable[Durable execution journal]
  Durable --> Collector[Collector + projections]
  Collector --> DB[(PostgreSQL)]
  Collector --> Telegram[Telegram notifications]
  Owner --> UI[Coalesced console state]
  Watch --> UI
  Exec --> UI
  Margin --> UI
```

Watcher computes; Executioner owns external effects and trade state. Margin Sense owns
REST fetching and publishes estimates. Collector persists projections and notifications.
There is one authoritative writer for each mutable domain; construct replacement
records and publish immutable versions to readers. Do not share partially changed fields.

All runtime services live under a supervisor outside the feed cycle. Login, feed
reconnect, profile application, kill, or daily reset must not drop in-flight broker
requests, outstanding positions, their journals, or recovery tasks. Add explicit
shutdown handling and task failure propagation; task panic never means “no exposure.”

### Snapshot boundary and scheduling

Use one market owner to serialize decoded coherent updates and snapshot capture.
At a due capture, finish the current bounded frame/application unit and copy the
calculation-facing records into an owned immutable snapshot. No reader walks the
live writer's arrays. Ingestion pauses only for measured capture work, not evaluation.

Baseline: publish `Arc<EvaluationSnapshot>` through a latest-value channel and use one
evaluator worker. Snapshot includes market sequence/generation/universe version, applied
config revision, versioned margin cache and exposure views, and monotonic capture time.
Margin/exposure versions need not represent the same instant as the market; admission
rechecks them.

**Capture is incremental, not a full universe copy.** A full copy is approximately
4,945 instruments × ~220 bytes ≈ 1.1 MB, and at any plausible cadence the great
majority of it is unchanged: roughly 950 of 4,945 instruments update per second, so a
2 ms window touches about two. Maintain a dirty set of instrument indices marked by the
feed applier; at capture, copy only dirty records into the outgoing buffer and carry the
rest forward. Full copies happen on generation change, universe change and first capture.
Record copied-records-per-capture so the assumption is measured, not asserted.

**Snapshot buffers are pooled, not allocated per capture.** Keep a small ring of
reusable buffers with explicit reclamation when the last `Arc` is dropped; never
overwrite a buffer a worker still holds. Per-capture allocation of a megabyte is the
dominant avoidable cost at any cadence and pooling is required from the first
implementation, not deferred to a later optimisation pass.

Scheduling: capture is requested by the feed applier when it marks instruments dirty,
and by a heartbeat timer. A request is deferred until the minimum interval floor has
elapsed since the previous capture, which bounds how often ingestion pauses. The
heartbeat ceiling uses Tokio interval with `MissedTickBehavior::Skip` and fires a capture
regardless of dirtiness, so expiry, deadline and position-monitoring predicates advance
on quiet books. A worker consumes the newest available snapshot and never evaluates two
simultaneously. A single bounded compute task may initially use `spawn_blocking` with at
most one job in flight; measure dispatch overhead. A persistent dedicated worker is a
later alternative if measurements justify it. Never spawn a task/thread per box or per
instrument.

Drop latest-value channel borrow guards before evaluation/await. At most one queued
latest snapshot plus the worker's current snapshot; no backlog of deferred captures.
Coalescing snapshots is allowed; silently dropping execution events is not. Publish the
actual sequence and capture time on every snapshot, and record the age of the newest
applied update at the moment evaluation starts — under event-driven scheduling that
age is the scheduling-latency measure, replacing a missed-tick counter. Do not describe
a snapshot as an exact simultaneous exchange observation at any cadence.

Expiry, exits, and open-position monitoring occur every evaluation even with unchanged
books. Reuse calculations for unchanged inputs only when all relevant versions and
time-dependent predicates are accounted for. Keep timers fair under sustained traffic.

## 5. Market data types and memory layout

Keep the complete decoded market fields already retained. Add a compact read model
for scanning; it is a published projection, not a second independently updated authority.

| Domain | Representation |
| --- | --- |
| Wire prices | Decode Dhan float fields; validate finite/usable values before conversion. |
| Calculation price/strike | Newtype around `i64` with existing scale 100,000 units per rupee. |
| Quantity/lot size | Existing `u32` records; checked wider accumulation and lots-to-units conversion. |
| Money totals | Checked `i128` for price × units, sums, and rational fee products. |
| Depth | `[DepthLevel; 5]`; `Option<Price>` plus quantity; no sentinel zero for missing. |
| Leg grouping | `[LegPlan; 4]` in a fixed documented role order. |
| Underlying/strike collections | Preallocated contiguous vectors; actual length for incomplete ladders. |
| Identity | Stable numeric IDs plus segment; interned metadata; no hot-loop string keys. |
| Routing | Existing map built during universe setup; scans use direct validated indices. |
| Timing | Monotonic instants/offsets in one process clock domain; wall time only for date/display/audit. |
| Versions | Explicit generation, universe, book revision, profile, rate-card, margin, and exposure versions. |

Preserve underlying, expiry, strike, option side, lot size, contract multiplier, tick
size, and freeze quantity from reliable instrument metadata. Never use the decimal storage
scale as the exchange tick or silently substitute another underlying's lot size.

**LANDED (`5f1b416`).** Source columns verified against the real master: `TICK_SIZE`
carries paise (`5.0` is ₹0.05) and is converted to price units and range-checked;
`SM_FREEZE_QTY` carries units, not lots. Both ride on `ContractTerms`, held by every
`ContractState` beside `lot_size`. A contract whose lot or tick is unusable is dropped at
parse rather than defaulting, and a ladder whose contracts disagree on either is refused
instead of taking the first contract's value. Contract multiplier is still not carried;
confirm whether Dhan states one separately from lot size before order planning.

Use checked integer arithmetic at boundaries and products; enforce maximum quantities
and scale invariants. Keep full exact totals for decisions/accounting, rounded VWAP
only for display. Financial rounding is explicit per fee head/order, not a generic
floating-point `round` sprinkled through formulas. Serialize potentially large
money integers as decimal strings to TypeScript to avoid unsafe JS integer precision.

Full packets replace all five levels, including clearing unavailable levels.
Supplemental OI/previous-close updates retain existing depth without refreshing its
book revision. A missing update retains prior values. Do not add a time-age or
cross-leg-age-spread rejection: record these diagnostics, while requiring received,
usable data in the active connection generation and an eligible feed lifecycle.
The snapshot is internally coherent, not proof of simultaneous exchange observations.

Static metadata should be shared through immutable `Arc` ownership, not copied strings
each tick. Avoid copying cold OI/day statistics into the evaluation projection if
unused by the strategy; still retain them in authoritative market state.

## 6. Selector, band management, and workload

Subscribe around ATM ±5 as the existing buffer; scan the selected ±1/±2/±3 around the
current spot-derived ATM using the actual eligible strike ladder and lower-strike tie
rule. Do not assume uniform spacing globally. Same underlying/expiry and paired CE/PE
contracts are required. Instrument counts are dynamic, not hardcoded assertions.

Selector builds pair indices and validates metadata once per universe/window change.
The drawing's five-minute refresh becomes a background reconciliation cadence, not
a five-minute freeze of ATM. Recenter when the required scan window leaves coverage;
mark affected candidates incomplete meanwhile. Retain subscriptions for open positions
outside the entry window. Account for the 5,000-instrument connection capacity before
adding replacements; do not unsubscribe required open-position legs to make room.

For N strikes: unordered pairs `N(N−1)/2`; each enabled direction is one candidate.

| Band | N | Pairs | Both directions/underlying | Across 215 | At 20 evaluations/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| ±1 | 3 | 3 | 6 | 1,290 | 25,800 |
| ±2 | 5 | 10 | 20 | 4,300 | 86,000 |
| ±3 | 7 | 21 | 42 | 9,030 | 180,600 |

These are maximum complete-window counts before filters. Depth does not multiply
identities by `5^4`; one fixed quantity is evaluated per candidate.

Naive ±3 work: 42 × 4 × 5 = 840 depth visits/underlying. Shared side calculation:
7 strikes × 2 option types × 2 sides × 5 = 140 visits, then 42 cheap combinations.
Across 215 this is 30,100 visits/snapshot or 602,000/s at 50 ms, excluding exits,
capture, fees, and admission. These are operation counts, not latency claims.

## 7. Exact mathematical contract

This section is the implementation authority for the new engine's arithmetic.
It follows the reference entry/exit logic while generalizing touch pricing to depth
and obeying the user's expected-net-only entry instruction.

### 7.1 Roles, quantity, depth totals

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

### 7.2 Entry gate — expected net only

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

### 7.3 Exit logic — preserve exact reference conditions and priority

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

### 7.4 Local charges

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

## 8. Fast Watcher algorithm

Inputs are immutable market, profile, margin, and position views. Output is bounded
typed proposals plus aggregate diagnostics. A pure evaluator takes borrowed inputs
and reusable exclusive scratch storage; no external handles and no await inside it.

1. Check session/admission mode and view versions; retain position monitoring even if discovery is stopped.
2. Evaluate exits/residual-monitor requests for existing positions, including outside-band contracts.
3. For each eligible underlying, obtain ordered scan indices and enabled directions.
4. Compute or reuse required per-contract buy/sell fixed-Q depth totals and local fee estimates. Entry candidates are recomputed only for underlyings whose dirty set is non-empty or whose config/margin/universe version changed; every other underlying reuses its previous per-contract summaries and its previous best candidate unchanged. Step 2 is exempt and always runs.
5. Combine each precomputed strike pair into complete four-leg economics.
6. Require all inputs, depth policy, expected-net gate, and cached eligibility; record explicit rejection counts.
7. Select best expected-net candidate per underlying when single policy is active; retain bounded alternatives under multiple policy.
8. Emit proposals; Executioner serializes final admission and reservations.
9. Publish scalar timings/counts and limited candidate summaries at console cadence.

For strike i define A[i] = BuyCallTotal[i] − SellPutTotal[i] and
B[i] = BuyPutTotal[i] − SellCallTotal[i]. For i<j:
long debit = A[i]+B[j]; short signed debit = B[i]+A[j]. Width and cashflow then
give G and expected net. Preserve explicit per-leg plans for prices, fees, and orders.
Only combine valid side summaries. Differential-test factorization against a slow
four-leg reference enumerator for every direction, quantity, and incomplete book.

**Fold per-leg fee estimates into the same side summaries.** Every head in the §7.4
rate card — brokerage, sell-side STT, exchange/IPFT, SEBI, buy-side stamp duty, and GST
on its charge base — is a function of one leg's own side, price and quantity, so each is
separable per leg even where a head is non-linear in price, such as a capped brokerage
minimum. Accumulate `A_fee[i]` and `B_fee[i]` alongside `A[i]` and `B[i]`, covering
entry fees and the §7.2 reversed-side exit estimate, so the pair loop performs additions
rather than re-deriving six rational fee heads per candidate. Without this the fee model
dominates the inner loop: a ±3 band is 42 candidates × 4 legs = 168 leg-fee computations
per underlying, against 7 strikes × 2 option types × 2 sides = 28 side-fee computations,
a sixfold reduction — 36,120 down to 6,020 across 215 underlyings, per pass, and again
for the exit estimate. Guard the reduction explicitly — any fee head that is not per-leg
separable, including per-box charges and any rule whose order count changes under
slicing or freeze-quantity splitting, must be applied after combination and must fail a
test if silently folded. The factorization equivalence test covers the fee-inclusive
totals, not only the cashflow totals.

Work is O(N×5 + N²) per underlying, not exponential in depth. Prefix quantity/notional
arrays are optional if multiple Q values are needed for existing positions; for one
configured Q a five-element walk is simpler. Do not materialize 625 depth combinations.
No floats/strings/JSON/sorting of all candidates in the core pair loop. Use a running
best for single-selection policy, deterministic ties, and bounded top-K only if needed.
Precompute invariant pair metadata; do not prebuild stale executable box prices.

Do not use an arbitrary gross threshold for speed. A mathematically proven optimistic
bound may prune only when it cannot discard a net-qualifying candidate; initially
omit pruning and establish equivalence before adding it. No assumed fee monotonicity.

Candidate evidence includes BoxId, fixed four contract IDs/sides/Q, per-leg allocations,
limits, D/G/N_detected, fee/budget breakdown, margin estimate identity, config/rate
versions, source book revisions, snapshot ID/time/generation, and rejection/rank facts.
BoxId = underlying + expiry + ordered strikes + direction; attempt ID is separate.

## 9. Margin Sense and admission

> **Superseded in part by `margin-sense-rotation-and-admission.md` (2026-09-23).** That
> document is authoritative for the cache key, the rotation, the split between an
> approximate scan-time filter and an exact pre-trade authority, and the point at which a
> reservation is taken. The cache key prescribed below — instruments, direction, Q, product,
> relevant prices, account, universe, request flags — churns on every snapshot and cannot
> hit; do not implement it. What remains correct here: margin is a capital requirement and
> not a deduction from edge, unknown is never zero, margin blocks admission rather than
> ranking it, and release happens only on an Executioner-confirmed close.

Margin is a capital requirement, not a deduction from expected edge. Funds, gross
premium notional, realised P&L, and broker margin are separate quantities.

Margin Sense asynchronously calls Dhan's multi-order margin calculation and funds
endpoint. It validates complete results, records source and account/position/order
context, and caches by actual instruments, direction, Q, product, relevant prices,
account, universe, and request flags. Unknown/failed estimates are unknown, never zero.
Do not reuse the old fallback that sums only successful single-leg requests.

Prefetch when a universe/configuration changes, prioritize promising candidates, use
bounded concurrency, and refresh on position/funds changes. Thousands of synchronous
per-box REST calls every 50 ms are prohibited. Cache miss yields `margin_pending`;
the external service may receive a bounded request hint. Watcher never waits on it.

Authoritative source is entered budget by default or available account margin. Proposed
effective entered budget = base budget + enabled realised gains − enabled realised
losses since the baseline, clamped at zero. Recompute from ledger totals, not by adding
the same P&L each tick. For live admission actual broker resources remain a constraint
even when the user's budget is larger. Avoid double-subtracting open-position margin
already included in the broker's available figure; version reservations relative to
that observation and identify unresolved commitments.

A final hedged estimate does not prove every intermediate leg sequence is affordable.
Admission must consider buy premium, short margin before hedges, pending orders, and
existing positions. A marginal estimate is not necessarily additive across boxes;
invalidate/reconcile against account state and document conservative reservation rules.

Executioner admits serially: recheck mode/kill, profile version, generation and required
books, current prices/depth, net gate, cached/current margin, shared quantity commitments,
duplicate identities, and order-rate capacity. Reprice/recalculate locally on the latest
view when needed; queued proposals never authorize execution indefinitely.
Expensive margin refresh happens here or in Margin Sense, then repeat admission.

Margin blocks admission rather than ranking it. ~~Once committed margin leaves less than a
candidate requires, no entry proposal is admitted at all, however good its expected net;~~
**Reversed by the operator on 2026-09-24:** a candidate that does not fit is skipped and other
candidates that fit still proceed — see §5.3 of
[the stage-flow document](../pipeline/stage-flow-pools-and-latency-universe.md). What follows still holds:
the Watcher keeps monitoring open boxes and keeps signalling exits. Release happens only
on an Executioner-confirmed close. A dispatched order, an ACK, a timeout or a missing
postback all leave the margin committed, because none of them is proof the position is
gone. Budgets that fit a single box therefore serialise trading to one box at a time, and
the duplication control has nothing to decide until the budget fits two.

Shared instrument-side commitments prevent the engine counting the same displayed
quantity for several concurrent boxes. They do not reserve exchange liquidity. Define
release by actual fill/cancel/reconciliation; do not replenish reservations merely
because another identical tick arrives. Implement a conservative initial policy and
test overlapping boxes before optimizing admission concurrency.

## 10. Executioner: speed with explicit order ownership

Dhan v2 documents separate orders, not atomic four-leg placement; `/orders/slicing`
splits one instrument's quantity. `LIMIT` supports DAY/IOC. Correlation-ID lookup is
a recovery mechanism, not documented broker-enforced idempotency. Confirm applicable
order behavior before live use. [Dhan Orders](https://dhanhq.co/docs/v2/orders/)

Published order limits at planning time: 10/s, 250/min, 1,000/hour, 7,000/day and 25
modifications/order. Central scheduling must enforce all windows and reserve capacity
for cancellation/recovery/exits. Actual slicing accounting and deployment-specific
limits remain verification items. [Dhan limits](https://dhanhq.co/docs/v2/#rate-limit)

Reuse one configured reqwest client/connection pool and authenticated session context.
Prebuild static request metadata; serialize only admitted orders. Use bounded concurrent
futures for a permitted group of legs, not detached requests. Never hold admission or
state locks across HTTP, fsync, or reconciliation. Measure queue, durable-intent, send,
acknowledgement, first-fill, final-fill, and recovery durations separately.

Buy-first ON means the two buys are written to the wire before the two sells within one
concurrent batch; no leg waits on another's ACK or fill. OFF drops that ordering. Neither
choice is a claim about exchange fill order, and neither prevents a partial establishment:
margin must be validated for the whole batch, not for a sequence, because there is no
sequence. LIMIT prices can be marketable and consume
several levels; IOC cancels unmatched remainder, not other legs' completed fills.
DAY requires a bounded deadline and explicit cancel/reconcile logic. MARKET retains
distinct policy and cannot promise the proposal's limit-based economics.

### Box and leg state machines

```text
Recovering -> Ready
Proposal -> Validating -> Reserved -> IntentDurable -> Establishing -> Open
Establishing -> ResolvingUnknown | AbortingEntry -> Reconciling -> Unwinding
Open -> Closing -> Reconciling -> Closed
Any unresolved external outcome -> RecoveryRequired / NeedsIntervention
```

Per leg retain planned, durable submission intent, unknown submission, acknowledged,
working, partially filled, filled, cancellation requested, cancelled, rejected, and
expired states. Quantity fields separately track requested, cumulative fills, remaining,
and offsetting fills. A cancelled order can still have nonzero fills. Never infer
flatness from one HTTP response or a missing postback.

Postbacks/live order events enter one validated reducer: match account, instrument,
side, known order/correlation identity; deduplicate fill IDs; handle out-of-order
status without rolling back confirmed quantities. `x-forwarded-for` in the existing
raw callback journal is not authentication. Establish broker-supported origin checks
where available and reconcile authoritative orders/trades when trust/outcomes are
uncertain. Invalid callbacks must not create or close positions.

Timeout after dispatch is unknown, not automatically failed. Resolve by correlation,
order/trade books and actual fills before retrying. Buy/sell retry budgets and price
budgets are explicit. Do not automatically replay an unknown request.

On failed/partial establishment: stop new legs as policy requires, cancel unfilled
entry remainders, reconcile late fills, then offset confirmed residual exposure.
Protective recovery can reduce partial quantities and may accept a loss; it must not
wait for the normal profitable box-exit condition or demand full-box depth before
reducing any known exposure. With partial-unwind OFF, bound completion attempts and
retain accountable recovery state. No outcome silently disappears from the ledger.

### Box-versus-broker delta belongs here

In this design “delta” means execution price/cashflow/P&L difference, **not Greek delta**.
Keep per-leg reference depth cost, submitted limit, and actual fill totals.
Adverse entry delta = sum(BUY actual−reference, SELL reference−actual), quantity weighted.
For partials compare only matched filled quantity against the corresponding reference
allocation. Price improvement is negative deterioration. Track fee differences separately.
Different snapshots are not a fair reference; persist the proposal used for dispatch.

Switch ON exposes this analysis only for live execution; OFF skips optional reporting,
not required fill reconciliation/accounting. All broker reads and comparison updates
live in Executioner. Watcher consumes local position facts, never broker responses.

## 11. Durability, paper execution, and Collector

Choose one execution source of truth: proposed baseline is a dedicated append-only,
versioned local execution journal on the existing persistent data volume, with sequence,
record length/checksum or equivalent torn-tail detection and replayable transitions.
Do not reuse the lossy/activity-only queue as a trading ledger. Persist stable box/leg
intent IDs and complete order intent before external dispatch. A separate single writer
acknowledges durability; fsync may be grouped for an admitted intent group but is never
omitted to win a latency benchmark. Measure this cost explicitly.

Persist responses/fills/recovery checkpoints, and preserve existing raw postbacks as
evidence. Crash recovery reconciles unfinished journal entries with broker state before
new admission. Correlation IDs fit the documented maximum and remain unique across
restart/day/account; no random regeneration on retry of an unresolved intent.

PostgreSQL receives idempotent projections keyed by event/attempt/order/fill IDs.
Add migrations for profiles/revisions, attempts, orders, fills, positions, fee evidence,
and notifications/outbox as needed. Do not silently switch between database and file
authority on failure. Projector outage may backlog within a bounded durable limit;
journal failure blocks new exposure and surfaces ongoing risk-reduction limitations.
Retention must never delete unfinished attempts or required replay evidence.

Collector consumes execution events, produces complete trade/abort histories and
telemetry, projects to PostgreSQL, and sends Telegram summaries independently. Persist
the outcome before notification; Telegram failure cannot delay orders or erase a trade.
Both paper and live histories include versions, actual/estimated provenance, exact
quantities, holding timestamps, incurred fees, and all partial/unwind outcomes.

Paper mode uses the same proposals, admission concepts, state machine and accounting
with a non-network execution adapter. Default planned paper model consumes available
depth at simulated arrival, respects limits and remaining quantity, and can model
partial fills. An unchanged book remains eligible; do not require a new post-arrival
tick. Latency/haircut assumptions are explicit and uncalibrated until measured.
Do not report simulated execution as broker-confirmed or allocate the same modeled
liquidity to overlapping paper trades. Optimistic touch-only estimates are labelled.

## 12. Profiles and every control in the new drawing

### 12a. Switch authority — the resolution order and who may override whom

Added 2026-09-23. This supersedes any earlier text that implies a switch is advisory, and
it is the specification for two new controls as well as a correction to three existing ones.

**The order. First match wins, evaluated top down.**

| | condition | result |
| --- | --- | --- |
| 1 | `Kill` engaged | halted. Nothing cycles, nothing dispatches, every switch below is irrelevant |
| 2 | outside `09:15–15:30` on a trading day | idle. The engine does not run and `EngineRun` cannot be set |
| 3 | `EngineRun` on | the engine runs |
| 4 | `EngineRun` off | idle |

`LiveTrading` appears nowhere in that table on purpose. It never decides whether the engine
runs, only whether the orders it places are real. It is subordinate to all four rows.

**`EngineRun` is the engine's run-state, not an override above it.**

This is the part most likely to be built wrong. `EngineRun` is not a manual flag consulted
alongside some separate notion of whether the engine is running — it *is* that notion. The
console reads engine state by reading this switch, and setting it is how the engine is
started or stopped. There is exactly one value.

**`EngineAutoStart` is edge-triggered, and it writes `EngineRun`.**

It fires twice a trading day and does nothing in between:

- at `MARKET_OPENS_AT` (09:15) on a trading day, it sets `EngineRun` on
- at `MARKET_CLOSES_AT` (15:30), it sets `EngineRun` off

That is the whole of its behaviour. It does not hold `EngineRun` at a value, does not
re-assert it, and does not watch it. The consequences are all intended:

- An operator who turns `EngineRun` off at 11:00 stays off for the rest of the day. Auto
  start already fired at 09:15 and will not fire again until tomorrow.
- An operator who turns `EngineRun` on at 11:00 with auto start off runs until 15:30.
- 15:30 turns `EngineRun` off whoever set it, so a manual start is a today-only decision
  and cannot latch into tomorrow. There is no expiry rule to write because the close does
  the work.

**`EngineRun` is locked outside market hours**, through the existing `locked()` and
`availability()` machinery, with a reason naming the session window. A switch that can be
set to a state it cannot act on is a switch that lies; refusing is better than accepting
and ignoring. Non-trading days lock it for the whole day.

**One value, two views.** `EngineRun` and `LiveTrading` both appear on the master control
page and on the trade control page. They are the same `Settings` field rendered twice,
posting to the same `/api/control/{switch}`, re-rendering from the same SSE state — not a
second boolean that means the same thing. Two booleans will disagree, and on the day they
do, neither page tells the truth.

### 12b. Three existing switches do not have the authority the page claims

Found by audit on 2026-09-23. All three must be closed before the Dhan adapter can place
anything, because a hierarchy is only as good as its weakest enforcement point.

**`Kill` does not reach the Executioner.** It is enforced where it should be for the
cycle — `engine::run` races the cycle future against a control change, so any switch change
drops the cycle, cancels the feed connection and re-checks at the top. That is authority by
structure and it is correct. But the Executioner is spawned per trading day and
deliberately outlives a feed connection, so cancellation never reaches it, and the `Kill`
branch does not clear `execution` the way the reset branch does. `request_unwind` checks no
switch, so with `Kill` engaged `POST /api/execution/{intent}/unwind` still reaches a live
Executioner and dispatches. Paper only today, which is the only reason this is a blocker
rather than an incident.

The check belongs at the Executioner's command intake — one place, for the same reason the
cycle's authority lives in the select rather than in scattered checks. A per-call-site check
is one forgotten site from being a lie. Refuse rather than clear: the journal is the thing
least worth dropping on a kill.

**This paragraph originally said "refusing every `Command`". That was wrong and §12c
corrects it:** the refusal is selective while live exposure is open, because a kill that
strands a real position freezes risk rather than stopping it. Read §12c before implementing
this.

**`LiveTrading` has no execution-path enforcement.** It is checked once, in
`http/login.rs`, as a guard on re-login. There is no check in `src/execution/`. Today that
is safe by absence of a broker client and the Phase 5 gate accepted exactly that reasoning.
Build the refusal seam now, while it still gates nothing, so Phase 6 extends an existing
gate instead of inventing one beside the thing it restrains.

**`BrokerAutomatedLogin` does not gate the forced path.** In `dhan_oauth/mod.rs`,
`LoginDrive::Scheduled` checks the switch and `LoginDrive::Automated` does not — it goes
straight to `browser::endpoint()`. `POST /api/dhan/login/automated` passes `Automated`
ungated, so with the switch off that route still drives the sidecar and completes an
automated login with stored credentials. The failure text at that site reads "automation
was forced", so this was designed as an operator override of scheduled policy. That design
is rejected: a switch named *Broker automated login* means no automated login happens by
any path while it is off. Gate it where the drive is resolved, not in the UI — the route is
reachable directly. `Manual` and `Cached` keep their behaviour, since neither drives the
sidecar, and the switch description should say so rather than leave an operator wondering
whether they can log in at all.

**Every refusal must reach the wire**, the way `unwinds_refused_unknown` does, and
`stage_blocked` should name the switch as the cause. A command that vanishes silently
teaches an operator that the console is unreliable, which is more expensive than the
refusal it was trying to communicate.

### 12c. Open questions on the new switches

**Decided 2026-09-23: stopping is a drain, not a switch flip.** `EngineRun` is therefore
not a boolean. It has three states, and the console must show the middle one.

| state | new entries | exits | feed |
| --- | --- | --- | --- |
| `Running` | yes | yes | up |
| `Draining` | **no** | yes, until flat | up |
| `Stopped` | no | no | released |

**Automatic.** `EngineAutoStart` gains a third edge. At `ENTRIES_CLOSE_AT` (15:20, a new
constant) it moves `Running` to `Draining`: evaluation stops proposing entries and the
Watcher keeps monitoring open boxes and signalling exits. At `MARKET_CLOSES_AT` (15:30) it
moves `Draining` to `Stopped`. The ten-minute window is the budget for getting flat.

**Manual.** Turning `EngineRun` off during market hours moves `Running` to `Draining`
immediately, not to `Stopped`. It stops evaluating, works the open boxes until flat, and
only then reaches `Stopped`. An operator who wants to abandon positions rather than close
them has `Kill`, and that distinction is the whole reason both switches exist.

**The feed stays up through a drain.** Exiting needs prices. `Draining` therefore does not
release the socket, which fits what the engine already does between 15:30 and
`FEED_CLOSES_AT` (15:43).

**Not flat at 15:30 is an incident, not a state transition.** 210 of the 215 underlyings
are physically settled stock options, which is why `MIN_DAYS_TO_EXPIRY = 1` exists at all.
A box still open when the drain window ends is a delivery obligation forming, so the engine
must not reach `Stopped` quietly with exposure on the book. It keeps working the exits
until the feed closes, alerts on Telegram at 15:30 with what remains, and alerts again at
15:43 if anything survives. Reaching 15:45 with an open box is the loudest event this
system can raise.

**`Kill` drains live exposure before it halts. Corrected 2026-09-23; this reverses the
earlier §12b instruction, which was wrong.**

§12b told the implementer to refuse every command at the Executioner's intake, and that was
built faithfully in `f78a9ca` — entry, exit and unwind alike. The implementer then
correctly rewrote the switch description to stop claiming the kill closes positions, since
the code no longer could. The description was right and the instruction was wrong.

A kill that strands an open box does not stop risk, it freezes it: the position resolves at
whatever the market does next, profit or loss, with nobody watching. On the 210 of 215
underlyings that settle physically, it also becomes a delivery obligation. An instantaneous
halt is not worth that.

So `Kill` has two behaviours, chosen by whether real exposure exists:

| condition | behaviour |
| --- | --- |
| no live positions open | immediate halt, exactly as built — every command refused |
| live positions open | **forced drain**, then halt |

Paper positions do not drain. They are fiction, they carry no delivery obligation, and the
residual-unwind path already frees their margin and box keys.

**During a kill drain**, only what closing needs stays alive:

- the feed stays up, because exiting needs prices
- evaluation stops dead; no entry command is accepted under any circumstances
- exit and unwind commands are accepted and worked until flat
- everything else — login, margin rotation, telegram control — stops immediately
- the moment the book is flat, `Kill` becomes the full immediate halt it already is

This makes the intake refusal **selective by command kind while live exposure exists**,
rather than blanket. `Authority` already carries `killed`; it needs to gate entries
unconditionally and exits only once flat.

**Exits during a kill drain ignore the economic exit conditions**, exactly as the
15:20 drain does. The instruction is close everything, profit or loss — §7.3's predicates
decide *when* an exit is worth taking, and neither drain is asking that question.

**A kill drain that cannot finish is the same incident** as a 15:30 drain that cannot
finish: keep working the exits until the feed closes, alert with what remains, and never
reach a quiet stop with exposure on the book.

The switch description must say all of this plainly. An operator reaching for `Kill` in a
panic needs to know it will take as long as getting flat takes, and that the one thing it
will not do is abandon money.
**A drain exit goes to market. Built 2026-09-23.**

A forced close that walks a limit is not a forced close. The 15:20-15:30 window and the
kill drain both say *close everything, profit or loss*, and a limit that nobody lifts
leaves the box open with the instruction nominally obeyed. So `ExitReason::Drain` now maps
to `MARKET` and every other exit reason to `LIMIT`, in one function, `plan::exit_order_type`.

`ExitIntent` carries the resulting `order_type` on the record. It did not before —
`EntryIntent` had one and the exit had none at all — so an exit was journaled with no
statement of what it was sent as, and there was nothing for a live placement to read. It is
the journal's one defaulted field: records written before it exist, and every exit that
predates it was a limit, so `LIMIT` is what those bytes meant rather than a guess.

`Kind::for_exit` derives the wire kind from the same reason. The pairing matters because
`place` refuses a market order on `Kind::Exit`: a drain journaled as `MARKET` and dispatched
as an ordinary exit would be refused at the builder, and the position would stay open with
no order and no error on the wire. Deriving both from `ExitReason` removes the chance to
pair them by hand.

The paper fill model honours this. At a limit the walk stops at the first level worse than
the leg's price; at market it takes every level the book shows until filled. It is still
bounded by the five published levels and still cannot take units another box already took,
so a drain into a thin book fills partially and cancels the remainder — which is the honest
answer, not a hidden failure.

**Still open, and it is the operator's call to settle:** `place` sends the journaled limit
as `price` on a `MARKET` order, because the schema requires the field and §3 of the
order-API document's open questions has not established whether Dhan wants it zero. One
live drain settles it.

- **Restart during market hours.** `EngineRun` is persisted like every other switch, so a
  process restarted at 11:00 reads it back and resumes whatever it was. That is the desired
  behaviour and it falls out of persistence rather than needing a rule — but it must be
  tested, because the alternative reading, that a restart waits for the next 09:15 edge,
  leaves a box dead through a trading session.


| Section | Control and behavior |
| --- | --- |
| Header | Saved-profile dropdown/name; saved and active revisions; one authoritative live execution switch. |
| Selector | Radio/segmented enum ±1/±2/±3; exactly one; live eligible counts beside it. |
| Margin Sense | Available account margin, observed time/status, Refresh; entered trade budget; authoritative source dropdown default entered budget. |
| Margin adjustment | Independent increase-with-realised-profit and decrease-with-realised-loss checkboxes; show baseline and effective budget. |
| Watcher | Heartbeat milliseconds; Entry Gate labelled expected net; safety buffer; entry/exit slippage fields; long/short switches with at least one enabled for entries. |
| Duplication | Radio choice multiple distinct boxes per underlying / highest expected-net box with one active/in-flight admission. |
| Quantity awareness | Preserve ON/OFF with explicit evaluation mode and capability/reason; ON uses five-level fixed-Q entry and normal exit pricing. |
| Executioner | Box vs broker delta switch here only, enabled only in live mode; lot multiplier integer default 1. |
| Same-day policy | Do not carry overnight toggle; close-by time in IST, with required entry-stop lead and recovery behavior. |
| Partial handling | Immediate partial-unwind switch plus bounded completion/recovery settings in advanced controls. |
| Broker fallback | REST confirmation fallback switch; postback wait milliseconds. OFF cannot treat an unknown order as failed; it must block/recover visibly. |
| Order sequencing | Buy-first toggle with confirmed-fill semantics shown. |
| Order type | Exclusive LIMIT/MARKET enum; validity DAY/IOC and permitted repricing under advanced settings. |
| Normal exits | Advanced convergence floor/fraction, capture fraction, minimum capture ratio, minimum exit net, realisable-net choice, expiry safety time/offset. |
| Actions | Save, Reset, Apply with draft/saved/active distinction. |
| Opportunity Sensor | Omitted from working controls; optional static “planned” note only. |

Profile Save validates/persists an immutable revision but does not activate it. Apply
accepts an exact saved revision with expected-current revision and becomes visible
at the next evaluation boundary. Dirty unsaved drafts cannot Apply. Reset restores
the selected saved draft under the proposed semantics. Market SSE updates never
overwrite draft input. Switching profiles with dirty input requires explicit discard
or saving, not silent loss. Show conflict/error states on save/apply failures.

Operational Refresh, live authorization, and Kill are distinct from Save. Persisting
a profile must never place an order or silently enable live execution. Backend is
authoritative for enums, positive integers, units/ranges, time consistency, permissions,
capabilities and revision conflicts. New risk/entry settings affect subsequent
admissions; each open box keeps immutable entry economics. Current exit-policy changes
apply at a documented version boundary. Do not disable monitoring on profile switch.

Proposed REST surface: list/get/save profile revisions, apply exact revision, request
margin refresh, and explicit runtime commands. Reuse existing same-origin client and
control route conventions. Use structured typed responses and actionable errors;
expose revision conflicts rather than last-writer-wins. Auth follows existing console
edge boundaries; broker public callbacks remain a distinct surface.

### 12d. The trade controls page, as built

`ui/src/pages/TradeControls.tsx`, with the controls in `panels/controls/` and one
draft in `stores/profile.ts`. The §12 table above is the contract; what follows is what
building it settled.

**The three states are held apart in the store, not in each panel.** A profile is a
*draft* on screen, a *saved* immutable revision, and an *active* revision the engine is
evaluating — routinely all different. Two rules fall out and are enforced in the store
rather than by convention: a dirty draft cannot be applied, because Apply names an exact
saved revision and would otherwise activate something the operator is not looking at; and
switching profiles is blocked while edits are unsaved rather than discarding them.

**Nothing subscribing to the stream may write the draft.** The snapshot arrives several
times a second. The profile is read once, when the active name first becomes known, and
never re-read. There is a test that pushes a fresh snapshot mid-edit and asserts the draft
survives it.

**A control that is not built says so instead of disappearing.** `multiple_per_underlying`,
`account_margin` and a `MARKET` entry are all rendered, disabled, carrying the reason.
Hiding them would make the console disagree with the profile schema, which still has to
refuse them.

**Two defects the tests found, both worth recording because neither is obvious:**

- *A controlled input bound to a parsed value cannot be typed into.* Every numeric field
  rejects what it cannot parse, so an empty box re-renders as the old number and the next
  keystroke lands inside it: clearing `0.15` and typing `0.2` yields `0.152`. Half the
  intermediate states of a decimal — `0.`, `0.0`, empty — are unparseable and all are on
  the way somewhere legitimate. `TypedInput` holds the typed text and commits the parsed
  value as it parses, resyncing only when the value changes from outside.
- *A zustand selector ending in `?? []` renders forever.* The fallback allocates a new
  array per call, reference equality reads it as a change, and the component re-renders
  without end. Select the field and default outside the selector.

**The right-hand column is live evaluation, not the pipeline flowchart.** §13 asks for
the engine flow beside the controls. The flowchart on the master page is a 1880-wide SVG
of the boot sequence, and squeezing it into half a column would say nothing about what a
setting does. What belongs beside a control is the admission it governs: both arms'
counts with the authorising one marked, the budget and what is committed against it, and
the proposals and exit signals of the last pass with the rate card each was priced
against. Change the entry gate, watch what qualifies.

Every number in that panel is the engine's, read from the snapshot, never computed from
the draft. The draft is what *would* apply; those are the admissions the *active*
revision is making. An operator comparing the two is the reason the page has both.

**Built 2026-09-24: the run switches, the execution book, and the E2E.** The page is now
two explicit columns — the Run switches and every profile group on the left, live evaluation
and the execution book on the right — and stacks at 900px with the controls first.
`EngineRun`, `EngineAutoStart` and `LiveTrading` render through the same `SwitchList` as the
master page, which is the §12a rule made structural rather than conventional.

`npm run e2e` boots the real binary in a temp home with no credentials and drives Save to
Apply in a browser, then kills and restarts the engine and requires the console to follow the
new stream without a reload while a typed draft survives. It also measures both viewports and
reduced motion, and that the engine flow draws its nine nodes. It found four defects no unit test could: execution lists frozen at recovery,
a top bar wider than a phone, an `@import` a browser would ignore, and live evaluation denying
an active revision because the Watcher had never reported. The handoff's §6a lists what the
run does not cover — chiefly a feed reconnect, which needs credentials.

## 13. Frontend and animated runtime pipeline

Desktop: Trade Controls on the left; live engine flow on the right, matching the new
drawing. Preserve existing dark console colors, mono/tabular values, spacing tokens,
status pills and restrained blue/green/amber/red semantics. Do not replace the product
with a generic landing page or handwritten decorative theme.

Use existing React/Zustand/SVG facilities; a new graph framework is unnecessary for
this fixed graph. Keep startup pipeline accessible separately. Runtime graph nodes
are Feed, Selector, Margin Sense, Watcher, Executioner, Dhan Broker, Collector,
PostgreSQL, and Session/Shutdown. Include margin-filtered eligibility into Watcher,
background selector-refresh requests, Executioner outcomes back to Watcher, and
paper outcomes into Collector. Paper must not animate broker execution arrows.

| Node | Useful live values |
| --- | --- |
| Feed | Connection/generation, frame and update throughput, missing book coverage. |
| Selector | Current band, eligible underlyings, pairs/directions, universe version, recenter status. |
| Margin Sense | Account/entered/effective budget, reserved capacity, eligible/pending candidates, estimate time. |
| Watcher | Heartbeat, snapshot sequence, evaluated/net-qualified counts, duration p50/p95/p99/max, overruns. |
| Executioner | Queued/in-flight/open/partial/recovery counts, dispatch/ack/fill durations, live price delta if enabled. |
| Collector | Durable sequence, projection lag, notification backlog/failures. |
| Session | Trading open/closed, entries stopped, draining/recovering, feed close/reset schedule, unresolved exposure. |

Runtime node states: waiting, ready, active, blocked, degraded, recovering, halted,
not-built. They are not startup's permanently done/not-done stages. Readiness must
come from backend checks, not “all upstream startup stages completed.” Remove the
hardcoded paper label when mode is real; preserve not-built until feature delivery.

Animate a path only on observed counter/sequence changes, coalesced at UI publication
cadence. No fake perpetual orders or one DOM update per market tick. UI publication
remains independent of the 50 ms snapshot (existing default 250 ms plus heartbeat).
Send summaries and bounded detail, not 4,945 full depth records every SSE frame.

Nodes show a few values; details open in a keyboard-accessible drawer/panel. Do not
embed the drawing's paragraphs as tiny SVG text. At narrow widths stack controls
above the graph; permit labelled graph pan/scroll or a vertical representation. Include
textual equivalent status, visible focus, semantic switches/radios, associated labels,
units, reduced-motion support, and non-color status cues. Prevent long labels from
overpainting values. Do not truncate critical monetary/order-state information.

Profile forms, live graph, and diagnostics subscribe to narrow state slices. Memoize
static geometry and stable components. Keep input focus/drafts stable under SSE updates.
Freeze/mark disconnected graph state when stream health is lost; cached green must not
imply live readiness. Preserve existing latency placeholders and diagnostic panels.

## 14. Session boundaries, kill, and process recovery

No new entries outside the trading window. A configurable close-by deadline must
leave time before 15:30 for normal execution; validate it against market/product policy.
Do not use the current 15:43 feed close as a last opportunity to trade after close.
15:45 reset may reset daily telemetry and subscription state only after execution
ownership is preserved. Carry positions, unresolved orders and journals survive days.

Kill first fences new admission, records halt, and triggers defined cancel/reconcile/
flatten actions. Keep broker communications and needed data available during that
work. Current kill/feed cancellation behavior must be refactored before live enablement.
Do not claim flatness when the market is closed or broker outcome unresolved.

On process termination: stop admission, preserve recoverable intent/state, drain durable
writes within a bounded grace, and record unfinished work. Restart always reconciles
live obligations even if the current profile says paper, halted, or no overnight trades.
An HTTP timeout, missing callback, task cancellation, or database outage is never proof
of zero positions. UI and Telegram report unresolved exposure explicitly.

## 15. Rust performance techniques: use deliberately

| Technique | Apply now / benchmark later |
| --- | --- |
| Ownership, immutable publication, borrowed slices | Now: no shared partially updated data; short critical sections only. |
| Fixed arrays and dense numeric indices | Now: five levels/four legs; no strings/hash lookup in pair enumeration. |
| Small `Copy` records; shared cold metadata | Now: avoid deep quote/string cloning per candidate. |
| Checked fixed-point integer math | Now: i128 totals, explicit scale/rates; no rounded VWAP decisions. |
| Newtypes and enums | Now: price/quantity/side/state correctness; avoid ambiguous booleans and invalid combinations. |
| Static dispatch for core maths | Now: small pure functions; enum/generic paper/live adapter at boundary rather than virtual calls per depth level. |
| Preallocation and scratch reuse | Now: capacity bounds from universe; clear/reuse exclusively owned vectors, no unsafe reuse while snapshots are borrowed. |
| Shared side costs and pair factorization | Now: main mathematical reduction O(N×5+N²). |
| Tokio bounded channels and skipped ticks | Now: latest-value telemetry/snapshots; non-droppable durable execution events; explicit full-queue behavior. |
| HTTP connection pooling and bounded concurrency | Now: reduce repeated setup; no unbounded leg/task fan-out. |
| Monotonic timers and local histogram/rings | Now: stage timings, queue and deadline evidence without hot-loop formatting. |
| Compiler LTO/codegen/CPU target and mimalloc | Already present; keep, verify deployment CPU compatibility. They are not proof of speed. |
| Dirty-set capture and evaluation | Now: the largest single lever. Copy and re-evaluate only what changed; measure copied records and re-evaluated underlyings per pass. |
| Book-version caching | After correctness baseline: include Q, limits, config/rate/universe versions; monitor cache hit rate. |
| ArcSwap/lock-free publication | Only if snapshot-channel contention is measured; add no dependency preemptively. |
| Buffer pools/double or triple buffering | Now, with explicit ownership/reclamation; never overwrite a worker's live snapshot. Required by incremental capture, which needs a carried-forward buffer rather than a fresh megabyte per pass. |
| SIMD/SoA, branchless operations, manual inlining | Benchmark later; tiny loops and data locality may already suffice. Preserve reference equivalence. |
| Rayon/per-underlying parallelism | Later if one worker misses targets; two-core VPS can lose to scheduling/contention. |
| CPU pinning/real-time priority/busy spinning | Not initial design; deployment evidence needed, avoid starving network and recovery. |
| Unsafe indexing, custom atomics, seqlocks | Not justified initially; do not introduce undefined concurrent reads for speed. |
| PGO and specialized allocator tuning | Optional measured later; compare representative burst workloads. |

“Every useful Rust feature” means evaluating the relevant techniques, not adding all
of them. Remove unnecessary work and network calls before low-level tricks. Reuse
existing dependencies; research primary docs and mature libraries before new utility
implementations. No unmeasured claim of guaranteed microseconds or exchange latency.

## 16. Performance targets and observability

Proposed engineering targets, not measurements: full ±3/both-directions/fixed-Q scan
p99 below 5 ms on deployment-class hardware, leaving headroom inside 50 ms; measure
snapshot capture independently with an initial sub-millisecond target. Revisit targets
using evidence rather than sacrificing correctness. Execution networking has separate
observed distributions; a fast scan does not promise fast fills.

Benchmark release mode with 215 complete underlyings, burst traffic, sparse/unchanged
books, L1-only/L5-needed/insufficient depth, open-position monitoring, margin misses,
and candidate saturation. Measure capture, evaluator, end-to-end decision, scheduling
delay, allocation count/bytes, RSS, CPU, ingest stalls, queue depth, and deferred
captures. Under event-driven scheduling the headline scheduling number is the age of
the newest applied update when evaluation starts, not a tick-miss count; also record
captures per second, copied records per capture, re-evaluated underlyings per pass,
and total ingestion pause time per second, since the floor exists to bound that last
figure. Set the floor from the measured `frame_interval` distribution already collected
by `src/metrics/latency.rs`: evaluating faster than frames arrive cannot change a
decision, so its p50 is the point below which added cadence is provably waste.
Use a deterministic slow oracle and compare outputs exactly before timing optimized code.

Use p50/p95/p99/max with count and time/window definition. Track last observation age
for stopped latency series; intervals are not processing durations. Preserve the
planned universe-scan/order/backend/overall rows but define actual endpoints per event.
Do not sum independent p99 values. Frontend cross-clock delivery estimate remains a
separate known issue; it is neither Watcher latency nor rendering time.

Fix inherited freshness-telemetry gaps: aggregation must eventually include updates
received within the initial/last partial second even without another frame; elapsed
age must use a monotonic domain rather than fixed epoch mapping plus adjustable wall
time. These are display/integrity fixes, not an age-based rejection policy.

## 17. Proposed module boundaries

Names are concrete starting points; create modules when their phase needs them.

```text
src/market_data/          types, routing, snapshot publication (extract existing large file)
src/strategy/            money, depth_cost, box_math, fees, selector, candidate
src/watcher/             evaluator, scheduler, position_monitor, summaries
src/margin/              provider, cache, budget
src/execution/           existing postback + admission, orders, reducer, recovery,
                         broker, paper, rate_limits, journal, positions
src/collector/           projections, trade_history, notification_outbox
src/control/             existing global switches + profiles, validation, activation
src/server/              lifecycle integration, HTTP commands, read-model summaries
ui/src/trading/          controls, profiles, runtime-flow, details
tests/                   mirror feature/domain modules; deterministic fixtures/oracle
ui/tests/trading/        controls, profile lifecycle, runtime state, critical flows
```

Keep focused files normally 200–400 lines and below the repository's 800-line limit.
Extract existing oversized market/state modules carefully with behavior-preserving
tests. Do not create speculative empty modules or duplicate authoritative stores.

## 18. Implementation phases and acceptance gates

| Phase | Deliverables | Acceptance before proceeding |
| --- | --- | --- |
| 0. Rebaseline/contracts — **PARTIAL (`5f1b416`)** | Read current code/docs, resolve assumption table, record API/tariff metadata evidence. Done: instrument metadata evidence recorded and the data-integrity faults found by the audit closed. Outstanding: the §3 assumption table is unresolved, tariff rates are unverified, and no broker round trip has been timed. | No hidden gross gate; units, exits, controls and lifecycle contract agreed; unchanged existing tests pass. |
| 1. Money/depth/math | Typed fixed-point helpers, depth side summaries, slow box oracle, net-only entry and exact exit predicates, versioned fees. | Golden/property tests pass; no API capability in evaluator dependencies. |
| 2. Snapshot/Selector | Coherent compact snapshots, dynamic windows/pair indices, generations, open-position subscription retention. | Concurrent feed update cannot change active snapshot; bounded memory; no age-only rejection. |
| 3. Watcher | 50 ms latest-snapshot evaluation, shared side costs, fixed lots, position monitoring, diagnostics. | Optimized output equals oracle; overrun skips backlog; release benchmark recorded. |
| 4. Profiles/Margin | Save/Reset/Apply revision semantics, local budget, asynchronous margin cache and eligibility. | No REST in Watcher; unknown margin blocks new admission; concurrent reservations consistent. |
| 5. Durable paper execution | Intent journal/replay, reducer, duplicate/quantity ownership, realistic paper fills, all outcome accounting. | Crash and partial-fill scenarios replay; paper cannot call live placement. |
| 6. Dhan adapter/recovery | Typed requests, rate scheduler, validated updates, unknown-order reconciliation, buy-first/validity policies, delta analysis. | Mocked full lifecycle including races passes; static-IP/product/tariff/API prerequisites verified. |
| 7. Runtime console — **handoff items built (2026-09-24); gate is the operator's** | Two-column controls + graph, all dependencies, honest readiness, exact economics labels, detail panels. Done: the trade controls page, every profile group editable, draft/saved/active held apart, Save/Reset/Apply, statutory charges, live evaluation, the run switches on both pages, the execution book with unwind, and `npm run e2e` (17 checks). Added on the operator's instruction: the live runtime flowchart with per-node detail (`fd72213`) and a Trade Telemetry page (`53ffed6`). | Save→Apply and reconnect E2E; no fabricated live values; reduced-motion/responsive checks. |
| 8. Collector/session integration — **built 2026-09-24; gate is the operator's** | PostgreSQL projections, Telegram outbox, kill/drain/session/reset ownership, recovery at boot. Done: `0002_execution` and an idempotent projection swept per day, a durable-cursor Telegram outbox, boxes carried across the reset instead of dropped (`782a43b`), and recovery plus a Collector sweep at boot. Verified against a real PostgreSQL through an outage. | Outages don't lose outcomes; no unfinished state deleted at feed close/reset. |
| 9. End-to-end qualification | Load/replay on deployment-class CPU, final maths review, failure matrix and docs. | All acceptance checks pass; performance evidence attached; live enablement remains a separate explicit action. |

Frontend shells can proceed alongside pure maths once contracts stabilize; live controls
remain unavailable until backend capability exists. Recovery and durable paper work
must precede any live execution. No implementation step authorizes an actual trade or
deployment merely because its code compiles.

## 19. Test matrix and review requirements

Write failing regression tests before implementing sensitive behavior. Use unit tests
for arithmetic, integration tests for ownership/API/durability, and E2E for critical
console flows. Apply the user's coverage requirement to new modules and report actual
coverage using available tooling; passing tests alone does not establish a percentage.

- Payoff identities for both directions and varied underlying settlement values;
  same-expiry/lot metadata rejection; irregular strike ladders and missing CE/PE pairs.
- Net-only entry: large gross/insufficient net rejects; gate equality passes; absent
  fees reject; no independent gross threshold; detection versus fill-based net differs
  only by actual prices/fees and removing entry allowance.
- Depth: exact fit, partial final level, empty side, invalid ordering/price, insufficient
  L5, distinct levels per leg, quantities in units, overflow, tick rounding, VWAP display
  not used as order limit, no duplicated depth/slippage deduction.
- Slow oracle versus shared A/B factorization for all bands/directions/Q; deterministic
  selection; tie rules; side cache invalidation across every relevant revision.
- Exit fixtures from section 7; OR capture logic; strict positive net; floor alone
  holds; convergence priority; zero denominator; manual/expiry risk bypass; no repeated
  safety buffer/allowance deduction from realised P&L; partial remaining quantities.
- Snapshot coherence under simultaneous updates; initial-second capture; sustained
  bursts and missed ticks; no frame dependency for clocks; clock adjustment immunity;
  unchanged values eligible; generation reset invalidates previous connection data.
- Margin unavailable/partial response remains unknown; account-budget/P&L baseline
  adjustment once only; overlapping boxes and pending reservations; account context
  changes while a proposal waits; no Watcher network/disk dependencies.
- Fill reducer: duplicate/out-of-order callbacks, partial then cancel, fill after cancel
  request, rejected leg, timeout after broker acceptance, unknown correlation lookup,
  late recovery, conflicting quantities, same-box duplicate heartbeat proposals.
- Crash immediately before/after intent durability, dispatch, reply, fill and projection;
  torn journal tail; disk full; missing database; restart while paper config holds live
  exposure; no blind request replay or false-flat results.
- Partial/unwind OFF/ON, buy-first OFF/ON, DAY/IOC and MARKET policy separately; rate
  capacity reserved for risk reduction; freeze slicing and changed charge order count.
- Save without activation, Apply saved revision only, conflict/persistence failure,
  dirty form plus SSE, profile switch, mode lock, all control dependencies and units.
- UI graph reflects paper/live/recovering/blocked/disconnected and notifications;
  no fake completion animation; bounded update rate, keyboard access, reduced motion,
  narrow-screen readability and long-label/value separation.

Run `cargo fmt --check`, `cargo test`, `cargo clippy --all-targets -- -D warnings`;
from ui run `npm test`, `npm run typecheck`, `npm run build`, and coverage/E2E commands
added for the critical flows. Benchmark release separately from debug tests. The prior
audit's 224 Rust/93 UI counts are historical, not results for future changes or this plan.
Use independent code, security, and maths review for new execution/control boundaries.

## 20. Completion definition and reference checks

Deliver a headless engine that continuously ingests, evaluates immutable 50 ms snapshots,
enters only on qualifying expected net and valid admission, monitors actual positions,
and durably accounts for every execution outcome. The console reflects those states
and applies versioned controls without participating in the decision loop. The measured
hot path is bounded and free of APIs. Broker latency is measured, not hidden.

Before calling the plan implemented, rederive both entry and exit equations from the
reference and verify executable golden tests. Check that no old touch-only/age-only/
gross-only gate slipped back in. Confirm the newest drawing's delta control is in
Executioner and Opportunity Sensor remains deferred. Report unresolved decisions and
external verification gaps rather than inventing defaults or success evidence.

Technical references checked during planning:

- [Tokio missed-tick policy](https://docs.rs/tokio/latest/tokio/time/enum.MissedTickBehavior.html):
  use Skip rather than catching up through old evaluation ticks; timers are not hard real-time.
- [Tokio watch](https://docs.rs/tokio/latest/tokio/sync/watch/index.html):
  latest-state communication; do not use it as an order-event ledger.
- [Rust Arc](https://doc.rust-lang.org/std/sync/struct.Arc.html):
  shared ownership does not itself freeze interior mutable data; publish immutable payloads.
- [Dhan feed](https://dhanhq.co/docs/v2/live-market-feed/):
  event-based updates and Full five-level fields; no synchronized full-universe refresh requirement.
- [Dhan funds/margin](https://dhanhq.co/docs/v2/funds/):
  use broker-derived indicative estimates outside evaluation, with account context recorded.

Do not infer deployment success from this document. It is a plan anchored to a source
revision, user decisions, mathematical references, and documented API capabilities.
