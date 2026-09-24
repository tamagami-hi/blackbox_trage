# Project context — read this before touching anything

This file is always in context. It exists because context gets compacted and the
reasoning behind this codebase does not live in the source.

## First priority, every session and after every context compaction

Do these before writing or changing any code. They are not optional and they are not
"only if the task looks related".

1. **Read the unpushed commits first.** They are the design log, they are not on the remote,
   and they are the most current thing in the repository:

   ```sh
   git log origin/main..HEAD --stat
   git log origin/main..HEAD          # full bodies, this is where the reasoning is
   ```

   The source carries no comments, so `git blame` on a line that looks arbitrary reaches the
   commit that explains it. Read the bodies, not just the subjects.
2. **Read `README.md` in full. It is not optional and it is not background.** It is the
   authority on every convention in this repository — no comments in source, where tests
   live, what gets tested at all, file size, and the shape of a commit body. The summary
   further down this file is a reminder, not a substitute; when the two differ, README wins.
   Read it again after a context compaction, because its rules are what a compacted agent
   most reliably forgets.
3. **Read `docs/plans/phases-5-to-8-handoff.md`.** It is the current handoff: what is built,
   the invariant each module carries, what is open, and where the traps are. It overrides
   the plan on scope and state. Start there, not at the plan.
4. **Then, as the work needs them**, from `docs/plans/`:
   - `stage-flow-pools-and-latency-universe.md` — the stage flow, the evaluation, in-flight
     and tracking pools, their edge cases, the latency universe by stage, the telemetry layout
   - `margin-sense-rotation-and-admission.md` — **authoritative over §9 of the plan.** Read
     before touching anything under `src/margin/`
   - `phases-2-to-8-handoff.md` — §4 is the console specification, §2 the execution decisions
   - `depth-aware-watcher-executioner-and-live-console.md` — the plan. Its §0 is stale past
     Phase 1 and its §9 is superseded; both say so inline
   - `dhan-order-execution-api.md` — the order API, for the Executioner
   - `websocket-market-data-and-option-state.md` — the feed reference

### Do not build from these

`docs/ARCHITECTURE_BUILT.md`, `docs/ARCHITECTURE_PLAN.md`, `docs/PROGRESS.md`,
`docs/SESSION_HANDOFF.md` and `docs/LATENCY_METRICS_AUDIT_HANDOFF.md` described the engine
before the strategy half existed. **They were removed on 2026-09-24 as stale**, after what
was still true in them was carried into the handoff's §11 and the websocket document's
verified protocol facts. §1 of the handoff says how to read them from git history. Do not
recreate them; `docs/README.md` indexes what is kept.

`docs/arbitrage-engine/` documents an earlier TypeScript system. Its entry and exit
formulas, charge heads and exit-reason priority are the reference the arithmetic was
verified against; its MongoDB, Kite endpoints, one-lot touch gate, age cutoffs and gross
prefilter are not migration targets. `ARBITRAGE_ALGO.md` is excluded deliberately — do not
read it unless the operator asks.

### Orienting in the code without credentials

```sh
cargo run -- --box-math     # charge card, entry and exit fixtures, one walked box
cargo run --release -- --box-scan   # full band scan benchmark over a synthetic universe
```

## Hard rules from README.md

These are a reminder of what `README.md` says, so a compacted session still has them. README
remains the authority; if this list and README disagree, follow README and fix this list.

1. **No comments in source.** Not `//`, `///`, `//!`, no banner dividers. Applies to Rust
   **and** TypeScript. The only exception is shell under `release_manager/`, where safety
   gates carry contract blocks.
2. **Tests only where a silent failure is expensive** — authentication and tokens, money,
   quantity and strike arithmetic, order construction and execution paths, and whether the
   interface can tell live data from stale. Not one test per function or per file.
3. **Plain, simple code.** No hardening for threat models that do not apply. No abstraction
   layers or traits until something concrete needs them.
4. **No leftover code.** No `allow(dead_code)` anywhere. Dead code is deleted, not
   permitted. **Zero build warnings and zero clippy warnings is the standing state**, and
   `clippy --all-targets -- -D warnings` fails on an unread field, an unused method or an
   unconstructed variant. Wire a field to a real reader in the same change that adds it, or
   do not add it yet. Treat this as a design tool: it has found four genuine gaps rather than
   being friction.
5. **`.env` is operator-owned.** No script reads its contents, writes it, chmods it or
   deletes it. Editing it directly is allowed only when the operator has said so.
6. **Files 200–400 lines normally, 800 maximum.** Split a file when your change touches it.
7. **The commit message is the log.** See below.

## Commit discipline

`git log` is the only place reasoning lives, so a terse commit permanently destroys the
why. Commit as each task lands rather than batching unrelated work.

Subject: `type(scope): imperative summary`, under ~70 characters. Types in use: `feat`,
`fix`, `refactor`, `style`, `docs`, `build`, `chore`.

The body must carry:

- **why**, not just what — the constraint, bug or limit that forced the change
- **what was verified**, with real numbers and observed output, never "should work"
- **tradeoffs taken**, and what was deliberately *not* done, so the next reader does not
  assume an oversight
- **corrections** to earlier assumptions, so a disproven belief does not outlive it

**Target 150–200 words; past ~250 it is an essay, not a log.** Those four points are what
the body must cover, not four sections to fill — most changes answer them in a sentence
each, and a change with no tradeoff should not invent one. Bodies here hit 650 words by
treating the list as a template. Do not restate the diff in prose. Paste output only when
the value is the evidence, trimmed to the rows that make the point.

Write it for someone reading `git log` in six months with no memory of the session.
`git blame` on a line should reach a commit that explains why the line is that way.

Split work so each commit compiles and passes on its own. If splitting would leave a
non-compiling step, say so in the body and keep it as one commit.

## Modularisation

Group by concern, one file per concern, shallowest path that still names it.

```
src/
  config.rs          .env loading, BLACKBOX_HOME path resolution
  control/           persisted switches, profile schema, immutable revisions
  dhan_api/
    dhan_oauth/      consent flow, callback gate, session file, TOTP
    instruments/     master parsing, spot resolution, subscription universe
    dhan_ws.rs       feed socket, snapshot capture, watcher supervision
    instrument_dl.rs master download
  execution/         order side: postback journal
  margin/            budget, estimate cache, admission, Dhan provider, Margin Sense
  market/            clock, trading calendar, session windows
  market_data/       retained state, routing, coverage, published snapshot
  metrics/           latency rings, rate-limit consumption
  server/            HTTP, SSE, engine supervision, state/ views and telemetry
  storage/           activity journal, drain, Postgres
  strategy/          money, depth cost, charges, box arithmetic, oracle, selector
  telegram/          outbound notification
  watcher/           evaluation, both measurement arms, scheduling, exit monitoring
ui/src/              console: api/ components/ pages/ panels/ stores/ types/
```

Tests live in a dedicated folder mirroring the source, never beside it: `tests/` for Rust
attached with `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file,
and `ui/tests/` for the console. **The `../` depth is relative to the source file's own
nesting** — `../tests/` from `src/x.rs`, `../../tests/` from `src/a/b.rs`. Shared fixtures go
in `tests/support/` and `ui/tests/support/`.

**Files 200–400 lines normally, 800 maximum.** Two modules were allowed past it and had to be
extracted (`3900182`, `207272e`); split a file when your change touches it, not later.

## Deployment

Never deploy. Images are built locally and shipped as tarballs; the VPS never compiles and
never holds source. The operator runs deployment with you, not for you.
