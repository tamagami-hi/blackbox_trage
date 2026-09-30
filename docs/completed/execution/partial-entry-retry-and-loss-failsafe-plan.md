# Partial entry: retry while it qualifies, rewind when it disappears, and a loss fail-safe — plan, 2026-09-28

**Status: built 2026-09-30, step 3** of [decisions.md](../../plans/decisions.md) §20 (ENT-6, in
force): decision 7, a drain or the close-by rewinds, `db3aaee` (handoff §6bb); decisions 2, 3, 5
and 6, the loss fail-safe, `6d02930` (§6bc); decision 1, the entry gate and the retry share as the
retry's floor, with every aborted entry naming its reason, `15254a9` (§6bd); decision 8, a Quote
pause waited out, `71feb70` (§6bd); decision 4, `retry_attempts` as the outer cap, was already
built. It was built with hedge-first entries
([hedge-first-entries-exits-and-open-box-tracking-plan.md](../../plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md) §2, `dcbe600`).
The behaviour it changed is in [partial-entry-and-rewind-as-built.md](partial-entry-and-rewind-as-built.md),
updated for each change. Of the §9 adjustments, the third (a drain rewinds) is decision 7; the
second, the spread inside the loss, is plan §0a row 82; the first, a retry only on new
information, was not built, and `retry_attempts` caps the rounds instead.

## 1. The operator's intent

1. The rewind should come late. When one or more legs have filled and others have failed, the
   box is not reversed at once.
2. The failed legs are retried while the box is still profitable, or still qualifies to enter.
3. The box is rewound completely when it disappears: when it no longer qualifies.
4. **Fail-safe (new):** if the partly entered box loses more than its expected net while the
   engine is still trying to complete it, it is rewound completely, at once.

## 2. Terms the build must pin down

- **Qualifies.** The box's completion net, re-priced on Dhan's quote, is at least the qualify
  floor. Two readings of the intent:
  - **entry gate:** the same bar a new box must clear ("still qualified to enter");
  - **breakeven:** above zero after charges and slippage ("still profitable").
- **Disappears.** The completion net falls below the floor, or a short leg has no price on the
  side it needs at Dhan (no ask to buy, no bid to sell).
- **Loss, for the fail-safe.** What rewinding now would realise on what has filled: the credit
  from unwinding the filled units at Dhan's current touch (filled buys sold at the bid, filled
  sells bought back at the ask), less what they cost, less the entry charges already paid and
  the unwind's estimated charges. This is a different measure from the completion net: it prices
  getting out, not finishing.
- **Limit.** Loss greater than the box's expected net at the signal (1× by the operator's
  words), or a multiple of it the operator sets.

## 3. Proposed behaviour

A partial entry is judged whenever a leg ends and on every watcher pass while it is unfinished,
in this order:

1. **Fail-safe:** loss above the limit → rewind now: cancel working legs, unwind filled units.
   Journal the reason "fail-safe" and the loss.
2. **Refusal:** a refusal-class ending (margin, ban, freeze, invalid…) → rewind now, as today. A
   refusal cannot be retried.
3. **Qualify:** completion net at Dhan's quote at or above the floor → retry the short legs'
   remaining units at Dhan's prices, plus any aggressive ticks.
4. **Otherwise** the box has disappeared → rewind, reason "box disappeared".

Retries are paced by the leg endings and by the one-a-second Dhan quote, with no timer. Keeping
`retry_attempts` as an outer cap is recommended: every round spends up to four orders against
the 10-a-second rate and the day's budget, and a box that keeps qualifying at Dhan but never
fills at the exchange is the pattern of 2026-09-25.

Unchanged: an unexplained rejection is read back first; a box whose fills all complete but miss
the gate is Missed and unwound; an aborted box is refuted; unwinds escalate a tick per attempt.

## 4. Today versus the plan

| today | planned |
| --- | --- |
| Retry while completion net ≥ retry share × expected net | Retry while completion net ≥ the qualify floor (gate or breakeven) at Dhan's quote |
| Retries capped at `retry_attempts` (0–10) | Retry while qualified; the cap stays as an outer safety limit (decision 4) |
| No loss check on the filled legs | Fail-safe: loss above the limit rewinds at once |
| Rewind share acts only on working legs | Fail-safe acts in every unfinished state: working, awaiting a retry, retrying |
| Poll share reads working legs back (live) | Unchanged |
| A drain lets a partial entry keep retrying | Decision 7: rewind a partial entry when the engine drains |
| Paper: retry path only, on Dhan's quote | Same, and the fail-safe applies in paper too, so paper results stay honest |
| A retry whose Dhan quote cannot be read rewinds. Since `7fc0788` that includes no quote permit within 2 s, which is what a Quote pause after a 429 produces | The box has gone unpriced, not disappeared. Decide with §6 whether a retry should wait out a pause while the fail-safe watches the loss |

## 5. Where it would live (design notes, not code)

- **Fail-safe measure:** the watcher already prices each unfinished box every pass. The
  published `UnconfirmedBox` carries sides, filled units and fill turnover; the loss needs the
  touch on the exit side and the rate card for charges. A new `Settling::Rewind` reason carries it.
