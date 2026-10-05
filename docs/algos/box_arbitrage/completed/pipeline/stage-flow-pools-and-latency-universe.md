# Stage flow, the three pools, and the latency universe

Date: 2026-09-24. Baseline: `53df692`.
Status: the operator's stage-flow plan, evaluated against the code, adapted where it would
not work, and turned into build steps. §10 records which steps have landed.

This document sits under [the handoff](../../../../plans/phases-5-to-8-handoff.md) in the order of authority
and **amends one sentence of §9 of [the plan](../../../../plans/depth-aware-watcher-executioner-and-live-console.md)**:
"once committed margin leaves less than a candidate requires, no entry proposal is admitted
at all". The operator has reversed that. A box that does not fit is skipped; other boxes
that fit still proceed (§5.3). Nothing here authorises a live order, and nothing here
rebuilds Margin Sense's rotation, which stays gated on the live answers in §9 of
[the margin document](../margin/margin-sense-rotation-and-admission.md).

## 1. The operator's model, as given

Market data arrives from the WebSocket as a stream. Four stages act on it in order, and two
lists travel with it: one of boxes to **evaluate**, one of boxes to **track** for exit.

| Stage | What it does | Latency it reports |
| --- | --- | --- |
| Selector | Builds and maintains the lists: ATM ±1, ±2 or ±3 per underlying, as the profile says | how long it takes to update and make the boxes |
| Margin Sense | Measures each box's margin at one lot, four legs in one call, and passes on only boxes that fit. If one box of an underlying exceeds the authoritative margin, every box of that underlying is ignored | the complete sweep over all boxes; one box's REST round trip |
| Watcher | Reads level-5 depth, checks each box at every level and lot size against quantity. Sees only boxes Margin Sense allows. No API calls. A box that passes the entry gate is signalled to the Executioner at once, its margin is subtracted, and it moves to the tracking pool so it cannot trigger an identical trade. A failed trade returns it to evaluation | one evaluation of every box it sees |
| Executioner | Places the orders, reads the postbacks, cancels an entry that only partly fills and closes the filled legs, keeps the authoritative margin and the box-versus-broker drift, and hands everything to the Collector | the order round trip, placement to confirmation |

The Trade Telemetry page shows where opportunities arise, what is open, the completed cycles,
the failures, and every postback, with counts, success rates and profit that is kept forever.
A security that is not updating is quiet, not stale.

## 2. Verdict

The model is sound, and most of it is already how the engine works. Of the sixteen claims in
it, nine are built, three need changing, and four are architecturally wrong as stated and are
adapted in §3.

| Claim | Where it stands |
| --- | --- |
| Feed → snapshot → evaluation, nothing kept after the pass | **Built.** `market_data::snapshot` publishes the latest capture on a `watch` channel. The Watcher only ever sees the newest one, and nothing older is kept. Only trades are durable, in the execution journal |
| The Selector keeps ATM ±1/±2/±3 per underlying | **Built.** `strategy::selector` rebuilds on a new connection, on drift past 65% of a strike step, and when a strike's eligibility changes |
| Both arms, touch-only and depth-aware, over L1–L5 | **Built.** Both are priced every pass, and the quantity-awareness switch picks which may authorise (§5 of the handoff) |
| Watcher has no API calls | **Built and enforced.** A test greps `evaluator.rs` for clients, clocks and `await` |
| Signal the Executioner at once | **Built.** A 32-slot bounded channel, `try_send`, with no waiting |
| A traded box is not re-evaluated for entry | **Built in step 3.** It was excluded once the Executioner had journaled it, but **not while the command was still queued** (§4) |
| Its margin is subtracted at once | **Built in step 3.** Margin was subtracted only once the book recorded the first dispatch, so a second box could be admitted against the same money meanwhile (§4, E4) |
| A failed entry returns to evaluation | **Built**, for an entry that fails flat. One that fails holding fills is not flat and stays out until it is unwound (§3.5) |
| One box too big does not stop the others | **Built in step 4.** It used to stop every entry for the rest of the pass (§5.3) |
| A partial entry is cancelled and the filled legs closed | **Built in paper.** Unfilled remainders are cancelled and the box aborts. The residual is unwound on request, or automatically with `immediate_partial_unwind` |
| A partial **exit** closes what is left | **Fixed in step 2.** It was wrong money: the unwind re-closed the legs the exit had already closed (§6, E7) |
| The Executioner keeps the authoritative margin | **Built in step 4.** It owns the reservations, and since step 4 its realised ledger reaches the budget (§5.4) |
| Box-versus-broker drift | **Blocked on Phase 6.** Paper fills are the reference, so there is nothing to compare against. §10 of the plan owns it |
| Collector logs every trade and postback | **Built** (Phase 8). The journal is the source of truth, PostgreSQL is a projection, and Telegram an outbox |
| Latency per stage | **Built in step 5**, except Margin Sense's full sweep, which waits on the rotation. The watcher pass and the order stages were measured before; the Selector and Margin Sense's round trip were not (§7) |
| A quiet security is not stale | **Built, and a hard rule.** Liveness is scoped to the connection generation, and ages are diagnostics only (§8) |

