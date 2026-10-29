# Decisions in force

**The locked record of what the operator has decided, and of the build choices the operator has
let stand.** Read it at the start of every session, after `README.md` and `CLAUDE.md`. Every
build follows it. Rebuilt on 2026-09-29 from the plan's §0a, the handoff's §5–§6ad, the plans in
`next/` and `CLAUDE.md`, all of which it now replaces as the place a decision is looked up.

**How it is kept:**
- **Only the operator makes or changes a decision.** A change is written here the day it is made:
  the new row takes the old row's place, and the old one moves to §21 with the date and the reason.
  Nothing is dropped silently.
- **A choice the build made** is marked "build". It stands until the operator overrules it.
- **Status:**
  - **in force** means built and running, with the commit;
  - **decided, not built** names the plan that carries it, and the build-order step (§20);
  - **open** names the question row in the group's `questions.md` (the engine's in the plan's §0a).
- **The operator's values** (profile settings) are in §19, in box arbitrage's file. They live in the profile, and the code
  gives them no default.
- **Where the code and this file disagree,** the code says what runs and this file says what was
  decided. Correct whichever is wrong in the same change, and say so (README rules 4 and 18).

**Where each group's decisions are (split 2026-10-08, ALG-6):** this file holds the engine's and
the project's own; the Dhan library's and each algorithm's are beside their documents. **Every row
keeps its id and its section number**, so "decisions §8" or "ENT-11" is found by the map below.

| group | file | sections it holds |
| --- | --- | --- |
| **the engine and the project** | this file | §0 the collection, §1 safety (all but SAF-5), §2 the clock's two edges and the calendar, §14 run state, switches and drains, §15 runtime, §16 collector, notices and retention, §17 the console's shell, §18 audits, and §20 to §22 whole |
| **the Dhan library** | [docs/dhan/decisions.md](../dhan/decisions.md) | §2 (CLK-4), §4 the feed's sockets and recovery (and the retired helper account, ACC-1), §10 and §11 the order wire and the order-update socket, §12 REST pacing, §23 the token |
| **box arbitrage** | [docs/algos/box_arbitrage/decisions.md](../algos/box_arbitrage/decisions.md) | §1 (SAF-5), §2 the entry stop and the close, §3 universe, §4 the main feed and the band, §5 to §9 the watcher, margin, the pre-trade stage, entries and exits, §10 and §11 its orders and reconciliation, §13 charges, §16 the journal, §17 its pages, §19 the operator's values |
| **IV blast** | [docs/algos/iv_blast/decisions.md](../algos/iv_blast/decisions.md) | none yet (ALG-5, ALG-9) |

