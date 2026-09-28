# Project context — read this before touching anything

This file is always in context. It exists because context gets compacted and the reasoning
behind this codebase does not live in the source. It mirrors `CLAUDE.md`; where they differ,
`CLAUDE.md` wins and this file should be corrected. Last brought in step on 2026-09-28.

Box-spread arbitrage engine for Indian index and stock options on Dhan (DhanHQ v2). A Rust 2024
engine (axum, tokio, tokio-postgres, serde) serves its own React 19 + TypeScript + Zustand
operator console from the same process and port. Private project, single operator.

## First priority, every session and after every compaction

1. **Read `CLAUDE.md` in full.** It holds the order of authority, the hard rules, the
   conventions and the verification sweep.
2. **Read the last 20 to 30 commit bodies:** `git log -30`. Commits are pushed as they land;
   the bodies are the design record because the source has no comments. A later body that
   reverses an earlier one is the current decision. `git blame` an arbitrary-looking line and
   read its commit.
3. **Read `docs/plans/phases-5-to-8-handoff.md`,** the source of truth: what is built, the
   decisions that override the plan, what is open (§10) and the traps (§11). Its §6 sections
   are dated and newest last; §6o maps the module paths moved on 2026-09-26.
4. **Then, as the work needs them:**
   - `docs/plans/depth-aware-watcher-executioner-and-live-console.md`: the master plan. §0a is
     the operator's open questions, answered rows struck through; §7 is the maths contract;
     §12a–§12d are switch authority and the trade page.
   - `docs/plans/next/`: work decided or open but not built: the live telemetry and manual exit
     plan with its build brief, and the partial-entry fail-safe plan.
   - `docs/completed/`: built plans and specs, by topic. `execution/live-order-cycle.md` (read
     before any live work), `margin/margin-sense-rotation-and-admission.md` (authoritative over
     the plan's §9; read its §4 before touching `src/box_arbitrage/margin/`),
     `pipeline/stage-flow-pools-and-latency-universe.md`, `telegram/`, the partial-entry and
     order-price records in `execution/`, and `superseded/phases-2-to-8-handoff.md` (§2
     decisions, §4 console specification).
   - `docs/reference/dhan/`: the order API and the feed. `docs/reports/<date>/`: dated findings,
     one folder per day.
   - `docs/README.md` indexes all of it, by status. A plan in `plans/next/` moves to
     `completed/<topic>/` with `git mv` once it is built.

**Order of authority when documents disagree:** the handoff, then the `git log` bodies, then the
plan, then `README.md` (conventions, commands, HTTP routes, layout). `docs/plans/assets/Pasted
image.png` is a skeleton blueprint only; never build from it.

**Reference only:** `docs/reference/arbitrage-engine/`, an earlier TypeScript system. Its formulas and
charge heads are the verification reference; its storage, endpoints and gates are not migration
targets. Skip `ARBITRAGE_ALGO.md` unless the operator asks. The architecture, progress and session
documents removed on 2026-09-24 must not be recreated.

## Where things stand (2026-09-28)

- Phases 1–8 are built. Their gates are the operator's to close; never declare one closed.
- **Live execution is unlocked** (2026-09-25). The Live Trading switch alone decides each new
  entry: on places real orders, off trades paper. It starts off, and only the operator turns it
  on. Every box stays on the venue it opened on.
- **Dhan's REST quote prices every order.** The pre-trade stage (`box_arbitrage/margin/exact.rs`,
  `confirm.rs`) re-prices every entry, retry, unwind and exit on `/v2/marketfeed/quote`, in paper
  and live alike. The websocket only finds boxes.
- **Paper and live are tallied apart everywhere;** no figure adds them together.
- **Servers:** `algo_engine` (SSH alias) serves console.algogon.xyz and is the active one.
  `algo_engine_2` is not configured. Check what a server runs with `docker ps` or its
  `engine-version.json`; do not assume.
- **Decided, not built:** the live Trade Telemetry page and manual exit
  (`docs/plans/next/implementation-prompt-live-telemetry-and-manual-exit.md`).
- **Undecided:** the partial-entry fail-safe (plan §0a row 37).

## Hard rules (from `CLAUDE.md`; violating any fails the work)

- **Nothing but the operator turns live trading on.** No code, script, profile or agent may
  switch it on or make it default on.
- **No broker client under `src/box_arbitrage/execution/`.** A test greps for one; Dhan calls live
  in `src/dhan/` and reach the executioner through the venue seam or the pre-trade stage.
- **Never deploy.** Images are built locally; the operator runs `release_manager/`. Export a
  bundle only when asked.
- **Commit to `main`, no branches.** Leave the operator's untracked `docs/prompts/` alone.
- **Never declare a gate closed.** Report the evidence; the operator decides.
- **No gross-edge gate:** entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection:** staleness and dispersion are diagnostics only.
- **The evaluator is pure:** no HTTP, broker, database, filesystem, Telegram, synchronous logging
  or `await`. A test enforces it.