## 3. Where the model is adapted, and why

### 3.1 Margin Sense filters the flow; it cannot hold it

The model has Margin Sense standing between the Selector and the Watcher, taking a snapshot
every 50 ms and passing on only boxes it has priced. As a **data** relationship that is right:
the Watcher should only authorise boxes whose margin is known and fits. As a **timing**
relationship it cannot work:

- One margin figure costs one REST call. ±3 across 215 underlyings is **9,030 boxes**
  (21 pairs × 2 directions × 215).
- At the most optimistic reading, 20 calls a second, one sweep takes 7.5 minutes. If the
  endpoint is metered as an Order API (7,000 a day, the reading the pacer assumes until Dhan
  says otherwise) a sweep never completes.
- A stage that holds the stream until it has priced every box would give the Watcher a view
  minutes old.

So Margin Sense runs **beside** the stream, not in it:

- It sweeps on its own schedule and publishes an immutable table.
- The Watcher reads the newest table at the start of each pass. That read is a map lookup,
  with no await.
- The filtering happens in the Watcher, against the table and the **current** headroom. The
  flow never waits for a margin call.

This is §7 of the margin document, which already says it for the same reason.

Margin Sense does not need market data at 50 ms either. What it prices changes only when the
**set** of boxes changes: a recentre, a new universe, a new session. It follows the Selector's
plan, not the tick stream.

### 3.2 "One box over the margin excludes its whole underlying" becomes a width rule

A box's margin grows with its width, because the risk being margined is about width × lot
size. So a box that does not fit says nothing about a **narrower** box of the same underlying,
which may fit easily. Excluding the whole underlying throws those away. That loses
opportunities without making anything safer, because every box admitted still has to fit on
its own.

The operator's rule also saves API calls, and that intent survives in a form that stays true:

- Measure each `(underlying, direction)` from the narrowest width upwards.
- The first width whose `requirement × lots × pad` exceeds the remaining headroom excludes
  itself and every wider width of that `(underlying, direction)`.
- Narrower widths stay eligible.

This depends on margin rising monotonically with width. That is part of the linearity
measurement in §9 of the margin document: three calls at widths 1, 3 and 6. **Until that
measurement exists, and until the rotating table exists, a box that does not fit skips only
itself.** Row 20 of the plan's §0a asks the operator to confirm the width form.

The comparison is always against **remaining headroom at the moment of reading**, never
against the authoritative total at the moment of measuring. Headroom falls with every trade
and rises with every close, so a table that baked in "fits" would be wrong after the first
fill.

### 3.3 The tracking list belongs to the Executioner, not the Selector

The model has the Selector maintaining both lists. The evaluation list, yes: it is a pure
function of the snapshot and the band, cheap to rebuild, and the Selector is rebuilt on every
feed connection. The tracking list cannot live there:

- It is the set of boxes holding real or paper exposure. If the Selector owned it, a
  reconnect would drop every open box from monitoring. That is the defect `2003923` fixed for
  reservations.
- It must survive a restart, which means being rebuilt from the journal. The Executioner's
  book is exactly that. `Exposure` is derived from it and published on a `watch` channel that
  lives as long as the trading day.

So:

- The Selector owns **evaluation**.
- The Executioner owns **tracking**, as `Exposure.positions`, and **recovery**, as
  `Exposure.residual`.
- The Watcher owns only the **in-flight** overlay between the two, in §4.

### 3.4 The Executioner must not wait on the broker inside a command

