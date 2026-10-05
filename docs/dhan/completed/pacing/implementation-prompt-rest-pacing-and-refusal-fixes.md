# Build brief: REST pacing and refusal fixes — 2026-09-28

**Status: built 2026-09-28** in `6296ce9` (A), `5432f17` (B), `7fc0788` (C), `e814cf5` (D) and
`95bb4b9` (E). What was built, the numbers verified and the four departures from this brief are in
the handoff's §6u; plan §0a row 40 is struck through, and rows 41 to 46 carry what stayed open. The
evidence is
[reports/2026-09-28/quote-429s-and-margin-refusal-loop.md](../../../algos/box_arbitrage/reports/2026-09-28/quote-429s-and-margin-refusal-loop.md).
Everything below is the brief as it was given, kept unchanged.

## 0. Prepare context

README.md "Preparing context" governs. In this order:

1. `README.md` (the 18 rules), `CLAUDE.md` (where the project stands, the task map), `git log -30`
   with bodies, and the handoff's §6p–§6s, §10 and §11.
2. The report above, then this brief to the end before touching code.
3. The code each part names, with its tests and `git log -- <path>`. The source has no comments;
   the reasoning is in the commit bodies:
   - `28e9d0d` for the module paths;
   - `295786d` for the quote stage and refutations;
   - the pacer's first commit, found with `git log --reverse -- src/dhan/pacing.rs`.
4. `docs/algos/box_arbitrage/completed/execution/order-prices-limit-average-and-dhan-quote.md` and
   `docs/algos/box_arbitrage/completed/margin/margin-sense-rotation-and-admission.md` §4.
5. `docs/dhan/reference/dhan-order-execution-api.md`, the rate limit section (Order 10/s,
   Data 5/s, Quote 1/s, Non-trading 20/s).

## 1. How the pieces fit today

- **One pacer, four meters.** `src/dhan/pacing.rs` runs a single scheduler task with a meter per
  category: `Order`, `Data`, `Quote`, `NonTrading`.
  - Each ticket asks for one category at `Critical` or `Background` priority.
  - Critical tickets are served before background ones, and categories never block each other.
  - The limits are in `src/metrics/limits.rs`.
  - Telegram has its own pacer (`src/telegram/pacing.rs`, 20 a minute, one a second), which this
    brief does not touch.
- **Who calls what:**

  | category | critical | background |
  | --- | --- | --- |
  | Quote | pre-trade quotes (`margin/exact.rs`) | the universe's spot price poll (`dhan/dhan_rest_polls.rs`, via `universe/load.rs`) |
  | Non-trading | pre-trade exact margin (`exact.rs`), login consent (`dhan_oauth/server_callbacks.rs`) | Margin Sense (`margin/rotation.rs`), `/fundlimit` (`dhan/funds.rs`), the instrument master (`dhan/instrument_dl.rs`) |
  | Order | placements, cancels (`dhan/orders/desk.rs`), status reads (`dhan/orders/reads.rs`) | nothing |
  | Data | nothing | nothing |

- **The pre-trade stage is one command at a time.**
  - The watcher, the order stream (`server/state/execution.rs::forward_update`) and the HTTP routes
    all send commands into one 32-slot `CommandLine` (`execution/line.rs`).
  - `exact::forward` takes them one by one. It quotes Enter, Retry, Exit and Unwind on Dhan, and
    measures an entry's exact margin. Everything else, **including every broker update**, passes
    straight through, in ticket order, to the executioner.
  - A command waits behind every quote ahead of it. When the line is full, a send returns
    `Sent::Full` and the command is dropped.
- **Refusals before the executioner.**
  - `QuoteRefused` refutes the box. `Exposure.refuted` holds the book revisions of the legs that
    disagreed, and the evaluator (`watcher/evaluator.rs`, `live.refutes`) and the exit scheduler
    (`watcher/scheduler/mod.rs`) skip it until one of those legs moves.
  - `MarginRefused` is only counted and printed (`executioner/mod.rs::accept`).

## 2. Rules that bite here

- Live trading stays off. Never deploy, touch a switch, a profile, `.env` or a server. Commit to
  `main`, and leave the untracked `docs/prompts/` alone.
- No comments in `src/` or `ui/src/`, and no `#[allow]`. The evaluator and the monitor stay pure:
  no I/O, clock reads or `await`. Pass time and state in as arguments.
- Files of 200–400 lines, 800 at most; split a file your change pushes past 400. New CSS goes in
  its own file.
- Every new view field goes through the state view, `ui/src/**/types`, and
  `ui/tests/support/factories.ts`.
- Watch every new guard fail with its fix reverted, and name what failed in the commit body. Never
  weaken a failing test.
- Commit bodies run 150–200 words: why, what was verified with real numbers, the tradeoffs, and
  corrections to this brief.

## 3. Values decided for this build

