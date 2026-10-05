# Build brief: fixes from the review of the REST pacing build — 2026-09-28

**Status: built 2026-09-28** in `d1aec1b` (1, the bounded margin permit), `7886cf8` (2, row 49),
`6d44bc9` (3, row 45), `f10ca27` (4, the carried command) and `97d0d42` (5, the kept reasons). The
numbers verified and the two departures are in the handoff's §6x; plan §0a rows 45 and 49 are struck
through and row 46 is narrowed. `31fad68`, the leftover status line §0 asks for, came first. The
only edit below the status line is §2's link to the margin-checks plan, repointed after this brief
moved folder.
- **Where these come from:** a review of the five REST pacing commits (`6296ce9`, `5432f17`,
  `7fc0788`, `e814cf5`, `95bb4b9`; handoff §6u) against their brief,
  [implementation-prompt-rest-pacing-and-refusal-fixes.md](implementation-prompt-rest-pacing-and-refusal-fixes.md).
- **What the review re-ran:** 982 Rust, 231 console and 6 sidecar tests, and the end-to-end check
  21 of 21. `cargo fmt` and `clippy -D warnings` were clean.
- Everything below is the brief as it was given, kept unchanged.

**Part 2 carries an operator decision** (§0a row 49). It builds the recommendation: an entry whose
exact margin cannot be measured is held back, not sent on Margin Sense's estimate. If the operator
has struck part 2 from this brief, skip it and build the rest.

## 0. Before you start

1. **Commit the leftover edit.** The tree holds one uncommitted edit from the last build: the status
   line of `docs/dhan/completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md`, now
   marked built. Commit it alone, for example
   `docs(pacing): mark the REST pacing brief built`.
2. **Prepare context.** `README.md` "Preparing context" governs:
   - `README.md` (the 18 rules), `CLAUDE.md` and `git log -30` with bodies;
   - the handoff's §6t, §6u and §6v, §10 and §11;
   - then this brief, to the end;
   - before editing a file: the file, its tests, and `git log -- <path>`.
3. **Read the code this touches:**
   - `src/box_arbitrage/margin/exact.rs`: `ExactStage::exact`, `settle` and `held_until`;
   - `src/box_arbitrage/margin/batch.rs`: `gather`, `books_for`, `confirm_one`, `measured` and
     `forward`;
   - `src/box_arbitrage/margin/confirm.rs`: `refused`, `unread` and `unread_exit`;
   - `src/box_arbitrage/execution/orders.rs`: `QuoteRefusal` and `Refutation`;
   - `src/box_arbitrage/execution/executioner/mod.rs`: `accept`, and how it counts refusals;
   - `src/dhan/pacing.rs`: `permit` and `permit_within`;
   - `src/dhan/quotes.rs`: `depths` and `parse`;
   - `tests/dhan/orders/desk.rs`.

## 1. How the stage works now, in brief

- **The pre-trade stage** (`batch::forward`) takes one command from the 32-slot command line,
  gathers every command already waiting, and quotes the union of their contracts once.
  - The quote permit waits at most 2 s (`QUOTE_PERMIT_WAIT`).
  - It confirms each command against its own books.
  - It measures the confirmed entries' exact margins together.
  - It forwards everything in ticket order. Broker updates from the order stream travel in the
    same batches.
- **The exact margin.** Each measure asks the pacer for a Non-trading permit at critical priority
  and then calls `/margincalculator/multi` (3 s timeout). `settle` turns the result into a command:
  - a figure above the headroom becomes `MarginRefused`, and the box is held by part D;
  - a figure that fits becomes `Enter`, carrying the exact figure;
  - **any other result also becomes `Enter`, on Margin Sense's estimate.**
- **A 429** in the Quote or Non-trading category pauses that category for 5 s. Margin Sense's
  rotation, the fund read and the stage all report it.

## 2. Rules that bite here

- Live trading stays off. Never deploy, touch a switch, a profile, `.env` or a server. Commit to
  `main`, and leave the untracked `docs/prompts/` alone.
- No comments in `src/` or `ui/src/`, and no `#[allow]`. The evaluator stays pure.
- Files of 200–400 lines, 800 at most. `batch.rs` is 267 lines and `exact.rs` 238; split one that
  your change pushes past 400.
- Every new view field goes through the state view, the console types and
  `ui/tests/support/factories.ts`.
- Watch each new guard fail with its fix undone, and say what it printed.
- **Never weaken a failing test.** Where part 2 reverses a behaviour a test asserts, the test was
  asserting the old decision. Change it, and name row 49 in the commit body.
- Commit bodies run 150–200 words, with real numbers.

## 3. Values

| value | part | why |
| --- | --- | --- |
| the stage waits **at most 2 s** for a Non-trading permit (`EXACT_PERMIT_WAIT`) | 1 | the same bound the quote permit has |
| an entry unmeasured because of a 429 or no permit is held **until the pause ends** (`held_until()`, now + 5 s) | 2 | the same hold part C gives a quote the pause stopped |
| an entry unmeasured for any other reason is held **60 s** | 2 | reuse `FAILED_RETRY_MS` from `margin/rotation.rs`: Margin Sense's own wait before re-asking about a box whose margin call failed. Move the constant where both can use it. |

