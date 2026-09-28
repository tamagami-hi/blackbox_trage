# Partial entry and rewind, as built — 2026-09-28

What the engine does today when a box's legs do not all fill. Read from the source at `28e9d0d`
(the module reshuffle; logic identical to `16a9c5a`, which algo_engine runs as
`0.1.1-dev.329`). Nothing was changed to write this. Line numbers are at `28e9d0d`.

**Changed later on 2026-09-28** (handoff §6u, §6x). The retry and rewind rules below still hold;
three things around them moved:
- **Where the stage lives:** its `confirmed` and `enter` are now `confirm_one` and `measured` in
  `margin/batch.rs`, which quotes every waiting command in one call.
- **When a retry rewinds:** also when no quote permit comes within 2 s, which is what a Quote
  pause after a 429 produces.
- **An unmeasured margin holds the entry:** an entry whose exact margin cannot be measured is held
  back, not sent (row 49).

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
  filled legs would realise if the box were rewound now; nothing computes that today.

## 2. Who decides what

| decision | where | rule |
| --- | --- | --- |
| A leg's ending is classed | `execution/retry.rs:86` `classify` | Retry, Rewind or ReadFirst (§3) |
| Rewind at once on a refusal | `executioner/retry.rs:28` `rewind_due` | any ended, unfilled leg classed Rewind |
| Unexplained rejection | `executioner/retry.rs:64` `confirm_rejections` | live only: read the order back from Dhan; still unexplained → Rewind |
| A retry is due | `executioner/retry.rs:36` `retry_due` | retry configured; box not rewinding; rounds so far < `retry_attempts`; every short leg either unsent or ended Retry-class. The box is published as awaiting a retry |
| Retry or rewind | `watcher/pending.rs:94` `retry_or_rewind` | once per round: walk each short leg's remaining units on the watcher's snapshot (the book must be live); completion net ≥ `retry_percent` % of the expected net → Retry, else Rewind |
| The retry is confirmed | `margin/confirm.rs:244` `confirm_retry` | the pre-trade stage re-prices the short legs on Dhan's quote; the share must still hold, else Rewind; an unreadable quote → Rewind |
| The retry is placed | `executioner/retry.rs:141` `retry_legs` | a stale round is ignored; a live box whose day order budget cannot cover the legs rewinds; otherwise only the short legs go again, for their remaining units, at the confirmed limits plus any aggressive ticks |
| Working legs: rewind share | `watcher/pending.rs:63` | every watcher pass while a leg is working: completion net at the touch ≤ `rewind_percent` % of expected → Rewind, sent once |
| Working legs: poll share | `watcher/pending.rs:68` | ≤ `confirmation_poll_percent` % → Verify: every working leg is read back from Dhan (live only), once per crossing |
| The entry finishes | `executioner/pending.rs:31` `settle` → `driver/finish.rs:14` `finish_entry` | every leg filled → Established, or Missed if the fills miss the gate; otherwise Aborted with the filled units as residual |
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

1. **No loss check on the filled legs.** Both shares judge the completion net. A legged box whose
   filled legs move against it is rewound only when finishing it stops paying, not when
   reversing it starts to cost more than it could earn.
2. **Retries stop at `retry_attempts`** (0 to 10) even while the box still pays, and continue only
   while the completion net holds the retry share of the original expected net, not the entry
   gate.
3. **Nothing re-checks between rounds**, and there is no timer, by design.
4. **The rewind share needs a working leg,** so under IOC it almost never runs.
5. **A stale or missing book** on the watcher's snapshot makes the retry decision rewind, and
   leaves the rewind share uncomputed for that pass.
6. **A drain does not stop a retry.** Only a new entry is refused while draining
   (`executioner/mod.rs:244`); a partial entry keeps retrying until its rounds or share run out.
   A stop or kill refuses every command.
7. **A restart forgets the round count** (it lives in memory); reconcile reads the working legs
   back, and an entry left partial is named for the operator.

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
