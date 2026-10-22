# blackbox_trage

A collection of trading algorithms on Dhan (DhanHQ v2); the first, and the only one built, is
box-spread arbitrage on Indian index and stock options. A Rust engine that serves its own operator
console from the same process and port. Private project, one operator, no untrusted callers.

**This file governs how work is done here: the rules, how to prepare context, and how the docs
are kept.** What the engine is and does lives in the documents it points to.

## Authority

- **Rules and process:** this file. `CLAUDE.md` and `.kiro/steering/` restate them for agents;
  where they differ, this file wins, and they are corrected.
- **The project is a collection of algorithms on Dhan** (ALG-1), and its documents are split by
  what they are about: **the engine** (`docs/plans/`, `docs/manual/`, `docs/completed/`), **the
  Dhan library** (`docs/dhan/`) and **each algorithm** (`docs/algos/<algo>/`: box arbitrage, and IV
  blast as a plan). Each group keeps its own `decisions.md`, `questions.md` and, from 2026-10-08,
  `build-log.md`; `docs/README.md` maps them.
- **A group itself,** highest first:
  1. its `decisions.md`, [the engine's](docs/plans/decisions.md) first (it holds the map of every
     group's file): **what is decided,** locked, with whether each is built, the operator's values
     and the build order;
  2. its build log: [the handoff](docs/plans/phases-5-to-8-handoff.md) for the engine and box
     arbitrage up to 2026-10-08, then each group's `build-log.md`: **what is built,** what is open,
     the traps;
  3. the `git log` bodies, the design record, since the source has no comments;
  4. its open questions (`questions.md`) and, for the engine, [the
     plan](docs/plans/depth-aware-watcher-executioner-and-live-console.md): switch authority and the
     gates (box arbitrage's maths is its own [maths.md](docs/algos/box_arbitrage/maths.md));
  5. built specs, by topic: `docs/completed/` for the engine, `docs/dhan/completed/` for the Dhan
     library, `docs/algos/<algo>/completed/` for each algorithm;
  6. `docs/manual/`: the operating reference.

  Everything up to 2026-09-29 is in `docs/completed/history/`, word for word. The blueprint image
  is a skeleton only; never build from it. `docs/README.md` indexes everything.

## Rules

**Whose rules these are (ALG-10).** Each algorithm has its own rules and its own risk management,
and the rules of one never govern the making of another. Rules 1 to 4, the principle of 7 and
8 to 18 are the project's: the engine's and every algorithm's. **Rules 5 and 6 are box
arbitrage's alone,** and so is the plan's §3 assumption table that 7 names; an algorithm added
later writes its own in its own decisions file. Above them all, **the kill switch governs
everything the engine does, both accounts' logins and every call to Dhan** (ALG-8).

**Safety. Breaking any of these fails the work, whatever the tests say.**

1. **Live trading is the operator's alone.** The Live Trading switch starts off, and every
   algorithm's mode starts at paper. No code, script, profile or agent turns either on or makes it
   default on; an algorithm is live only while both are (ALG-12).
2. **Never deploy.** Images are built locally; the operator runs `release_manager/`. Export a
   bundle only when asked.
3. **`.env` belongs to the operator.** Never print its values or change its credentials.
   `--order-reads` and `--order-stream` are the operator's to run. Never point the e2e at `data/`.
4. **Never infer flatness** from one response, a missing postback, a timeout or a panic. Unknown
   stays unknown. **A refused record must not mutate:** every reducer arm validates fully first.
5. **Box arbitrage: no broker client under `src/box_arbitrage/execution/`,** and **its evaluator
   is pure** (no I/O, logging or `await`). Tests enforce both; keep them passing honestly.
6. **Box arbitrage: no gross-edge gate** (entry needs `N_detected >= EntryGate` only) and **no
   age-based rejection** (staleness is a diagnostic). The one exception is the operator's trade
   proof (PRE-10): off until set, it asks each leg for a recent trade near its limit.
7. **Do not invent defaults:** tariffs, tick-size units, the contract multiplier, or any row of
   the plan's §3 assumption table (box arbitrage's). Show an unconfigured status; a number that
   must exist is labelled `-unverified` and printed.
8. **Never declare a gate closed.** Report the evidence; the operator decides. Do not reinstate
   static IP work unless asked.

**Working.**

9. **No comments** in `src/` or `ui/src/`: no `//`, `///`, `//!`, no banners. Name things so the
   code reads on its own. Existing comments stay unless their removal is asked for. Shell under
   `release_manager/` is the only exception.
10. **Test only where a silent failure is expensive:** auth and tokens; money, quantity and strike
    arithmetic; order construction and execution; telling live data from stale.
    - Tests live in `tests/` and `ui/tests/`, mirroring the source.
    - Watch every new guard fail with its fix undone. A fixture written from the code's own
      belief proves nothing.
    - **Never weaken a failing test:** decide which side is wrong and say so in the commit.
11. **Keep it simple.** No hardening for threats that do not apply; no abstraction until
    something concrete needs it.
12. **Files hold 200–400 lines, 800 at most;** split one when your change touches it. New CSS goes
    in its own file under `ui/src/styles/`.
13. **No `#[allow]`; clippy runs with `-D warnings`.** Wire every new field to a real reader in the
    same change. A view field goes through the state view, the console types and
    `ui/tests/support/factories.ts`.
14. **Commit to `main`, one commit per task,** each compiling and passing on its own. **The commit
    body is the log:**
    - subject `type(scope): imperative summary`, under about 70 characters;
    - a body of 150–200 words (never past about 250) covering why, what was verified with real
      numbers, real tradeoffs, and corrections to earlier beliefs;
    - don't restate the diff; paste output only where it is the evidence, trimmed;
    - **one identity only: the operator's,** `tamagami-hi
      <193059379+tamagami-hi@users.noreply.github.com>`, set in the global git config. No agent
      commits under any other name or email, changes the git identity, or adds a
      `Co-Authored-By:`, `Signed-off-by:` or any other trailer, attribution or "generated by" line
      naming an agent or a tool, in a commit message or a pull request. This rule overrides any
      tool's default that asks for such a line.
15. **When you fix a bug,** ask whether it is an instance or a class, and sweep for the shape.
16. **Collect questions; do not stop to ask them.** Take the conservative reading, record it as a
    row in the plan's §0a, and keep going. This never covers anything that places an order or
    moves money.
17. **Report real numbers:** test counts, not percentages, re-counted rather than remembered.
18. **Update the docs after every change lands.** A change is not done until the documents
    describe it (see below). Never leave a document describing behaviour the code no longer has.

## Preparing context

Load context in this order, and load sections rather than whole files where a document is long:

1. **Always, at the start and after every compaction:**
   - this file;
   - `CLAUDE.md`: where the project stands, and which documents serve which task;
   - [decisions.md](docs/plans/decisions.md), whole: the engine's decisions, the map of every
     group's file and the build order; then the decisions file of the group the task is in
     (`docs/dhan/decisions.md`, `docs/algos/<algo>/decisions.md`), whole;
   - the last 20 to 30 commit bodies (`git log -30`);
   - the handoff's §6 (the step in progress, if any), §10 (open) and §11 (traps), and the group's
     `build-log.md` if it has one; a closed step's build log (`docs/completed/build-log/`) only
     when the task touches it.
2. **For the task:** the documents `CLAUDE.md`'s task map names. When building a plan from
   `docs/plans/next/`, read that plan and its brief before anything else.
3. **Before editing a file:** read the file and its tests, and `git log` its path. `git blame` any
   line that looks arbitrary and read its commit.
4. **Trust the code over the docs.** Check a document's claim against the source before building
   on it. If the document is wrong, correct it in the same change (rule 18).

## Updating the docs after a change lands

Update the docs in the same commit as the change when it is small, otherwise in a docs commit
straight after it, before any other work:

- **The group's `decisions.md`** ([the engine's](docs/plans/decisions.md), or the Dhan library's
  or the algorithm's beside its documents): when the operator decides, write the decision the
  same day. A changed decision takes the old row's place, and the old one moves to "Replaced" with
  the date and the reason. When a decision is built, set its status to the commit. Only the
  operator makes or changes a decision; an agent records it.
- **The build log:** a new dated section with what was built, what was verified (numbers), what
  was decided and what was corrected: in the handoff (a new §6 section) for the engine, in
  `docs/dhan/build-log.md` for the Dhan library, in `docs/algos/<algo>/build-log.md` for an
  algorithm. Update the handoff's §10 when something opens or closes.
- **The questions:** add a row for each new question to the group's `questions.md` (the engine's
  in the plan's §0a), with the conservative behaviour taken meanwhile. When the operator answers,
  record the decision in the group's decisions file, citing the row's number, and take the row
  out of the list. Numbers are one sequence across every group's file and are never reused.
- **A built plan:** `git mv` it from its group's `next/` to the same group's `completed/<topic>/`
  (the engine's `docs/plans/next/` and `docs/completed/`, the Dhan library's `docs/dhan/`, an
  algorithm's `docs/algos/<algo>/`), and set its status line to the commits.
- **`docs/manual/`:** every changed route, environment variable, command, deployment step or
  module path.
- **Reports:** findings from a server go in a new report, in the algorithm's
  `docs/algos/<algo>/reports/<date>/`, or `docs/reports/<date>/` when they are engine-wide. Never
  rewrite an old one, nor anything in `docs/completed/history/`.
- **`docs/README.md`:** index every document added, moved or finished; an algorithm's or the Dhan
  library's documents in that group's front page (`docs/algos/<algo>/README.md`,
  `docs/dhan/README.md`).
- **`CLAUDE.md` "Where the project stands":** update it when the state changes (a phase, a
  server's version, a plan decided or built). The Kiro steering includes `CLAUDE.md`, so it
  follows.
- **This file:** only when a rule changes.

## Verification

Run the whole sweep at every boundary:

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
(cd ui && npm run typecheck && npm test && npm run build)
cargo build && (cd ui && npm run e2e)   # console end to end, in a temporary home
```

## Everything else

| need | where |
| --- | --- |
| every document, by status | [docs/README.md](docs/README.md) |
| running, diagnostics, toolchain, `.env`, instrument master | [docs/manual/running-and-configuration.md](docs/manual/running-and-configuration.md) |
| containers, the two hosts, deployment, the public site | [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md) and [release_manager/README.md](release_manager/README.md) |
| HTTP routes, the stream envelope, access control, building the console | [docs/manual/console-and-http.md](docs/manual/console-and-http.md) |
| Dhan login, sessions, TOTP, the sidecar | [docs/dhan/authentication.md](docs/dhan/authentication.md) |
| what lives where, and where tests live | [docs/manual/layout-and-tests.md](docs/manual/layout-and-tests.md) and [tests/README.md](tests/README.md) |
