# Margin checks, Margin Sense's share and the selector's minimum interval — plan, 2026-09-28

**Status: decided by the operator on 2026-09-29 (§7a), built 2026-09-30 and 2026-10-01**
(`6632dc1`, `265bee6`, `5101c03`; the foot of §7a). **Amended on 2026-10-29** (rows 100 and 129):
§7a's 16 of 20 calls and its ⌈added boxes ÷ 16⌉ no longer stand. Margin Sense stays at 8 a second,
its figure since `286abc6`, until the operator sets another after a measured session (MRG-8), and
the selector's minimum divides by Margin Sense's batch, whatever it is (UNI-4); the old figures
are in the engine's decisions §21. This records the operator's
proposals of 2026-09-28, what the code does today, the analysis, and the decisions (§7). Plan §0a rows 42, 43, 47 and 48. **None of it
is in the REST pacing brief**
([completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md](../../../../dhan/completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md)),
whose parts A to E were built the same day (handoff §6u). Once decided, this becomes a brief of
its own.

**Evidence:**
- [reports/2026-09-28/quote-429s-and-margin-refusal-loop.md](../../reports/2026-09-28/quote-429s-and-margin-refusal-loop.md);
- `algo_engine`'s `/api/state`, read after the close on 2026-09-28:
  - Margin Sense held 1,270 boxes, all measured;
  - the active profile has `selector.refresh_ms` 12,000, `margin.refresh_seconds` 300,
    `margin.pad_percent` 100, `execution.lot_multiplier` 1 and product `margin`.

## 1. Where margin is checked today

| step | where | what it asks | when |
| --- | --- | --- | --- |
| **Margin Sense** | `margin/rotation.rs`, its own task | `/margincalculator/multi` for one box: one lot, `includePosition` and `includeOrder` false, at the touch when measured | continuously; one box at a time; background priority, at most 8 a second; a box is re-measured once `margin.refresh_seconds` has passed (0 means once a session) |
| **Admission** | the watcher's evaluator (pure), through `margin/filter.rs` and `margin/admission.rs` | the cached one-lot figure × lots × pad, or a held exact figure for that box if larger (part D), against the remaining headroom | every pass, before a pair is priced; a box Margin Sense has not measured is blocked |
| **Exact check** | the pre-trade stage, `margin/exact.rs`, after Dhan's quote confirms the box | `/margincalculator/multi` for that box at the full quantity and the quoted limits, with `includePosition` and `includeOrder` **true** | once per entry that passes the quote, at critical priority, 3 s timeout |
| **Reservation** | the executioner | nothing from Dhan: it reserves the amount the order carries | at entry; released only on a confirmed close |
| **Fund rebase** | `margin/funds.rs` → `dhan/funds.rs` | `/fundlimit` | once at start, then whenever the count of closed, aborted or unwound boxes changes |

The exact check's three outcomes:
- **Above the headroom:** the stage sends `MarginRefused`. Since part D the executioner publishes
  it on `Exposure.margin_held`, and admission blocks the box until headroom covers the figure.
- **It fits:** the order's margin becomes the exact figure (`MarginBasis::Exact`) and goes on to
  the executioner.
- **No figure:** a 429, no permit within 2 s, a timeout or an error. Since `7886cf8` (row 49) the
  entry is refused and held: until the pause ends after a 429 or no permit, and for 60 s otherwise.
  Before that it went ahead on Margin Sense's figure.

- **The pad is a total percentage,** from 100 to 500. At 100 the estimate is used as it stands,
  with no allowance. At 125 it is raised by 25%. The active profile is at **100**.
- **The executioner never calls Dhan for margin.** Rule 5 keeps broker clients out of
  `execution/`. The margin spec's §8 step 4 says "the Executioner calls
  `/margincalculator/multi`"; the build put that call in a stage in front of it (handoff §6g
  row 9).
- **P&L comes from fills** (the order stream and status reads); **margin never does.** Neither a
  postback nor a fill reports the margin Dhan blocked.

## 2. Who shares the Non-trading budget

Dhan allows 20 Non-trading calls a second. Critical calls may use all 20. Background calls are
capped at 8, and since part A (`6296ce9`) they also count against the 20.

| caller | priority | when it calls | calls on 2026-09-28 |
| --- | --- | --- | --- |
| Margin Sense | background | all the time | almost all of them |
| exact check | critical | once per entry that passes the quote | 53: 42 entered, 11 refused on margin |
| fund limit read | background | once at start, then after each finished box; boxes finishing together share one read | about 43 |
| instrument list download | background | once per universe build, before 09:15, and again only if a build is retried | morning only |
| login consent | critical | the morning login | morning only |

- **The demand other than Margin Sense is small, with a ceiling.** In market hours it is the exact
  check and the fund reads: about 96 calls over the session.
  - The exact check follows a quote, so it cannot run faster than quotes: one per 1.2 s since part
    B (`5432f17`).
  - Since part E (`95bb4b9`), the confirmed entries of one batched quote are measured together,
    so a batch of several entries asks for several margins at once.
