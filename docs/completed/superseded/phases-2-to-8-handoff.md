# Handoff — Phases 2 to 8

> **Superseded by [the Phases 5 to 8 handoff](../../plans/phases-5-to-8-handoff.md), 2026-09-24.** Two
> parts of this file are still live and are cited from there: **§2**, the decisions that
> override the plan, and **§4**, the console specification. Everything else is the record of
> how Phase 2 began. That includes the reading order, the "this file wins" rule, §1's starting
> point and counts, and §3's phase order, and none of it overrides the newer handoff.

Authorised scope: build Phases 2 through 8 of
[the watcher plan](../../plans/depth-aware-watcher-executioner-and-live-console.md). Phase 9
(end-to-end qualification) and live enablement are not in scope and remain a separate
explicit decision by the operator.

Read in this order: this file, then §0 of the plan, then the plan itself, then `README.md`.
Where this file and the plan disagree, this file wins. Where the plan and the drawing
disagree, the plan wins.

## 1. Where you are starting

HEAD is on `main`. Phase 1 is complete and merged: `src/strategy/` holds fixed-point money,
the fixed-Q five-level depth walk, the slow oracle, the expected-net-only entry predicate,
the §7.3 exit predicates, and a versioned rate card. 312 Rust tests, 96 console tests,
clippy and fmt clean. Phase 0 is partial — instrument metadata evidence is recorded; the §3
assumption table, tariff verification and broker round-trip timing are still open and stay
open.

§0 of the plan lists everything already built. Re-implementing any of it is the fastest way
to waste this pass. In particular `ContractTerms` (lot, tick, freeze) already rides on every
`ContractState`, depth ordering is already enforced at the decoder so the walk may assume
it, and the day's `Catalog` is already retained so the full ladder is in memory.

## 2. Decisions that override the plan text

These were settled after the plan was written. They are recorded in §1 and §3 of the plan;
they are repeated here because getting them wrong is expensive.

- **Buy-first means dispatch order, not confirmed fills.** All four legs dispatch
  concurrently in one batch with the two buys written first. Nothing waits on an ACK or a
  fill. The naked-short window this accepts is covered by recovery, not prevented.
- **Quantity awareness is a measurement, not only a control.** Every evaluation computes
  both arms over the same snapshot — touch-only (level one, no quantity sufficiency) and
  depth-aware (fixed Q across five levels) — and records both opportunity counts. The switch
  selects which arm may authorise an entry. The other arm must never reach admission. This
  comparison is a primary deliverable, not telemetry garnish.
- **Authoritative margin blocks admission, it does not rank it.** When committed margin
  leaves less than a candidate needs, the Watcher stops proposing entries entirely and keeps
  only monitoring and exit signalling. Margin releases on an Executioner-confirmed close and
  on nothing else — not a dispatch, not an ACK, not a timeout. At a budget fitting one box
  this serialises trading to one box at a time and makes the duplication control moot.
- **Both slippage allowances are kept.** Entry and exit are each deducted from
  `N_detected`, separately configurable. The post-fill rule is unchanged: `N_entry` drops
  the entry allowance because that deterioration is already inside `D_filled`.
- **Scheduling is event-driven**, 2 ms floor and 50 ms ceiling, floor to be set from the
  `frame_interval` distribution `src/metrics/latency.rs` already collects. The drawing's
  "every 50 ms" is the ceiling and remains true.

## 3. Phase order and gates

Build in order. Do not start a phase before the previous one's gate is met. Commit at each
phase boundary; do not deliver seven phases as one commit.

