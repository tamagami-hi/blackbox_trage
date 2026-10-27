# Cover-led legging, quote-locked retries and the re-quote, 2026-10-02

**Status: decided by the operator on 2026-10-02 (ENT-11 to ENT-15, EXT-8, EVAL-13); built by the
build agent the same day: `dbd91f9`, `fc73d55`, `6170b03`, with `427f2e5` and `c823370` (handoff
§6ck to §6cp).** Moved here from `next/` on 2026-10-27. The operator read a box-spread execution
playbook prepared with another agent (summarised in §2, not copied) and asked for the executioner
to be evaluated against it and upgraded where it helps the engine: land more boxes, keep every
state money-safe, decide everything from placing to exiting on Dhan's quote, and stay inside
Dhan's order limits.

## 0. What the operator asked, in order

1. Dhan's quote before entry decides the entry and its limits (it already does).
2. Hedging is not "buys first, then sells". Any two legs may go at once, **never two legs of the
   same strike**, and a sell never goes before the leg that covers it.
3. When a leg fails, try **other legs** rather than the same one again, all at the prices of the
   quote taken just before entry. Those prices are kept until the box completes: the feed is
   never used to price a retry.
4. Each leg may be retried up to `retry_attempts` times (2 in the saved profile) at those prices.
   Once every combination and retry is spent, **quote again**, and try again at the new prices
   **only while the gate still holds**. When it no longer holds, the playbook's stuck-state rule
   decides between finishing and unwinding.