- **Margin calls cannot be batched across boxes.** `/margincalculator/multi` returns one
  portfolio total with hedge offsets across everything sent, and that total cannot be split back
  into boxes (margin spec §4, "Do not batch several boxes into one request"). "Twenty at once"
  therefore means twenty single-box calls in flight together, not one call carrying twenty boxes.

## 3. The operator's proposal: drop the per-entry exact check

**The proposal:**
- Margin Sense caches every box's margin, and the selector triggers a fresh Margin Sense cycle
  on every re-centre.
- Any difference is settled by the executioner from the broker's postbacks after execution.
- The operator expects little difference between the cached figure and a check at entry.

**Assessment: keep the check,** and make it cheaper (§4). Four reasons follow.

### 3.1 Re-centring does not refresh Margin Sense
- When the selector publishes a new band, the rotation measures the boxes new to it and drops the
  ones that left (`MarginTable::banded`).
- A box that stays in the band keeps its figure until `margin.refresh_seconds` passes, 300 s in
  the active profile.
- At 1,270 boxes and 8 a second, one full pass takes at least 160 s. It takes longer in practice,
  because the rotation waits for each answer before asking the next.
- A cached figure is therefore minutes old by design.

### 3.2 The gap was large on 2026-09-28
- The exact check refused 11 entries that Margin Sense had admitted.
- Where the log gives figures, the exact margin was 20%, 46% and 88% above the **whole remaining
  headroom**. The estimate sat under that headroom, so the gap between estimate and exact was
  larger still.
- The pad was 100, so the estimate was used with no allowance.
- The chains expired on 2026-09-29, and stock-option margins rise on the days before expiry.

### 3.3 After execution is too late
Margin comes back from Dhan only through `/fundlimit`, and the engine reads that when a box
finishes, not when it enters. Without the check, a live entry on an under-estimated margin goes
like this:
1. The buys go first. They need only their premium, so they fill.
2. The sells need the margin, and Dhan's risk system rejects them.
3. The rewind sells the buys back across the spread and pays charges both ways.

That is the pattern of the eight boxes legged on 2026-09-25 (−₹3,024.05), the costliest outcome
this engine has had. In paper nothing refuses such an entry, so paper would record trades live
could not make.

### 3.4 What the check costs
- **One Non-trading call per entry:** 53 on 2026-09-28.
- **Time between Dhan's quote and the orders:** the margin call runs after the quote. By the log's
  timing the two together took about 0.2 s; that has not been measured.
- **The retry loop:** a margin-refused box was re-proposed every pass. Part D (`e814cf5`) now holds
  such a box back until headroom covers its exact figure.

### 3.5 Why the gap exists is open (§0a row 42)
The day's facts rule out the obvious causes:
- **Not open positions:** the session was paper, and Dhan holds no paper positions, so
  `includePosition` had nothing to add.
- **Not quantity:** `lot_multiplier` is 1, so both calls ask about one lot.

What remains:
- **Prices:** the touch when Margin Sense measured, against the padded, walked limits set from
  Dhan's quote.
- **Age:** up to 300 s, on a day when margins were rising.
- **The flags themselves:** what Dhan's calculator returns with `includePosition` and
  `includeOrder` true. The margin spec records this as still to be confirmed against a live call.

## 4. Proposed F: measure the exact margin alongside the quote

- **Start both together.** Start the margin call at the moment the quote goes out, at the feed's
  limits. The two calls sit in different categories, so they do not compete, and the check stops
  adding time after the quote.
- **Use or discard the figure.** If the quote confirms the box, the figure decides as today. If
  the quote refuses it, the figure is discarded: that would have been 9 extra calls on
  2026-09-28.
- **The tradeoff:** the margin is measured at the feed's prices rather than the quoted limits.
  For a box that passes the gate the two are close, and the difference is the premium on the buy
  legs. With the pad at 100 nothing absorbs that difference. Either raise the pad, or re-measure
  only when the quoted limits move the buys' premium beyond a set amount (decision 2).
- **Where:** part E (`95bb4b9`) measures a batch's margins together, after its quote, in
  `margin/batch.rs`. F would start them with the quote instead.

## 5. Proposed G: close the gap between the estimate and the exact figure (§0a row 42)

**Constraints already decided:**
- no margin linearity: one box's margin is never scaled from another's (operator, 2026-09-25);
- no batching of boxes into one margin call;
- a box Margin Sense has not measured stays blocked.

**Options, in the order recommended:**

| option | what | cost |
| --- | --- | --- |
| **a. Measure the gap first** | Every exact check records Margin Sense's figure for the same box and its age next to the exact figure, in the activity note and a running count on the console. | No Dhan calls; answers row 42 with numbers. |
| **b. Set the pad** | The pad is the operator's allowance for exactly this gap, and today it is 100. | A profile change; it admits fewer boxes. |
| **c. Exact figures overrule the estimate** | Part D holds a refused box's exact figure (`Exposure.margin_held`). Extend it to every exact figure, accepted ones included, for that box until Margin Sense re-measures it. | Small. An accepted box is then live and not proposed again, so the gain is small too. |
| **d. Measure at the full quantity** | Margin Sense asks for lots × lot size, not one lot. | No change while `lot_multiplier` is 1. |
| **e. Measure with positions** | Margin Sense sends `includePosition` true. | Figures then depend on the portfolio when measured. In paper Dhan holds nothing, so it changes nothing there. |