## Part 1 — Bound the stage's wait for a margin permit

**Defect.**
- `ExactStage::exact` asks `self.pacer.permit(Bucket::of_margin_calculator(), Priority::Critical)`
  with no bound.
- A 429 anywhere in the Non-trading category pauses it for 5 s. That can come from Margin Sense's
  rotation, the most frequent caller, or from the fund read.
- Every entry in a batch then waits out the pause. `measured` joins them all before forwarding, so
  **every broker update in that batch waits too**: up to 5 s, plus the 3 s margin call.
- The pacing brief meant a pause never to hold the stage for more than 2 s, and the build bounded
  only the quote permit.

**Fix.**
- Ask with `permit_within(…, EXACT_PERMIT_WAIT)`.
- If no permit comes, the result is the same as the call answering 429: `Exact::Throttled`, with a
  detail saying no permit came within 2 s.
- **Make it testable.** Factor the permit-then-fetch into a function that takes the pacer and the
  call, so a paused pacer and a stub call can prove the bound without credentials.

**Tests:**
- With the Non-trading category paused, the measure returns within about 2 s of paused time, as
  throttled.
- **In the stage:** an entry whose measure is held that way, with a `BrokerUpdate` in the same
  batch. The update reaches the outbound channel after about 2 s, not 5 s, still in ticket order.
- **Watch it fail:** with the plain `permit` restored, the update arrives after the full pause.

**Worst case after this part:** a broker update in a batch can still wait for the quote permit
(2 s), the quote (2 s), the margin permit (2 s) and the margin call (3 s): 9 s in all. Routing
broker updates around the stage is row 44, still open. Say so in the commit body.

**Commit:** `fix(margin): wait at most 2 s for a margin permit in the pre-trade stage`.

## Part 2 — Hold an entry whose exact margin cannot be measured (row 49)

**Defect, and the decision.**
- `settle` sends an entry on Margin Sense's estimate whenever the exact figure is missing: a 429,
  a pause, a timeout, an error, or no cached session. This has been so since `0.1.1-dev.320`.
- On 2026-09-28 that estimate ran 20% to 88% under the exact figure, and the active profile's pad is
  100, which is no allowance. The operator kept the per-entry exact check because the estimate
  cannot be trusted (row 47, and
  [margin-checks-and-selector-interval-plan.md](../../../algos/box_arbitrage/completed/margin/margin-checks-and-selector-interval-plan.md) §3).
- An entry sent on the estimate is the case the check exists to stop. In live, the buys can fill
  and the sells be refused for margin.

**Fix.**
1. **Refuse, don't send.** `settle` sends an entry whose exact figure is missing **nowhere**. It
   becomes a refusal that holds the box, in **paper and live alike**, since paper must not record
   entries live could not make:
   - **429 or no permit:** held until the pause ends (`held_until()`);
   - **anything else:** held for `FAILED_RETRY_MS` (60 s).
2. **Reuse the hold.** Hold it with `Refutation.until_ms`, as part C does for an unquoted box. The
   evaluator already honours that.
3. **Count it apart.**
   - `QuoteRefusal.unquoted: bool` cannot say "the price was fine but the margin was not read".
     Replace it with a reason: price, unquoted, or margin unmeasured.
   - The executioner counts margin-unmeasured entries in their own counter, for example
     `entries_margin_unmeasured`, shown in `ExecutionBook.tsx` beside the others. Wire it through
     the view, the types and the factories.
4. **Say what happened.** The activity note says the box was not sent because its exact margin
   could not be measured, with the reason and how long it is held. Remove the "enters on its cached
   margin" note, and its path.
5. **Leave refusals on a measured figure alone.** A measured figure above the headroom stays
   `MarginRefused` with part D's hold. A measured figure that fits enters on it, exactly as now.

**Tests:**
- `settle` with each unmeasured kind (throttled, failed, no session) gives a refusal, not an
  `Enter`, with the right `until_ms` and reason.
- The executioner counts it as margin-unmeasured, not as a price refusal or unquoted.
- The evaluator skips the box until `until_ms`, and proposes it after.
- **Change, don't weaken:** tests that assert the old "enters on its cached margin" behaviour
  (search `tests/box_arbitrage/margin/` for `Unmeasured`) change with it.
- **Watch it fail:** with `settle` sending an unmeasured entry again, the new tests fail.

**Commit:** `fix(margin): hold an entry whose exact margin could not be measured`.

## Part 3 — Row 45: the two order-desk tests race for a port

**Cause** (the tests were right to flag it, but it is not the desk):
- `a_placement_that_never_reaches_the_broker_is_unknown_not_refused` binds `127.0.0.1:0`, reads
  the port, **drops the listener**, and expects nothing to answer there.