5. Entries stay allowed on expiry day and the playbook's other no-entry days, but **no new entry
   on an underlying while another box on it is mid-way** (entering, exiting, unwinding or holding
   a residual). A complete, locked box does not block (operator's answer, 2026-10-02).
6. Every order goes from the trading account; the helper account only shares quote and Margin
   Sense calls (ACC-1).
7. After the build, a bug hunt of the executioner stage, including Dhan's order rate limits.

## 1. The executioner today

- **Hedge-first at the box's level** (ENT-2, EXT-6): within an entry, exit or unwind attempt, no
  sell is placed until **every** buy of the attempt has filled. It is safe, but coarse:
  - an entry whose K1 call filled and whose K2 put did not holds a naked long call while the put
    is retried, though the K2 call sale that would cover it is allowed;
  - an exit whose K1 put buy-back filled and whose K2 call buy-back did not cannot sell the K2
    put, which no longer covers anything. The attempt ends, the box goes to `NeedsIntervention`,
    and the watcher unwinds the rest. That is what happened to the 7 partial exits on 2026-10-01
    (journal; paper).
- **Retries priced on the feed:** a leg that could not fill waits for the watcher, which walks
  the 5-level feed. If the feed says the box still clears the retry share, the pre-trade stage
  takes a fresh Dhan quote and re-confirms. If the feed says it does not, the box is rewound
  without asking the quote. Each retry costs a watcher pass and a quote call.
- **The in-flight checks read the feed:** the fail-safe (unwinding the fills would lose more than
  the expected net) and the poll and rewind shares (ENT-4, ENT-6) run on the feed every pass.
- **No guard on an underlying** with a box mid-way. EVAL-12's `multiple_per_underlying` mode,
  which the saved profile uses, lets a second box on the same underlying enter while the first is
  still legging in or being unwound.
- **Evidence:** on 2026-10-01 (paper), 75 of 76 entries filled every leg at the first try; paper
  fills from the quote's own depth, so it cannot show legging risk. Seven exits came up a leg
  short and finished through an unwind. No live entry has run since live was unlocked.

## 2. The playbook: adopted, adapted, left out

| playbook | here | why |
| --- | --- | --- |
| **The cover invariant:** a short never exceeds the filled long of its own type, working sells counted as filled | **adopted** as the one sequencing rule, for entries, exits and unwinds alike (§3.1) | it is exactly the set of safe states; every forbidden state (a naked short, a synthetic future) breaks it |
| No two legs of one strike at once (the operator's rule) | **adopted** (§3.2) | the operator's; the cover rule alone already forbids every synthetic, so it costs at most one round trip |
| Live edge before every order | adapted: retries go at the cycle's quote prices, so they can only fill at or better than that quote's net; the edge is checked again at each re-quote | fills at a limit can only be at or better than the limit |
| Liquidity ranking (`depth_ratio`) | adopted inside a round: the harder leg is placed first | the hard leg gets the book first |
| Vertical-first legging (one buy, its cover, the other buy, its cover) | **not adopted**: both buys go together, then each cover as soon as its long fills | IOC orders resolve in milliseconds, so placing the buys together never holds a naked long longer than placing them in sequence would, and it saves two round trips |
| Hedge each fill increment (a cover sized to a partial fill) | **left out for now** | a dispatch carries no quantity of its own in the journal; a cover waits for its long to fill in full. Needs a journal format change (§6) |
| Shrink the box to the filled quantity | left out | the same reason; the remainder is retried, then re-quoted, then the box finishes or unwinds |
| Stuck-state rule: finish if it beats unwinding and holds the floor, else unwind | **adopted** at each re-quote (§3.4) | the operator's choice for a gate that has gone |
| Stuck-state waiting with a resting order and wait budgets (`T_base`) | **not adopted** | a resting DAY order is a different lifecycle; IOC plus re-quote cycles bound the wait instead |
| Exit shorts first | already so (EXT-6), now per type (§3.6) | |
| Exit revert (re-sell the bought-back short to restore the box) | not adopted | EXT-6: a begun exit is completed, never reversed |
| Unwind: sell the excess long first, then each short, then its long | adopted, through the cover rule and the round priority (§3.6) | |
| Two cutoffs, kill switch, reconciliation, freeze quantity, rate limits | already built (CLK-3 to CLK-5, the kill switch, the fund reads of MRG-6 and MRG-12, ORD-4, the pacer) | corrected 2026-10-02: the `box_versus_broker_delta` switch listed here was never read by the engine, and is removed (UPD-7) |
| No entries on expiry day or around events | **not adopted** (operator) | replaced by the underlying guard (§3.7) |
| Slices for size | not adopted | the engine sizes each box to the depth already (`depth_pad_percent`) |

## 3. The design

### 3.1 The cover rule

Legs are indexed `0` K1 CE, `1` K2 CE, `2` K2 PE, `3` K1 PE. The calls `0` and `1` cover each
other, as do the puts `2` and `3`. The strikes are K1 `{0, 3}` and K2 `{1, 2}`. For each option
type, the long is the leg bought at entry, and the short is the one sold.

**A buy is always allowed.** A sell on a leg is allowed only if, once it has filled in full, the
long of its type is still at least the short of its type, counting the other leg's filled units
only:

- **entry** (opening): selling the short needs its long filled for the whole box (`filled long ≥
  filled short + remaining short`, which is the box's quantity);
- **exit and unwind** (closing): selling a long needs what stays held after the sale to cover the
  short still held (`held long − remaining sale ≥ held short`). An unwind's excess long, whose
  short was never filled, sells at once.

This replaces ENT-2's and EXT-6's rule that every buy fills before any sell (ENT-11).

### 3.2 Rounds

A round places every leg that may go now, subject to:

1. **The cover rule** (§3.1).
2. **One leg per strike in flight** (the operator's rule): a leg is not placed while another leg
   of the same strike is working or chosen in the same round. At most two legs go together, one
   at each strike.
3. **Which leg a strike takes**, in order:
   - a leg that has not just failed before one that has (try the other leg after a failure);
   - a sell (a cover just freed, or an excess long) before a buy, since it closes exposure;
   - the harder leg first, by depth ratio: units the quote's book offers at or inside the leg's
     limit, divided by the units it still needs.
4. Inside a round, the harder leg is placed first.

Paper loops rounds until nothing more may go. Live places a round, and each broker update that
ends the round's last working order lets the next one go.

**Worked example, long box** (buy C1 and P2, sell C2 and P1), IOC:

| round | sends | result | holds |
| --- | --- | --- | --- |
| 1 | C1 (K1) + P2 (K2) | C1 fills, P2 expires | C1 |
| 2 | C2 (K2) | fills | C1 + C2, a vertical |
| 3 (retry 1 of P2) | P2 (K2) | fills | C1 + C2 + P2 |
| 4 | P1 (K1) | fills | the box |

Today the same entry holds a naked C1 through every P2 retry.

### 3.3 The cycle's prices and retries

- **The first cycle's prices** are the pre-trade quote's: each leg's limit and the quote's depth
  for it. They stay until the box completes or the cycle is replaced by a re-quote. **No retry is
  ever priced on the feed** (ENT-12).
- A leg that ends unfilled for a reason a retry can mend (IOC expiry, a broker cancel it did not
  ask for, a rate limit; unchanged from ENT-5) may be placed again **up to `retry_attempts` times
  in the cycle**, at the cycle's prices, by the executioner itself, at once, with no watcher pass
  and no quote. A refusal still rewinds at once (ENT-5).
- A retry is a new entry round (a new correlation id), as today.

### 3.4 The re-quote

Once some leg still needed has spent its retries, and nothing else may go:

1. The box waits for a **re-quote**: the watcher asks, and the pre-trade stage takes a fresh Dhan
   quote of the box's four legs (one quote call; a Quote pause is waited out, as ENT-6's
   decision 8). The feed is never consulted.
2. The decision, at that quote, with the fills so far:
   - **finishing net**: the expected net if every remaining leg filled at the quote's walk for
     its remaining units;
   - **unwinding result**: what reversing every filled leg at the quote's touch would leave,
     charges both ways (the fail-safe's loss, negated).

   | at the re-quote | then |
   | --- | --- |
   | finishing net ≥ the entry gate **and** ≥ `retry_percent` of the expected net: **the gate holds** | a new cycle at the quote's prices: its own first try, then up to `retry_attempts` retries per leg |
   | the gate has gone, and finishing net ≥ `rewind_percent` of the expected net (the floor) **and** ≥ the unwinding result | a **finishing** cycle at the quote's prices, as above; the box is established on completion even though it is below the gate (EVAL-13) |
   | anything else, or a leg the quote cannot price | rewind: cancel what works, abort, unwind at the quote |

3. **This repeats after every cycle**, the price fixed within each (the operator, 2026-10-02).
   There is no count: the loop ends when the box completes, the table above rewinds it, the
   fail-safe trips, the engine drains or passes the close-by, or a new cycle would not fit Dhan's
   order windows with every box's closing orders kept (ORD-9). With `retry_attempts` 0, every
   failed attempt takes a fresh quote. (Built first with a `requote_attempts` cap, unset meaning
   none; removed the same day.)

### 3.5 The in-flight checks on Dhan's quote

While a box is entering, its four legs ride the quote poll (with the open boxes), and the
watcher's in-flight checks read the quote instead of the feed (ENT-14):

- **fail-safe**: unwinding the fills at the quote's touch would lose more than the expected net,
  **and** finishing at the quote does not clear the retry share. A box that can still be finished
  above the gate is never rewound by the fail-safe;
- **the poll and rewind shares** (ENT-4) on the quote's touch for the remaining legs;
- only a quote taken after the entry began counts; with none, nothing is decided that pass.

### 3.6 Exits and unwinds

The cover rule and the round rules apply to every attempt:

- **exits**: both buy-backs together (they are at different strikes), then each long once its
  type's short is bought back. A failed buy-back no longer stops the other type's long from being
  sold. The attempt ends when nothing more may go, and the rest is unwound as today (EXT-0,
  EXT-4: re-priced on the quote, one tick deeper per attempt, never stopping) (EXT-8);
- **unwinds**: an excess long sells first, each short is bought back, then its long sells. A drain,
  the close-by or the expiry guard still falls back to the 5-level book when the quote cannot be
  read (FEED-19), so a box always gets out.

### 3.7 The underlying guard

The executioner refuses an entry whose underlying (symbol) has a box **mid-way**: one in
`Establishing`, `Closing`, `Unwinding` or `NeedsIntervention`, or with an entry, exit or unwind
pending. An `Open` box does not block. The watcher skips such underlyings too, so no quote or
margin call is spent on an entry the executioner would refuse (EVAL-13).

### 3.8 Accounts

Orders, cancels, order reads, fund reads, trade history and the exact margin stay on the trading
account (ACC-1). The re-quote and the in-flight quotes are quote calls, so they share both
accounts' quote windows (`accounts::take_turn`).

### 3.9 Order limits

- Every placement passes the session's order meter (10 a second, 250 a minute, 1,000 an hour and
  7,000 a day), and every order call (placement, cancel, read) also passes the pacer's order
  bucket, so the engine never sends faster than Dhan allows.
- Worst case for one entry: each leg is placed at most `(1 + retry_attempts)` times per cycle,
  over `(1 + requote_attempts)` cycles. With 2 and 1 that is 6 orders a leg, 24 a box, against
  the 8 reserved at accept today.
- A retry or a re-quote cycle checks the day's room first, as retries do today.

## 4. Settings

| field | meaning after this change |
| --- | --- |
| `execution.retry_attempts` | each leg's retries in a cycle, at the cycle's prices |
| `execution.retry_percent` | the gate's share at a re-quote (with the entry gate), and the fail-safe's precedence (§3.5) |
| `execution.rewind_percent` | the rewind share (ENT-4), and the floor for a finishing cycle (§3.4) |
| `execution.confirmation_poll_percent` | unchanged, on the quote |

## 5. Tests that must bite

- The cover rule: no sell is ever placed before its own type's long has filled (entry); no long is
  sold while it still covers a short (exit, unwind); an excess long sells at once.
- No two legs of one strike are ever working together.
- A failed leg yields its strike to the other leg there.
- Retries never read the feed, and go at the cycle's limits.
- After `retry_attempts`, a re-quote is asked for, and again after every cycle; at the quote the
  gate holds, a finishing cycle starts, or the box rewinds, each by the table in §3.4; a new
  cycle that would not fit the order windows rewinds instead.
- A finishing cycle's box is established below the gate.
- The fail-safe does not rewind a box that can still be finished above the gate.
- The underlying guard refuses mid-way, admits beside an open box.
- The order meter is passed by every placement.

## 6. Not built, and why

- **Hedging each fill increment and shrinking the box:** needs each dispatch to journal its own
  quantity, a format change across replay, recovery and the collector. A cover waits for its long
  to fill in full.
- **Waiting with a resting order:** see §2.
- **The exit revert:** see §2.