In paper, a command finishes in one step: the fill model runs in-process. The Executioner
takes commands one at a time, which is correct for paper.

Live, a placement is answered in tens to hundreds of milliseconds, and fills arrive later by
postback. If the Executioner awaited those inside a command, one slow entry would hold every
exit behind it in the queue.

The Phase 6 adapter must therefore:

- dispatch the four legs and return;
- feed postbacks and reconciliation reads back in as events to the same validated reducer;
- keep the queue moving.

§5c step 3 of the handoff already says the live seam is not symmetric with paper. This is the
same point, seen from the queue.

### 3.5 "A failed trade goes back to evaluation" only when it is flat

An entry that fails with **no** fills is flat, its margin is released, and its box is eligible
again on the next pass. That is built.

An entry that fails **with** fills is not flat. It holds real legs until they are unwound, so
it must not be re-proposed: that would open a second box on top of the residual one. It stays
in the recovery pool (`NeedsIntervention`) until an unwind brings it flat, and only then
returns to evaluation.

"Failed" therefore means two different things, and the telemetry page shows them apart (§9).

### 3.6 Quantity awareness does not add boxes

The model says the box count grows when quantity awareness is on. It does not. Both arms price
the **same** pairs at the **same** quantity, `Q = lot size × lot multiplier`.

Quantity awareness changes the **price**: the touch arm prices Q at the best level as if that
level held all of it, while the depth arm walks L1 to L5 until Q is met. That usually costs
more, so the depth arm qualifies **fewer** boxes, not more. The difference is exactly the
"missed with quantity awareness" figure in §9.

Sizing a box **up** to what the depth can absorb, with more lots when more depth rests, would
be a new feature. It changes the fixed-Q contract in §7.1 of the plan. Row 19 of §0a asks
whether the operator wants it.

## 4. The three pools

Every box is in exactly one of these at a time, and each has one owner.

| Pool | Owner | Held in | Survives a reconnect | Survives a restart |
| --- | --- | --- | --- | --- |
| **Evaluation** | Selector | `ScanPlan`, rebuilt from the snapshot | rebuilt | rebuilt |
| **In flight** | the day's command line | `CommandLine`, one per trading day | yes | no. The queue dies with the process, and the journal says what reached the Executioner |
| **Tracking**, plus **recovery** | Executioner | the journal-backed `Book`, published as `Exposure` | yes | yes, by replay |

The Watcher evaluates `evaluation − live keys − in-flight keys` and monitors `tracking −
in-flight exits`.

### Transitions

```text
evaluation ──gate passes, command sent──▶ in flight (entry)
in flight (entry) ──processed: established──▶ tracking
in flight (entry) ──processed: aborted flat, refused, duplicate──▶ evaluation
in flight (entry) ──processed: aborted with fills──▶ recovery
tracking ──exit condition, command sent──▶ tracking + in flight (exit)
in flight (exit) ──processed: settled──▶ evaluation (flat, margin released)
in flight (exit) ──processed: partial──▶ recovery (the filled exit legs are already offset)
recovery ──unwind sent──▶ recovery + in flight (unwind)
in flight (unwind) ──processed: flat──▶ evaluation
in flight (unwind) ──processed: not flat──▶ recovery (next unwind attempt)
```

### How "in flight" ends: tickets

A command's effect is visible only after the Executioner has processed it. Looking at
`Exposure` alone cannot tell "not yet processed" from "processed and aborted flat", because
neither puts the box on the book. So every command carries a **ticket**:

- The command line hands out tickets in the order commands enter the queue. Taking the
  ticket and `try_send` happen under one lock, so ticket order is queue order even with two
  senders, the Watcher and the console's unwind button.
- The Executioner publishes `processed`, the ticket of the last command it finished,
  including one it refused, in `Exposure`.
- The queue is FIFO, so every ticket at or below `processed` is done. Its outcome is already
  on the book that same `Exposure` describes.

The reservations travel **inside the same `Exposure` frame** as `processed`. The first
version read two channels, `Exposure` then `Reservations`, and a publish landing between the
reads could count one entry's margin twice for a pass. That was the safe direction, but still
a double subtraction, and the operator asked that a trade never be subtracted twice. So there
is now one frame per moment: a box's margin is in flight until the frame that marks its
ticket done, and in the book's reservations from that same frame on. A test follows one box
through queued, placed, exit queued and closed, and finds its margin held exactly once at
each stage.

