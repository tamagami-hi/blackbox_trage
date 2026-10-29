# Dhan's quote as the authority: the promotion quote, the shared poll, the switch, the deltas

**Status: decided by the operator on 2026-09-30 and 2026-10-01; built, and since partly retired by
FEED-19 (2026-10-01, `4ffb35c`).** **Built and in force:** §4, the shared quote poll (PRE-8),
`13c830c` (handoff §6bo), its idle call kept by the operator on 2026-10-29 (row 96); §6's journal
record (PRE-9), `f35bed2` (§6bq), with PRE-11's quoted book (`4c947ce`) and the `box_figures`
columns (`497704d`). **Built, then retired by FEED-19:** §3, the quote at promotion (PRE-7,
`0005f90`, §6bp), with §4's promotions rider; §5's switch, `execution.quote_before_orders`
(`0c1e0cf`, §6br), so the quote stays before every order (PRE-6); §6's 20-level source and its
gap cards; and the revised EXT-7's 20-level exit walk (`e303056`). **Retired by FEED-19 before it
was built:** §6's bias follow-up. **Not built:** what PRE-9 still asks, restated by the operator on 2026-10-29 (row 126: no 20-level source, no
winner, no bias follow-up), is step 4c with UPD-7 (row 127), placed after B and before C in
decisions §20 (ALG-16). Moved here from `next/` on 2026-10-27 (`611b9a9`). Written by the planning
agent from the operator's answers in the session that followed `1bb5875`. Decisions PRE-6 to PRE-9
and the revised EXT-7 carry them, now in box arbitrage's [decisions.md](../../decisions.md)
(FEED-12 and PRE-7 in the engine's [§21](../../../../plans/decisions.md#21-replaced)); the body
below is the plan as written, before FEED-19.

## 1. The premise

- **Three sources, independent, never matched.** The 5-level feed, the 20-level depth socket and
  Dhan's REST quote are separate streams from Dhan, each with its own timing, in a running market
  that moves between any two reads. No source is checked for equality against another. What can be
  measured is how far apart they are (§6).
- **Dhan's quote is the authority** before every order today, paid for with one REST call a window,
  because it is the broker's own figure at the moment of asking. The feed's stale books found false
  edges on 2026-09-25, which is why the quote was put in front of every order, and why the 20-level
  socket came after it.
- **Which source is right is settled only by live fills:** the one whose prices sit closest to
  Dhan's fills, and that said yes to more profitable trades, wins (§6). Until a live session gives
  that evidence, nothing moves the quote off the path.
- `1bb5875` walked exits past five levels on a 20-level book only while its first five levels
  equalled the quote. That premise was wrong and is replaced (`e303056`, EXT-7): the 20-level exit
  walk is a switch, loaded off, and walks the 20-level book on its own.

## 2. The structure, and its switches

| step | what | switch | state |
| --- | --- | --- | --- |
| 1. The 5-level feed | finds boxes (stage 1) | `watcher.quantity_aware`: touch only, or the five levels' depth and quantity | built |
| 2. **The quote at promotion** (PRE-7) | a box the feed qualifies or finds near is priced at Dhan's quote before its legs go on the 20-level socket; stale and false boxes stop here | `watcher.quote_before_depth`, **loaded on**; off only once the watcher can filter bad boxes on the 20-level data | **to build** (§3) |
| 3. The 20-level socket (stage 2) | the listed boxes evaluated on 20 levels, depth and quantity aware | `twenty_level_confirmation`, `twenty_level_decides` (EVAL-9 steps 1, 2), off | built |
| 4. **The quote before orders** (PRE-6) | the safeguard: every order priced on Dhan's quote | `execution.quote_before_orders`, **loaded on**; off only once the deltas (§6) show the 20-level book as good | **to build** (§5) |
| 5. The executioner | paper or live | the Live Trading switch, the operator's alone | built |

All quote calls, whatever they are for, ride one poll (§4).

## 3. The quote at promotion (PRE-7)

- **Who asks.** The watcher's pass lists the boxes it wants on the 20-level socket
  (`outcome.watch`: qualifying first, then near by nearness). Today that list goes straight to the
  watchlist. With `quote_before_depth` on, a box enters the watchlist only once the quote has
  confirmed it; until then its legs are not subscribed.
- **What is asked.** Each box awaiting promotion carries what pricing it needs: its four contracts,
  direction, width, quantity, the entry's pricing (touch or the depth pad), the rate card and the
  budgets. Its legs ride the next quote call when room allows (§4).
- **The verdict** (build, the conservative reading): the box is priced at Dhan's quote exactly as the
  pre-trade stage prices an entry (`confirm_entry`'s re-pricing, with no margin call). It is
  promoted when its expected net at the quote reaches the near share of its gate
  (`watcher.near_percent`), or the gate itself with near off. A promotion lasts the near linger
  (`near_linger_ms`), after which the box is quoted again if it is still wanted.
- **A refused box is refuted,** as PRE-3 holds a box the pre-trade quote refused: it waits until a
  disputed leg's book moves on the feed. So neither its promotion nor its entry is asked for again
  on the same stale book. The refutation travels the existing path (the executioner's `refute`,
  published on `Exposure`), so the watcher skips the box in every arm.
- **Entries.** With stage 2 on, an entry already waits for four live 20-level books, so the
  promotion quote adds at most one poll window (1.2 s) before the socket's first book. With stage 2
  off, an entry does not wait for promotion; it is priced at the pre-trade quote as today, and a
  refusal at promotion refutes it all the same.
- **Off,** the watchlist takes the pass's list directly, as today.

## 4. The shared quote poll (PRE-8, EXT-6 §5)

- **One call per window.** Dhan's quote allows one call a second; the pacer spaces them 1.2 s
  (a 200 ms guard). Every quote the engine needs rides that call.
- **Room.** At most 1,000 instruments and 250 boxes a call. The spots ride at most once a selector
  interval and take their room first: with 218 spots due, 782 contracts are left, 195 boxes.
- **Riders, in order,** each only while room remains:
  1. the waiting commands (entries, retries, exits, unwinds), in ticket order, and the spots when
     due;
  2. the open boxes' legs: a Dhan mark for every open box, the exit's pre-quote at
     `exits.prequote_percent` of the minimum hold, and the book an exit after the hold is decided
     on;
  3. the boxes awaiting promotion (§3), best standing first.
  Whatever does not fit waits for the next call. A command that does not fit is carried, as PRE-2
  does today.
- **When no command waits,** the poll still calls once a window for the open boxes and the
  promotions, so the window is never wasted; with nothing to carry, it does not call.
- **The exit pre-quote** (EXT-6): at `prequote_percent` of the hold (the operator's 70, so 1,400 ms
  of 2,000), the box's legs ride the next call; when the hold ends, the exit is decided on that
  quote, so a box that qualifies goes at once on a Dhan price about 600 ms old. After the hold,
  exits are decided on the freshest Dhan quote of the box, at most one window old, and confirmed as
  today. `exits.prequote_percent` is unset in saved profiles, so off until the operator sets 70.
- **The stage becomes the poll.** `margin/batch.rs` `forward` today waits for a command and quotes
  what is waiting. It becomes a loop over windows: gather commands without waiting, add the open
  boxes and the promotions, call, then hand each rider its books.

## 5. The quote before orders, as a switch (PRE-6, EVAL-9 step 3)

- `execution.quote_before_orders`, loaded on. **On,** nothing changes: every entry, retry, exit and
  unwind is priced at Dhan's quote (PRE-1).
- **Off** (sockets plan §6 step 3): an entry the 20-level book decided (EVAL-9 step 2, four live
  books) goes to the margin check and the executioner without a quote, its limits from the 20-level
  walk the proposal already carries. Every other entry is still quoted. **Exits, retries and
  unwinds keep their quote** unless the operator decides otherwise.
- **Validation:** off requires `twenty_level_decides` on, so no order can go out on the 5-level
  feed's prices alone.
- It reverses PRE-1 and the settled fact "order limits come from Dhan's REST quote" for those
  entries only; the handoff says so when it is built.

## 6. The delta record (PRE-9), replacing metric 2's exact matches

- **Per entry, per leg,** at the moment each source is read for it: the walked price for the
  order's quantity and the book's age, from the 5-level feed, the 20-level book and Dhan's quote,
  and the verdict each gave. In live, Dhan's average fill price for the leg.
- **The deltas:** quote vs 20-level (measurable now, in paper too), and in live quote vs fill and
  20-level vs fill, signed per side so a positive delta is always a worse fill, in rupees and ticks.
- **Per box:** the outcome (filled in full, partial, rewound, refused) and the realised net against
  the expected net each source predicted.
- **The winner** has the smaller typical delta to the fills (median and 90th percentile) and the
  more profitable trades among those it said yes to.
- **Selection bias:** while the quote gates every order, a box only the 20-level book passed never
  trades. For each such box the record keeps the quote's prices over the next few seconds, so the
  comparison shows what it would have met. The console states the bias beside the figures.
- **Where:** journalled with the entry's records (so the collector projects it into PostgreSQL,
  kept forever under REC-8 as per-box figures), summed on Trade Controls where metric 2's line is
  today, and per box on Trade Telemetry once step 4b builds its tables.

## 7. Build order (inside decisions §20)

1. The shared poll with the exit pre-quote and the promotion quote (§3, §4): step 5.
2. The delta record (§6): step 4, replacing metric 2's exact-match counts.
3. The quote-before-orders switch (§5): step 7, as EVAL-9 step 3.

Each lands green with its guards watched failing, as every step does.

## 8. Only a live session can say

- How far each source sits from Dhan's fills, and so which is authoritative.
- How long a promotion quote delays the first 20-level book in practice.
- Whether the 20-level book lands as many profitable trades as the quote.