Each goes in a named constant beside the limit it qualifies, in `src/metrics/limits.rs` unless the
part says otherwise.

| value | used by | why |
| --- | --- | --- |
| **200 ms** guard on the Quote category's one-second window | B | Dhan saw calls up to about 110 ms closer together than we sent them; 200 ms covers that with room. It costs sustained throughput, 0.83 a second instead of 1. |
| **5 s** pause of a category after Dhan answers HTTP 429 | C | Dhan's reply warns that further requests may get the user blocked. It documents no cooldown, so name this one `-unverified` in the constant's evidence string, as the margin category's is. |
| the stage waits **at most 2 s** (`QUOTE_TIMEOUT`) for a quote permit | C | Caps how long a broker update can sit behind a quote. |
| **250 boxes, 1,000 contracts** per batched quote | E | Dhan's documented per-request ceiling; `MAX_PER_REQUEST` in `dhan_rest_polls.rs` already names it. |
| a held exact margin lasts **`margin.refresh_seconds`**; 0 means the session | D | The period Margin Sense already re-measures its own entries on. |

## Part A — Low-priority calls count against the category's total

**Defect.**
- `Meter::ready_at` checks a background ticket against its own sub-cap only
  (`background_per_second`, counted over the background log). It never checks the total per-second
  count that critical grants have already used.
- In the Non-trading category, 20 critical grants plus 8 background grants can land in one second
  against a limit of 20. In the Quote category, a critical quote and the spot poll can land in the
  same second.
- A background share of **zero** admits one background call a second: an empty log finds no oldest
  entry to block on. The universe's spot poll depends on that.

**Fix.**
1. A background ticket must pass **both** its sub-cap and the category's total over the same
   window, together with the minute, hour and day windows it already checks.
2. Move the spot price poll (`last_prices_with_retry`) to `Priority::Critical`. It runs once per
   universe build, four attempts at most, 1.2 s apart.
3. A background share of zero means **none**. A background permit on such a category is never
   granted and never hangs: `permit` answers false at once. After step 2, no caller asks for one.

**Tests** (`tests/dhan/pacing.rs`, paused tokio time); the first and third fail on today's code:
- Interleave critical and background tickets on Non-trading for at least 3 s. The busiest
  one-second window holds 20 grants at most. Today it goes past 20, up to 28.
- Criticals alone on Non-trading still reach 20 in a second: the reserve for critical calls is
  unchanged.
- A background permit on a zero-share category answers false within a few milliseconds.
- The existing eight pacer tests stay green, unchanged.

**Commit:** `fix(pacing): make low-priority calls count against the category's total`.

## Part B — A guard on the Quote category's one-second window

**Defect.** Grants are released at exactly the oldest grant plus one second. Dhan counts each call
when it reaches and processes it, so jitter makes some pairs look closer than a second. Every
429 of the day came in a run of quotes spaced this way (report §2).

**Fix.**
- Give `Window` a guard duration, added to the one-second span wherever that span is measured:
  `consider` and `prune`.
- Quote gets 200 ms: at most one call in any 1.2 s. Every other category stays at 0 in this change.
  **Do not add a guard to Non-trading.** The operator is deciding that together with the selector's
  minimum interval (§0a row 43).
- The REST limits view (`metrics/limits.rs`, the `quotes_per_second` row) must say what is enforced
  (for example "1 per 1.2 s"), so the console does not claim 1 a second.

**Tests:**
- Five critical quote grants: no two within 1.2 s, and a span of at least 4.8 s. This fails with
  the guard set to 0.
- Ten Order grants still fit in one second. The guard must not leak into other categories.
- The existing test `the_quote_bucket_is_paced_at_one_a_second_not_at_the_order_rate` still holds.

**Commit:** `fix(pacing): space Dhan quotes 1.2 s apart, not exactly 1 s`.

## Part C — Pause a category after a 429, and never let the stage wait on it

**Defect.**
- Nothing reacts to a 429. A 429'd entry is refused with all four legs marked stale, so the next
  tick clears it and it is quoted again about a second later.
- It is counted as a price refusal (`entries_refused_quote`), so the console cannot tell Dhan
  refusing the call from Dhan's prices refusing the box.

**Fix.**
1. **Tell 429 apart.** The Dhan callers in the Quote and Non-trading categories return a distinct
   rate-limited error, decided on the HTTP status and not on the text: `quotes.rs::depths`,
   `margin_calculator.rs::fetch`, `funds.rs::fetch` and `dhan_rest_polls.rs::last_prices`.
   Everything else stays a plain failure.
2. **Pause the category.**
   - The caller that holds the pacer reports a 429.
   - The scheduler grants nothing in that category for 5 s from the report. Tickets wait; other
     categories are untouched.
   - A second 429 during a pause extends it to 5 s from the new report.
