# Partial entry and rewind, as built — 2026-09-28

What the engine does today when a box's legs do not all fill. Read from the source at `28e9d0d`
(the module reshuffle; logic identical to `16a9c5a`, which algo_engine runs as
`0.1.1-dev.329`). Nothing was changed to write this. Line numbers are at `28e9d0d`.

**Changed later on 2026-09-28** (handoff §6u, §6x). The retry and rewind rules below still hold;
three things around them moved:
- **Where the stage lives:** its `confirmed` and `enter` are now `confirm_one` and `measured` in
  `margin/batch.rs`, which quotes every waiting command in one call.
- **When a retry rewinds:** also when no quote permit comes within 2 s, which is what a Quote
  pause after a 429 produces. **Since step 3's F3 (handoff §6bd) such a retry waits the pause out
  instead.**
- **An unmeasured margin holds the entry:** an entry whose exact margin cannot be measured is held
  back, not sent (row 49).

**Changed on 2026-09-30, step 3** (handoff §6ba to §6bd):
- **Hedge-first entries (ENT-2, `dcbe600`):** the sells are held back until both buys are
  confirmed filled (`driver/hedge.rs` `held_back`), then sent at once at the entry quote's limits
  (`stage_two`: in `enter()` for paper, in `settle` for live). A rewind never sends them; a retry
  of a missing buy keeps them back. So §4 step 1 now sends the two buys, and a partial entry can
  hold only long options, or a vertical spread and a long option.
- **A drain or the close-by rewinds (ENT-6 decision 7, `db3aaee`):** §6 item 6 no longer holds.
- **A restart rewinds an entry it cannot finish (ENT-9, `11b0f8f`):** §6 item 7.
- **The loss fail-safe (ENT-6 decisions 2, 3, 5, 6; handoff §6bc):** §6 item 1 no longer holds.
  On every watcher pass, before any other rule, an unfinished entry whose filled legs would lose
  more than its expected net if unwound at the feed's touch now is rewound at once, journalled
  "fail-safe" with the loss, and counted in `rewinds_fail_safe`.
