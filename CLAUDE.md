# CLAUDE.md

Box-spread arbitrage engine for Indian index and stock options on Dhan (DhanHQ v2). A Rust 2024
engine (axum, tokio, tokio-postgres, serde) that also serves its own React 19 + TypeScript +
Zustand operator console from the same process and port. Private project, single operator.

**`README.md` governs the rules, how context is prepared and how the docs are kept. Read it
first.** This file adds what an agent needs on top:
- where the project stands;
- which documents to load for which task;
- the architecture in one pass;
- the facts that look wrong.

Where this file and `README.md` disagree on a rule, `README.md` wins; correct this file. The
Kiro steering (`.kiro/steering/project-context.md`) includes both files rather than copying them.

## Order of authority

- **Rules and process:** `README.md`.
- **The engine,** highest first:
  1. `docs/plans/phases-5-to-8-handoff.md`, the source of truth. Its §6 sections are dated,
     newest last. §10 is what is open; §11 is the traps; §6o maps the module paths moved on
     2026-09-26.
  2. **The `git log` bodies,** the design record, since the source has no comments. A later body
     that reverses an earlier one is the current decision.
  3. `docs/plans/depth-aware-watcher-executioner-and-live-console.md`, the master plan:
     - §0a is the operator's question list, with answered rows struck through;
     - §7 is the exact maths contract;
     - §12a–§12d are switch authority and the trade page.
  4. `docs/completed/`: built specs, by topic.
  5. `docs/manual/`: the operating reference.

  `docs/plans/assets/Pasted image.png` is a skeleton only; never build from it.

## Task map: what to load for which work

Always load first what `README.md` "Preparing context" lists: `README.md`, this file,
`git log -30`, and the handoff's newest §6 sections, §10 and §11. Then add the row for the task:

| task | read |
| --- | --- |
| building a plan from `docs/plans/next/` | that plan and its brief first, then the rows it touches below |
| orders, the executioner, retries, rewinds, unwinds | `docs/completed/execution/` (live-order-cycle, partial-entry-and-rewind-as-built, order-prices-limit-average-and-dhan-quote); `docs/reference/dhan/dhan-order-execution-api.md`; handoff §5c–§5e, §6h–§6j, §6p |
| margin, budgets, admission | `docs/completed/margin/margin-sense-rotation-and-admission.md`, its §4 itself; handoff §6, §6e–§6g, §6u; open: `docs/plans/next/margin-checks-and-selector-interval-plan.md` |
| REST pacing, rate limits, a 429 | `docs/completed/pacing/`; `docs/reports/2026-09-28/quote-429s-and-margin-refusal-loop.md`; handoff §6u, §6x |
| the watcher, the maths, thresholds, exits | plan §7; `docs/completed/pipeline/stage-flow-pools-and-latency-universe.md`; handoff §6f |
| the feed and market data | `docs/reference/dhan/websocket-market-data-and-option-state.md` |
| the console, routes, the stream | `docs/manual/console-and-http.md`; §4 of `docs/completed/superseded/phases-2-to-8-handoff.md`; the stage-flow document's telemetry layout; handoff §6a, §6q, §6s |
| live telemetry, marks, the manual exit | `docs/completed/telemetry/`; handoff §6s |
| switches and run state | plan §12a–§12d; handoff §5d, §6e |
| Telegram | `docs/completed/telegram/`; handoff §6k |
| login, sessions, the sidecar | `docs/manual/authentication.md`; handoff §6l, §6m |
| the servers and releases | `docs/manual/containers-and-deployment.md`, `release_manager/README.md` (an agent never deploys) |
| where code and tests live | `docs/manual/layout-and-tests.md`, `tests/README.md`; handoff §6o |
| a server's findings | `docs/reports/<date>/` |
| the earlier TypeScript system's formulas | `docs/reference/arbitrage-engine/` (skip `ARBITRAGE_ALGO.md` unless asked) |

## Where the project stands (2026-09-28)

- **Phases 1–8 are built.** Phase 5's gate was accepted; the other gates are the operator's to
  close.