3. **The stage never waits long for a quote permit.** Add a bounded permit (for example
   `permit_within(bucket, priority, deadline)`); the stage waits at most 2 s. If the permit does not
   come, or the call answers 429, the command takes the **existing** unquoted path from
   `exact::confirmed`:
   - an entry is refused;
   - a retry becomes a rewind;
   - an unwind, or a forced exit, goes on the feed's book;
   - a merit exit is refused.

   Broker updates therefore never sit behind a paused quote for more than 2 s.
4. **Hold the refused box until the pause ends, not until the next tick.**
   - A refusal caused by a 429 or a pause refutes the box with an expiry: `Refutation` gains
     `until_ms`.
   - While `now < until_ms`, the refutation holds whatever the legs do. After it, the refutation
     is gone.
   - The evaluator and the exit scheduler receive `now` as an argument; they must not read the
     clock.
   - Refutations based on price keep today's behaviour exactly.
5. **Margin Sense and funds.**
   - A rotation call answered 429 is not recorded as `Entry::Failed`, which would block that box
     for 60 s. The rotation waits on the pause and asks for the same box again.
   - A `/fundlimit` 429 takes its existing error path.
   - A 429 on the stage's exact margin keeps today's "enters on its cached margin" path, and pauses
     the category.
6. **Count them apart.**
   - Add an `entries_unquoted` counter beside `entries_refused_quote` (and the exit equivalent) in
     `execution/stats.rs`. Wire it through `server/state/execution.rs`, the console types, the
     factories and `ExecutionBook.tsx`.
   - Show a count of **429s today per category** in the REST limits view on Master Control.
   - Each 429 is one activity note naming the category and the pause.
   - Nothing about a 429 goes to Telegram.

**Out of scope, recorded as §0a row 41:** the Order category. A placement answered 429 already
reads as `DH-904`, a retry-class ending (`execution/retry.rs`). Do not pause orders in this build.

**Tests:**
- **Pacer:** a pause on Quote at time t delays the next quote grant to t + 5 s, while an Order
  grant at t + 10 ms is served at once. A second 429 extends the pause. The bounded permit answers
  false when the pause outlasts it, and true when the grant comes within it.
- **`tests/dhan/quotes.rs`:** status 429, with the body from the report, is the rate-limited error,
  not a parse failure. Do the same in `tests/dhan/margin_calculator.rs`.
- **Stage (`tests/box_arbitrage/margin/exact.rs`, with a stub that answers rate-limited):**
  - the entry comes out as a refusal counted unquoted, with `until_ms` set;
  - a `BrokerUpdate` queued behind it reaches the outbound channel in ticket order, **without
    waiting out the pause**;
  - a retry behind it becomes a rewind.
- **Evaluator:** a refutation with `until_ms` holds before that time while every leg ticks, and
  clears after it with no tick.
- **Rotation:** a 429 leaves no `Entry::Failed` for the box.

**Commit:** `fix(quotes): pause a category after Dhan's 429, and hold the box till then`.

## Part D — Hold back a box refused on exact margin

**Defect.**
- A box refused because its exact margin exceeds the headroom it was admitted against
  (`exact.rs::settle` → `Command::MarginRefused`) is counted and printed, and nothing reaches the
  watcher.
- The next pass admits it again on the same one-lot Margin Sense estimate, so it is quoted and
  measured again, once a second. That happened 11 times today, and three of the five 429s ended
  such a run.

**Fix.**
- The exact figure is this box's margin at this quantity, measured with positions and orders. It
  outranks the table's one-lot estimate.
- **Carry the refusal.** `MarginRefusal` gains what admission needs to find the box: the fields of
  the Margin Sense `BoxKey` (symbol, expiry, strikes, direction, product), the quantity, and
  `at_ms`.
- **Publish it.** The executioner keeps the latest refusal per box and quantity, capped as
  refutations are (`REFUTATIONS_KEPT`), and publishes it on `Exposure`.
- **Admit against it.**
  - Admission (`margin/admission.rs::admit`, reached through `margin/filter.rs::WindowGate`) takes
    the larger of the table's padded estimate and a held exact figure, for a box at the quantity
    the figure was measured at.
  - A box whose held figure exceeds the remaining headroom is blocked before it is priced, with its
    own reason (for example `Blocked::ExactAboveHeadroom`). It costs no quote and no margin call.
  - Once headroom covers the figure, because a box closed or funds rebased, it is admitted again.
- **Expire it.** The held figure lasts `margin.refresh_seconds` from `at_ms`; with 0, it lasts the
  session. A new exact measure of the same box replaces it.
- **Show it.** Count the reason in the watcher's admission counts, and show it where Margin Sense
  shows its other blocks (for example "3 boxes held: exact margin above headroom"). Wire it through
  the view, the types and the factories.
