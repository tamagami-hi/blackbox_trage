# CLAUDE.md

Box-spread arbitrage engine for Indian index options on Dhan (DhanHQ v2). Rust 2024 engine
(axum, tokio, tokio-postgres, serde) that also serves its own React 19 + TypeScript + Zustand
operator console from the same process and port. Private project, single operator, no
untrusted callers.

## Order of authority

When documents disagree, the higher one wins:

1. **`docs/plans/phases-5-to-8-handoff.md`**: the source of truth, updated after the latest work.
2. **`git log` bodies**: the design record. The source has no comments, so reasoning lives
   only in commits. Read the last 20–30 bodies before building. A later body that reverses an
   earlier one is the current decision. `git blame` an arbitrary-looking line and read its commit.
3. **`docs/plans/depth-aware-watcher-executioner-and-live-console.md`**: the master plan,
   derived from the operator's blueprint. §0a is the list of open questions for the operator.
   §12a–§12d cover switch authority and the trade page. §7 is the exact maths contract.
4. **`README.md`**: authority on conventions, commands, HTTP routes and the layout.
5. **`docs/plans/assets/Pasted image.png`**: a skeleton blueprint only. Never build from the drawing.

`docs/` is sorted by status (`docs/README.md` is the index):
- **`docs/plans/`: active.** The two living authorities above, and `plans/next/` for work
  decided or open but not built. Read `plans/next/` before building anything it names.
- **`docs/completed/`: built.** Plans and specs whose work is done, by topic. Still accurate;
  the handoff records anything built differently:
  - `completed/execution/live-order-cycle.md`: the live order cycle, the operator's
    decisions, the flow and the unlock gate. Read it before any live work;
  - `completed/margin/margin-sense-rotation-and-admission.md`: supersedes §9 of the plan.
    Read its §4 before touching `src/box_arbitrage/margin/`;
  - `completed/pipeline/stage-flow-pools-and-latency-universe.md`: the stage flow, the three
    pools and their edge cases, the latency universe, the Trade Telemetry layout;
  - `completed/superseded/phases-2-to-8-handoff.md`: console specification in §4 and earlier
    decisions in §2.
- **`docs/reference/`: facts from outside the engine.** `reference/dhan/` holds the order
  API (its §8 lists what only a live one-lot trial can settle) and the feed and retained
  option state.
- **`docs/reports/<date>/`: dated findings** from the servers, one folder per day, never
  rewritten.

When a plan in `plans/next/` is built, move it to `completed/<topic>/` with `git mv` and update
`docs/README.md`.

**Reference only:** `docs/reference/arbitrage-engine/`, an earlier TypeScript system. Its formulas and
charge heads are the verification reference; its storage, endpoints and gates are not
migration targets. Skip `ARBITRAGE_ALGO.md` unless asked.

`docs/README.md` indexes what is kept. The stale architecture, progress and session documents
were removed on 2026-09-24; §1 of the handoff says where what was still true now lives and
how to read them from git history. Do not recreate them.

## Where the project stands

- Phases 1–5 are built. Phase 5's gate was accepted by the operator.
- Phase 6, the Dhan adapter, is built as Phases 3–5 of `live-order-cycle.md` and was
  **unlocked on the operator's instruction on 2026-09-25**:
  - the order desk, the paper/live venue seam, broker updates, thresholds, the failed-leg
    retry, the exact margin stage and the `/fundlimit` rebase exist;
  - `live_execution_built` is `true`. The Live Trading switch alone decides each new entry:
    on places real orders, off trades paper. Every box stays on the venue it opened on. The
    switch starts off and only the operator turns it on. Handoff §6h has the rest.
- Phase 7 (console), 7b (Trade Telemetry page and live engine flowchart) and 8 (collector,
  carry across days) are built. **Their gates are the operator's to close.**
- The operator's requests of 2026-09-24 (switches, Telegram, rate limits, dispatch order,
  tracking, duplication) are mapped in §6d of the handoff. That section also lists the
  vendor pages the build container could not read, and the live checks only the
  operator's local agent can run. Read the pages before the checks.
- What remains is in §10 of the handoff and §0a of the plan. Most of it needs:
  - the first live session: `--order-stream` and `--order-reads` first, then a contract
    note and the first real rejections;
  - or an operator decision.

## Hard rules: violating any fails the work regardless of tests

- **Nothing but the operator turns live trading on.** Live placement is built; the Live
  Trading switch starts off, and no code, script, profile or agent may switch it on or make
  it default on.
- **No broker client under `src/box_arbitrage/execution/`.** A test greps for one.
- **Never deploy.** Images are built locally; the operator runs `release_manager/`.
- **Commit to `main`, no branches.**
- **Never declare a gate closed.** Report the evidence; the operator decides.
- **No gross-edge gate.** Entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and dispersion are diagnostics only.
- **The evaluator is pure.** No HTTP, broker, database, filesystem, Telegram, synchronous
  logging or `await` in it. A test enforces this; keep it passing honestly.