- `a_cancel_withdraws_the_remainder_and_reports_it_cancelled` runs in parallel. Its `mock_dhan`
  also binds `127.0.0.1:0`, and the operating system can hand it the port just freed.
- The placement then reaches the cancel test's mock and is accepted, and the mock records a
  placement the cancel test never made. Both fail together, which is the signature row 45
  recorded.

**Fix.** Never free the port. Keep a listener bound for the test's lifetime, in a task that accepts
each connection and drops it at once. The request then fails on a closed connection, which the
desk reads as `Outcome::Unknown`, and nothing else can take the port.

**Sweep** (rule 15): this is the only test in `tests/` that frees a port and then expects it dead.
The fixed-port strings in `tests/dhan/dhan_oauth/flow_tests.rs` and `tests/storage/db.rs` never
connect, or aim at port 1. Confirm that and say so.

**Proof:**
- First reproduce the old failure deterministically in a scratch test: drop the listener, bind a
  mock to the same port, then place. The old assertion fails. Do not commit the scratch.
- Then run `cargo test --offline dhan::orders` 200 times in a loop with no failure, and report the
  count.

**Commit:** `test(desk): hold the dead port open instead of freeing it for reuse`. Strike row 45
through with the cause.

## Part 4 — A command that does not fit a batch must wait for the next

**Defect.**
- `batch::gather` pushes a command that would take the batch past 250 boxes or 1,000 contracts
  into `waiting` **without adding its contracts to the quote**, then stops gathering.
- `confirm_one` then looks up books the quote never asked for, and refuses the command as
  "Dhan's quote left out" its contract.
- The 32-slot command line cannot reach those limits today, so it has not happened. It would the
  moment the line grows.

**Fix.** Carry the command that did not fit into the next batch, as that batch's first command,
still in ticket order.

**Tests:**
- Through a test-owned channel larger than the command line, queue 251 entries on distinct
  contracts. The stub sees two quote calls, the 251st is confirmed against its own books, and ticket
  order holds across both batches.
- **Watch it fail:** with the carry undone, the 251st is refused as "left out".

**Commit:** `fix(quotes): carry a command that does not fit into the next batch`.

## Part 5 — Keep the reason a book was unusable

**Defect.**
- Since part E, `quotes::parse` keeps the books it can read and silently drops the rest.
- A crossed book ("is out of price order") or an unusable price ("has an unusable price …") now
  reads the same as a book Dhan left out, so the refusal names the wrong cause.

**Fix.**
- `parse` keeps the books it can read and, for each contract it cannot use, the reason.
- `books_for` refuses with that reason: "Dhan's book for {id} is out of price order" rather than
  "left out".
- A contract missing from the reply still reads "left out".
- **Keep the per-command contract:** one bad contract refuses only the commands that need it
  (row 46 stays open).

**Tests:**
- A reply with one crossed book: the command needing it is refused and the detail names the price
  order; a command on the other contracts confirms.
- A missing contract still says "left out".
- **Watch it fail:** with the reasons dropped again, the crossed-book test fails on the detail.

**Commit:** `fix(quotes): name why a quoted book was unusable`.

## 4. Not in this build

- Broker updates bypassing the stage (row 44).
- The selector's minimum interval and Margin Sense's share (row 43).
- Measuring the exact margin alongside the quote (row 48), and the estimate's gap (row 42).
- Pausing orders on a 429 (row 41).
- The partial-entry fail-safe (row 37).

## 5. Verify

After every part, run the sweep and report the real counts. The baseline is 982 Rust, 231 console
and 6 sidecar tests, and the end-to-end check 21 of 21.

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
(cd ui && npm run typecheck && npm test && npm run build)
cargo build && (cd ui && npm run e2e)
```

For part 2, open Master Control and Trade Telemetry against a temporary home
(`node ui/scripts/e2e.mjs <dir>`) at 375 and 1600 px. Check the new counter renders with no
sideways scroll. Never point the e2e at `data/`.

## 6. Docs (README rule 18)

Do these in each part's commit, or in a docs commit straight after:
- **The handoff:** a new dated section after the last one, with a paragraph per part covering what
  was built, the numbers, and any departure from this brief.
- **The plan's §0a:**
  - strike through row 45 with its cause;
  - strike through row 49 with the part 2 commit;
  - leave rows 41–44, 46–48 open, but say in row 46 that the reasons are now kept.
- **This brief:** `git mv` it to `docs/dhan/completed/pacing/`, and set its status line to the commits.
- **`docs/manual/console-and-http.md`:** the new counter.
- **`docs/manual/layout-and-tests.md`:** any file added or split.
- **`docs/README.md`:** index the move.
- **`CLAUDE.md` "Where the project stands":** record that an unmeasured entry is now held, not
  sent.

## 7. Report back

- What was built, part by part, with the commits.
- The Rust, console and sidecar test counts, and the end-to-end result.
- Each guard you watched fail, and what it printed; for part 3, the loop count.
- Anything built differently from this brief, and why.
- New questions, as §0a rows.