- **Keep it simple.**
  - It is not journalled: after a restart, the first re-proposal measures and holds the box again.
  - Do not write the exact figure into Margin Sense's table. The table's one-lot estimate and the
    exact figure are measured on different bases, and whether one should correct the other is
    §0a row 42.

**Tests:**
- **Admission:** a box with a table estimate under the headroom and a held exact figure over it is
  blocked, and costs nothing. With the headroom raised above the figure it is admitted. At a
  different quantity, the held figure does not apply. After the expiry it does not apply.
- **Executioner:** a `MarginRefused` shows up on the published `Exposure`, and the cap holds.
- **Watch it fail:** with the larger-of removed, the box is proposed again.

**Commit:** `fix(margin): hold a box refused on exact margin until headroom covers it`.

## Part E — One quote for every command waiting in the stage

Build this only after A to D are verified. If the change grows past about 400 lines, stop after a
design note in the handoff and report.

**Today.** `exact::forward` quotes the four contracts of one command per call. An exit sweep of
eight open boxes costs eight quote calls, about 8.4 s at part B's spacing.

**Fix.**
1. **Gather.** After taking a command, take every command already waiting (`try_recv`, without
   waiting), up to 250 quote-needing boxes or 1,000 contracts after de-duplication.
2. **Quote once.** One call for the union of contract ids. `quotes::parse` must return a result
   per contract: a book Dhan left out, or cannot be read, refuses only the commands that need it.
   Today one missing id fails the whole call.
3. **Confirm in order.** Confirm each command against its own four books, in ticket order, exactly
   as today.
4. **Measure margins concurrently.** Measure the confirmed entries' exact margins at the same time
   (Critical, Non-trading, within its 20 a second), so no entry waits for another's margin call and
   the shared quote ages by one margin call, not several.
5. **Forward in order.** Forward everything in ticket order. Commands that need no quote,
   including broker updates, keep their place in the order.
6. **Resize the reply cap.** `quotes.rs`'s `MAX_RESPONSE_BYTES` (256 KB) will not hold 1,000
   contracts. Measure the bytes per contract from the test fixture or a recorded reply, and set
   the cap for 1,000 with room. The spot poll's cap is 4 MB.
7. **Fall back as one.** If the whole call fails, each command takes part C's unquoted path.

**Tests:**
- Three entries and an exit waiting: exactly one quote call, carrying the union of ids; each command
  confirmed against its own books; ticket order preserved at the outbound channel; a `BrokerUpdate`
  in the middle keeps its place.
- A missing id refuses only its box.
- With a stub measure that takes 1 s per entry, three entries finish in about 1 s of paused time,
  not 3.
- **Watch it fail:** undo the gathering, and the stub sees four quote calls.

**Commit:** `perf(quotes): quote every waiting command in one call`.

## 4. Not in this build

- **The selector's minimum interval from Margin Sense's coverage time** (§0a row 43): the
  operator's next item. Do not change `rotation.rs`'s pacing, its concurrency, or the Non-trading
  category's shares or guard.
- **The partial-entry fail-safe** (§0a row 37).
- **Any change to entry or exit maths, the gate, profiles or their validation.**
- **Broker updates bypassing the stage** (§0a row 44). Part C bounds their wait; routing them
  around the stage is a separate decision.

## 5. Verify

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
(cd ui && npm run typecheck && npm test && npm run build)
cargo build && (cd ui && npm run e2e)
```

- Run the sweep after every part and report the real counts. Today's baseline is 958 Rust, 228
  console and 6 sidecar tests, and e2e 21 of 21.
- For parts C and D, open Master Control and Trade Telemetry against a temporary home
  (`node ui/scripts/e2e.mjs <dir>`) at 375 and 1600 px. Check the new counters render without
  horizontal scroll.
- Never point the e2e at `data/`.

## 6. Docs (README rule 18), in each part's commit or a docs commit straight after

- **The handoff:** a new dated section after §6s, with a paragraph per part covering what was
  built, the numbers verified, and where the build departed from this brief. Update §10 for rows 41
  to 44.
- **The plan's §0a:** strike row 40 through with the commits. Rows 41 to 44 stay open unless the
  build answers one.
- **This brief:** `git mv` it to `docs/dhan/completed/pacing/`, and set its status line to the commits.
- **`docs/manual/console-and-http.md`:** the new counters and the limits view's fields.
- **`docs/manual/layout-and-tests.md`:** any file added or split.
- **`docs/README.md`:** index the move.
- **`CLAUDE.md` "Where the project stands":** move this from decided to built.
- The report under `docs/algos/box_arbitrage/reports/2026-09-28/` is never rewritten.

## 7. Report back

- What was built, part by part, with the commits.
- The Rust, console and sidecar test counts, and the e2e result.
- Each guard you reverted to watch fail, and what it printed.
- Anything built differently from this brief, and why.
- Open questions, as new §0a rows.