- **Never infer flatness** from one response, a missing postback, a timeout or a panic.
  Unknown stays unknown.
- **A refused record must not mutate.** Every reducer arm validates fully before it writes.
- **Do not weaken a failing test.** Decide which side is wrong and say so in the commit.
- **Do not invent defaults.** This covers:
  - tariffs;
  - tick-size units;
  - the contract multiplier;
  - any row of the plan's §3 assumption table.

  Show an unconfigured status instead. When a number must exist for the code to run, label
  it `-unverified` and print it.
- **Do not reinstate static IP work** unless asked.
- **`cargo run -- --order-reads` and `--order-stream` are the operator's to run.** They
  need a cached session and place nothing.
- **Never point the e2e at the operator's `data/`.**
- **Collect questions; do not ask them mid-build.** Take the conservative reading, record the
  assumption, add a row to §0a of the plan, and keep going. This never extends to anything
  that places an order or moves money.

## Conventions

- **No comments** in `src/` or `ui/src/`: no `//`, no `///` or `//!`, no banners. Name things
  so the code reads on its own. The only exception is the shell scripts under `release_manager/`.
- **Tests only where it matters:**
  - auth and tokens;
  - money, quantity and strike arithmetic;
  - order construction and execution paths;
  - telling live data from stale.

  Not a test per function. When you add a guard, reinstate the bug it catches and watch it
  fail before calling it covered. A fixture written from the same belief as the code proves
  nothing.
- **Test location:**
  - Rust tests live in `tests/`, mirroring `src/`, attached at the foot of the source file
    with `#[cfg(test)] #[path = "../tests/…"] mod tests;`. The `../` depth follows the
    file's own nesting.
  - Console tests live in `ui/tests/`, mirroring `ui/src/`.
  - Shared fixtures live in `tests/support/`, `tests/box_arbitrage/execution/support.rs`,
    `tests/box_arbitrage/watcher/support.rs` and `ui/tests/support/`.
- **File size:** 200–400 lines normally, 800 maximum. Split when your change touches the
  file, not later. New CSS goes in its own file under `ui/src/styles/`: `console.css` is
  already past the maximum, and `styles.css` holds `@import`s only.
- **No `#[allow]` anywhere; clippy `-D warnings` is enforced.** Wire every new field to a
  real reader in the same change, or don't add it. Test-only helpers take `#[cfg(test)]`.
  A new `Frame` or view field must be threaded through all of these, or typecheck fails:
  - `Coverage`;
  - the state view;
  - `ui/src/types/*.ts`;
  - `ui/tests/support/factories.ts`.
- **The commit message is the log:**
  - Subject: `type(scope): imperative summary`, under ~70 characters.
  - Body: 150–200 words, never past ~250.
  - Cover why, what was verified (real numbers), real tradeoffs and corrections to earlier
    beliefs. Don't restate the diff.
- **After each phase:** update the `.md` files in `docs/plans/`, mainly the handoff and the plan.
- **When you fix a bug, ask whether it is an instance or a class,** and sweep for the shape.

## Commands