- **The retry floor and named reasons (ENT-6 decision 1; handoff §6bd):** §6 item 2 no longer
  holds. A retry needs the entry gate as well as the retry share, on the feed and at Dhan's quote,
  where the fail-safe is measured first too; every Aborted record names why (§2's last rows).
- **A Quote pause is waited out (ENT-6 decision 8; handoff §6bd):** a retry whose quote is held by
  a pause keeps its round, published with the pause's end; the watcher asks again once it ends, the
  fail-safe watching every pass meanwhile; a drain or the close-by still rewinds it.

## 1. Words

- **Ended leg:** filled in full, rejected, cancelled or expired. **Working leg:** sent, not ended.
- **Partial entry:** at least one leg (or part of one) filled and at least one ended short.
- **Rewind:** the all-or-none reversal of an entry. Cancel every leg still working, journal the
  box `Aborted` with whatever filled as its residual, then unwind that residual.
- **Expected net:** the box's expected net at the signal. Since `0.1.1-dev.320` it is the net
  re-priced on Dhan's REST quote in the pre-trade stage, not the feed's.
- **Completion net** (`share.rs`, `live_net` and `retry_net`): the expected net recomputed as
  if the unfilled units were completed now at current prices, with the filled units at their
  real fill prices. It answers "does finishing the box still pay?". It is **not** the loss the
  filled legs would realise if the box were rewound now; since step 3's F1 that is `rewind_loss`
  in the same file, the measure the fail-safe trips on.

## 2. Who decides what

| decision | where | rule |
| --- | --- | --- |
| The loss fail-safe (step 3, F1) | `watcher/pending.rs` `assess`, `execution/share.rs` `rewind_loss` | first, on every watcher pass while the entry is unfinished: the filled units reversed at the feed's touch, less their cost, plus the entry charges and the unwind's charges, more than 1× the expected net → Rewind, journalled "fail-safe" with the loss, sent once |
| A leg's ending is classed | `execution/retry.rs:86` `classify` | Retry, Rewind or ReadFirst (§3) |
| Rewind at once on a refusal | `executioner/retry.rs:28` `rewind_due` | any ended, unfilled leg classed Rewind; since `db3aaee`, any ended unfilled leg at all while the engine drains or past the entry's close-by |
| Unexplained rejection | `executioner/retry.rs:64` `confirm_rejections` | live only: read the order back from Dhan; still unexplained → Rewind |
| A retry is due | `executioner/retry.rs:36` `retry_due` | retry configured; box not rewinding; rounds so far < `retry_attempts`; not draining and not past the entry's `close_by_ist_minute` (since `db3aaee`); every short leg either unsent or ended Retry-class. The box is published as awaiting a retry |
| Retry or rewind | `watcher/pending.rs:94` `retry_or_rewind` | once per round: walk each short leg's remaining units on the watcher's snapshot (the book must be live); completion net ≥ the entry gate and ≥ `retry_percent` % of the expected net → Retry (since step 3's F2; the share alone before), else Rewind "box disappeared" |
| The retry is confirmed | `margin/retry.rs` `confirm_retry` (in `margin/confirm.rs` until step 3) | the pre-trade stage re-prices the short legs on Dhan's quote; since F2 the fail-safe is measured there first, then the gate and the share must both still hold, else Rewind; an unread quote → Rewind, but since F3 a quote held by a pause → `RetryPaused`, and the round is asked for again when the pause ends |
| The retry is placed | `executioner/retry.rs:141` `retry_legs` | a stale round is ignored; a drain or a passed close-by rewinds (`retries_wound_down`, since `db3aaee`); a live box whose day order budget cannot cover the legs rewinds; otherwise only the short legs go again, for their remaining units, at the confirmed limits plus any aggressive ticks |
| Working legs: rewind share | `watcher/pending.rs:63` | every watcher pass while a leg is working: completion net at the touch ≤ `rewind_percent` % of expected → Rewind, sent once |
| Working legs: poll share | `watcher/pending.rs:68` | ≤ `confirmation_poll_percent` % → Verify: every working leg is read back from Dhan (live only), once per crossing |
| The entry finishes | `executioner/pending.rs:31` `settle` → `driver/finish.rs:14` `finish_entry` | every leg filled → Established, or Missed if the fills miss the gate; otherwise Aborted with the filled units as residual (`abort_entry`), its detail the reason: the one the rewind was ordered with, else draining or past the close-by, a refusal, or retries spent (`executioner/retry.rs` `why_short`, since F2) |
| The residual is unwound | `watcher/scheduler/positions.rs:35` → `watcher/dispatch.rs:155` → `margin/confirm.rs:279` → driver `unwind` | without asking: priced on the snapshot, re-priced on Dhan's quote, each attempt a tick deeper (`execution/plan.rs:122`) |
| The box is held back | `executioner/pending.rs:107` `refute_unfilled` | an aborted entry is not proposed again until the unfilled legs' books move |

`settle` runs after every broker update, placement reply and command for the box. Its order:
confirm unexplained rejections → cancel working legs if a rewind is due or ordered → wait while
any leg works → mark the box awaiting a retry if one is due → otherwise finish the entry.

## 3. How a leg's ending is classed (`execution/retry.rs`)

- **Retry:** Expired; Cancelled when the engine did not ask for it (an IOC the exchange could not
  match, `EXCH:16388 : Order Cancelled By System`); Rejected with a could-not-fill reason (price
  band, DPR, LPP, circuit, liquidity, no counterparty); `DH-904` rate limit; `DH-906` naming an
  unfillable price; a paper leg the book could not fill (`PaperShort`).
- **Rewind:** Cancelled when the engine asked for it; Rejected with a refusal reason (margin,
  funds, ban period, freeze, lot size, tick size, invalid, blocked…); any other placement code;
  an unexplained rejection once read back.
- **ReadFirst:** Rejected with no recognisable reason; `DH-908`/`DH-909` network errors; Transit.

Whether the engine asked for a cancel is whether its tag is in the executioner's withdrawn set
(`executioner/broker.rs:118`). The reason lists are `-unverified` (plan §0a row 34).

## 4. The sequence with today's settings

IOC, confirmation poll 80, rewind 50, retry share 85, retry attempts 2.

1. The watcher proposes a box. The stage quotes Dhan (at most one quote a second), re-prices it,
   measures its exact margin, and passes it on. The executioner journals it and sends all four
   legs without waiting for replies: buys first, then the 10 ms gap, then the sells.
2. IOC legs end within milliseconds: some trade, the rest are cancelled by the exchange
   (Retry-class). A refusal-class ending instead goes straight to step 6.
3. When no leg is still working, a retry is due: the box is published as awaiting a retry.
4. The watcher's next pass walks the short legs on its snapshot. A completion net of at least
   85% of the expected net sends a Retry; less, or a leg whose book is not live, sends a Rewind.
5. The stage re-quotes Dhan. If 85% still holds at Dhan's prices, the executioner places the
   short legs again (round 1, then 2) and the sequence returns to step 2. If not, it rewinds.
6. After the second round, or on any rewind: working legs are cancelled (live), the entry is
   journalled Aborted with the filled units as residual ("the book could not fill every leg at
   its limit"), and the box is refuted.
7. The watcher sees the residual and sends an unwind; the stage prices it on Dhan's quote; the
   reverse orders go out, each failed attempt a tick deeper, until the box is flat (Unwound).

Each round costs a watcher pass (25 ms heartbeat), a Dhan quote (the one-a-second pacer is
shared with every entry, exit and unwind) and the IOC round trip: about a round a second.

With **DAY** validity the legs stay working, so no retry is ever due. Only the two shares act,
each pass, on the completion net at the touch: 80% reads the legs back, 50% rewinds.

**The rewind is already late under IOC:** a partial entry is retried before it is reversed. It
is reversed early only for a refusal (which cannot be retried), an unreadable Dhan quote, a
leg with no live book, the day's order budget, or a completion net below the retry share.

## 5. Paper mode

- **Yes, paper entries are checked against Dhan's quote.** The pre-trade stage sits in front of
  the executioner for every command in both modes (`margin/exact.rs:175` `confirmed`, `:241`
  `enter`), since `0.1.1-dev.320` (`295786d`). It is the stage, not the executioner, that calls
  Dhan: the executioner holds no broker client by rule. The exact margin
  (`/v2/margincalculator`) is measured for paper entries too.
- An entry that fails at Dhan's quote never reaches the executioner (`entries_refused_quote`).
  One that passes carries Dhan's depth, and the paper fill walks that depth. With no Dhan session
  cached, the quote cannot be read and the entry is refused.
- Paper legs end at once: each fills what Dhan's depth allows, and a shortfall is cancelled as
  `PaperShort` (Retry-class). So a paper box never has a working leg, and the rewind and poll
  shares never act in paper; only the retry path does. Paper never cancels (`withdraw` returns
  early), never reads back (`verify` returns early) and never counts against the day's order
  budget. Paper retries and unwinds are quoted on Dhan like live ones.

## 6. What it does not do

1. ~~No loss check on the filled legs.~~ **Since F1 of step 3 (handoff §6bc) the fail-safe checks
   it:** on every pass, whether a leg works, the box awaits a retry or its retry is on its way, the
   filled units reversed at the feed's touch, less their cost, plus the charges both ways, more
   than 1× the expected net rewinds at once (`watcher/pending.rs` `assess`, paper and live). A
   filled leg with no live book leaves the loss unknown, and nothing trips on it.
2. **Retries stop at `retry_attempts`** (0 to 10) even while the box still pays, the operator's
   outer cap (ENT-6 decision 4). ~~They continue only while the completion net holds the retry
   share, not the entry gate.~~ **Since F2 of step 3 (handoff §6bd)** they need the entry's gate
   as well as the retry share, on the feed and again at Dhan's quote.
3. **Nothing re-checks between rounds**, and there is no timer, by design.
4. **The rewind share needs a working leg,** so under IOC it almost never runs.
5. **A stale or missing book** on the watcher's snapshot makes the retry decision rewind, and
   leaves the rewind share uncomputed for that pass.
6. ~~A drain does not stop a retry.~~ **Since `db3aaee` a drain or the close-by rewinds a
   partial entry** instead of retrying it: no retry is due, a Retry already on its way rewinds,
   and a live leg that ends short cancels the others at once. A stop or kill still refuses every
   command.
7. **A restart never resumes a retry; it rewinds** (ENT-9, `11b0f8f`). The round count and the
   entry order that allows a retry live in memory, so after a restart a Retry reads as stale.
   `reconcile` reads a live entry's working legs back, cancels what still works, and journals the
   entry Aborted with its fills as residual, paper too, so the watcher unwinds them. A leg still
   working after the cancel, or an entry with every leg filled, is named for the operator.

## 7. Settings rules (`control/validation.rs:255–282`)

- `confirmation_poll_percent` 1 to 100; `rewind_percent` below it.
- `retry_percent` above the poll share and at most 100; `retry_attempts` 0 to 10.
- None has a default. A retry share of 75 with a poll share of 80 is refused.

## 8. Friday's evidence

On 2026-09-25 the profile ran retry 95% and 5 attempts, before the Dhan quote check existed. The
two ADANIENT boxes retried five times at the same limits: the feed's book never moved, so every
round passed the share and failed at the exchange
([report](../../reports/2026-09-25/live-boxes-legged-on-dead-strikes.md)). Since
`0.1.1-dev.320` each round is re-priced on Dhan's quote and an aborted entry is refuted
([report](../../reports/2026-09-25/dhan-feed-probed-and-quote-confirmation.md)).
