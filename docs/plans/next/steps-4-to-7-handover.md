# Steps 4a, 4, 4b, 5, 6 and 7 — handover, 2026-09-30 evening

**Status: the working handover for the build agent's run through build steps 4a to 7** (decisions
§20), written by the planning agent at 16:50 IST. The operator's aim: build all of them tonight;
the planning agent then reviews and audits them before the 2026-10-01 session. Delete this file, or
move it to `docs/completed/`, once they close.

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

Plan: `docs/completed/telemetry/console-metrics-and-telemetry-plan.md` §1, §2, §4, §5 (built, `e19503f`).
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
- **FEED-13:** `docs/plans/next/depth-feed-health-plan.md` §2 to §5, with its six guards.
- **FEED-12, metric 1** (is the 20-level feed real time) and **metric 2** (does it agree with Dhan's
  quote, measured in the pre-trade stage at send and at answer): the sockets plan
  `docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md` §4, placed as its §5 says, with
  the guards of its §8. Before a figure exists, its line says why.

### Step 4b: the console redesign (CON-5, CON-6, CON-9, CON-10)

Plan: `docs/plans/next/console-redesign-plan.md`. Its §8 items 1 and 2 are built (`87ac8f6`
CON-11, `5bef85e` CON-12). Build items 3 to 6: the engine flow's three lanes and 14 nodes (the e2e
node count goes from 10 to 14), the Engine page with its status strip (the "Arbitrage engine" panel
and the boot SVG go), Trade Controls in eight groups, and Trade Telemetry's remaining tables. The
375 px viewport and reduced motion hold; the e2e check is updated with each commit.

### Step 5: exits to the entry's standard, partial exits, the quote poll (EXT-6, EXT-7)

Plan: `docs/plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md` §3, §4, §5, with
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

Plan: `docs/plans/next/margin-checks-and-selector-interval-plan.md` §4, §5, §6, with the answers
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