**Where the rest lives:**
- the handoff: what is built (the engine's and box arbitrage's, to 2026-10-08; later entries are in
  each group's own `build-log.md`), what is open (§10), the traps (§11);
- the plan: the engine's open questions (§0a; each group's are in its own `questions.md`), a stub
  at §7 (the maths is box arbitrage's [maths.md](../algos/box_arbitrage/maths.md)), switch
  authority (§12a, §12d), the gates (§18);
- `next/`: how each decided-but-unbuilt piece is to be built: the engine's in `plans/next/`, each
  algorithm's in `docs/algos/<algo>/next/`, the Dhan library's documents in `docs/dhan/`;
- `docs/completed/history/`: the full record up to 2026-09-29. "History §5d" below means
  §5d of [the archived handoff](../completed/history/handoff-to-2026-09-29.md); "row N" is a
  question row, one sequence across every group: open ones in the group's `questions.md` (the
  engine's in [the plan](depth-aware-watcher-executioner-and-live-console.md)'s §0a), answered
  ones in their decision or, before 2026-09-29, in
  [the plan's archive](../completed/history/master-plan-to-2026-09-29.md).

## 0. The collection of algorithms

**The project is a collection of algorithms on Dhan.** The decisions are split by what they are
about (the map is at the top): this file is the engine's, the Dhan library's are in
[docs/dhan/decisions.md](../dhan/decisions.md), each algorithm's in its own folder. A new
algorithm's decisions get a file of their own with their own prefix (IVB- for IV blast). The design
is the [collection plan](next/algorithm-collection-plan.md); the open questions are in the
`questions.md` of the group they belong to.

| id | decision | since | status |
| --- | --- | --- | --- |
| ALG-1 | **A collection of algorithms, all on Dhan.** Box arbitrage is the first. "this is going to be a collection of various algos. all related to dhan." | the operator, before and on 2026-10-05 | decided; box arbitrage is the only one built |
| ALG-2 | **`dhan` becomes the project's own library, used by every algorithm.** "dhan is going to be our custom made library which will be used with various algos." | the operator, 2026-10-05 | decided, not built: [collection plan](next/algorithm-collection-plan.md) §3, build step B, approved into §20 on 2026-10-29 and not started (ALG-16) |
| ALG-3 | **Each algorithm prepares its own subscription list, outside the library; the library holds the downloading** (the instrument master) and the subscribing. "subscription list is going to be prepared per algo and won't be in dhan library logic, but it will contain the downloading of the subscription." The engine joins the lists into the one feed (FEED-15). | the operator, 2026-10-05 | decided; box arbitrage's list is already `src/box_arbitrage/universe/`; the join is not built (collection plan §2, step C, approved into §20 on 2026-10-29 and not started, ALG-16) |
| ALG-4 | **An algorithm panel on Engine Master Control**, in the empty space beside the Latency panel: one switch per algorithm, and the switches decide which algorithms have Trade Controls and Trade Telemetry pages. "there is a blank space in here so i am thinking of making a panel with switches to on and off various algos, these switches are the one that's going to make the trade control and trade telemetry pages." | the operator, 2026-10-05 | **in force** (`90dfd0a`, `5a7febc`, handoff §6dg): the Algorithms panel beside Latency, one card per algorithm, and the navigation built from it; what the switch does to a running algorithm is ALG-7 |
| ALG-5 | **IV blast is the next algorithm,** from the operator's `fintech_kalinga_v2`, which "is going to get a major change and will be integrated in the current repo": `src/iv_blast/` and `ui/src/iv_blast/`, not a separate program. | the operator, 2026-10-05 | decided, not built; its rules are row 114; [docs/algos/iv_blast/](../algos/iv_blast/README.md) |
| ALG-6 | **The documents are grouped by what they are about, with Dhan's kept separately:** `docs/dhan/`, `docs/algos/<algo>/`, and the project's own in `docs/plans/`, `docs/manual/`, `docs/completed/` and `docs/reports/`. "group the docs per algo and keep dhan seperately." **Amended 2026-10-08, "categorized and split according to what we are doing":** the living authorities are split too: decisions (this file, [the Dhan library's](../dhan/decisions.md), [box arbitrage's](../algos/box_arbitrage/decisions.md), [IV blast's](../algos/iv_blast/decisions.md)), open questions (a `questions.md` per group) and, from this date, each group's build log (a `build-log.md` per group). | the operator, 2026-10-05 and 2026-10-08 | **in force** (handoff §6da, §6db) |
| ALG-7 | **An algorithm's switch deactivates it.** Off, an algorithm is not used: its subscription universe is not prepared and its Trade Controls and Trade Telemetry pages are not made. The choice is made before the day's subscription universe is prepared, and **the switches cannot be changed during the trading session or while the market is open.** They govern those two pages only: Engine Master Control belongs to the engine, and the automated login and the instrument download are part of it. The pages follow the type of algorithm running, which the switches decide, **one switch per algorithm**. | the operator, 2026-10-08 (answering rows 108, 109) | **in force for one algorithm** (`5c661ef`, `b73f800`, handoff §6dg): with no algorithm on, the cycle logs in and parks (no master, no feed), and an algorithm that is off has no tab; preparing one algorithm's universe while another's is off waits for the joined subscription (step C, row 113); the lock window is ALG-13, an algorithm holding a box ALG-14, several on at once ALG-12 |
| ALG-8 | **The kill switch is at the top of the chain,** above every algorithm, every login and everything else the engine does; **Live Trading stays too,** and governs only whether orders are real. Kill governs both accounts' logins, the helper's included, and every call to Dhan: nothing is sent after it is engaged except, while a live box is open, the orders and quotes that close it; once the book is flat nothing is sent at all. | the operator, 2026-10-08 | **in force** (`d5b8913`, handoff §6db): [PACE-4](../dhan/decisions.md), [AUTH-1](../dhan/decisions.md); the order-update websocket stays connected, since it is no poll and a late fill is never inferred away, which the operator confirmed on 2026-10-29 ([UPD-8](../dhan/decisions.md), row 128); since 2026-10-24 there is one account and no login: kill stops the token fetch (AUTH-1, AUTH-3) |
| ALG-9 | **IV blast is a plan only for now.** What it trades, its size, its risk and its rules are discussed later; nothing of it is built or decided past ALG-5. | the operator, 2026-10-08 | decided; rows 114 and 115 stay open, and with row 117 it keeps the collection's steps D and E a proposal (ALG-16) |
| ALG-10 | **Each algorithm has its own rules and its own risk management.** Box arbitrage is a separate algorithm with its own rules and regulations; the rules of one never bring in or govern the making of another. What is shared is the engine (the clock, the switches and the kill switch, the run state, the console's shell, Telegram, storage) and the Dhan library. | the operator, 2026-10-08 | **in force:** box arbitrage's rules are marked as its own in README rules 5 to 7, [SAF-5](../algos/box_arbitrage/decisions.md) and its decisions file |
| ALG-11 | **Machine learning is a separate topic,** discussed and brought in later. It is not part of any algorithm's documents, IV blast's included. | the operator, 2026-10-08 (answering row 116) | decided; no document yet |
| ALG-12 | **One switch per algorithm, and a live switch of its own for each.** "yes only one algo per switch. like arbitrage gets a dedicated switch, iv-blast gets a dedicated switch." More than one algorithm may be on at once, **paper and live together**: "i would like to have a dedicated switch for the paper and live as well per algo." An algorithm trades live only when the kill switch is off, **Live Trading is on** (ALG-8) **and its own live switch is on**; otherwise it trades on paper. A third algorithm, **an index algorithm,** is prepared: "i will provide the context and docs later". At most one algorithm may have its live switch on at a time until rows 110 and 111 (Dhan's limits, the account's money) are answered, which the operator accepted as the default. "since you proposed the idea you are required to see through it and decide how the layout and all is going to be." **Refined the same day:** "dedicated switches per algo, and mutually exclusive subswitches for live v/s paper": per algorithm an **on** switch and a **paper | live** pair, exactly one selected, which settles the live switch's form. | the operator, 2026-10-08 (answering row 119) | **in force** (`5c661ef`, `b73f800`, `90dfd0a`, handoff §6dg): `settings.algorithms.<key> { on, mode }`; `Authority::of(settings, algorithm, ..)`, live only with Live Trading on and the mode live, kill its own term; the first start after the deploy is on paper. The one-live-at-a-time refusal is built and waits for a second algorithm to be exercised |
| ALG-13 | **The algorithm switches are locked from 08:45 IST, the instrument download, until the 15:45 IST reset, on a trading day;** free outside it, and **free all day on a non-trading day** (CLK-10: nothing is prepared then, so there is nothing to lock). "2. default"; narrowed the same day by "weekends are weekends nothing runs at the weekend". A special session set for a weekend or a holiday makes it a trading day, so it is locked like one. | the operator, 2026-10-08 (answering row 120) | **in force** (`b73f800`, handoff §6dg): `session::algorithms_locked`, from 08:45 to the day's reset (shifted by a special session's close) on a trading day; on a weekend or a holiday the switches stay free, so Monday's algorithms can be set on the Sunday |
| ALG-14 | **An algorithm that holds exposure, paper or live, cannot be switched off;** the switch refuses with what it holds. "3. default" | the operator, 2026-10-08 (answering row 121) | **in force** (`b73f800`, handoff §6dg): "holds N box(es), M live: close them first", from every box not yet closed, aborted or unwound |
| ALG-15 | **The algorithm panel's layout, the switches' rules and the routes are the planning agent's design** ([collection plan](next/algorithm-collection-plan.md) §4), made under the operator's delegation in ALG-12 ("i agree with your proposal" covers the defaults, not yet the layout). It stands until the operator overrules it, and the operator reviews it when step A is built. | build, 2026-10-08 | **built 2026-10-22** (handoff §6dg), **for the operator's review**; differences from the design are in the step A plan's §7 |
| ALG-16 | **The collection's build order.** "B and C go into §20 as approved, in that order. Neither starts until the token fetch is deployed and a paper day passes. D and E stay a proposal, blocked by ALG-9 and rows 114, 115 and 117." B is the Dhan library's boundary, with its guard test, then its own crate (ALG-2); C is the engine's arbitration: the joined subscription and its routing (ALG-3), the pacer's shares per algorithm, the order owner tag and the update fan-out. **Completed the same afternoon, with box arbitrage's step 4c placed:** "The order is: deploy the token fetch, then a paper day, then B, then 4c, then C." "C is only needed before a second algorithm trades. 4c gives live evidence (quote against fill) that box arbitrage needs now." | the operator, 2026-10-29 (answering row 125), and the full order that afternoon | **decided, not built:** §20 steps B, 4c and C, in that order, none started. The deploy and the paper day are the operator's preconditions, and whether they hold is the operator's to say; the last record (2026-10-24) has `algo_engine` on `0.1.1-dev.562` (`dbc3fec`), which predates the token fetch (`cddf211`). D and E stay in the [collection plan](next/algorithm-collection-plan.md)'s §7 as a proposal |

## 1. Safety and authority

| id | decision | since | status |
| --- | --- | --- | --- |
| SAF-1 | **Live trading is the operator's alone.** The Live Trading switch starts off, and only the operator turns it on. | README rule 1 | in force |
| SAF-2 | **No agent deploys.** The operator runs `release_manager/`. The servers stay on `0.1.1-dev.329` until the pre-deploy audit (AUD-1) is done, even while it cannot trade: from 2026-09-30 it builds no universe (FEED-16), and the operator will not hotfix it, because it lacks the margin pacing fixes and its bad requests risk Dhan blocking the account. | README rule 2; operator 2026-09-29 | **in force: no agent deploys.** The hold on `0.1.1-dev.329` is over: the servers have run later builds since 2026-10-01, the day after the planning agent's audit closed at the candidate (2026-09-30, AUD-1). By the record, not checked on the servers on 2026-10-27: <br>• `algo_engine`: `0.1.1-dev.505` on 2026-10-01 (handoff §6bv); `0.1.1-dev.536` (`c823370`) on 2026-10-02 (`849d27b`); `0.1.1-dev.542`, its date unrecorded; `0.1.1-dev.562` (`dbc3fec`) on 2026-10-22 (`5f850ba`); <br>• `algo_engine_2`: `0.1.1-dev.544` (`b0d952e`), live on 2026-10-05 (handoff §6cv to §6cx, the 2026-10-05 report) |
| SAF-3 | `.env`, `data/`, `--order-reads` and `--order-stream` are the operator's. An agent never runs a credential-using diagnostic. | README rule 3 | in force; `--depth-probe` was the operator's too, until FEED-19 removed it (2026-10-01, `4ffb35c`) |
| SAF-4 | **Never infer flatness** from one response, a missing update, a timeout or a panic. A refused record never mutates. | README rule 4 | in force |
| SAF-6 | **No invented defaults.** Tariffs, tick units, the contract multiplier, thresholds and every profile value are the operator's. | README rule 7 | in force |
| SAF-7 | **Roles.** The operator and the planning agent write the context; a build agent builds from it; both review the build before the next step. The planning agent writes no code. | operator 2026-09-29 | in force |

## 2. The trading day and the clock

| id | decision | since | status |
| --- | --- | --- | --- |
| CLK-1 | **Auto start fires on two edges:** 09:15 sets `EngineRun` on, and 15:30 sets it off. The 15:30 edge is unconditional. `EngineRun` is locked outside market hours. | plan §12a; history §5d | in force |
| CLK-2 | Entries stop at the profile's close-by or 15:20, whichever is earlier; open boxes keep being worked. | row 12 | in force |
| CLK-5 | NSE has closed derivatives at 15:40 since 2026-08-03. The engine's own stop stays 15:30; the console's market label shows 09:15–15:40. | row 67 | in force (`b79a892`) |
| CLK-9 | **The market calendar is set from the console.** **Special holidays** (a weekday; the holidays file still counts) close the market for the engine. **Special trading days** open a day, a weekend included, from its own open to its own close (09:00 at the earliest, 23:40 at the latest, 15 minutes at least); a day is a holiday or a session, never both. On a special day the day's close moves with the session: entries close, the profile's entry stop and close-by, the expiry guard, the feed window and the reset keep the same distance from that day's close as from 15:30 (the session clock reads that day's minutes shifted to the regular day); the auto start follows the session's open; the login window and the universe build stay in the morning. Saved in `data/market/calendar.json`; a change wakes the schedule at once. | the operator 2026-10-01 | in force (handoff §6ci) |
| CLK-10 | **A non-trading day runs nothing but the login.** "weekends are weekends nothing runs at the weekend, except login to the account". **Saturday and Sunday are non-trading days by default, unless a special trading day is set for that date from Master Control; a special holiday set there governs the same way** (CLK-9): no instrument download, no spot poll, no feed, no websocket subscription, no Margin Sense, no evaluation, and the algorithms' universes are not prepared. The daily login stays, both accounts, inside its window. **Weekend tasks are a future plan** ("i am thinking of adding tasks for weekends as well"), not built: until then a non-trading day does nothing else. | the operator, 2026-10-08 | **in force** (handoff §6de): `feed_window_open` asks the calendar, so the cycle parks after the login and wakes on a calendar change; since 2026-10-24 "the login" is the token fetch from 08:30 IST, every day (AUTH-3) |

## 14. Run state, switches and drains

| id | decision | since | status |
| --- | --- | --- | --- |
| RUN-1 | **The run state is derived, never stored:** `Running`, `Draining(Killed \| EntriesClosed \| Halting)` or `Stopped`, from the switches, the clock and what is open. The table is history §5d. | `9643925` onwards | in force |
| RUN-2 | `EngineRun` off stops evaluation, not the feed; `Kill` releases the feed. | history §5d | in force |
| RUN-3 | A kill over paper exposure only halts at once. | history §5d | in force |
| RUN-4 | **A drain exits every box;** overnight carry drains only the boxes expiring today. | `d264650` | in force |
| RUN-5 | Three alerts escalate if a drain has not finished: 15:30, 15:43 and 15:45. | history §5d | in force |
| RUN-6 | **One switch value, shown on both pages** (`EngineRun`, `EngineAutoStart`, `LiveTrading`). | plan §12a, §12d | in force |
| RUN-7 | **Master and spectator are the website's mode.** Spectator refuses every `/api/` change with 423; Telegram obeys the operator's id alone. | history §6k-bis | in force |

## 15. Runtime

| id | decision | since | status |
| --- | --- | --- | --- |
| RT-1 | **Two tokio runtimes of two workers, trading and background,** unpinned. Background threads run 10 nicer than the process started; no `SYS_NICE`, no real-time scheduling. | `9d2b206`; row 61 | in force |
| RT-2 | Container CPU weights (`cpu_shares`) are the operator's deploy setting. | row 61 | in force |

## 16. Journal, collector and notices

| id | decision | since | status |
| --- | --- | --- | --- |
| REC-2 | The collector projects whole days idempotently into PostgreSQL; Telegram notices go at least once, through an outbox. | row 11 | in force |
| REC-3 | Paper and live outcomes are both announced, each prefixed with its mode. | row 9 | in force |
| REC-7 | **Telegram messages are HTML,** with icons, bold headlines and figures, and folded error chains; **a message holds 4,094 characters of visible text,** the markup not counted. | row 23 in part (the operator, 2026-09-30) | in force: [Telegram notices](../completed/telegram/telegram-notices.md) §1–§3 |
| REC-8 | **Retention:** every log and audit-level record goes to PostgreSQL. Kept forever: the trade history, per-box figures (stage latencies, slippage, marks) and the charge check's results, paper and live, and every raw broker message (order-update socket and postback) during live. Everything else is kept 7 days. "Every log" includes the engine's own stdout and stderr lines. PostgreSQL is the backup; the files on disk stay as they are and are kept 7 days. | the operator, 2026-09-30 | **partly built** (handoff §6bu): migration `0004_records` (`box_figures`, `broker_message`, `charge_check`, `activity_record`); the collector copies postbacks, raw order-update messages, the activity log and the charge check into PostgreSQL; one after-hours sweep (from 15:45 IST, never in market hours, the operator 2026-10-01) prunes the 7-day tables and files; subscriptions 7 days. **Not built:** the stdout/stderr capture (§0a row 97) and marks per box (row 98); [retention plan](../completed/records/retention-and-postgres-records-plan.md) |
| REC-4 | **Paper and live are tallied apart everywhere,** never added. | history §6j | in force |
| REC-6 | Drop `0001_init`'s four empty tables. | row 10 | **in force** (`1d90d6d`, migration `0003_attempts`, handoff §6bt) |

## 17. The console

| id | decision | since | status |
| --- | --- | --- | --- |
| CON-1 | Three pages: Engine Master Control, Trade Controls, Trade Telemetry. | — | **replaced by ALG-4 on 2026-10-22** (`5a7febc`): Engine Master Control, then a tab per switched-on algorithm with its own Trade Controls and Trade Telemetry |
| CON-2 | The first profile is posted through the API; there is no About page. | rows 7, 8 | in force |
| CON-4 | Readiness and its reasons travel in the stream frame. | row 18 | **in force** (`6c552c9`, handoff §6bt) |
| CON-5 | **The redesign** (operator, 2026-09-29; step 4b, row 71), for an engine moving to sub-millisecond work: <br>• every page restructured into categorised views of each stage and its health; <br>• every figure that informs no decision removed, with no resources spent on it; <br>• Trade Controls' settings categorised; <br>• the flowchart shows the two-stage watcher and the 20-level sockets; <br>• every Trade Telemetry table shows 8 rows, then scrolls; <br>• the postback table shows parsed, readable fields instead of raw JSON. | operator 2026-09-29 | **built, 2026-09-30 to 2026-10-01, but for two pieces** ([redesign plan](../completed/console/console-redesign-plan.md) §8): <br>• its items: 1, the table, `87ac8f6` (CON-11), and 2, the parsed postbacks, `5bef85e` (CON-12), both with step 2; 3, the engine flow, `0575e59` (handoff §6bw; 12 nodes since FEED-19, CON-9); 4, the Engine page, `41d1166` (§6bx); 5, Trade Controls, `0713623` (§6by), `bdc2640` and `0c0a75c` (§6ca); 6, Trade Telemetry's tables, done with item 1, since `ScrollTable` draws the only `<table>` in `ui/src`; <br>• the operator's revisions from the console on 2026-10-01, and the fixes they prompted: the Live pipeline kept on the Engine page and the engine flow on Trade Controls only (`a8cc78f`, `e1e23e4`, `0224ae6`; §6bz, CON-9); the Limits panel counting every REST category (`7127da8`, §6cb); no label under its value (`ab71d75`); an empty opportunity table naming the gate (`b67b6f6`); settings panels holding only settings, live figures in Live evaluation's cards (`7dc3c08`, §6cc); Trade Telemetry's five busiest tables at 15 rows (`6953781`, §6cd, CON-11); the latency panel showing every measurement (`bf72aa8`); <br>• the flowchart's two-stage watcher and 20-level sockets were retired by FEED-19 (2026-10-01, `4ffb35c`); <br>• **not built:** PRE-9's per-box fill deltas and UPD-7's box-versus-broker row, placed together on 2026-10-29 as step 4c (rows 126, 127; §20) |
| CON-6 | **What stays on the console** (M1): a figure stays only if it informs a decision or a health check the operator acts on, and otherwise goes from the engine, not only from the page; a diagnostic stays only as a near-free counter, shown only when it is not zero; no percentile or formatted string is computed on the trading path. | operator 2026-09-29 | applied by step 4a (`934ae78`, `e19503f`; handoff §6bf): the 24 cuts left the engine, the three diagnostics show only when not zero (two since FEED-19, 2026-10-01, `4ffb35c`, took `deep_packets` with the depth feed), and every percentile and string is computed where the view is built; the redesign (4b) applies it to the pages |
| CON-7 | **The cuts** (M2): drop 24 published fields no one reads (the 11 capture statistics and the p50 sort behind them, `unpriced_underlyings`, `excluded_strikes`, the watcher's `coalesced`, `heartbeats`, `newest_update_age_us`, `exit_signals`, `skipped_stopped`, `entries_drained`, `committed_reservations`, the collector's `projections`, `projected_at_ms`, both `exit_charge_estimate`s); `StalenessView.oldest_at_ms` stays, because it is never published (`skip_serializing`) and is the basis of the age the console shows (corrected 2026-09-29); surface 12 (`held_overnight`, `expiring_open`, `entries_after_close_by`, `margin_unmeasured`, `margin_oldest_ms`, the mark's `profit_target`, `convergence_threshold`, `minimum_exit_net`, `closing_credit`, and `depth_unordered`, `negative_quantity`, `deep_packets` as diagnostics). | operator 2026-09-29 | in force (`934ae78`; handoff §6bf; [metrics plan](../algos/box_arbitrage/completed/telemetry/console-metrics-and-telemetry-plan.md) §4): `entries_after_close_by` is `entries_after_entry_stop` since CLK-3; `deep_packets`, the 20-level depth packet count, went with the depth feed (FEED-19, 2026-10-01, `4ffb35c`), so 11 are surfaced; **amended 2026-10-27:** `evaluation.sequence`, which the list did not name, was cut with the latency rows' `p95` and `max` and 18 more published fields nobody read, answering row 91 with the operator's "Fix all these" (`ae7c2ef`, handoff §6dl) |
| CON-8 | **The telemetry path** (M3, phase B): the trading path never takes the console's lock. It writes atomic counters and swaps `Arc`s of raw outcomes; the background runtime builds every view once per interval; the stream serialises once for every tab; measured before and after. | operator 2026-09-29 | in force (`e19503f`; handoff §6bf): relaxed atomics and writer-owned rings in one `Wire`, the watcher's pass and the executioner's report as `Arc`s on their own `watch` slots, events queued, one publisher serialising once for every tab; measured with `--telemetry-bench` before and after (`68ac8ff`, `32abcad`); rare transitions still update through the lock |
| CON-10 | **Master Control's "Arbitrage engine" panel is removed** (C2); P&L now and headroom move to the status strip. | operator 2026-09-29 | **in force** (handoff §6bx): the panel is gone; the strip shows P&L now per mode and the engine's budget and committed margin side by side, since the console computes no figure |
| CON-11 | **Every table in the console shows 8 rows, then scrolls** (C3), with a fixed header, newest first and its row count. | operator 2026-09-29 | in force (`87ac8f6`): `components/ScrollTable`, the only way a table is drawn; **amended by the operator on 2026-10-01** from the console (handoff §6cd, `6953781`): Trade Telemetry's qualifying now, open, completed and failed trades and broker postbacks show 15 rows (`TELEMETRY_ROWS`) and drop the cap while a row's detail is open, and the latency panel's table shows every measurement (`bf72aa8`); every other table keeps 8, `ScrollTable`'s default (`VISIBLE_ROWS`) |

## 18. Audits

| id | decision | since | status |
| --- | --- | --- | --- |
| AUD-1 | **A detailed, comprehensive audit before any deploy past `0.1.1-dev.329`.** The candidate is cut after step 3 (the operator, 2026-09-30, replacing "after step 2"), and the audit reads `main` at step 3's final commit; the deploy criteria are the plan's §6; the paper day is the candidate's first day on `algo_engine` with Live off and the rollback ready; `cargo audit` and `npm audit` run. | operator 2026-09-29 (D1–D4); D1 again 2026-09-30 | **the planning agent's audit closed at the candidate, 2026-09-30** ([report](../reports/2026-09-30/pre-deploy-audit.md)): rustls bumped for RUSTSEC-2026-0285, the rest accepted or open there; the paper day (D3) and the operator's review remain; [plan](../completed/audits/pre-deploy-audit-plan.md) |
| AUD-2 | A Rust system-design audit (the operator's prompt, `docs/prompts/RUST_AUDIT.md`) and an API audit, held until the engine settles. | operator 2026-09-29 | held |

## 20. Build order

**Approved by the operator on 2026-09-29.** A step's detail is in its plan; the handover for the
next step is written after the operator and the planning agent have reviewed the last one.

| step | what | plan | state |
| --- | --- | --- | --- |
| 0 | the core split, priority not pinning (RT-1) | [completed/depth](../algos/box_arbitrage/completed/depth/twenty-level-depth-and-core-split-plan.md) §6 | built, `9d2b206` |
| 1 | the websocket budget with its review fixes and dynamic depth sockets (FEED-7, FEED-10), the order-update socket always on while live (UPD-3), the main feed's immediate recovery (FEED-14), failover (FEED-9), the depth probe (FEED-11) | sockets plan §3; §7 | **built** (`c607b36`, `ccd91b8`, `b5b252a`, `6706870`, `4de65ec`, `1d92bc6`, `b4b7ae8`, `46e46da`, `d2f5d6d`, `aac0ea7`); handoff §6ah to §6an; **the depth parts retired by FEED-19** (2026-10-01, `4ffb35c`): FEED-7's depth pool, FEED-9, FEED-10 and FEED-11; UPD-3 and FEED-14 stay, and the budget counts the main feed and the order-update socket (FEED-15) |
| 2 | **spots by REST and the capacity guard (FEED-16, FEED-17), first, since no real session can start without them**; broker-update bypass (PRE-5), late fill (ENT-7), limit drains (ORD-1), unwind alert (EXT-5), the day's close (CLK-3 to CLK-5), the charge check (CHG-4), multiple boxes per underlying (EVAL-12), the 8-row tables (CON-11) and parsed postbacks (CON-12) | hedge-first plan §9 step 1; [session-close plan](../algos/box_arbitrage/completed/execution/session-close-and-charges-reconciliation-plan.md); [multiple-boxes plan](../algos/box_arbitrage/completed/pipeline/multiple-boxes-per-underlying-plan.md) | **built, 2026-09-30; review pending** (the operator and the planning agent), split with the planning agent (`completed/handovers/step-2-resume.md` §9): item 0, the probe's fixes and monotonic windows (`0df7a45`, `74541cd`; handoff §6ao); item 0b, FEED-16 and FEED-17 (`01c2883`, `f1beea6`, `40cf5e5`, `7486f49`; §6ap); item 1, PRE-5 (`f0af385`; §6aq); item 2, ENT-7 (`4ba7762`; §6ar); item 6, EVAL-12 (`4d1461d`; §6av); by the planning agent, item 3, ORD-1 (`1f17775`; §6as), item 4, EXT-5 (`7f996f5`; §6at), item 5, CLK-3 to CLK-5 (`b79a892`; §6au), item 7, CHG-4 (`3ab1d1d`; §6aw), item 8, CON-11 (`87ac8f6`; §6ax), item 9, CON-12 (`5bef85e`; §6ay), and its audit fixes (§6az); the pre-deploy audit so far is `docs/reports/2026-09-30/pre-deploy-audit.md` |
| 3 | hedge-first entries (ENT-2) with the partial-entry fail-safe (ENT-6) | hedge-first plan §2; [partial-entry plan](../algos/box_arbitrage/completed/execution/partial-entry-retry-and-loss-failsafe-plan.md) | **built, 2026-09-30; review pending** (the operator and the planning agent), split in `completed/handovers/step-3-handover.md`: by the planning agent, the core `dcbe600` and P1 `dc45cfb` (handoff §6ba), P2 and P3 `db3aaee` and ENT-9 `11b0f8f` (§6bb); by the build agent, F1 the fail-safe `6d02930` (§6bc), F2 the retry floor and named rewinds `15254a9`, F3 the wait through a Quote pause `71feb70` (§6bd). **The candidate is cut after step 3** (AUD-1) |
| 4a | the telemetry path and the cuts (CON-8, CON-7) | [metrics plan](../algos/box_arbitrage/completed/telemetry/console-metrics-and-telemetry-plan.md) §4, §5 | **built, 2026-09-30; review pending** (the planning agent): the benchmark `68ac8ff`, `32abcad`; the cuts `934ae78`; the telemetry path `e19503f`; handoff §6bf |
| 4 | the two depth metrics (FEED-12), the depth feed's health figures (FEED-13), and the delta record (PRE-9) | sockets plan §4, §5; FEED-13's plan | **built, 2026-09-30:** FEED-13 `d66b734` (§6bg); FEED-12 metric 1 `4289141` and metric 2 `0d975a2` (§6bj), metric 2 finished by the planning agent after the build agent's credits ran out; review pending; **FEED-12 and FEED-13 retired by FEED-19** (2026-10-01, `4ffb35c`), with the first-book time stage 2's card was to show; **PRE-9 partly built** (`f35bed2`, §6bq), its remainder under PRE-9 and in step 4c |
| 4b | the console redesign (CON-5, CON-6, CON-9, CON-10) | [redesign plan](../completed/console/console-redesign-plan.md) | **built, 2026-09-30 to 2026-10-01, but for PRE-9's per-box fill deltas and UPD-7's row, step 4c since 2026-10-29 (rows 126, 127); review pending:** items 1 and 2 with step 2 (`87ac8f6`, `5bef85e`), items 3 to 5 by the planning agent (`0575e59`, `41d1166`, `0713623`, `bdc2640`, `0c0a75c`; handoff §6bw to §6by, §6ca), item 6 done with item 1, and the operator's revisions (§6bz to §6cd); CON-5 names each commit |
| 5 | exits to the entry's standard (EXT-6, EXT-7), partial exits, the shared quote poll (PRE-8) with the promotion quote (PRE-7) | [hedge-first plan](../algos/box_arbitrage/completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md) §3–§5; the quote plan §3, §4 | **built, 2026-09-30 and 2026-10-01, by the planning agent:** hedge-first exits and unwinds (`bd59e18`, §6bk), EXT-7 (`de3e3e0`, `1bb5875`, `e303056`; §6bl to §6bn), the pre-quote and PRE-8's poll (`13c830c`, §6bo), PRE-7 (`0005f90`, §6bp); review pending; **PRE-7 and EXT-7's 20-level exit walk (`e303056`) retired by FEED-19** (2026-10-01, `4ffb35c`) |
| 6 | Margin Sense's share and batches, the selector's minimum, F, the gap record (MRG-8 to MRG-10, UNI-4) | margin plan | MRG-8 and UNI-4 **built by the planning agent** (`6632dc1`, handoff §6bi), review pending; UNI-4's figure shown (`53c5be5`); MRG-9 and MRG-10 **built by the planning agent** (`5101c03`, handoff §6bs); **step 6 built**, review pending; **reduced on 2026-10-01** by the planning agent's live fix after Dhan's 429s (`286abc6`, handoff §6bv): Margin Sense's share and batch are 8, not 16 (MRG-8), so UNI-4's cover divides by 8; **decided so by the operator on 2026-10-29** (rows 100 and 129): 8 until a measured session and the operator's figure, and UNI-4 dividing by Margin Sense's batch, whatever it is |
| 7 | the 20-level evaluation decides (EVAL-9 step 2), and the quote-before-orders switch (PRE-6, EVAL-9 step 3) | sockets plan §6; the quote plan §5 | **retired whole by FEED-19** (2026-10-01, `4ffb35c`; §21): step 2 had been built on 2026-09-30 by the planning agent (`387d4b0`, handoff §6bh; its Trade Controls switch `53c5be5`), and PRE-6's switch after it (`0c1e0cf`, §6br) |
| 8 | housekeeping (ENT-8, ENT-10, REC-5, REC-6, CON-4), and retention with PostgreSQL records (REC-8, placed here by the operator 2026-09-30) | hedge-first plan §9 step 5; [retention plan](../completed/records/retention-and-postgres-records-plan.md) | **built** but REC-8's stdout capture and marks (§0a rows 97, 98): ENT-8, ENT-10, REC-5, REC-6, CON-4 (handoff §6bt), REC-8 (§6bu) |
| A | the algorithm panel with box arbitrage alone: its on switch and paper \| live pair, the routes, the per-algorithm authority, the navigation (ALG-4, ALG-7, ALG-12 to ALG-15); the operator's "go ahead with step A" | [step A plan](../completed/algorithms/algorithm-panel-step-a-plan.md) | **built 2026-10-22** (`5c661ef`, `b73f800`, `90dfd0a`, `5a7febc`, `a8b99f2`; docs `dbc3fec`); handoff §6dg; ALG-15's layout is for the operator's review |
| B | the Dhan library's boundary inside the crate, with its guard test, then its own workspace crate (ALG-2) | [collection plan](next/algorithm-collection-plan.md) §3, §7 | **approved by the operator on 2026-10-29** (ALG-16, row 125), **not started:** it starts only once the token fetch is deployed and a paper day passes, and the operator says when that holds |
| 4c | box arbitrage's telemetry deltas, built together: PRE-9's remainder (per box, live only, on Trade Telemetry: each leg's price on Dhan's quote and on the 5-level feed, Dhan's fill, the deltas quote−fill and 5-level−fill, realised net against each source's predicted net) and UPD-7's live-only box-versus-broker delta | [quote plan](../algos/box_arbitrage/completed/pipeline/quote-authority-promotion-and-deltas-plan.md) §6, but for what PRE-9 dropped; UPD-7 in [box arbitrage's decisions](../algos/box_arbitrage/decisions.md) | **decided 2026-10-29, not built, not started:** after B (rows 126 and 127) and before C (ALG-16) |
| C | the engine's arbitration: the joined subscription and its routing (ALG-3), the pacer's shares per algorithm, the order owner tag and the update fan-out, one algorithm live at a time | [collection plan](next/algorithm-collection-plan.md) §2, §5, §7 | **approved by the operator on 2026-10-29, after B and 4c** (ALG-16, row 125), **not started:** the same precondition as B; its open questions are rows 110 to 113 |

Placed on 2026-09-29 (row 71): UPD-3 in step 1, FEED-13 in step 4, CON-5 as step 4b; EVAL-12 in
step 2. **Step 4a is built before step 4** (F1, operator 2026-09-30), so the depth metrics and
health figures are born on the telemetry path rather than moved onto it later. AUD-1 follows the last step the operator wants deployed.
**The collection plan's steps B and C joined this order on 2026-10-29, in that order** (ALG-16,
row 125), **and box arbitrage's step 4c goes between them** (rows 126 and 127). The operator, that
afternoon: "The order is: deploy the token fetch, then a paper day, then B, then 4c, then C." "C is
only needed before a second algorithm trades. 4c gives live evidence (quote against fill) that box
arbitrage needs now." The deploy and the paper day are the operator's preconditions, not build
steps: an agent never deploys (SAF-2), and only the operator says when each has happened. Until
then B does not start, and 4c and C wait behind it. **The collection plan's steps D and E**
([its §7](next/algorithm-collection-plan.md#7-the-build-order-b-and-c-approved-d-and-e-proposed):
IV blast on paper, then live) **stay a proposal, outside this order,** blocked by ALG-9 and rows
114, 115 and 117.

## 21. Replaced

Decisions that no longer stand, with what replaced them. Kept so a stale reading can be recognised.
What FEED-19 replaced, dated 2026-10-01 below, left the group files on 2026-10-27, one row for each
decision, each part of a row amended in place, each §19 setting and each §22 fact. Their full text
stays readable with `git show 5a7f70d:<path>`; FEED-18's, removed with FEED-19 itself, with
`git show 4ffb35c^:docs/plans/decisions.md`.

| was | replaced by | when |
| --- | --- | --- |
| §12b's "refuse every `Command`" when stopping | a drain (RUN-1) | 2026-09-23, `9643925` |
| the static IP assertion | removed; do not reinstate unasked | 2026-09-23, `93504e7` |
| margin keyed by prices, then by width class | exact box at the touch (MRG-2) | 2026-09-24 to 25, `51fd6e3`, `4d9fd17` |
| a box missing from the margin table passes the filter | an unmeasured box blocks (MRG-1) | 2026-09-25 |
| `immediate_partial_unwind` and time-gated settings | the poll and rewind shares (ENT-4) | 2026-09-25, `49850f2` |
| `--order-wire` and a hand-placed order | removed; the first live session is the capture | 2026-09-25, `1108fe0` |
| a margin pad starting at 120% | the pad at 100, the option kept | 2026-09-29 |
| an entry sent on Margin Sense's estimate when the exact margin fails | refused and held (MRG-4) | 2026-09-28, `7886cf8` |
| the `telegram_control` switch, master and spectator as Telegram modes | the website's mode (RUN-7) | 2026-09-26 |
| Margin Sense taking 18 of 20 calls | 16 of 20 (MRG-8) | 2026-09-29 |
| buy-first dispatch as the entry order | hedge-first (ENT-2), `dcbe600` | 2026-09-29, built 2026-09-30 |
| buy-first dispatch for exits and unwinds | hedge-first in every phase (EXT-6), `bd59e18` | 2026-09-30 |
| EXT-0, box arbitrage's: a partial exit settles only when every closing leg filled in full; otherwise the box moves to `NeedsIntervention` and the watcher unwinds what is left, all or none, in no set order (its text: `git show 5a7f70d:docs/algos/box_arbitrage/decisions.md`) | EXT-6 (`bd59e18`) with EXT-8's cover order (2026-10-02): the remainder is completed through the residual unwind, buy-backs before sells. The mechanism stays: `finish_exit` (`execution/driver/finish.rs`) still settles a box only on full fills, so EXT-8's "through the unwind (EXT-0, EXT-4)" still reads true | 2026-09-30, `bd59e18`; left box arbitrage's file on 2026-10-27 |
| a MARKET drain for index options | a limit (ORD-1), `1f17775` | 2026-09-29, built 2026-09-30 |
| the order-update socket's lifetime tied to the watcher | always connected while live (UPD-3), once built | 2026-09-29 |
| FEED-2: Dhan's 20-level book kept apart from the 5-level book, never merged, so stage 2 was an independent read | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-3: open boxes' legs always on the depth feed, a mark and its exit signal on 20 levels when all four legs were live | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-4: boxes near the gate put on the depth feed before they qualified, ranked open, qualifying, then near, lingering `near_linger_ms` | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-5: no blue/green depth sockets; a subscription change on an open socket left the other contracts streaming | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-6: contracts stayed on their socket, a list change sent as a subscribe or unsubscribe message on the open socket | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-7: Dhan's five counted with a depth pool: the main feed and two base depth sockets fixed, the order-update socket in live, dynamic depth sockets in the free slots, giving way to the main feed and the order-update socket | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-8: any 805 gave up one depth socket for the session | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-9: failover, a dropped depth socket's open-box legs moved to a live socket at once | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-10: the two base depth sockets warm, open with the main feed and kept open when empty | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-11: `--depth-probe`, the operator's websocket diagnostic for rows 58 and 66, stopping at the first 805 | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-12: two metrics on Trade Controls, the depth feed real time against the main feed, and the 20-level book against Dhan's quote | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-13: the depth feed's latency and health figures, per socket | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| FEED-18: the 20-level websocket as the operator's switch (`watcher.twenty_level_feed`); off, stage 1 decided alone and open boxes rode the quote poll | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| EVAL-7's stage 2: a stage-1 pass walked again on four 20-level books, behind `twenty_level_confirmation`; stage 1 stays, as the Watcher | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| EVAL-9: trusting the 20-level book in three steps, confirmation on, the 20-level evaluation deciding (`twenty_level_decides`), then entries without Dhan's quote | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| PRE-6's switch: `execution.quote_before_orders`, off sending a 20-level-decided entry without a quote; the quote before every order stays | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| PRE-7: the quote at promotion (`watcher.quote_before_depth`), a near or qualifying box priced at Dhan's quote before its legs went on the 20-level socket | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| PRE-8's promotions rider: the boxes awaiting promotion riding the shared quote poll; the poll stays | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| PRE-9's 20-level arm: the 20-level book as a third source, its deltas to the quote and the fills, and the boxes only it passed followed for their bias; the feed, the quote and the fills stay | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| EXT-7's 20-level exit walk (`watcher.twenty_level_exits`, `e303056`): the cover and limits past Dhan's five levels on each leg's 20-level book; the cover within the five stays | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| CON-7's `deep_packets` diagnostic: the 20-level depth packet count, shown only when not zero until the Engine page's redesign dropped its row (`41d1166`), still published until FEED-19; `depth_unordered` and `negative_quantity` stay | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §19's quote at promotion and quote before orders, both on | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §19's 20-level exit walk, off | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §19's near linger, 3,000 ms, set with the near share | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §19's depth sockets: two fixed, the pool growing into the free slots, the third at 24 boxes, at most three in live and four in paper | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §22's fact that Dhan's depth packet header carries a sequence number Dhan labels "to be ignored" | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| §22's fact that the 20-level book was live once both its sides arrived on its own depth socket's connection, not in the main feed's generation (FEED-14, `4de65ec`) | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01, `4ffb35c` |
| exits marked on the 5-level feed or the 20-level book | every mark and merit or manual exit on Dhan's quote poll (FEED-19) | 2026-10-01 |
| pinning runtimes to cores | priority (RT-1) | 2026-09-29, `9d2b206` |
| blue/green depth sockets | warm, sticky sockets with failover (FEED-5, FEED-9, FEED-10) | 2026-09-29 |
| two depth sockets during live trading | the budget of five (FEED-7) | 2026-09-29 |
| three depth sockets, always | two fixed, the rest dynamic within the free slots (FEED-7) | 2026-09-29 |
| spots on the main feed | spots by REST, riding the quote calls (FEED-16) | 2026-09-30 |
| a main-feed reconnect after 5 s, doubling to 300 s | immediate, with 1, 2, then 5 s only after a failed attempt, in market hours (FEED-14) | 2026-09-29 |
| reconnect the main feed anyway after 2 s if a depth socket will not confirm its close | never a sixth; the depth pool gives way, else the feed waits the window (row 70) | 2026-09-29 |
| warm sockets in step 4 | the base two warm, in step 1 (FEED-10) | 2026-09-29 |
| a 15:00 close | 15:10 entry stop, 15:20 close (CLK-3) | 2026-09-29 |
| the candidate cut after step 2, step 3 audited on its own before it deploys | the candidate includes step 3, audited with it at its final commit (AUD-1) | 2026-09-30 |
| an exit walk past five levels only while the 20-level book's first five levels agree with Dhan's quote (row 74) | the 20-level exit walk, a switch loaded off, on the 20-level book alone (EXT-7), `e303056` | 2026-10-01 |
| "if the 20-level book proves reliable, the quote gate and the quote polling of open boxes can go" (PRE-6, open) | the quote at promotion stays (PRE-7), the quote before orders goes only by a switch (PRE-6), on the evidence of the deltas (PRE-9) | 2026-10-01 |
| metric 2 as exact-match counts between the 20-level book and the quote | the delta record (PRE-9) | 2026-10-01 |
| PRE-9's winner, box arbitrage's: the source with the smaller delta to the fills and the more profitable trades among its yeses wins; with it the 20-level source and the bias follow-up, which FEED-19 had already retired (above), leave PRE-9's text too. The 2026-10-01 text: `git show 89ea08b:docs/algos/box_arbitrage/decisions.md` | PRE-9's remainder as the operator stated it: per box, live only, on Trade Telemetry, each leg's price on Dhan's quote and on the 5-level feed, Dhan's fill, the deltas quote−fill and 5-level−fill, and realised net against each source's predicted net; step 4c with UPD-7 (§20) | 2026-10-29, the operator answering row 126: "The 20-level source, the 'winner' and the bias follow-up are dropped" |
| MRG-8's share as decided on 2026-09-29 (row 54), box arbitrage's: Margin Sense takes 16 of Dhan's 20 Non-trading calls a second (3 kept for exact margins, fund reads and login, 1 free), in batches of up to 16, at least 1.1 s apart | 8 a second, rising only after a measured session, by a figure the operator sets (MRG-8) | 2026-10-01, `286abc6`: cut to 8 by the planning agent's live fix, after 16 drew 21 HTTP 429s from Dhan in 15 minutes; 2026-10-29, the operator answering rows 100 and 129: "Margin Sense stays at 8 calls a second" |
| UNI-4's fixed divisor, box arbitrage's: the selector's minimum interval as ⌈boxes a re-centre adds ÷ 16⌉ × 1.1 s (row 43) | ⌈boxes a re-centre adds ÷ Margin Sense's batch⌉ × 1.1 s, whatever the batch is (UNI-4) | 2026-10-29, the operator answering rows 100 and 129: "the divisor is Margin Sense's batch, whatever it is, not a fixed 16". The code's cover had followed the batch since `6632dc1` built both at 16, so it has divided by 8 since `286abc6` |

## 22. Facts that look wrong, and are not

Do not "fix" these.

- `TICK_SIZE` in Dhan's detailed master is in **paise**, while `STRIKE_PRICE` is in rupees.
  Converting the tick to rupees would silently round every limit to five rupees.
- STT on an option sale is 0.15% from 2026-04-01 (Finance Act 2026).
- `Event` is externally tagged, because serde's internally tagged enums and `flatten` cannot
  carry `i128`.
- Every entry, exit and unwind is hedge-first (ENT-2 `dcbe600`, EXT-6 `bd59e18`): its sells wait
  for every buy of the same attempt to fill. Buy-first now only orders legs sent together.
- `retry_percent` > `confirmation_poll_percent` > `rewind_percent` is required by validation.
- `averageTradedPrice` is a decimal, whatever Dhan's table says; `availabelBalance` is Dhan's own
  spelling.