- **Live execution is unlocked** (2026-09-25, on the operator's instruction):
  - the Live Trading switch alone decides each new entry: on places real orders, off trades
    paper. It starts off and only the operator turns it on;
  - every box stays on the venue it opened on;
  - handoff §6h and `docs/completed/execution/live-order-cycle.md` have the rest.
- **Dhan's REST quote prices every order** (since `0.1.1-dev.320`, 2026-09-25). The pre-trade
  stage (`box_arbitrage/margin/exact.rs`, `confirm.rs`) re-prices every entry, retry, unwind and
  exit on `/v2/marketfeed/quote`, in paper and live alike; the websocket only finds boxes.
  - Refused boxes, and entries the exchange left unfilled, are held back until the disputed
    legs' books move.
  - Unwinds price a tick deeper per attempt.
  - Paper and live are tallied apart everywhere (handoff §6j).
- **2026-09-26:**
  - inbound Telegram control, and master and spectator website modes with switch locks (§6k);
  - spaced login retries and a clean sidecar (§6l, §6m);
  - the profile form locked in spectator mode and newest rows first on Trade Telemetry
    (`0a64ce2`);
  - the modules sorted into `dhan/`, `box_arbitrage/`, `common/` and shared (§6o).
- **2026-09-28:**
  - The partial entry as built, and order prices (§6p, §6q).
  - **The live Trade Telemetry page and a manual exit per open trade are built** (§6s, plan §0a
    rows 38–39, spec in `docs/completed/telemetry/`):
    - the opportunity table holds the **current watcher pass only**, published every pass, with a
      status per row and a reason when nothing qualifies;
    - every open box is **marked to the feed's touch each pass**, unpriced with its reason rather
      than zero when a leg's book is not live;
    - **running P&L per mode** — realised, unrealised and their sum — on Trade Telemetry and in
      Master Control, in exact paise;
    - `POST /api/execution/{intent}/exit` closes **one open box** as a forced `MANUAL` exit that
      skips the minimum hold and never goes to market; the operator confirms it twice on the page;
    - the execution book keeps the **newest** eight boxes, not the oldest.
  - **The partial-entry loss fail-safe is open:** seven decisions, plan §0a row 37.
  - **Dhan's quote answered 429 five times** (report `docs/reports/2026-09-28/`). The REST pacing
    and refusal fixes are **built** (§6u, plan §0a row 40 struck, brief in
    `docs/completed/pacing/`), in five commits:
    - a background permit now passes the **category's per-second total**, not just its own share,
      so Non-trading can no longer reach 28 against a documented 20; a share of zero means none,
      and the spot poll is `Critical`;
    - the Quote window carries a **200 ms guard** — at most one call in any 1.2 s — and the limits
      view says `per 1.2 s` rather than claiming a second;
    - an HTTP 429, typed on the status and never on Dhan's words, **pauses that category for 5 s**
      (our own duration, marked `-unverified`); the stage waits at most 2 s for a quote permit and
      otherwise takes the existing unquoted path, and the refused box is held until the pause ends
      via `Refutation.until_ms`;
    - a box refused on **exact margin** is held until headroom covers it: admission takes the
      larger of the table estimate and a held exact figure, blocking it before it is priced;
    - the stage **quotes every waiting command in one call**, up to 250 boxes or 1,000 contracts,
      and measures the confirmed entries' margins together.
    - Still open: rows 41–44 and 46–48.
  - **Five fixes from reviewing that build are also built** (handoff §6x, brief in
    `docs/completed/pacing/`, in `d1aec1b`, `7886cf8`, `6d44bc9`, `f10ca27`, `97d0d42`):
    - the stage's margin permit is bounded at 2 s, like its quote permit, so a 429 anywhere in the
      Non-trading category no longer makes a batch's broker updates wait out the 5 s pause. The
      worst an update batched with an entry can wait is 9 s (row 44 is still open);
    - **an entry whose exact margin cannot be measured is refused and held, never sent on Margin
      Sense's estimate** (row 49), in paper and live alike: until the pause ends after a 429 or no
      permit, and for 60 s after any other failure. `QuoteRefusal` carries
      `Because { Price, Unquoted, MarginUnmeasured }` and `entries_margin_unmeasured` is counted
      apart;
    - row 45's flake was the tests: one freed its port and a parallel mock could be handed it. The
      port is held open now, and `dhan::orders` ran 200 times clean;
    - a command that does not fit a batch is carried into the next instead of being confirmed
      against a quote that never asked for its contracts;
    - `quotes::parse` keeps **why** a book was unusable, so a crossed book no longer reads as one
      Dhan left out.
  - **Margin checks and the selector's minimum interval are planned, not decided**
    (`docs/plans/next/margin-checks-and-selector-interval-plan.md`, handoff §6v):
    - the per-entry exact check stays unless the operator decides otherwise (row 47, recommended);
    - measuring it alongside the quote (row 48) and closing the estimate's gap (row 42) are
      proposed;
    - the selector's minimum from Margin Sense's cover time (row 43) is designed at 18 calls a
      second, and conflicts with the 60 s maximum;
    - the active profile's margin pad is 100, which is no allowance.
  - `docs/` is sorted by status; `README.md` became the short rulebook, and its operating
    detail moved to `docs/manual/`.
- **Servers:**
  - `algo_engine` (console.algogon.xyz) is the active one. On 2026-09-28 it ran
    `0.1.1-dev.329` (`16a9c5a`); `main` is ahead by the module reshuffle, the newest-rows-first
    console fixes, the live telemetry and manual exit of §6s, and the REST pacing and refusal
    fixes of §6u and §6x. None of it is deployed.
  - `algo_engine_2` is not configured.
  - Check a server's version with `docker ps` or its `engine-version.json`; do not assume it.
- **Open questions:**
  - whether Dhan's data matches the exchange at the moment a box is detected (row 35);
  - a small live test, which is the operator's decision;
  - the rest of handoff §10 and plan §0a.

## Rules at a glance (`README.md` governs, by number)

1. Only the operator turns live trading on.
2. Never deploy.
3. `.env`, `--order-reads`, `--order-stream` and `data/` belong to the operator.
4. Never infer flatness; a refused record never mutates.
5. No broker client under `execution/`; the evaluator is pure.
6. No gross-edge gate; no age-based rejection.
7. No invented defaults.
8. Never declare a gate closed.
9. No comments in source.
10. Test only where it matters; watch each guard fail; never weaken a failing test.
11. Keep it simple.
12. Files of 200–400 lines, 800 at most.
13. No `#[allow]`; wire every field.
14. Commit to `main`; the body is the log.
15. Fix classes, not only instances.
16. Collect questions into §0a.
17. Report real numbers.
18. **Update the docs after every change lands.**

## Architecture in one pass

- **Layout:** `src/dhan/` holds every Dhan call; `src/box_arbitrage/` everything specific to box
  spreads (strategy, watcher, execution, margin, universe); `src/common/` money, fees and depth;
  `collector/`, `control/`, `market/`, `market_data/`, `metrics/`, `server/`, `storage/` and
  `telegram/` are shared. The console mirrors it under `ui/src/box_arbitrage/`, `ui/src/dhan/`
  and `ui/src/telegram/`. `docs/manual/layout-and-tests.md` has the tree.
- **Feed → Selector → Margin Sense → Watcher → pre-trade stage → Executioner.**
  - `dhan/dhan_ws.rs` feeds `market_data/`, which publishes a snapshot. The universe also retains
    every leg of a box still holding exposure, outside the entry ladders.
  - The selector runs on its own timer (`selector.refresh_ms`) and publishes strike windows; a
    window is used only against the feed generation it was built from.
  - Margin Sense filters each window by width, in strike steps, before anything is priced.
  - The watcher evaluates both arms every pass, touch-only and depth-aware; the switch picks which
    may authorise. Thresholds are the larger of flat and per unit times quantity (handoff §6f).
  - Commands cross a 32-slot bounded channel. The pre-trade stage takes every command already
    waiting, confirms each on one Dhan quote covering the union of their contracts, measures the
    confirmed entries' exact margins together, and passes everything to the executioner in ticket
    order. A command that does not fit Dhan's per-call ceiling is carried into the next batch. It
    waits at most 2 s for the quote permit and 2 s for the margin permit, so a broker update never
    sits behind a paused category for the whole pause.
  - **An entry whose exact margin cannot be measured is refused and held, never sent on the
    estimate** — a 429, a paused category, no permit, a timeout, an error or no session — in paper
    and live alike.
- **Execution journal:**
  - `data/execution/execution-<day>.jsonl` holds `<crc32> <json>` lines, fsynced before the leg
    they authorise.
  - `Book::replay` is the validated reducer; `Reservations` and `Exposure` derive from the book,
    so they survive reconnects and restarts. Recovery replays the journal before authentication.
  - At day open, every record of a box still holding exposure is carried into the new day's
    journal, deduplicated by `(at_ms, event)`.
- **Collector** (shared): re-projects whole days idempotently into PostgreSQL (migration
  `0002_execution`, BIGINT units), and sends Telegram outcome notices through an outbox,
  at least once. Durable `projected-<day>` and `notified-<day>` cursors advance only on success.
- **Run state** derives from the switches, the clock and what is open.
  - Only engine auto start acts on the clock: entries close at 15:20 and the engine switches off
    at 15:30.
  - A drain exits every box; overnight carry drains only boxes expiring today; nothing is carried
    past its expiry.
  - All or none: a stranded residual is unwound without asking.
  - A leg with no broker update is governed by two shares of its expected net (poll, then
    rewind), never by a timer. Read handoff §5d before touching any of this.
- **Margin:**
  - every Dhan REST call goes through one pacer (`dhan/pacing.rs`, its windows and per-category
    meters in `dhan/meters.rs`, four categories). A background ticket passes both its own share and
    the category's per-second total; the Quote window adds a 200 ms guard, so one call in any
    1.2 s; an HTTP 429 (typed in `dhan/rate_limit.rs`) pauses that category for 5 s, orders
    excepted;
  - Margin Sense is a rotating one-lot table per exact box inside the band, padded by
    `margin.pad_percent`. An unmeasured box blocks; no box's margin stands in for another's;
  - a box refused because its **exact** pre-trade margin exceeded the headroom it was admitted
    against is held back: admission takes the larger of the padded estimate and that figure, for
    the same box at the same quantity, until `margin.refresh_seconds` expires it. A box whose exact
    figure could not be measured at all is held too, for the pause or 60 s (`FAILED_RETRY_MS` in
    `margin/mod.rs`, shared with Margin Sense's own wait);
  - `/fundlimit` rebases the live authoritative figure after every terminal box.
- **Console:** three pages (Engine Master Control, Trade Controls with the runtime flowchart,
  Trade Telemetry). The stream's envelope carries `sequence`, `feed_age_ms` and
  `feed_silence_limit_ms`, so the client can judge staleness. Money crosses the wire as decimal
  strings. Since 2026-09-28 the snapshot also moves with the market rather than with a journal
  event: `opportunities` is the current pass only, `watcher.marks` carries a mark per open box and
  the unrealised sum per mode, and `execution.exit_requested` names the boxes the operator has
  asked to close.
- **With no profile applied, the engine evaluates nothing, deliberately.** Save with
  `POST /api/profiles/{name}`, then `POST /api/profiles/{name}/apply` with
  `expected_active_revision`.

## Settled facts that look wrong: do not "fix"

- `TICK_SIZE` in Dhan's detailed master is in paise, while `STRIKE_PRICE` is in rupees.
- STT on an option sale is 0.15% from 2026-04-01. Tariffs live in the profile; the card version
  is a fingerprint of the values.
- `Event` is externally tagged, because serde's internally tagged enums and `flatten` cannot
  carry `i128`.
- Buy-first means dispatch order, not confirmed fills. Both buys go before either sell with an
  operator-set gap of 0 to 20 ms, and since 2026-09-25 no leg waits for a reply.
- Margin releases only on an executioner-confirmed close (handoff §5a has the one exception).
- The profile requires `retry_percent > confirmation_poll_percent > rewind_percent`.
- Order limits come from Dhan's REST quote, not the websocket. LIMIT is the padded walk's
  deepest level; AVERAGE is the fill.

## Diagnostics

Credential-free diagnostics exercise paths no test reaches in the same order:

```sh
cargo run -- --box-math            # charge card, entry and exit fixtures, one walked box
cargo run -- --paper-box           # best single read of the execution half
cargo run --release -- --box-scan  # scan benchmark; target 5 ms on a two-core host
```

The verification sweep is in `README.md`. Playwright is a local, undeclared install: `npm ci`
removes it, so reinstall it if it vanishes. Read handoff §11 before a session of real work: clippy
caps, `#[path]` depth after splits, `git add` missing deletions, zustand selectors that
allocate, and the controlled-input trap in `TypedInput`.
