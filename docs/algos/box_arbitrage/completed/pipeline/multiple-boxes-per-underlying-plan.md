# Multiple boxes per underlying — plan, 2026-09-29

**Status: decided by the operator on 2026-09-29; built on 2026-09-30 (`4d1461d`, handoff §6av).**
Decision EVAL-12 in [decisions.md](../../../../plans/decisions.md); build order step 2 (§20). Row 73 was
answered the same day. §1 describes the code before the build.

## 1. Today

- **The setting exists but cannot be used.** `watcher.duplication` has two values:
  - `highest_expected_net`, which every saved profile carries;
  - `multiple_per_underlying`, which validation refuses as not built (`control/validation.rs`)
    and Trade Controls' entry panel shows disabled, with the reason.
- **The evaluator keeps one best box per underlying each pass,** whatever the setting: every
  candidate on an underlying competes through `better()` (`watcher/evaluator.rs`), and only the
  winner can be proposed. `highest_expected_net` also holds the winner back while the underlying
  already holds a box, in flight or open (`underlying_held`).
- **A box's identity includes its direction.** `box_key` is the underlying, expiry, both strikes
  and long or short (`watcher/outcome.rs`). The "already live" and "in flight" guards therefore
  would not stop a short box on a pair that is open long. Today that cannot happen, because
  `underlying_held` blocks any second box on the underlying.

## 2. Decided (the operator, 2026-09-29)

With `multiple_per_underlying` on:
1. **Every box that clears the gate is eligible.** Boxes on one underlying no longer compete for
   the best: each is judged on its own expected net, as for a single box.
2. **No identical box ever reaches the executioner.** A box's pair is its underlying, expiry,
   lower strike and upper strike, **without its direction**. No two proposals in a pass share a
   pair, and no proposal shares one with a box in flight or holding exposure, in either
   direction.
3. **A pair that qualifies both long and short** proposes only the direction with the higher
   expected net. Ties follow `better()`'s existing order.
4. **Boxes that share a strike are independent** (row 73, answered 2026-09-29). 18000/18100 and
   18100/18200 are two boxes and may both trade. Each is walked on the whole book, as for a single
   box; Dhan's quote and the fills decide.
5. **A proposed pair leaves the watcher's entry evaluation** until the executioner has finished
   with the box: its orders, partial fills, hold, exit, partial exit and any unwind. The
   executioner then hands the pair back, and it is evaluated again. It is skipped before it is
   priced, so it costs the pass nothing. Its exit is still monitored as today: the watcher prices
   the exit, and the executioner executes it.

With `highest_expected_net` on, nothing changes.

**Choices the build makes, which the operator may overrule:**
- **Order within a pass:** proposals take the headroom in expected net order, highest first, so
  a shortfall drops the smallest.
- **Everything downstream is per box, as today:** margin admission and the exact margin check,
  Dhan's quote, stage 2 on 20 levels, hedge-first entries once built, and the partial-entry
  fail-safe.
- **The opportunity table** may show several rows per underlying; each keeps its own status.

## 3. What it touches

These are design notes, not code:
- **The evaluator:** gather every qualifying candidate per underlying instead of one best;
  collapse each pair to its better direction; drop pairs in flight or held; reserve headroom in
  net order.
- **The guards:** a pair key without direction beside `box_key`, carried by the in-flight line
  (`execution/line.rs`) and the live keys (`execution/orders.rs`), and a counter for proposals
  held back because their pair is taken.
- **Validation and the console:** accept `multiple_per_underlying`, and enable the option in
  the entry panel.
- **The depth feed:** more boxes can be near or qualifying at once. That is what the third,
  on-demand depth socket is for (FEED-7).

## 4. Two boxes that share a leg (row 73, answered)

The question was whether 18000/18100 and 18100/18200, sharing the 18100 legs, may both trade.
**The operator's answer: yes, they are independent boxes.** What this accepts:
- **Depth:** each box is walked on the whole book at the shared contract, so two proposals in one
  pass can count the same resting quantity. Dhan's quote re-prices each order, and a leg that
  does not fill is handled as a partial entry.
- **Positions:** Dhan nets positions per contract, so opposite legs at the shared strike cancel
  in Dhan's position view. The engine tracks each box by its own orders and never reads its state
  from positions (SAF-4).

## 5. Guards for the build

Each is watched failing with its fix undone:
- two boxes on one underlying with different pairs are both proposed;
- the same pair never twice: not in one pass, not while one is in flight, not while one is open,
  in either direction;
- a pair handed to the executioner is not priced again until the executioner hands it back;
- two boxes sharing a strike are both proposed;
- a pair qualifying long and short proposes only the higher expected net;
- with `highest_expected_net`, one best box per underlying and the held-underlying rule, as today;
- headroom is taken in expected net order;
- validation accepts `multiple_per_underlying`, and the console enables it.