| Phase | Deliverable | Gate |
| --- | --- | --- |
| 2 | Snapshot boundary and Selector | A concurrent feed update cannot mutate an in-flight snapshot; capture is incremental against a dirty set with pooled buffers; bounded memory; no age-only rejection |
| 3 | Watcher | Optimised output equals the Phase 1 oracle exactly; both A/B arms computed and counted; deferred captures never backlog; release benchmark recorded |
| 4 | Profiles and Margin Sense | No REST anywhere in the evaluator; unknown margin blocks admission; margin reservations consistent under concurrency |
| 5 | Durable paper execution | Crash and partial-fill scenarios replay from the journal; paper cannot reach live placement |
| 6 | Dhan adapter and recovery | Mocked full lifecycle including races passes; per-leg dispatch/ACK/fill timings instrumented |
| 7 | Runtime console | Save→Apply and reconnect verified end to end; no fabricated live values; reduced-motion and narrow-width checks pass |
| 8 | Collector and session integration | Outages lose no outcome; nothing unfinished is deleted at feed close or reset; recovery runs at boot |

**Phase 6 caveat.** Instrument the per-leg timings before the adapter can place anything.
The operator will place at most one to five live boxes ever, eight to forty order calls in
total. That is the only round-trip measurement this system will get, and it cannot be
collected retroactively.

## 4. The console — Phase 7 in detail

This is the part the plan under-specifies. The operator's drawing is the layout; the text
inside it is indicative and in places stale. Build the mechanics described here, not the
handwriting.

### 4.1 What exists and must be preserved

`ui/` is React 19, TypeScript, Zustand, Vite, plain CSS and SVG. Read before writing:

- `src/styles/tokens.css` — the whole palette and scale. `--page`, `--panel`, `--nested`,
  `--header`; `--text`, `--dim`, `--faint`, `--rule`; status colours `--running`, `--done`,
  `--failed`, `--warn`, `--blocked`, `--reset`, `--live`, `--stale`. Monospace body,
  `font-variant-numeric: tabular-nums`, `--radius: 0px`. **Introduce no new colour and no
  new radius.** Reduced motion is already handled globally; do not defeat it.
- `src/components/Panel.tsx` — `Panel` with `title`, `span`, `tone`
  (`control | telemetry | ledger | reserved`), plus `Group` and `Facts`. Reuse these.
- `src/components/Value.tsx` — `Value` renders the three capability states apart:
  measured, waiting (`—`), and `not built`. **Every new optional reading crosses the wire as
  `Metric<T>` and renders through `Value`.** A panel must never be able to print a zero it
  invented. Formatters exist for integers, bytes, micros, millis, durations and clocks —
  use them rather than writing new ones.
- `src/api/client.ts` — the `request<T>` wrapper and the `api` object. Extend it; do not
  introduce a second HTTP style or an absolute URL.
- `src/panels/ControlSwitches.tsx` — the established control pattern: POST, then let the
  SSE frame carry the new truth back. No optimistic local mutation. Busy state per control,
  a visible failure line, disabled when `available` is false or `locked` is true, and the
  backend's `reason` string rendered verbatim.
- `src/flowchart/Flowchart.tsx` — the startup pipeline SVG. **Keep it.** The runtime graph
  is a second, separate component.

`App.tsx` currently renders one page. It gains routing here. Page one stays
`EngineMasterControl` unchanged — it is the diagnosis surface and must survive. Page two is
the trade console below.

### 4.2 Layout

Desktop: two columns. **Trade Controls on the left, the animated runtime graph on the
right.** At narrow widths stack controls above the graph. The graph gets labelled pan or
scroll, or a vertical variant; it never silently clips.

### 4.3 Trade Controls — every control, and what each one means

Group them as the drawing does. Normalise its numbering; do not reproduce its typos.

**Header.** Saved-profile dropdown by name. Show saved revision and active revision as
distinct values. One authoritative live-execution switch.

**I. Selector.** Scanning band ±1 / ±2 / ±3 as a segmented radio — exactly one active, not
three independent toggles. Show live eligible counts beside it.

**II. Margin Sense.** Available account margin with observed time and status, plus a
Refresh that is an operational command and not a profile field. Entered trade margin as an
input with a state indicator. Authoritative source dropdown, defaulting to the entered
budget. Two independent checkboxes for increasing with realised profit and decreasing with
realised loss, showing both the baseline and the resulting effective budget.