The command line lives with the day's execution channels, not with the Watcher. A feed
reconnect rebuilds the Watcher, but the commands still queued from before stay in flight.

## 5. Margin, as the flow uses it

### 5.1 What the Watcher subtracts

`remaining = authoritative − committed − in flight − reserved this pass`

- **authoritative** is the entered budget adjusted by the realised ledger (§5.4), or the
  account figure once `/fundlimit` is built.
- **committed** is the book's reservations: every box whose first leg was dispatched and
  which is not confirmed flat.
- **in flight** is the margin of every entry command sent and not yet processed. This is
  the operator's "subtract the margin from the authoritative margin" at the moment of
  signalling.
- **reserved this pass** is what earlier underlyings' proposals took in the same pass.

### 5.2 Unknown margin

The margin document's §8.1 lets an unmeasured box pass the scan filter, because the exact
pre-dispatch call in §8.4 catches it. That call is not built. **Until it is, unknown margin
blocks authorisation.** The code already does this. Both arms still **count** the box, so the
depth-aware versus touch-only comparison collects data whatever the margin table holds.

### 5.3 A box that does not fit skips itself

`InsufficientHeadroom` latched `entries_stopped` for the rest of the pass, so one wide box on
one underlying stopped every other underlying. Since step 4, a box whose known requirement
exceeds the remaining headroom is skipped and counted, and the evaluator moves on. Only
`NoAuthoritativeBudget` stops every entry, because with no budget nothing can fit.

What stays true from §9 of the plan:

- margin blocks and never ranks: a cheaper box is not preferred for being cheaper;
- every admitted box fits in what remains;
- release happens only on an Executioner-confirmed close.

### 5.4 The realised ledger reaches the budget, and accumulates

`Book::realised()` summed settlements and flat unwinds since Phase 5, but `Watcher::new` passed
`Ledger::default()` into `effective`, so the profile's two switches changed nothing. Step 4
connected it; the operator then asked that it **accumulate**, and that one trade never be
subtracted twice. As built:

- **The baseline** is the moment the entered budget was last set. An apply that keeps the
  entered budget and its source keeps the baseline, so tuning an entry gate does not forget
  last week's profit; entering a new figure starts the count again. `Active.budget_since_ms`
  holds it; a file written before it existed counts from its apply.
- **The count** is every result realised at or after the baseline, across trading days. The
  book logs each settlement and flat unwind with its time. Today's come from the Executioner
  on every `Exposure` frame; earlier days' are read once from the journals when the Watcher
  starts. A carried box realises once, on the day it settles.
- **Unknown is never zero.** If an earlier journal will not replay and either switch follows
  the ledger, the budget is unknown and no entry is admitted. Exits carry on. With both
  switches off the ledger is irrelevant and nothing stops.
- **Paper and live alike.** The ledger reads the journal's confirmed fills. In paper those are
  the fill model's, and live they will be the broker's.
- **One subtraction per trade.** A queued entry's margin counts in flight. From the frame that
  marks its ticket processed, it counts as the book's reservation instead, released on the
  confirmed close. When the close lands, its result enters the ledger in that same frame.

**When the authority becomes the broker's figure.** `AccountMargin` will read `/fundlimit`,
which already reflects the margin the broker has blocked and every realised result. So two
rules hold for it, and must when `/fundlimit` is built:

- The ledger must not be applied to it. `effective` already applies the ledger only to the
  entered budget.
- Reservations for boxes the broker already reflects must not be subtracted again. Only
  commitments newer than the observation may be, which needs the observation's timestamp.

Until then the source is refused at the console and yields no budget.

**Applying a revision now restarts the Watcher.** It used to be built once per feed
connection, so an applied revision was shown as active and not enforced until the next day's
reconnect. The socket task now relaunches the Watcher on the same snapshot stream when a
revision is applied. The command line keeps everything in flight, and the Live evaluation
panel says which revision the Watcher is evaluating.

### 5.5 What stays gated

The rotation, the published table, the pad, the width keying and `/fundlimit` all wait on the
four live answers in §9 of the margin document, on the operator's sequencing (after the Phase
6 adapter). Nothing in this document starts them.