- **Price source:** the watcher's feed touch trips the fail-safe without waiting for a quote
  permit. The unwind that follows is priced on Dhan's quote anyway. Tripping on the feed alone
  can rewind on a phantom move, so decision 6 is whether a trip must be confirmed on Dhan first.
- **Qualify floor:** replaces the retry-share test in `watcher/pending.rs` `retry_or_rewind` and
  in `margin/confirm.rs` `confirm_retry`.
- **Executioner:** `retry_due` keeps the cap; `Aborted.detail` names the reason ("fail-safe",
  "box disappeared", "retries spent", "refused"); counters per reason.
- **Profile** (no defaults, each validated and shown in Trade Controls → Unconfirmed legs):
  - `execution.retry_floor`: `entry_gate` or `breakeven`;
  - `execution.failsafe_loss_multiple`: the loss limit as a multiple of the expected net (1.00
    by the operator's words).
- **Console and Telegram:** rewinds counted by reason; a fail-safe rewind names the loss it
  stopped.

## 6. Decisions for the operator

1. Qualify floor: the entry gate, breakeven, or keep the current retry share?
2. Loss measure: the cost of unwinding the filled legs now (recommended), or the completion net
   falling below minus the expected net?
3. Limit: 1× the expected net, as stated, or another multiple?
4. Keep `retry_attempts` as an outer cap? Recommended, with the existing range of 1 to 10.
5. Should the fail-safe act in paper (recommended) and on DAY-validity working legs (recommended)?
6. Trip on the feed's touch alone, or confirm on Dhan's quote first (slower by up to a second)?
7. On a drain or a close-by, should a partial entry rewind instead of retrying? Recommended.

## 6a. The operator's answers, 2026-09-29

1. **Qualify floor: the entry gate at Dhan's quote.** Only the unfilled legs are retried, and only
   while the box stays within the entry's criteria ("under the entry radar"). `retry_percent`
   stays as a second floor (§0a row 53): a retry needs the completion net at Dhan's quote to clear
   both the entry gate and the retry share of the expected net.
2. **Loss measure:** the cost of unwinding the filled legs now.
3. **Limit:** 1× the expected net, on one lot, as configured.
4. **`retry_attempts` stays the outer cap:** configurable on the control panel, at most 10.
5. **Scope:** it acts in paper, and on DAY-validity working legs.
6. **Trigger:** it trips on the feed's touch. The rewind's unwind is priced on Dhan's quote anyway.
7. **Drains:** on a drain or the close-by, a partial entry rewinds instead of retrying.
8. **Quote pauses:** once the fail-safe exists, a retry waits out a Quote pause instead of
   rewinding.

**Hedge-first changes the shape of a partial entry** (the plan's §2):
- stage 1 can leave one bought leg, a long option;
- stage 2 can leave both buys and at most one sell, a spread and a long option.

Both are bounded. A synthetic future, the 2026-09-25 loss, can no longer form.

## 7. Edge cases the build must cover

- A leg partly filled: only its remaining units are retried; the fail-safe counts what filled.
- A stale feed book: today the retry decision rewinds; the fail-safe should then price on Dhan.
- An unreadable Dhan quote: a retry rewinds (today); the fail-safe falls back to the feed.
- The day's order budget spent: rewind (today).
- A cancel refused with "Order Has Traded": the leg traded; it is read back (built 2026-09-25).
- A restart mid-retry: the round count is in memory. The correlation tags carry the round (`rN`),
  so the count can be rebuilt from the journal.
- Several partial boxes at once: each costs quote permits, so the one-a-second pacer is the limit.

## 8. How to prove it when built

- Unit tests on the pure measures: the fail-safe trips just above the limit and not at it; the
  qualify floor retries at the floor and rewinds just below; a refusal rewinds whatever the net.
  Each test must fail with its guard removed.
- Executioner tests with the scripted venue: a box with two legs filled and two cancelled by the
  exchange retries while it qualifies, rewinds when the quote moves below the floor, and rewinds
  at once when the filled legs' loss passes the limit; paper and live take the same path.
- A paper session with the fail-safe on, read against the refusal and rewind counters, before
  any live use.

## 9. Review against the morning's session (09:40)

The plan works in principle; three adjustments come from the data:

1. **Retry only on new information.** A box can keep qualifying on Dhan's data while the exchange
   refuses to fill it; that was the pattern of 2026-09-25. Each retry needs a changed book, or a
   different Dhan price from the one that just failed, and the attempt cap stays.
2. **Measure the fail-safe's loss without the spread.** Unwinding just after a partial fill
   already costs about one bid-ask spread on the filled legs. On YESBANK 22/23 (31,100 units) one
   ₹0.05 tick is ₹1,555, more than that box's ₹1,139.53 expected net. A limit of 1× the expected
   net, measured at the exit touch, would trip at once and make every partial an instant rewind.
   On MIDCPNIFTY (120 units) the same tick is ₹6. Measure the loss as the adverse move since the
   fill plus charges, or let the limit include the spread paid at the fill.
3. **Rewind partials on a drain** (decision 7).

A related entry filter, not part of the operator's plan: refuse a box whose quantity times one
tick exceeds its expected net, since one tick of slippage erases the edge.
