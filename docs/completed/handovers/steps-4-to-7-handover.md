# Steps 4a, 4, 4b, 5, 6 and 7 — handover, 2026-09-30 evening

**Status: closed; steps 4a to 7 were built from 2026-09-30 to 2026-10-01** ([decisions.md](../../plans/decisions.md)
§20 names each commit; the build log is handoff §6bf to §6cd), and **FEED-19 retired step 7 whole
and the depth parts of steps 4, 4b and 5** the same day (`4ffb35c`). Moved here from `docs/plans/next/`
on 2026-10-27, as its own text below asked; the rest is as written. It was the working handover
for the build agent's run through build steps 4a to 7 (decisions §20), written by the planning
agent at 16:50 IST. The operator's aim: build all of them tonight; the planning agent then reviews
and audits them before the 2026-10-01 session. Delete this file, or move it to
`docs/completed/`, once they close.

## 0. The candidate is safe whatever happens tonight

- The audited candidate is tagged **`candidate-2026-10-01`** (`63db3dd`: step 3, the audit closed
  at `130d4fe`). The operator exports it before this run starts, or from a checkout of the tag.
- **Each step ends green and self-contained,** so the tree is always a candidate: whatever is built
  and reviewed by the operator's cut-off ships, and the rest waits. Never leave `main` mid-step
  when you stop.
- Steps 4a to 7 reach a deploy only after the planning agent's review and audit of them.

## 1. Load, in this order

1. `README.md`, `CLAUDE.md`, `docs/plans/decisions.md` whole (§20 the order; CON-5 to CON-10,
   FEED-12, FEED-13, EXT-6, EXT-7, MRG-8 to MRG-10, UNI-4, EVAL-9 matter most).
2. **This file, whole.**
3. `git log -25` with bodies, from `candidate-2026-10-01` back.
4. Handoff `docs/plans/phases-5-to-8-handoff.md` (301 lines since the docs were rearranged):
   §6's table, §7 to §11. Then step 3's build log, `docs/completed/build-log/step-3-2026-09-30.md`
   (§6ba to §6be), the code you build on.
5. **For each step, only when you reach it,** its plan (§3 below names the sections), then every
   file you will touch, its tests, and `git log` of its path.

## 2. Where things stand at `63db3dd`

- Steps 0 to 3 are built. 1,201 Rust tests, 258 console, 6 sidecar, e2e 23 of 23; fmt and clippy
  clean; `cargo audit` clean but for `dotenv` (unmaintained, accepted).