## 6. Edge cases

The operator asked for the case where an entry is still waiting for confirmation and the
Watcher signals an exit for the same box, and for others like it. Each row says what happens
and whether it is handled.

| # | Case | What must happen | State |
| --- | --- | --- | --- |
| E1 | **An exit condition while the entry is still in flight or establishing** | Nothing. The Watcher monitors only **established** boxes, so no exit can be signalled for a box whose entry is unresolved. Once it establishes, the next pass evaluates the exit against the book at that moment, and no signal carries over from before. If the entry completes partially, the box goes to recovery, where an unwind, not an exit, offsets what filled. Live, this holds only if the adapter keeps `Establishing` until every leg is resolved. It must never publish a half-filled box as open | handled by construction. Pinned by a test |
| E2 | The same exit signalled on every pass while its command is queued | Send once. Suppress the intent while its ticket is in flight. Before step 3 a box meeting its exit condition sent a new exit every few milliseconds, and those filled the 32-slot queue that entries also use | **fixed**, step 3 |
| E3 | The same entry proposed again while its command is queued | Exclude in-flight box keys from proposals | **fixed**, step 3 |
| E4 | Margin taken twice: a second box admitted before the first is journaled | Subtract in-flight margin from headroom | **fixed**, step 3 |
| E5 | The feed reconnects with commands still queued | The command line outlives the Watcher, so they stay in flight | **fixed**, step 3 |
| E6 | The queue is full | The command is dropped, not recorded as in flight, counted, and shown. The next pass re-derives it | **fixed**, step 3. The count is on the Live evaluation panel |
| E7 | **An exit fills some legs and not others** | Mark the box for intervention, and offset the exit's filled units against the residual, with the exit's credit and charges counted towards the realised result. Before step 2 the unwind sold again what the exit had already sold, opening a new position in the opposite direction, and the realised figure ignored the exit's credit | **fixed**, step 2 |
| E8 | The same unwind sent on every pass while one is queued | Suppress it while in flight, as E2 | **fixed**, step 3 |
| E9 | The kill switch or a drain while an entry is queued | Intake refuses the entry, the ticket is processed, and the box returns to evaluation. The drain then works exits only | handled (§5d of the handoff) |
| E10 | An exit processed after the box already settled | Refused as unknown and counted (`exits_refused_unknown`) | handled |
| E11 | The operator's unwind button pressed while an automatic unwind is queued | The second request finds the box flat or still in recovery. The request only marks it, so nothing is doubled | handled |
| E12 | A fill arriving after a flat abort (live only) | The box must move to recovery, not stay flat. Row 15 of §0a | open. Phase 6 |
| E13 | A held box whose legs leave the subscription band | It must stay subscribed. Meanwhile it is silently unmonitored. Row 16 of §0a | open |
| E14 | A stubborn residual: every unwind attempt fills nothing | Each pass after the previous attempt is processed sends another attempt against fresh depth. That is bounded by E8 to one at a time, but it is not paced, and each attempt journals its records. A retry interval is a policy choice. Row 21 of §0a | open |
| E15 | A profile apply while commands are in flight | The command line is day-scoped, so in-flight state survives the rebuilt Watcher | **fixed**, step 3 |
| E16 | The Executioner task dies | `processed` stops advancing, so in-flight entries keep their margin held and their keys excluded. That is fail-closed. Nothing would process an exit anyway, and the 15:30 alert reports it | handled by construction |

## 7. The latency universe

Each stage gets the rows the operator asked for. Every row has one start point and one end
point. Rows are never summed, because independent p99s do not add up (§16 of the plan).

