# Step 3: hedge-first entries and the partial-entry fail-safe — handover, 2026-09-30

**Status: the working handover for step 3, shared by the build agent and the planning agent.** The
operator decided on 2026-09-30 that **tomorrow's candidate includes step 3**: everything is built,
reviewed and merged into `main` tonight, the pre-deploy audit reads `main` at that point, and
`export.sh` builds from `main` only (it builds from the working tree, so the tree must be clean and
at the audited commit). This replaces D1's "the candidate is cut after step 2". Delete this file, or
move it to `docs/completed/`, once step 3 is closed.

## 1. Load, in this order

1. `README.md`, `CLAUDE.md`, `docs/plans/decisions.md` whole (ENT-2, ENT-6, UPD-6 matter most).
2. **This file, whole.**
3. `git log -15` with bodies. Step 3's first commit is the hedge-first core (§2).
4. `docs/algos/box_arbitrage/completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md` §2, and
   `docs/algos/box_arbitrage/completed/execution/partial-entry-retry-and-loss-failsafe-plan.md` whole (moved there once built) (§2 terms, §3 order,
   §5 where it lives, §6a the operator's answers, §7 edge cases, §8 proofs).
5. `docs/algos/box_arbitrage/completed/execution/partial-entry-and-rewind-as-built.md`, the behaviour being changed.
6. Handoff `docs/plans/phases-5-to-8-handoff.md`: §6ar (the late fill), §6as (drains at limits),
   §6at (the dead-unwind alert), §6az (postbacks are evidence only), §10, §11.
7. Before editing a file: read it and its tests, and `git log` its path.

## 2. Built: the hedge-first core (planning agent)

**`feat(execution): hedge-first entries: no sell before both buys fill`** (ENT-2). An entry's sell
legs are held back while either buy is unfilled (`driver/hedge.rs` `held_back`, in both
`driver/dispatch.rs` and `driver/live.rs`). Stage 2 (`stage_two`) sends them as soon as both buys
are confirmed filled, at the limits the entry's Dhan quote set: in `enter()` for paper, and in
`executioner/pending.rs` `settle()` for live, before the entry could be read as finished. A rewind
never sends them. A retry of a missing buy keeps the sells back too (`retry_due` already counts a
never-dispatched leg as retryable), and they go in the same round once it fills. A partial entry
can therefore hold only long options, or a vertical spread and a long option.

Tests that assumed four legs placed at once now assert the two stages. 1,149 Rust tests with
item 6. Its docs section is §6ba (§5 below).

## 3. The split

| who | tasks | files |
| --- | --- | --- |
| **build agent** | **F1, the fail-safe (ENT-6 decisions 2, 3, 5, 6):** the loss of rewinding now, per the plan's §2 "Loss" (the filled units unwound at the feed's touch, less their cost, the entry charges paid and the unwind's estimated charges), against 1× the expected net; it trips on the feed's touch on every pass while the entry is unfinished (working, awaiting a retry, retrying), in paper and on DAY legs; a `Settling::Rewind` reason that the executioner journals in `Aborted.detail` ("fail-safe" with the loss), and a counter. **F2, the qualify floor (decision 1):** a retry needs the completion net at Dhan's quote to clear both the entry gate and the retry share (`margin/confirm.rs` `confirm_retry`, `watcher/pending.rs` `retry_or_rewind`); the other rewind reasons named ("box disappeared", "retries spent", "refused"). **F3, Quote pauses (decision 8):** a retry whose quote is unread for a pause waits it out instead of rewinding, the fail-safe watching the loss meanwhile. | `watcher/` (pending, scheduler), `execution/share.rs`, `margin/confirm.rs`, `margin/batch.rs`, and the rewind reason's path through `executioner/` |
| **planning agent** | **P1:** buy-first and the leg gap now govern exits and unwinds only; Trade Controls says so, and entries are hedge-first. **P2, drains (decision 7):** on a drain or the close-by, a partial entry rewinds instead of retrying. **P3, a restart mid-retry (plan §7):** the round count is rebuilt from the journal's `rN` correlation tags, so `retry_attempts` still caps it. **The review** of every step-3 commit, and **the pre-deploy audit** at the final commit. | `executioner/retry.rs`, `executioner/mod.rs` (open), `control/` and the console's execution controls |

If a task needs a file the other holds, finish what does not need it first, or ask the operator.

**Built by the build agent, 2026-09-30:** F1 `6d02930` (handoff §6bc); F2 `15254a9` and F3
`71feb70` (§6bd). Plan §0a rows 82 and 83 are theirs.

## 4. How work lands (the operator, 2026-09-30)

- **Everything lands on `main` tonight.** The build agent commits in the main tree, by path, as
  before. The planning agent works in `../blackbox_trage-step3` on `planner/step3`, rebases onto
  `main`, runs the sweep, and fast-forwards `main` only when the main tree's index is empty and no
  file overlaps its uncommitted edits.
- **When step 3 is done, every worker branch is merged and its worktree removed.** Only `main`
  remains (the old `dev/agents` branch is the operator's).
- **The main tree must be clean when the operator exports:** `export.sh` runs `docker build` on the
  working tree, so an uncommitted source file would be baked into the image. (`docs/` is excluded
  from the build, so the untracked `docs/prompts/` only marks the version "dirty".)
- Neither agent pushes; the operator does.

## 5. Docs, so the two never collide

- **Handoff sections:** §6ba the hedge-first core (planning agent), §6bb P1–P3 (planning agent),
  §6bc F1 (build agent), §6bd F2 and F3 (build agent). Insert each in order before §7.
- **§0a rows:** the build agent's continue from 82 (78–81 used), up to 89; the planning agent's
  from 90.
- **decisions.md:** ENT-2 is the planning agent's to set in force; ENT-6 the build agent's. The
  build agent's last docs commit updates §20 (step 3 built; the candidate cut after step 3),
  `CLAUDE.md`, `docs/README.md`, and moves the two step-3 plans to `docs/completed/`.
- **The partial-entry as-built note** (`docs/algos/box_arbitrage/completed/execution/partial-entry-and-rewind-as-built.md`)
  is updated by whoever changes the behaviour it describes, in that commit's docs.

## 6. Rules that bite

Live trading stays off; never deploy; commit to `main` by path; leave `docs/prompts/` alone; never
point e2e at `data/`; no comments in `src/` or `ui/src/`; no `#[allow]`; clippy `-D warnings`;
files of 200–400 lines, 800 at most, split when your change touches one; no invented defaults (the
fail-safe's 1× is the operator's, row 37); never weaken a failing test (a test that encodes a
replaced decision is rewritten to the new one, and the commit says so); watch every guard fail with
its fix undone; commit bodies of 150–200 words with real numbers; a question takes the conservative
reading and a §0a row.

**The sweep before every commit:** `cargo fmt --check`; `cargo test --offline`;
`cargo clippy --all-targets --offline -- -D warnings`; `node --test tests/sidecar/*.test.mjs`;
`(cd ui && npm run typecheck && npm test && npm run build)`; `cargo build && (cd ui && npm run e2e)`.

## 7. The prompt for the build agent's new context

```text
You are the build agent for the box-spread arbitrage engine at
"/home/nethunter07/Learning/1. RUST/blackbox_trage". Step 2 is built. You start step 3 with the
planning agent, and tomorrow's candidate includes it: everything must be built, reviewed and
merged into main tonight.

CONTEXT: read docs/plans/next/step-3-handover.md whole and load what its §1 lists, in order.

YOUR TASK: F1, F2 and F3 of its §3, in that order, one commit each with its docs (§6bc, §6bd), the
full sweep before each commit, committed to main by path. The planning agent has built the
hedge-first core and takes P1 to P3; do not edit its files while its tasks are open (§3). When you
finish, write your last docs commit per §5, and report each commit, the counts, each guard watched
failing with what it printed, and what only a live session can confirm.

Live trading stays off; never deploy; leave docs/prompts/ alone; no credential-using diagnostic.
```

## 8. The planning agent's resume notes (written before a context reset, 2026-09-30 ~15:30)

**State at `dc45cfb`:**
- **Step 2 is built and reviewed.** Every commit re-run and accepted (report
  `docs/reports/2026-09-30/pre-deploy-audit.md` §1; item 6 `4d1461d` accepted too, still to be
  added to the report's table). The build agent's §0a rows 76–81 wait for the operator; each runs
  on its conservative reading.
- **Step 3 so far:** the hedge-first core `dcbe600` (§2), this handover `1687979`, P1 `dc45cfb`
  (buy-first and the gap relabelled exit-only; the stale market-drain hint fixed). 1,149 Rust, 258
  console, 6 sidecar, e2e 23 of 23 at `dc45cfb`.
- **The planning agent's worktree** is `../blackbox_trage-step3` on `planner/step3`, level with
  `main`. It is removed, with its branch, once step 3 is merged (the operator's rule). No other
  worktree or branch remains; `dev/agents` was deleted at the operator's request (`e153562`).

**Next, in order:**
1. **Done: `db3aaee` and its docs (§6ba, §6bb, ENT-2 in force); row 90 answered and built as ENT-9 (`11b0f8f`).** P2 (a drain or the close-by rewinds a partial entry instead of retrying; `executioner/retry.rs`
   `retry_due`, and where the executioner knows it is draining) and P3 (rebuild `rounds` from the
   journal's `rN` tags when the executioner opens; `executioner/mod.rs`). Each with guards watched
   failing, then the docs: handoff §6ba (the core and P1) and §6bb (P2, P3), ENT-2 in force in
   decisions.md, the partial-entry as-built note.
2. Review F1–F3 as they land (re-run the tests in isolation; check each against §3 and the
   partial-entry plan §3, §6a, §7).
3. Close the audit at the final commit: re-read everything after `e298ca4` (step 2's items 2, 6, 7
   and all of step 3); area 6 (journal, carry file, collector cursors); the full sweep;
   `cargo audit` and `npm audit` (D4); finish the report (draft notes in the planning agent's
   scratchpad `audit-draft.md`, already folded into the report). Note in it: `git_dirty` counts the
   untracked `docs/prompts/`, so every export reads "dirty" though `docs/` is excluded from the
   image; an uncommitted source file would be baked in, so export from a clean `main`.
4. Tell the operator, in the order they happen: run `--depth-probe` (engine stopped, or after
   15:45); export from a clean `main` (`export.sh --engine --centrum`); ship before 09:14
   (`deploy.sh --engine --centrum --ship-only` stages it); after the deploy, in Trade Controls set
   the entry stop 15:10 and close-by 15:20 (the saved profile has close-by 15:00, no entry stop);
   duplication stays `highest_expected_net` until the operator changes it.
5. Merge, then remove `../blackbox_trage-step3` and `planner/step3`.
