# Step A: the algorithm panel with box arbitrage alone

**Status: built 2026-10-22** (`5c661ef`, `b73f800`, `90dfd0a`, `5a7febc`, and the fix `a8b99f2`;
handoff §6dg), **deployed on `algo_engine` that day as `0.1.1-dev.562`** (`dbc3fec`, by
`5f850ba`'s record). §7 below records how the build differed from this plan. It builds
the design of the [collection plan](../../plans/next/algorithm-collection-plan.md) §4 (ALG-4, ALG-7, ALG-12 to ALG-15) for the one
algorithm that exists. **Nothing about how boxes are found, priced, entered or closed changes.** What
changes is who decides that an entry is real: today the Live Trading switch alone; after this step,
Live Trading **and** box arbitrage's own mode.

**Read first:** the collection plan §4; decisions ALG-7 to ALG-15 and SAF-1 (the engine's file),
ORD-6 (box arbitrage's); `src/control/switches.rs`, `src/control/authority.rs`,
`src/server/state/profiles.rs` (`persist`), `src/server/http/login.rs` (the shape of a refusing
route and its tests), `ui/src/panels/SwitchList.tsx`, `ui/src/pages/EngineMasterControl.tsx` and
`ui/src/App.tsx`.

## 1. Scope

| in | out (later steps, or never) |
| --- | --- |
| per-algorithm **on** and **mode** (paper \| live) in the persisted settings, box arbitrage only | a second algorithm of any kind (steps C, D) |
| each algorithm's own `Authority`, `live_permitted = Live Trading && on && mode is live` | the Dhan library's crate boundary (step B) |
| the refusals: lock window, holding exposure, no live path, another algorithm live, kill, spectator | sharing Dhan's limits between algorithms (step C, rows 110 to 113) |
| two routes, the snapshot's `algorithms`, the **Algorithms** panel, navigation by algorithm | Telegram commands for an algorithm (row 122) |
| the first-start migration: mode starts at paper | profiles per algorithm (a second algorithm brings them) |

## 2. The commits, in order

Each compiles and passes the whole sweep on its own (README rule 14), carries its tests, and has its
body written as the log. **No comments in source** (rule 9); files stay under 800 lines (rule 12),
so the new code goes in new files.

| # | commit | what | tests, each watched failing with its fix undone |
| --- | --- | --- | --- |
| 1 | `feat(control): each algorithm's on switch and mode in the settings` | `src/control/algorithms.rs`: `Algorithm` (key, label, whether a live path is built: box arbitrage yes), `AlgorithmSettings { on, mode }` reusing `execution::records::Mode`; `Settings.algorithms`, `serde(default)`; switching off resets the mode to paper | a settings file from today (`live_trading: true`, no `algorithms`) loads as box arbitrage **on, paper**; the round trip; off resets the mode; the default is paper, never live (SAF-1) |
| 2 | `feat(control): an authority for each algorithm` | `Authority::of_algorithm`; `live_permitted` is the three-way AND; `EngineState::authority()` still returns box arbitrage's receiver, so the executioner and the watcher are untouched; `publish_authority()` publishes it | live only with kill off, Live Trading on, the algorithm on **and** its mode live: each of the four, undone, makes it paper; the existing authority and executioner tests pass unchanged |
| 3 | `feat(control): why an algorithm's switches cannot move` | `src/control/algorithm_refusals.rs`: one pure function from (settings, algorithm, the change wanted, the IST second and the calendar, what it holds, whether another is live) to the exact refusal text of collection plan §4.2 | every row of the table with its **exact text**; the lock window at 08:44:59, 08:45:00, 15:44:59, 15:45:00 on a trading day, free all day on a Saturday and on a special holiday, and locked on a Saturday that has a special session; paper never refused while on; turning off refused while it holds a box; a second algorithm's live refused |
| 4 | `feat(server): the algorithm routes` | `POST /api/algorithms/{key}/on` and `/mode`; validated, persisted with the existing `persist`, announced through the notice outbox, authority republished; 200 with the new view, 409 with the refusal, 423 in spectator, 404 for an unknown key | like `http/login.rs`'s tests: each refusal, success persisting to a temporary settings file, spectator, kill, an unknown key |
| 5 | `feat(console): the algorithms in the snapshot` | `AlgorithmView` built on the background runtime (CON-8): key, label, on, mode, effective (`off`, `paper`, `armed`, `live`), state, holds and P&L per mode, pages, the two refusals; the console types and `ui/tests/support/factories.ts` (rule 13); a field with no reader is not added (rule 13) | `effective` for each combination of the five levels; holds and P&L read from the book per mode, never added (REC-4) |
| 6 | `feat(console): the Algorithms panel` | `ui/src/panels/Algorithms.tsx`, `ui/src/components/ModePair.tsx` (a `role="radiogroup"`, `live` drawn dangerous), `ui/src/styles/algorithms.css`; placed after the Latency panel as `span-3` | the pair offers exactly one selection; `live` carries the danger mark; each refusal text is the tooltip and the muted line; spectator disables both; off disables the pair and selects neither; the e2e layout checks at 1024, 1440 and 375 px |
| 7 | `feat(console): navigation by algorithm` | `App.tsx` builds its tabs from `snapshot.algorithms`: Engine master control, then one tab per algorithm that is on, with a controls and telemetry toggle inside; the header's mode label; with no `algorithms` in the frame it falls back to today's three pages, so an older engine still renders | `App.test.tsx` updated; an algorithm that is off has no tab; the fallback |
| 8 | `docs: the algorithm panel built` | decisions ALG-12 to ALG-15 status to the commits; handoff section; the manual's routes and layout; the Live Trading switch's hint; `CLAUDE.md` | (docs) |

**Why this order:** 1 to 3 are pure and testable before anything is wired, and 2 is the only commit
that touches how an order is authorised, so it lands alone and is reviewed hardest. 4 to 7 are the
visible part and can stop after any of them without leaving the engine inconsistent: until 6 the
routes exist and the console shows nothing new.

## 3. What the operator will see, and must do

- **After the first deploy of commit 2 or later, box arbitrage trades on paper** until `live` is
  selected on its card, whatever Live Trading held (it persists). The engine says so at start-up, in
  the activity log and as a Telegram notice, so it is not found out from a quiet day.
- **Live Trading alone no longer makes anything live.** It is the permit; the card's `live` is the
  choice. `/live on <code>` from Telegram arms the permit only (row 122).
- **The algorithm switches are locked 08:45 to 15:45 IST** (ALG-13), so the day's choice is made
  before then. The live mode is not locked: it moves at any time.
- **A deploy is the operator's** (rule 2). This plan builds and tests; it never ships.

## 4. Risks

| risk | why it matters | what holds it |
| --- | --- | --- |
| commit 2 changes how a real order is authorised | the one place a paper box could become a live one, or a live one fail to | it lands alone; the three-way AND is a pure function with one test per term failing; the executioner's own tests stay unchanged; the migration starts at paper, the safe direction |
| the settings file is read at start | a malformed or old file must not turn live on | `serde(default)` to paper; an unreadable file already falls back to defaults (`switches::load`); a test from the real shape of today's file |
| a mode change while an entry is in flight | a box could start on one venue and finish on the other | already impossible by ORD-6: a box stays on the venue it opened on, and `session.follow` reads the authority per command; a test pins it |
| the lock window uses the IST clock | an off-by-one at 08:45 or 15:45 | the four edge times are tested; the window's ends are the existing `UNIVERSE_OPENS_AT` and `Day::resets()` in `market/session.rs`, not new numbers, so the end follows a special session's shift, and "a trading day" is `calendar::is_trading_day`, the same test the feed window now uses |
| navigation refactor in `App.tsx` | the one page every operator action starts from | commit 7 is separate and reversible; the fallback keeps today's three pages when the frame has no `algorithms` |
| **not in this step, but the reason step C exists:** a paper algorithm beside a live one shares Dhan's REST limits | the analysis algorithm could starve the live one's quotes | step A runs one algorithm, so nothing is shared yet; rows 110 and 111 must be answered, and the pacer given per-algorithm shares, **before** a second algorithm runs next to a live box arbitrage |

## 5. Verification

The README's whole sweep at every commit (`cargo fmt --check`, `cargo test --offline`, clippy with
`-D warnings`, the sidecar tests, `npm run typecheck && npm test && npm run build`, and `cargo build
&& npm run e2e`), with the counts re-taken and reported (rule 17): at this plan's writing, 1,266 Rust
tests, 280 console tests and 33 end-to-end checks. A guard is not done until it has been watched
failing (rule 10). The operator then checks, on a paper day: the panel at 1024 and 375 px; selecting
`live` while Live Trading is off reads `armed · paper`; a refusal's text in the lock window; and that
turning Live Trading on makes the next box live and only then.

## 6. After step A

The next steps are independent of each other: **B**, the Dhan library's boundary, with its guard
test; **C**, the engine's arbitration, which must precede any second algorithm that runs beside a
live one; then **IV blast** and the **index algorithm**, each when the operator supplies its rules
and context. The panel needs no change for either: each adds a card.

## 7. As built, 2026-10-22

The plan's eight commits landed as five, because README rule 13 fails clippy on a field or function
with no reader: the settings could not land before the authority that reads them, nor the refusals
before the routes, nor the view before the panel.

| built | the plan's commits | what changed from the plan |
| --- | --- | --- |
| `5c661ef` feat(control): each algorithm's on switch and mode, and its own authority | 1, 2 | `Authority::of` takes the algorithm; `live_permitted` is Live Trading AND on AND mode live, while **kill stays its own term** (`killed`), so a kill drain still closes a live box on Dhan and the executioner is untouched. `running` also needs the algorithm on. **With no algorithm on, the cycle logs in and parks**: no master download, no feed (ALG-7). The Live Trading description, its notices and the flowchart's Dhan node now read Live Trading as the permit. Two flowchart tests and one authority test now also select live. |
| `b73f800` feat(server): the algorithm routes and why a switch cannot move | 3, 4 | The change is decided by a pure function (`server/state/algorithms.rs`), so the route tests never persist. A choice already in force answers 200 and writes nothing, even under kill. **Under `cfg(test)` the settings path is a per-process temp file**: a mutation run had written `data/settings.json`, the operator's file (rule 3). The one-live-at-a-time refusal is built but untestable until a second algorithm exists. |
| `90dfd0a` feat(console): the Algorithms panel, from the engine's algorithm view | 5, 6 | `live_refusal` became **`mode_refusal`**, the refusal for the mode not selected, since under kill paper is refused too. The state word adds `stopped` for an engine that is not running. The pages line reads "controls · telemetry". The e2e round-trips live and paper through the route into the temporary home's settings. |
| `5a7febc` feat(console): navigation by algorithm | 7 | An algorithm's tab opens its Trade controls, and its two pages sit beside the tab while it is open. The wordmark is unchanged: the collection's name is the operator's (rule 7). |
| `a8b99f2` fix(telegram): /status names box arbitrage's mode | (found in review) | `/status` said only "live trading on"; it now carries the algorithm's line. |
| this commit | 8 | the docs |

**Counts at the end:** 1,305 Rust tests (from 1,278: 27 new), 291 console tests (from 280), e2e
36/36 (from 33), sidecar 6; clippy and fmt clean. Every guard was watched failing with its fix undone.