**III. Watcher.** Heartbeat in ms. Entry Gate, labelled as expected net, with units shown.
Safety buffer. **Two slippage fields, entry and exit**, under one Slippage group — the
drawing's single field is a layout, and one number silently applied twice is a defect.
Long-box and short-box switches with at least one required for entries. Duplication as a
radio: multiple distinct boxes per underlying, or the highest expected-net box only.
Quantity awareness ON/OFF with its evaluation mode and capability reason stated — and,
because it is the experiment, the panel shows both arms' opportunity counts side by side
whatever the switch says.

**IV. Executioner.** Box-versus-broker delta switch, enabled only in live mode, and only
here. Lot multiplier, integer, default 1. Do-not-carry-overnight toggle with a close-by
time in IST. Immediate partial-unwind switch. REST confirmation fallback with a postback
wait in ms — OFF must not treat an unknown order as failed; it blocks and recovers visibly.
Buy-first toggle, labelled with the dispatch-order semantics above, not "confirmed fills".
Order type LIMIT/MARKET as an exclusive enum, with DAY/IOC validity under advanced settings.

**Advanced exits.** Convergence floor and fraction, profit-capture fraction, minimum
capture ratio, minimum exit net, realisable-versus-net floor choice, expiry safety window.

**Actions.** Save, Reset, Apply, with draft, saved and active kept visibly distinct.

**V. Opportunity Sensor.** Omitted. A static "planned" note only, with no working control.

### 4.4 Profile semantics — get these exactly right

- **Save** validates and persists an immutable revision. It does **not** activate it, and it
  must never place an order or enable live execution.
- **Apply** takes an exact saved revision plus the expected current revision, and takes
  effect at the next evaluation boundary. A dirty unsaved draft cannot Apply.
- **Reset** restores the selected profile's last saved values into the draft. It is not a
  factory reset and not a live-state rollback.
- **SSE frames must never overwrite a draft the operator is editing.** Keep input focus and
  in-progress text stable under incoming frames. This is the single most likely UI defect.
- Switching profiles with a dirty draft requires an explicit discard or save.
- The backend is authoritative for enums, ranges, units, permissions, capabilities and
  revision conflicts. Surface a conflict as a conflict; never last-writer-wins.

### 4.5 The runtime graph

> **Status, 2026-09-24: built in `fd72213`**, on the operator's instruction, at the top of
> the trade page's right column. Node states come from the engine's `runtime` view; edges move
> only on a counter change. The node table below is what it shows.

A fixed graph. Use SVG and the existing React and Zustand facilities — **no new graph
library**.

Nodes: Feed, Selector, Margin Sense, Watcher, Executioner, Dhan Broker, Collector,
PostgreSQL, Session. Edges follow the drawing, including the two feedback paths that are
easy to miss: the Watcher's band-update request back to the Selector, and the Executioner's
acknowledgement back to the Watcher that lets it track open boxes and release aborted ones.

Per-node live values:

| Node | Shows |
| --- | --- |
| Feed | Connection, generation, frame and update throughput, missing book coverage |
| Selector | Current band, eligible underlyings, pairs and directions, universe version, recentre status |
| Margin Sense | Account, entered and effective budget, reserved capacity, eligible and pending candidates, estimate age |
| Watcher | Heartbeat, snapshot sequence, evaluated and net-qualified counts **for both A/B arms**, duration p50/p95/p99/max |
| Executioner | Queued, in-flight, open, partial and recovery counts, dispatch/ACK/fill durations, price delta when enabled |
| Collector | Durable sequence, projection lag, notification backlog and failures |
| Session | Open or closed, entries stopped, draining or recovering, feed close and reset schedule, unresolved exposure |

Node states are `waiting, ready, active, blocked, degraded, recovering, halted, not-built`.
They come from backend checks. They are **not** the startup pipeline's done/not-done stages,
and readiness must never be inferred from "all upstream startup stages completed".

Animation rules, all of which matter:

- Animate a path **only** on an observed counter or sequence change, coalesced at the SSE
  publication cadence. No perpetual motion, no DOM update per market tick.
- **Paper mode must not animate the broker execution arrows.** Paper outcomes flow to the
  Collector, not through Dhan.
- Remove the hardcoded paper label once mode is backend-owned. Preserve `not built` until a
  feature genuinely exists.
- When stream health is lost, freeze the graph and mark it disconnected. Cached green must
  never imply live readiness.
- Honour `prefers-reduced-motion`; the tokens file already sets the global rule.

Nodes show a few values each; detail opens in a keyboard-accessible drawer or panel. Do not
render the drawing's paragraphs as tiny SVG text. Include textual status equivalents,
visible focus, semantic radios and switches with associated labels and units, and
non-colour status cues. Long labels must not overpaint values, and monetary or order-state
text must never be truncated.

### 4.6 Wire discipline

Send summaries and bounded detail. **Never 4,945 depth records in an SSE frame.** Money
integers that can exceed JavaScript's safe range serialise as decimal strings. Profile
forms, the graph and the diagnostics each subscribe to narrow state slices; memoise static
geometry.

New REST surface, following the existing same-origin conventions: list and get profile
revisions, save a revision, apply an exact revision, request a margin refresh, and the
explicit runtime commands. Structured typed responses and actionable errors.

## 5. Conventions — not optional

From `README.md`, which you must read in full:

1. **No comments anywhere in `src/` or `ui/src/`.** No `//`, no `///`, no banners. The
   commit message carries the reasoning.
2. **Rust tests live in `tests/` mirroring `src/`**, attached with
   `#[cfg(test)] #[path = "../tests/…"] mod tests;`. **Console tests live in `ui/tests/`
   mirroring `ui/src/`.** Never beside the code — vitest only discovers under `tests/`.
3. Test what matters: money, quantity and strike arithmetic, order construction and
   execution paths, and whether the interface can distinguish live data from stale. Not a
   test per function.
4. **Commit to `main`. No branches.**
5. **Commit body 150–200 words**, and under 250. Cover the constraint that forced the
   change, what was verified with real numbers, tradeoffs, and corrections to earlier
   beliefs. Do not restate the diff. Bodies here previously reached 550–700 words by
   treating the four points as four sections to fill; do not repeat that.
6. Files 200–400 lines normally, 800 maximum.

## 6. Verification

Run all of these at every phase boundary:

```
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
cd ui && npm run typecheck && npm test && npm run build
```

Baseline to beat, not regress: 312 Rust tests, 96 console tests, clippy and fmt clean.

`clippy -D warnings` fails on unused struct fields and there is no `#[allow]` anywhere in
`src/`. Wire a field to a real reader in the same change that adds it, or do not add it yet.

A counter added to `Frame` must be threaded through `Coverage`, `MarketDataView`,
`ui/src/types/api.ts` and `ui/tests/support/factories.ts` or typecheck fails.

## 7. Prohibitions

Violating any of these fails the pass regardless of test results.

- **No gross-edge gate.** Entry is authorised only by `N_detected >= EntryGate`. The
  reference system's `minGrossEdge` prefilter is safe only while it stays below the net
  gate, which nothing enforces — that is why it is dropped, not tuned. See §7.2 of the plan.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics,
  never rejection conditions.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the
  evaluator**, and no `await` inside it.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task
  panic. Unknown is unknown.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This repo has caught real regressions that way.
- **Do not invent defaults** for tariffs, tick-size units, the contract multiplier, or any
  §3 assumption-table row. Show unconfigured or invalid status instead.
- **Nothing in these phases may place a live order.** Live enablement is a separate
  explicit action by the operator after Phase 9.

## 8. Reporting

At each phase boundary report: the gate criteria assessed honestly, actual test counts,
anything you assumed, and anything in the plan you found to be wrong. The plan has been
corrected several times from implementation findings and that is the expected direction of
travel. Report unresolved decisions rather than inventing success evidence.