- Nothing since `0.1.1-dev.329` is deployed; the candidate is the tag above.
- Open rows the operator has not answered run on their conservative readings: plan §0a 76 to 83
  (82, the fail-safe's spread, is measured on the paper day).

## 3. The steps, in this order, one commit per unit, each with its docs

**Re-split by the operator, 2026-09-30, evening.** The planning agent now builds **step 7** and,
of step 6, **MRG-8** (Margin Sense's 16 of 20 and its batches: `margin/rotation.rs` and the pacer's
Non-trading share) and **UNI-4** (the selector's minimum: `strategy/selector.rs`, `selection.rs`),
in its own worktree, landing on `main` by fast-forward. **The build agent's order is step 4, step
4b, step 5, then step 6's MRG-9 and MRG-10**, which live in the pre-trade stage it owns after step
5, and it does not edit `watcher/deep_stage.rs`, `watcher/evaluator.rs`, `margin/rotation.rs`,
`dhan/pacing.rs`, `dhan/meters.rs` or `strategy/selector.rs`. The planning agent adds its settings'
console rows after 4b lands; its §0a rows start at 120, and its handoff sections take the next free
letters after the build agent's, announced by the operator.

### Step 4a: the telemetry path and the cuts (CON-8, CON-7, CON-6)

Plan: `docs/algos/box_arbitrage/completed/telemetry/console-metrics-and-telemetry-plan.md` §1, §2, §4, §5 (built, `e19503f`).
1. **Measure first.** There is no Dhan session here, so build a local, credential-free benchmark
   that drives the feed loop with synthetic frames and the watcher with synthetic passes, and
   report the feed loop's time per frame and the watcher's scan and tick-to-signal times, with 0, 1
   and 2 stream subscribers. Run it before and after 4a; the figures go in the handoff section. The
   host's figures come from the paper day.
2. **The trading path never takes the console's lock.** `feed_frame`, `feed_snapshot` and
   `depth_frame` become relaxed atomics in one shared `Arc`; the p50 sort on every capture goes.
   The watcher's evaluation and the executioner's tallies are handed over as an `Arc` of raw numbers
   on their own `watch` slots, with no strings built and no mutex taken (the opportunity table's
   `Streaks` and its `format!`s move to the background runtime). Latency samples go into rings their
   writer owns, read by copy.
3. **The background runtime builds every view once per publish interval,** and the stream
   serialises once for every tab and sends the same bytes to each.
4. **Events** (the activity log) are appended off the trading path's critical section.
5. **The cuts (CON-7):** drop the 24 fields of the plan's §4.4 and surface the 12. The list was
   written at `b07f8f8`; since then `entries_after_close_by` became `entries_after_entry_stop`
   (CLK-3), which is the one to surface. Every other name still exists; check each again.
6. **Split `server/state/execution.rs`** (433 lines, audit finding P2) as you rewrite the view path.
- **Guards, among others:** a test that holds the console's lock while the trading path writes
  and shows it never waits; a second subscriber adds no work on the trading path; each surfaced
  field reaches the console.

### Step 4: the depth metrics and the depth feed's health (FEED-12, FEED-13)

Born on 4a's path, never on the console's lock.
- **FEED-13:** `docs/algos/box_arbitrage/next/depth-feed-health-plan.md` §2 to §5, with its six guards.
- **FEED-12, metric 1** (is the 20-level feed real time) and **metric 2** (does it agree with Dhan's
  quote, measured in the pre-trade stage at send and at answer): the sockets plan
  `docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md` §4, placed as its §5 says, with
  the guards of its §8. Before a figure exists, its line says why.

### Step 4b: the console redesign (CON-5, CON-6, CON-9, CON-10)

Plan: `docs/plans/next/console-redesign-plan.md`. Its §8 items 1 and 2 are built (`87ac8f6`
CON-11, `5bef85e` CON-12). Build items 3 to 6: the engine flow's three lanes and 14 nodes (the e2e
node count goes from 10 to 14), the Engine page with its status strip (the "Arbitrage engine" panel
and the boot SVG go), Trade Controls in eight groups, and Trade Telemetry's remaining tables. The
375 px viewport and reduced motion hold; the e2e check is updated with each commit.

### Step 5: exits to the entry's standard, partial exits, the quote poll (EXT-6, EXT-7)

Plan: `docs/algos/box_arbitrage/completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md` §3, §4, §5, with
the operator's answers in its §8 and row 52 (`exit_depth_cover` 2).
- Exits held to the entry's standard: the pre-quote at `exits.prequote_percent` of the minimum
  hold; buy-backs confirmed before sells; limits only (ORD-1 holds: never MARKET).
- A partial exit is completed, never reversed: only the missing legs, buy-backs first, walked on
  Dhan's quote for their remaining quantity, one tick deeper per attempt, no merit floor once begun.
- EXT-7's own depth rule, and walks past five levels as it says.
- The unified quote poll (§5).
- **Paper and live take one path** (ORD-6). **Also move the hedge-first plan to
  `docs/completed/`** once its §3 to §5 are built.

### Step 6: Margin Sense's share, F, the gap record, the selector's minimum (MRG-8 to MRG-10, UNI-4)

Plan: `docs/algos/box_arbitrage/completed/margin/margin-checks-and-selector-interval-plan.md` §4, §5, §6, with the answers
in its §7a. Margin Sense takes 16 of the 20 Non-trading calls a second in batches of up to 16, at
least 1.1 s apart; the exact margin is measured alongside the quote (F) and again when Dhan's
buy limits raise the premium; the estimate and its age are recorded beside every exact figure;
the selector's minimum interval is enforced and shown.

### Step 7: the 20-level evaluation decides (EVAL-9 step 2)

Plan: the sockets plan §6, step 2 only. A new profile setting, valid only with
`twenty_level_confirmation` on, that saved profiles load **off**: with it on, a listed box with four
live 20-level books is decided by the 20-level evaluation alone; Dhan's quote still gates every
order. **Step 3 of §6 (skipping the quote) is not built.**

## 4. How work lands

- **You commit in the main tree, to `main`, by path,** after `git diff --cached --name-only`. The
  planning agent is not building tonight; if the operator gives it work, it will use its own
  worktree and tell you through the operator which files it holds.
- **The full sweep before every commit:** `cargo fmt --check`; `cargo test --offline`;
  `cargo clippy --all-targets --offline -- -D warnings`; `node --test tests/sidecar/*.test.mjs`;
  `(cd ui && npm run typecheck && npm test && npm run build)`; `cargo build && (cd ui && npm run e2e)`.
- **Chain a commit with `&&`, never `;`,** so a failed `git add` stops it (the lesson of `e8c3ebe`).
- Neither agent pushes; the operator does.

## 5. Docs

- **Handoff sections:** from §6bf, one per step or per sizeable commit, inserted in order before
  "## 7. Conventions". Record the benchmark's before-and-after figures in 4a's section.
- **§0a rows:** yours from 91 to 119; the planning agent's from 120.
- **decisions.md:** set each decision in force with its commit as it lands (CON-6 to CON-10,
  FEED-12, FEED-13, EXT-6, EXT-7, MRG-8 to MRG-10, UNI-4, EVAL-9 step 2), and §20's rows.
- **Plans:** move each to `docs/completed/<topic>/` once all of it is built, and index the move in
  `docs/README.md`. `CLAUDE.md`'s "where the project stands" follows at the end.
- **Your last docs commit** also reports what only a live session can confirm, step by step.

## 6. Rules that bite

Live trading stays off; never deploy; leave `docs/prompts/` alone; never point e2e at `data/`; no
credential-using diagnostic (`--order-reads`, `--order-stream`, `--depth-probe` are the operator's);
no comments in `src/` or `ui/src/`; no `#[allow]`; files of 200–400 lines, 800 at most, split when
your change touches one; no invented defaults (a setting the plans leave open takes the conservative
value and a §0a row); never weaken a failing test (one that encodes a replaced decision is rewritten
and the commit says so); watch every guard fail with its fix undone; commit bodies of 150–200 words
with real numbers; every order stays a limit order.

## 7. The prompt for the build agent's new context

```text
You are the build agent for the box-spread arbitrage engine at
"/home/nethunter07/Learning/1. RUST/blackbox_trage". Steps 0 to 3 are built and the audited
candidate is tagged candidate-2026-10-01. Tonight you build steps 4a, 4, 4b, 5, 6 and 7 in that
order; the planning agent reviews and audits them afterwards, before the next session.

CONTEXT: read docs/plans/next/steps-4-to-7-handover.md whole and load what its §1 lists, in order.
Load each step's plan only when you reach that step.

YOUR TASK: its §3, step by step, one commit per unit with its docs (§5), the full sweep before each
commit, committed to main by path, chained with && so a failed git add stops the commit. End every
step green and self-contained: whatever is finished by the operator's cut-off ships, the rest
waits. When you finish, or stop, report each commit, the counts, each guard watched failing with
what it printed, the 4a benchmark's before-and-after figures, and what only a live session can
confirm.

Live trading stays off; never deploy; leave docs/prompts/ alone; no credential-using diagnostic.
```

## 8. The planning agent's resume notes (written before a context reset, 2026-09-30, late evening)

**The build agent stopped** after `4289141` (its credits ran out); the operator asked the planning
agent to take over `main` and retire every other branch and worktree. Only `main` remains, plus the
tag `candidate-2026-10-01` (`63db3dd`). The planning agent now builds alone, directly on `main`.

**`main` is at the docs commit after `de3e3e0`, green:** 1,255 Rust tests, 299 console, 6 sidecar,
e2e 23 of 23; fmt and clippy clean. **It carries steps 4 to 7 unaudited**, so tomorrow's export is
the tag, not `main`: from a checkout of `candidate-2026-10-01`, or the export the operator already
made from it.

**Built tonight, each with its handoff section:**
- step 4a (§6bf), FEED-13 (§6bg), FEED-12 metrics 1 and 2 (§6bj; metric 2 finished by the planning
  agent, `0d975a2`): **step 4 built**;
- step 7, the 20-level book decides (§6bh, `387d4b0`), with its switch (`53c5be5`);
- step 6's MRG-8 and UNI-4 (§6bi, `6632dc1`, the full cover `265bee6`), the pace shown (`53c5be5`);
- step 5 part 1, hedge-first exits and unwinds (§6bk, `bd59e18`), which with the existing unwind of
  a residual completes a partial exit in order; ENT-1 replaced;
- step 5 part 2, EXT-7's depth cover (§6bl, `de3e3e0`), and its walk past five levels on an
  agreeing 20-level book with no console ceiling (§6bm, the operator's answers to rows 94 and 95);
  row 93 became ENT-10, for step 8; on 2026-10-01 the operator rejected the match check, and the
  walk became a switch loaded off (§6bn, `e303056`).

**The operator's order for the rest (2026-09-30):** the rest of step 5, then step 6's MRG-9 and
MRG-10, then step 4b, then the review and audit.

**Decided on 2026-10-01** (decisions PRE-6 to PRE-9; `quote-authority-promotion-and-deltas-plan.md`):
Dhan's quote is the authority; the quote at promotion, one shared poll, the quote before orders as a
switch, and the delta record. They join the order below.

**Next, in order:**
1. **Step 5, part 3: the shared quote poll (PRE-8) with the exit pre-quote** (built, `13c830c`,
   §6bo) **and the quote at promotion (PRE-7)** (built, `0005f90`, §6bp). **Step 5 is built.** (hedge-first plan §3.2 item 1 and §5; the quote plan §3, §4). A new
   `exits.prequote_percent` (the operator's 70; unset in saved profiles, so off), the open boxes'
   four legs and the boxes awaiting promotion riding every quote call, a call when nothing waits,
   and exits after the hold decided on the freshest Dhan quote. It rebuilds the pre-trade stage's
   loop (`margin/batch.rs` `forward`, `exact.rs`), so read those files whole first.
2. **The delta record (PRE-9)** in place of metric 2's exact matches (the quote plan §6): the
   journalled sources and the gaps built (`f35bed2`, §6bq); the fill deltas per box come with
   step 4b's tables.
3. **The quote-before-orders switch (PRE-6)**, EVAL-9 step 3 (the quote plan §5): built,
   `0c1e0cf`, §6br. **Step 7 is built.** The operator's order from here (2026-10-01): step 6's
   MRG-9 and MRG-10, then step 8, then step 4b, then the full verification sweep before running
   `main` on `algo_engine` in market hours.
4. **Step 6, MRG-9 and MRG-10** in the same stage: the exact margin measured alongside the quote,
   and again when Dhan's quoted buy limits raise the premium above the feed's (MRG-9, row 48); the
   estimate and its age recorded beside every exact figure (MRG-10, row 42).
5. **Step 4b**, the console redesign's items 3 to 6 (`console-redesign-plan.md` §8): the engine
   flow's 14 nodes in three lanes (e2e node count 10 to 14), the Engine page's status strip, Trade
   Controls in eight groups, Trade Telemetry's tables; stage 2's card gets FEED-13's first-book
   time, and the FEED-13 plan then moves to `completed/depth/`.
6. **The review and audit** of everything after `candidate-2026-10-01`, as for step 3: the sweep,
   `cargo audit`, `npm audit`, the areas the steps touched; a report in `docs/reports/`.
7. **The last docs commit:** decisions §20, `CLAUDE.md`'s "where the project stands",
   `docs/README.md`, the built plans moved to `docs/completed/`, this handover moved to
   `docs/completed/handovers/`.

**Traps met tonight, keep avoiding them:**
- Every scripted replace asserts it matched once; an unchecked one left §20's row 7 wrong until
  `ab38545`.
- `npx prettier` is not this project's formatter (it wraps at 80); edit console files by hand.
- Pacing tests run on tokio's paused clock, so pacing code uses `tokio::time::Instant`.
- In paper, buys fill in the dispatch pass, so a hedge-first guard bites only with
  `buy_first_dispatch` off.
- The runtime niceness test is flaky under load (a task chip exists); rerun it alone before
  believing it.
- Neutral pronouns for the operator in every commit body and doc (`de3e3e0`'s body slipped).

**Open for the operator:** plan §0a rows 76 to 83, 91 and 92 (82, the fail-safe's spread, is
measured on the paper day); the flaky-test task chip.

## 9. Resume notes for the 05:20 IST run, 2026-10-01 (written 01:56 IST)

**The operator stopped the planning agent at 01:55 IST (credit limit) and scheduled it to resume at
05:20 IST today** and carry on until everything below is finished: the remaining build, then the
verifications, then the production export and **the deploy to `algo_engine`**, which the operator
authorised in chat at 01:55 IST on 2026-10-01 for this one run (README rule 2 is waived for it, by
the operator, and for nothing else). Live Trading stays **off**: never touch the switch.

**`main` at `6c552c9`, green:** 1,291 Rust tests, 307 console, 6 sidecar, e2e 23 of 23; fmt and
clippy clean. Pushed by the operator up to `126601c`; everything after is local.

**Built since §8 (all committed, each with its guards unless noted):**
- step 5 complete: PRE-8 poll and EXT-6 pre-quote `13c830c`; PRE-7 promotion `0005f90`;
- step 7 complete: PRE-6 quote-before-orders switch `0c1e0cf`;
- step 4: PRE-9 first part `f35bed2` (journalled sources, gaps on Trade Controls);
- step 6 complete: MRG-9, MRG-10 `5101c03`;
- step 8 so far: REC-5 and REC-6 `1d90d6d` (migration `0003_attempts`, tested on postgres:17-alpine),
  ENT-10 `f6a05e9`, ENT-8 `19b5511`, CON-4 `6c552c9` (**its guards not yet watched failing**).
- Docs are written through §6bs (step 6). **Not yet written:** handoff sections and decision
  statuses for REC-5, REC-6, ENT-10, ENT-8, CON-4 (set each "in force" with its commit).

**The 05:20 run** stopped after 28 turns with nothing committed but the exit archive's guard. At
08:00 IST the planning agent did items 1 and 2 (handoff §6bt) and the verification of item 6 on
`main` before the open (`docs/reports/2026-10-01/pre-open-verification.md`); the operator deploys.
Item 3, REC-8, was then built (handoff §6bu) but for the stdout capture and marks (§0a rows 97, 98);
items 4 and 5 remain, then the review and audit.

**Remaining, in the operator's order:**
1. **CON-4's guards:** undo `ready`/`ready_reasons` in `stream_frame` (Rust test must fail) and the
   frame-driven `link` in `ui/src/stores/engine.ts` `applyFrame` (vitest must fail); restore.
2. **Docs for step 8 so far:** handoff §6bt onward (one section per commit above), decisions
   ENT-8, ENT-10, REC-5, REC-6, CON-4 in force; §20 row 8. One unguarded path to note: a new exit
   attempt archiving the previous one (`book/mod.rs` `begin_exit`) has no test yet.
3. **REC-8, retention** (`docs/plans/next/retention-and-postgres-records-plan.md` §3): migration
   `0004_records` (`broker_message` live only, `box_figures`, `charge_check`, `activity_record`,
   `engine_log`, each with a day column); writers on the background runtime only, through the
   collector's outbox pattern, never on the trading path; one daily prune in
   `server/engine/maintenance.rs` (7 days for all but the kept-forever tables, which get no delete
   path; subscriptions 14 → 7 days; postbacks files join the 7-day sweep; execution journals are
   never pruned); the engine's stdout and stderr lines into `engine_log`. Test every migration on
   `docker run postgres:17-alpine` (0001 → 0004, then 0004 again). If time is short, build the
   tables, writers and prune first and leave the stdout capture as a §0a row.
4. **Step 4b** (`console-redesign-plan.md` §8 items 3 to 6; e2e node count 10 → 14). **The operator's
   placement (01:50 IST):** every arbitrage switch stays on the arbitrage Trade Controls page, in
   the plan's eight groups in flow order: quantity awareness in group 3; "quote before 20-level",
   then 20-level confirmation and decides in group 4; "quote before orders" first in group 5;
   pre-quote share, exit depth cover and the 20-level exit walk in group 6; Live Trading stays in
   the Run switches at the top. Also: PRE-9's per-box fill deltas on Trade Telemetry's tables
   (fill turnover against each source's journalled turnover, signed so positive is worse), and
   FEED-13's first-book time on stage 2's card; then move the FEED-13 plan to `completed/depth/`.
5. **Final docs:** decisions §20 rows 4 to 8, `CLAUDE.md`'s "where the project stands",
   `docs/README.md`, built plans to `docs/completed/`, this handover to `docs/completed/handovers/`.
6. **Verification:** the full sweep (README); `cargo audit` (`rustls` 0.23.43 has RUSTSEC-2026-0285:
   upgrade to ≥ 0.23.45 with `cargo update -p rustls`, then re-run everything; `dotenv` stays
   accepted); `npm audit` (vite and vitest advisories are dev-only: record, do not force-upgrade
   majors); the credential-free diagnostics `--box-math`, `--paper-box`, `--box-scan` (release);
   a report in `docs/reports/2026-10-01/`.
7. **Export and deploy to `algo_engine`:** follow `release_manager/README.md` and
   `docs/manual/containers-and-deployment.md` exactly. Conditions, each a hard stop that leaves the
   operator a report instead:
   - only from a clean, green `main` after step 6;
   - **finish the deploy before 08:45 IST**; if it cannot start by 08:15 IST, do not deploy during
     market hours: stop and report;
   - never change `.env`, credentials or the Live Trading switch; never run `--order-reads`,
     `--order-stream` or `--depth-probe`;
   - if the pipeline needs anything the agent does not have (a push, a key, a login), stop and
     report exactly what is missing rather than working around it;
   - after the deploy, check the version (`docker ps`, `engine-version.json`), `/health` and
     `/ready`, and that saved profiles loaded (the new switches load: quote before 20-level on,
     quote before orders on, 20-level exit walk off, pre-quote unset).

**Rules unchanged:** commits in the operator's identity only, **no Co-Authored-By or any other
trailer**; commit by path, never `git add docs` (it would take `docs/prompts/`); chain with `&&`;
every scripted replace asserts it matched; `cargo fmt` reflows lines, so re-read before replacing.