- **Never infer flatness** from one response, a missing postback, a timeout or a panic.
- **A refused record must not mutate:** every reducer arm validates fully before it writes.
- **Do not weaken a failing test.** Decide which side is wrong and say so in the commit.
- **Do not invent defaults** (tariffs, tick-size units, the contract multiplier, any row of the
  plan's §3 assumption table). Show an unconfigured status; a number that must exist is labelled
  `-unverified` and printed.
- **Do not reinstate static IP work** unless asked.
- **`--order-reads` and `--order-stream` are the operator's to run.**
- **Never point the e2e at the operator's `data/`.**
- **`.env` is operator-owned:** never print its values, and never change its credentials.
- **Collect questions; do not ask them mid-build.** Take the conservative reading, record it as a
  row in the plan's §0a, and keep going. This never extends to anything that places an order or
  moves money.

## Conventions

- **No comments** in `src/` or `ui/src/`: no `//`, `///`, `//!`, no banners. Shell under
  `release_manager/` is the only exception.
- **Tests only where a silent failure is expensive:** auth and tokens; money, quantity and
  strike arithmetic; order construction and execution paths; telling live data from stale. When
  you add a guard, put the bug back and watch its test fail before calling it covered.
- **Test location:** Rust tests in `tests/` mirroring `src/`, attached at the foot of the source
  file with `#[cfg(test)] #[path = "…/tests/…"] mod tests;`. The `../` depth follows the file's own
  nesting. Console tests go in `ui/tests/`. Shared fixtures are in `tests/support/`,
  `tests/box_arbitrage/execution/support.rs`, `tests/box_arbitrage/watcher/support.rs` and
  `ui/tests/support/`.
- **File size:** 200–400 lines normally, 800 maximum; split when your change touches the file.
  New CSS goes in its own file under `ui/src/styles/`, `@import`ed from `styles.css`.
- **No `#[allow]`; clippy `-D warnings`.** Wire every new field to a real reader in the same
  change. A new view field goes through the state view, `ui/src/…/types/*.ts` and
  `ui/tests/support/factories.ts` (and `Coverage` for a new frame field).
- **The commit message is the log.** Subject `type(scope): imperative summary` under ~70
  characters. Body 150–200 words, never past ~250, covering:
  - why;
  - what was verified, with real numbers;
  - real tradeoffs;
  - corrections to earlier beliefs.
  Don't restate the diff. Split work so each commit compiles and passes on its own.
- **After each phase,** update the `.md` files in `docs/plans/`, mainly the handoff and the plan.
- **When you fix a bug,** ask whether it is an instance or a class, and sweep for the shape.

## Layout (since 2026-09-26; handoff §6o maps the old paths)

```
src/
  dhan/            every Dhan call: oauth and login, feed socket and packets, instruments,
                   orders, order stream, funds, margin calculator, quotes, the REST pacer
  box_arbitrage/   everything specific to box spreads
    strategy/      box maths, oracle, selector, thresholds
    watcher/       evaluation (both arms), scheduling, exit monitoring, dispatch
    execution/     journal, book, executioner, driver, paper venue, retry classes, tallies
    margin/        Margin Sense, admission, budget, exact stage, Dhan quote confirmation
    universe/      security selection: band, catalog, master list
  common/          money, fees, depth: what any algorithm needs
  collector/       shared trade telemetry, Postgres projection, the notice outbox
  telegram/        outbound notices and inbound control
  control/         switches, profiles, revisions, validation, authority
  market/          clock, calendar, session windows
  market_data/     retained contract state, routing, coverage, published snapshot
  metrics/         latency rings, rate-limit consumption
  server/          HTTP and SSE, engine supervision, state views and telemetry
  storage/         activity journal, drain, Postgres, retention
ui/src/            App, api/, components/, panels/ (shared), pages/ (Master Control),
                   box_arbitrage/ (controls, telemetry, flowchart, pages, types, stores),
                   dhan/, telegram/, stores/, styles/
tests/             mirrors src/; tests/sidecar/ holds the login sidecar's node tests
```

## Commands

Verification sweep at every boundary:

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
cd ui && npm run typecheck && npm test && npm run build
```

Console end-to-end check. It boots its own engine in a temporary `BLACKBOX_HOME`; pass a folder
to save screenshots:

```sh
cargo build && (cd ui && npm run build && npm run e2e)
```

Credential-free diagnostics:

```sh
cargo run -- --box-math            # charge card, entry and exit fixtures, one walked box
cargo run -- --paper-box           # best single read of the execution half
cargo run --release -- --box-scan  # scan benchmark; target 5 ms on a two-core host
```

## Settled facts that look wrong: do not "fix"

- `TICK_SIZE` in Dhan's detailed master is in paise; `STRIKE_PRICE` is in rupees.
- STT on an option sale is 0.15% from 2026-04-01. Tariffs live in the profile.
- `Event` is externally tagged: serde's internally tagged enums and `flatten` cannot carry `i128`.
- Buy-first means dispatch order, not confirmed fills. Both buys go before either sell, with an
  operator-set gap of 0 to 20 ms; since 2026-09-25 no leg waits for a reply.
- Margin releases only on an executioner-confirmed close (handoff §5a covers the one exception).
- The profile requires `retry_percent > confirmation_poll_percent > rewind_percent`.

## Deployment

Never deploy. `release_manager/export.sh --engine --centrum` builds a bundle for `algo_engine`
when the operator asks. The operator runs `release_manager/deploy.sh`. The VPS never compiles
and never holds source.