| Stage | Row | From | To | Measured in paper as |
| --- | --- | --- | --- | --- |
| Feed | every instrument updated once | a sweep's first update | its last | the same |
| Feed | frame arrival interval | one frame | the next | the same |
| Selector | **selector pass** | the Watcher takes a snapshot | the plan is reconciled | the check every pass, and the rebuild when one happens: p50 is the check, max is a rebuild |
| Margin Sense | **full sweep** | a rotation starts | every key is measured | **not built**. The rotation waits on the margin document's §9 |
| Margin Sense | **one box round trip** | the pacer grants the call | the response is read | the real `/margincalculator/multi` calls the demand-driven worker makes today. The pacing wait is excluded, so this is Dhan's round trip plus ours |
| Watcher | **evaluation pass** | the pass begins | every box is priced, admitted and monitored | the same |
| Executioner | **command round trip** | the command is taken off the queue | its outcome is journaled and published | our own fsyncs. There is no broker in paper. Live, this is placement to confirmation |
| Executioner | leg dispatch, acknowledgement, first fill, final fill | the leg's dispatch begins | each boundary | cumulative, not disjoint (§5c of the handoff). Kept because Phase 6's gate needs them |
| Console | frontend update | a frame is published | the console renders it | across two clocks, so an estimate |
| End to end | **tick to signal** | the newest websocket frame in the snapshot the Watcher priced | the entry command is queued for the Executioner | one sample per entry queued; it spans the capture floor, the Watcher's scheduling, the Selector, the evaluation and dispatch |
| End to end | **tick to established** | the same frame, carried on the entry order | the Executioner journals the box established | one sample per box established, none for an abort; in paper it adds our fsyncs, live it adds the broker |

The panel groups rows under their stage, so the page reads in the order the stream flows.

## 8. Quiet is not stale

A security that has not updated has not moved. Nothing in the engine rejects on age:

- **Liveness is generation-scoped.** A book is live if it arrived on the current connection,
  however long ago.
- **"Oldest book", "oldest spot" and "oldest activity"** on the master page are diagnostics,
  and each says so.
- The only staleness judgement is on the **stream as a whole**. The console turns stale when
  frames stop arriving, measured against the heartbeat, not against any one instrument.

This is prohibition two of §9 of the handoff, and the operator's statement confirms it.

## 9. The Trade Telemetry page

Five rows, top to bottom. Today follows the journal, and a past day is read once.

| Row | Panel | Contents |
| --- | --- | --- |
| 1 | **Counts and rates** (left) | entries sent, established, aborted flat (failed to execute), aborted with fills (partial), cancelled legs, settled, unwound, still open; success rate (established ÷ entries) and completion rate (settled ÷ established); where opportunities arose, by underlying; missed with quantity awareness (boxes the touch arm qualified that the depth arm rejected, distinct per day) |
| 1 | **Profit and loss** (right) | today's realised gains, losses and net; **all-time** gains, losses and net across every journal day, which are never deleted; box-versus-broker delta, which is "no broker fills to compare" in paper |
| 2 | **Open trades** | establishing, open and closing boxes only |
| 3 | **Completed trades** | settled boxes: underlying, margin used, entry fees, exit fees, gross edge, net profit, held time, exit condition; each expands to its orders and timeline |
| 4 | **Failed trades** | aborted flat, aborted with fills, unwound, needing intervention, with the reason and the residual |
| 5 | **Postback log** | every postback received, as stored |

**Where each number comes from:**

- **The journal**, for everything per box. The collector's reader replays it through
  `Book`, so the page cannot disagree with the Executioner.
- **The stream**, for the Watcher's arm comparison.
- **For all-time totals, every journal day.** Each day is replayed on its own. A past day's
  total is memoised by file length, so only today is re-read.
- **Carried boxes are counted once.** A carried box settles on one day only, so summing each
  day's realised ledger does not count it twice.

**Held time** runs from establishment to settlement. **Exit fees** are the settlement's
charges minus the establishment's entry charges.

## 10. Build steps

Each step is one commit. It compiles, passes the sweep, and is proven by a test that fails
without it.

| Step | What | State |
| --- | --- | --- |
| 1 | This document; rows 19–21 in the plan's §0a | this commit |
| 2 | A partial exit offsets the residual (E7) | landed |
| 3 | Tickets, the day's command line, and the in-flight overlay (E2–E6, E8, E15) | landed |
| 4 | A box that does not fit skips itself (§5.3); the realised ledger reaches the budget (§5.4) | landed |
| 5 | The latency universe by stage (§7) | landed |
| 6 | The Trade Telemetry page as §9 lays it out, with all-time totals and missed-with-quantity-awareness | landed |

**Not in these steps, and why:**

- **Margin rotation**, the table and the width rule: §5.5.
- **The live Executioner seam** and box-versus-broker delta: Phase 6, paused on the
  operator's decision.
- **Retaining subscriptions for held boxes** (E13) and **pacing unwind retries** (E14): each
  needs a policy the operator has not set.