## 6. The selector's minimum interval (§0a row 43)

**The operator's proposal:**
- The selector's re-centre starts a full Margin Sense cycle.
- Margin Sense sends 20 calls, waits 100 ms, then sends the next 20.
- The time to cover every box is the least interval the selector may be set to.

**As built:**
- `selector.refresh_ms` is validated between 10 ms and 60 s; the active profile uses 12 s.
- Margin Sense is a separate loop, one call at a time, at most 8 a second. It re-measures on
  `margin.refresh_seconds`, whatever the selector does.

**Design:**
- **Margin Sense's share:** 18 of the 20 calls a second, keeping 2 for the exact check and fund
  reads. That is recommended, since their demand is about 1–2 a second at most (§2). At 20, an
  exact check can wait up to about 1.1 s behind a batch.
- **A batch:** up to 18 single-box calls in flight together. The next batch starts no sooner than
  1.1 s after the last one began: one second, plus the operator's 100 ms.
- **Cover time:** ⌈boxes ÷ 18⌉ × 1.1 s. At today's 1,270 boxes that is 71 batches, 78.1 s. At 20
  a batch it is 64 batches, 70.4 s.

**Conflicts to decide:**
1. **The cap.** A cover time of 78 s is past the selector's 60 s maximum, and 6.5 times the
   active 12 s. Either raise the maximum, narrow the band so fewer boxes are covered, or count
   only what a re-centre adds.
2. **Which boxes set the minimum.** Counting every box in the band means a full cycle per
   re-centre, as proposed, and makes `margin.refresh_seconds` redundant. Counting only the boxes a
   re-centre adds keeps figures for boxes still in the band, and the minimum is then usually far
   smaller.
3. **Enforced when running, not when saving.** A profile cannot know the count when it is saved,
   because the band depends on the market. The engine would run the selector at the larger of the
   profile's interval and the last cover time, and show both beside the setting in Trade
   Controls. Profile validation cannot refuse on it.
4. **The guard.** The 100 ms gap belongs to Margin Sense's batches. Part B's guard is on the Quote
   category only, and Non-trading was left at 0 for this decision.

## 7. Decisions for the operator

1. **Keep the per-entry exact check?** Recommended: keep it, for the reasons in §3. Row 49's hold
   (`7886cf8`) now depends on it: dropping the check would drop that hold too.
2. **Build F**, the exact margin alongside the quote? Recommended: yes. How should
   the premium difference be covered: a higher pad, or a re-measure beyond a set amount?
3. **Row 42:** start with option a, measuring the gap? And what pad should the profile carry
   meanwhile? (Recommended: a, and a pad above 100.)
4. **Margin Sense's share:** 18 with 2 kept back (recommended), or all 20?
5. **The selector's minimum:** count every box (a full cycle per re-centre) or only the boxes a
   re-centre adds? And raise the 60 s maximum, or narrow the band?
6. **Enforce the minimum when running**, shown in Trade Controls? Recommended, because it cannot
   be checked when saving.

## 7a. The operator's answers, 2026-09-29

1. **Keep the exact check:** yes (row 47).
2. **Proposal F, the exact margin alongside the quote:** yes (row 48).
   - The pad stays at 100, so nothing absorbs the buy legs' premium difference.
   - **Decided:** re-measure whenever Dhan's quoted buy limits raise the premium above the feed's
     (operator, 2026-09-29, row 48).
3. **Row 42:** first record Margin Sense's estimate and its age beside every exact figure. The pad
   option stays, and stays at 100 (none) for now.
4. **Margin Sense's share: 16 of the 20** calls a second, with 3 reserved for exact margins, fund
   reads and login, and 1 left free. The operator confirmed this reading (§0a row 54). It supersedes
   the 18 of the first answer.
   - A batch is up to 16 single-box calls. The next batch starts no sooner than 1.1 s after the
     last began.
5. **What sets the minimum: only the boxes a re-centre adds.**
   - Boxes still in the band keep their figures and are re-measured on `refresh_seconds`.
   - The minimum is ⌈added boxes ÷ 16⌉ × 1.1 s.
   - The 60 s maximum is unchanged.
6. **Enforce the minimum when running,** shown beside the setting in Trade Controls: yes.

Build order: step 6 of [decisions.md](../../../../plans/decisions.md) §20. **Answers 4 to 6 built 2026-09-30** (`6632dc1`, handoff §6bi) by the planning agent; UNI-4's figure in Trade Controls waits for step 4b. Answers 2 and 3, F and the gap record, **built 2026-10-01** (`5101c03`, handoff §6bs) by the planning agent; the plan moved to `docs/algos/box_arbitrage/completed/margin/` the same day.