Verification sweep at every boundary:

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
cd ui && npm run typecheck && npm test && npm run build
```

Credential-free diagnostics. They exercise paths no test reaches in the same order:

```sh
cargo run -- --box-math            # charge card, entry/exit fixtures, one walked box
cargo run -- --paper-box           # best single read of the execution half
cargo run --release -- --box-scan  # scan benchmark; target 5 ms on a two-core host
```

Console end-to-end check. It boots its own engine in a temp `BLACKBOX_HOME` on a random port:

```sh
cargo build && (cd ui && npm run build && npm run e2e)
```

Playwright is a local extraneous install, not a declared dependency. `npm ci` removes it;
reinstall it if it vanishes.

Other commands:
- `cargo run` starts the engine normally.
- `--catalog` builds the subscription list without logging in.
- `--dhan-login` forces a fresh login; `--totp` prints the current 2FA code.
- `npm run dev` in `ui/` serves on port 5179 and proxies to the engine.

No coverage tool is configured. Report actual test counts, never a percentage, and re-count
file sizes and test counts rather than quoting them from memory.

## Architecture in one pass

- **Layout for more than one algorithm (2026-09-26, handoff §6o):** `src/dhan/` holds every
  Dhan call (API, orders, login, instrument download and parse), `src/telegram/` all Telegram,
  `src/collector/` the shared trade telemetry and notice outbox, `src/box_arbitrage/`
  everything specific to box spreads (strategy, watcher, execution, margin, and `universe/`,
  which picks the securities), and `src/common/` what any algorithm needs (money, fees,
  depth). The console mirrors it under `ui/src/box_arbitrage/`,
  `ui/src/dhan/` and `ui/src/telegram/`. Older documents use the pre-move paths; §6o maps them.

- **Feed → Selector → Margin Sense → Watcher → Executioner.**
  - `dhan/dhan_ws.rs` feeds `market_data/`, which publishes a snapshot. The universe also
    retains every leg of a box still holding exposure, outside the entry ladders.
  - The selector runs on its own timer (`selector.refresh_ms`) and publishes strike windows;
    a window is used only against the feed generation it was built from.
  - Margin Sense filters each window by width, in strike steps, before anything is priced.
  - `box_arbitrage/watcher/` evaluates both arms every pass, touch-only and depth-aware, on what passed.
    The switch picks which may authorise. Thresholds are the larger of flat and per unit
    times quantity (§6f of the handoff).
  - Proposals cross a 32-slot bounded channel to `box_arbitrage/execution/`.
- **Execution journal:**
  - `data/execution/execution-<day>.jsonl` holds `<crc32> <json>` lines, fsynced before the
    leg they authorise.
  - `Book::replay` is the validated reducer.
  - `Reservations` and `Exposure` are derived from the book, so they survive reconnects and
    restarts. Recovery replays the journal before authentication.
- **Carry (`box_arbitrage/execution/carry.rs`):** at day open, every record of a box still holding exposure
  in the latest earlier journal is copied into the new day's journal, deduplicated by
  `(at_ms, event)`.
- **Collector (`collector/`, shared):** the journal is the source of truth. It works in two halves:
  - It re-projects whole days idempotently into PostgreSQL, migration `0002_execution`, with
    BIGINT units.
  - It sends Telegram outcome notices through an outbox. Delivery is at-least-once.
  - Durable `projected-<day>` and `notified-<day>` cursors advance only on success.
  - A sweep retries the 30 most recent days that are still behind.
- **Run state:** `RunState` is derived from the switches, the clock and what is open.
  - Only engine auto start acts on the clock: with it on, entries close at 15:20 and the
    engine switches off at 15:30. With it off, only the operator moves the engine switch.
    No switch is ever refused by the clock (§6e of the handoff).
  - A drain exits at market. When the session ends and the profile carries overnight, only
    boxes expiring today are drained; a kill or a manual stop drains everything, and no box
    is ever carried past its expiry.
  - All or none: a stranded residual is unwound without asking. A leg with no broker update
    is governed by two shares of its expected net (poll, then rewind), never by a timer.
  - Read §5d of the handoff before touching any of this.
- **Margin:**
  - Every Dhan REST call goes through one pacer, `dhan/pacing.rs`, with four windows.
  - Margin Sense is a rotating one-lot table keyed per exact box inside the selector's band,
    priced at the touch. It is published on a `watch` channel and padded by the profile's
    required `margin.pad_percent`. An unmeasured box still blocks.
  - Margin is never linear: no box's margin stands in for another's.
  - An exact stage (`box_arbitrage/margin/exact.rs`) between the command line and the executioner prices
    each entry with `includePosition` and `includeOrder` true.
  - `/fundlimit` rebases the live authoritative figure after every terminal box.
  - Read §6, §6e, §6f and §6g of the handoff before touching `src/box_arbitrage/margin/`.
- **Console:** three pages, selected in `App.tsx` without a router:
  - Engine Master Control;
  - Trade Controls, with the runtime flowchart in `ui/src/box_arbitrage/flowchart/`;
  - Trade Telemetry.

  The SSE envelope carries `sequence`, `feed_age_ms` and `feed_silence_limit_ms`, so the
  client can judge staleness. Money crosses the wire as decimal strings.
- **With no profile applied, the engine evaluates nothing, deliberately.** Configure with
  `POST /api/profiles/{name}`, then `POST /api/profiles/{name}/apply` with
  `expected_active_revision`.

## Settled facts that look wrong: do not "fix"

- **`TICK_SIZE` in Dhan's detailed master is in paise, while `STRIKE_PRICE` is in rupees.**
  The parser is right.
- **STT on an option sale is 0.15%** from 2026-04-01. Tariffs live in the profile. The card
  version is a fingerprint of the values.
- **`Event` is externally tagged** because serde's internally tagged enums and `flatten`
  cannot carry `i128`.
- **Buy-first means dispatch order, not confirmed fills.** Since 2026-09-24, on the
  operator's instruction, a box's legs go one at a time. Both buys are sent before either
  sell, with an operator-set gap of 0 to 20 ms between them. Nothing waits for a fill.
- **Margin releases only on an Executioner-confirmed close.** §5a of the handoff covers the
  one zero-residual exception.

Read §11 of the handoff ("Traps that cost me time") before a session of real work. It covers
clippy caps, `#[path]` depth after splits, `git add` missing deletions, zustand selectors
that allocate, and the controlled-input trap in `TypedInput`.
