# docs

Only documents that describe this project as it is, or that it was verified against, live here.
[`README.md`](../README.md) governs the rules, how to prepare context, and how these documents are
kept (rule 18: update them after every change lands). For the project itself,
[decisions.md](plans/decisions.md) comes first, then the handoff, the `git log` bodies, the plan,
`completed/` and `manual/`.

**The project is a collection of algorithms on Dhan** (ALG-1), and the documents are grouped the
same way (ALG-6, 2026-10-05): what every algorithm shares, the Dhan library, and one folder per
algorithm. The design is the [collection plan](plans/next/algorithm-collection-plan.md).

| folder | group | status | holds |
| --- | --- | --- | --- |
| [plans/](#plans--active) | the project | **active** | the engine's living authorities (decisions with the map of every group's file, the handoff, the plan with the engine's open questions), and `next/` for the engine's work decided but not built |
| [manual/](#manual--the-engine-as-operated) | the project | **current** | how the engine is run, configured, deployed, reached and laid out; kept in step with the code |
| [completed/](#completed--built) | the project | **built** | the build record (`history/`, `build-log/`, `handovers/`), the engine's built specs (Telegram, the algorithm panel, the console redesign, retention, the pre-deploy audit), the superseded handoff |
| [reports/](#reports--engine-wide-release-checks) | the project | findings | the engine-wide release checks; an algorithm's server findings are in its own folder |
| [dhan/](dhan/README.md) | **the Dhan library** | reference, built | its decisions, questions and build log, the Dhan token from the broker login service, its API's facts (orders, the feed, the option chain), the pacer's built specs |
| [algos/](algos/README.md) | **the algorithms** | per algorithm | [box arbitrage](algos/box_arbitrage/README.md) (built) and [IV blast](algos/iv_blast/README.md) (a plan only), each with its own `decisions.md`, `questions.md`, `build-log.md`, `next/`, `completed/`, `reference/` and `reports/` |

**Moving a document.** When a plan in a `next/` folder is built, `git mv` it to the same group's
`completed/<topic>/`, update its status line and the index that lists it (this file, `dhan/README.md`
or the algorithm's front page), and name the commits in the handoff. The operator's `prompts/`
folder is untracked and ignored (2026-10-27), and is not part of this index.

## plans/ — active

The engine's living authorities. **Split by group on 2026-10-08** (ALG-6): the engine's
decisions stay here and hold the map of every group's file; the Dhan library's and each
algorithm's decisions, open questions and build log are in their own folders
([dhan/](dhan/README.md), [algos/](algos/README.md)). The paths here are cited throughout
`CLAUDE.md` and the commit history, so they do not move. On 2026-09-29 the handoff and
the plan were archived word for word in [completed/history/](#completed--built) and cut down to
what is current, and the decisions were locked in one place.

| document | what it is for |
| --- | --- |
| [decisions.md](plans/decisions.md) | **What is decided, locked, for the engine and the project,** and **the map of every group's decisions file** (§0 the collection, ALG-1 to ALG-16). Every row keeps its id and section number across the split: the Dhan library's rows are in [dhan/decisions.md](dhan/decisions.md), box arbitrage's (with §19, the operator's values) in [algos/box_arbitrage/decisions.md](algos/box_arbitrage/decisions.md). Here: safety, the clock's edges, run state, runtime, collector, the console's shell, audits, the build order (§20), decisions replaced (§21) and facts that look wrong (§22). Read whole at the start of every session, then the group's file. |
| [phases-5-to-8-handoff.md](plans/phases-5-to-8-handoff.md) | **What is built.** The build log of the steps not yet moved (from §6ce), what is open (§10), the traps (§11), conventions and reporting. Its §6 table says where every closed step's sections went (`completed/build-log/`, numbers unchanged). |
| [depth-aware-watcher-executioner-and-live-console.md](plans/depth-aware-watcher-executioner-and-live-console.md) | **The plan:** the engine's open questions (§0a; each group's are in its own `questions.md`), switch authority (§12a, §12d) and the phase gates (§18). |
| `plans/assets/` | The operator's blueprint (`Pasted image.png`, a skeleton only, never built from) and the trade-controls drawing the plan's §1 cites. |

### plans/next/ — the engine's, decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [algorithm-collection-plan.md](plans/next/algorithm-collection-plan.md) | **decided 2026-10-05, 2026-10-08 and 2026-10-29 (ALG-1 to ALG-14 and ALG-16, and ALG-15 the planning agent's design for the operator's review); built so far: the kill switch above everything (ALG-8, `d5b8913`), the documents' grouping (ALG-6) and step A, the algorithm panel (2026-10-22, handoff §6dg); steps B and C approved into decisions §20 on 2026-10-29 (ALG-16), box arbitrage's step 4c between them, none started until the token fetch is deployed and a paper day passes; D and E a proposal** | The collection: the Dhan library, the engine and the algorithms; the library's cut file by file; the algorithm panel on Master Control and the pages its switches make; how Dhan's shared limits, the account's money and the feed are split; where the documents go; the build order, B and C approved, D and E proposed. Open: plan §0a rows 110 to 113 and 122, and IV blast's 114, 115 and 117. |
| [audits-and-redesign-roadmap.md](plans/next/audits-and-redesign-roadmap.md) | **proposed 2026-09-29; A done, B and C built (CON-6 to CON-8, steps 4a and 4b, C but for step 4c, rows 126 and 127); D, the planning agent's audit, closed at the candidate, the paper day and the operator's review left (AUD-1); E held (AUD-2)** | The phases: A the metrics inventory, B the telemetry path, C the console redesign, D the pre-deploy audit (AUD-1), E the later audits (AUD-2); how each runs and where it sits against the build. |

Box arbitrage's plans moved to [its own next/](algos/box_arbitrage/README.md#next--decided-or-open-not-built)
on 2026-10-05. On 2026-10-27 the four engine plans and the five of box arbitrage that were built or
superseded moved to their group's `completed/` ([the table below](#moved-on-2026-10-27)).

## manual/ — the engine as operated

Moved out of `README.md` on 2026-09-28, which kept only the rules. Every change to a route, an
environment variable, a command, a deployment step or a module path updates these in the same
change. `authentication.md` moved to [dhan/](dhan/README.md) on 2026-10-05 and became `token.md` on 2026-10-24, when the engine's own login was removed.

| document | what it covers |
| --- | --- |
| [running-and-configuration.md](manual/running-and-configuration.md) | Starting the engine and its diagnostics (`--box-math`, `--paper-box`, `--box-scan`, `--telemetry-bench`, `--order-reads`), the toolchain, `.env`, Dhan's websockets, and the instrument master. |
| [containers-and-deployment.md](manual/containers-and-deployment.md) | The image and volume, the two hosts and their selectors, the release pipeline, and the public site. |
| [console-and-http.md](manual/console-and-http.md) | Every HTTP route, health and readiness, the stream envelope, access control at the edge, and building and checking the console. |
| [layout-and-tests.md](manual/layout-and-tests.md) | What lives where since the 2026-09-26 module move, and where tests live. |

## completed/ — built

The work each describes is in the code, or the record of how it got there. Built specs that belong
to one algorithm or to the Dhan library are in that group's own `completed/`.

**history/**, archived 2026-09-29 and never rewritten. Its links point at the paths of the day;
the tables below map the ones that moved since ([2026-10-27](#moved-on-2026-10-27), [2026-10-05](#moved-on-2026-10-05)).

| document | what it covers |
| --- | --- |
| [handoff-to-2026-09-29.md](completed/history/handoff-to-2026-09-29.md) | The whole handoff as it stood at `c607b36`: the working agreement, the phase record, §5a (why a paper abort releases margin), §5d (the run state and drains), §5e (Dhan's types), §6 (margin) and the dated log §6a–§6ad. "History §N" in `CLAUDE.md` and `decisions.md` means this file. |
| [master-plan-to-2026-09-29.md](completed/history/master-plan-to-2026-09-29.md) | The whole master plan as it stood at `c607b36`: the design of 2026-09-22 (§1–§20), the switch analysis (§12b, §12c) and every answered §0a row, numbers unchanged. |

**telegram/**, the engine's:

| document | what it covers |
| --- | --- |
| [telegram-notices.md](completed/telegram/telegram-notices.md) | Telegram's limits and where they are enforced, the pacer and batching, the message shape, and the catalogue of which events notify. |
| [telegram-control.md](completed/telegram/telegram-control.md) | Inbound Telegram commands: master and spectator, operator-id authority, and the TOTP gate on commands that add risk. Decided and built 2026-09-26 (handoff §6k). |

**algorithms/**, the engine's side of the collection:

| document | what it covers |
| --- | --- |
| [algorithm-panel-step-a-plan.md](completed/algorithms/algorithm-panel-step-a-plan.md) | Step A of the collection plan, **built 2026-10-22** (handoff §6dg): the Algorithms panel with box arbitrage alone, an on switch and a paper \| live pair, the per-algorithm authority, the routes, the navigation. §7 records how the five commits differ from the eight planned. |

**console/**, the engine's console:

| document | what it covers |
| --- | --- |
| [console-redesign-plan.md](completed/console/console-redesign-plan.md) | **Built 2026-09-30 to 2026-10-01 as step 4b, but for step 4c, rows 126 and 127** (CON-5 names each commit; handoff §6bw to §6cd). The redesign (CON-5): rules for every page; the Engine page by stage with a status strip; Trade Controls' settings in eight groups in flow order; Trade Telemetry's tables capped at 8 rows and its postbacks parsed; the engine flow in three lanes with both watcher stages and Dhan's websockets; where every panel goes; the build as step 4b. |

**records/**:

| document | what it covers |
| --- | --- |
| [retention-and-postgres-records-plan.md](completed/records/retention-and-postgres-records-plan.md) | **Built 2026-10-01 in `497704d` (REC-8, handoff §6bu), but for rows 97 and 98; row 99 open.** What goes to PostgreSQL and how long it stays: the trade history, per-box figures, charge checks and live broker messages forever, the rest 7 days; where each record stands today, the gaps, a build sketch and three open questions. |

**audits/**:

| document | what it covers |
| --- | --- |
| [pre-deploy-audit-plan.md](completed/audits/pre-deploy-audit-plan.md) | **Phase D (AUD-1): the planning agent's audit closed at the step-3 candidate, 2026-09-30 (`130d4fe`); the paper day and the operator's review are the operator's.** The audit before any deploy past `0.1.1-dev.329` (AUD-1): the freeze, ten areas each checked against every decision in force, what is run (the sweep, the diagnostics, the operator's probe, a paper day), the reports it produces, proposed deploy criteria, and why going live is a separate list. |

**superseded/**

| document | what it covers |
| --- | --- |
| [phases-2-to-8-handoff.md](completed/superseded/phases-2-to-8-handoff.md) | Superseded by the Phases 5 to 8 handoff, except §2 (decisions) and §4 (the console specification). |

**build-log/**, a closed step's handoff sections, moved word for word with their numbers unchanged
(2026-09-30 and 2026-10-27); read one only when your task touches that step:

| document | what it covers |
| --- | --- |
| [step-1-2026-09-29.md](completed/build-log/step-1-2026-09-29.md) | §6ae–§6an: the websocket budget and its review fixes, the order-update socket, the main feed's recovery, dynamic depth sockets, the give-way reconnect, the depth probe; the docs restructure and the decisions of 2026-09-29. |
| [step-2-2026-09-30.md](completed/build-log/step-2-2026-09-30.md) | §6ao–§6az: the probe's fixes, spots by REST and the capacity guard, the broker-update bypass, the late fill, limit drains, the dead-unwind alert, the day's close, multiple boxes per underlying, the charge check, the 8-row tables, parsed postbacks, the audit fixes. |
| [step-3-2026-09-30.md](completed/build-log/step-3-2026-09-30.md) | §6ba–§6be: hedge-first entries, the drain and restart rewinds, the loss fail-safe, the retry floor and named rewinds, Quote pauses, the Telegram notices. |
| [steps-4a-to-8-2026-10-01.md](completed/build-log/steps-4a-to-8-2026-10-01.md) | §6bf–§6bv, moved 2026-10-27: the telemetry path and the cuts, the depth feed's health and trust metrics, the 20-level book deciding, Margin Sense in batches and the selector's minimum, hedge-first exits and the exit's depth cover, the shared quote poll, the quote at promotion, the delta record, the quote-before-orders switch, the exact margin beside its estimate, step 8's housekeeping and retention, Margin Sense back to 8. |
| [step-4b-2026-10-01.md](completed/build-log/step-4b-2026-10-01.md) | §6bw–§6cd, moved 2026-10-27: the console redesign (the engine flow in three lanes, the Engine page by stage, live evaluation in cards, Trade Controls in eight groups) and the operator's revisions (the Live pipeline, the Limits panel, settings against live figures, 15-row telemetry tables). |

**handovers/**, the working handovers of closed steps, kept as written:

| document | what it covers |
| --- | --- |
| [step-2-resume.md](completed/handovers/step-2-resume.md) | Step 2's handover: what was built when, the task text for items 1 to 9, the split between the build agent and the planning agent (§9), and the prompt that resumed the build agent. |
| [step-3-handover.md](completed/handovers/step-3-handover.md) | Step 3's handover, shared by both agents: the split (the hedge-first core and P1 to P3, F1 to F3), how work landed on `main`, the docs numbering, and the planning agent's resume notes (§8). |
| [steps-4-to-7-handover.md](completed/handovers/steps-4-to-7-handover.md) | Steps 4a to 7's handover, 2026-09-30 evening; the steps were built by 2026-10-01 (review pending, decisions §20) and it moved here on 2026-10-27. The build agent's run through steps 4a, 4, 4b, 5, 6 and 7, re-split by the operator that evening (step 7, MRG-8 and UNI-4 to the planning agent; its §3): the tagged candidate that stays safe, what to load, each step with its plan's sections and the traps found tonight, how work lands, the docs numbering (§6bf on, §0a rows 91 to 119), and the prompt. |

## reports/ — engine-wide release checks

What was checked on `main` or a server before a release, one folder per day, newest first. A report
is never rewritten. An algorithm's findings from a trading session are in its own `reports/`.

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-01 | [pre-open-verification.md](reports/2026-10-01/pre-open-verification.md) | Written by the planning agent at 08:00 IST for the operator before the day's export and deploy: what `main` carried and what was verified. Not indexed before 2026-10-05. |
| 2026-09-30 | [pre-deploy-audit.md](reports/2026-09-30/pre-deploy-audit.md) | Closed at the step-3 candidate, by the planning agent: its reviews of the build agent's step-2 commits, the audit's findings so far (A1 postbacks, R1 false disconnects, L1 the slot lookup, all fixed), the areas read (access and secrets, operations after the server's resize, the maths) and what is left before the deploy (AUD-1). |

## Moved on 2026-10-27

The plans in a `next/` folder that were built, or built and then retired by FEED-19, moved with
`git mv` to their group's `completed/<topic>/`, each with its status line set to its commits
(handoff §6dn). The archive, the reports and the commit bodies keep the old paths; read them
through this table. The five `docs/algos/box_arbitrage/next/` paths in the 2026-10-05 table moved
again here.

| old path | new path |
| --- | --- |
| `docs/plans/next/steps-4-to-7-handover.md` | `docs/completed/handovers/steps-4-to-7-handover.md` |
| `docs/plans/next/retention-and-postgres-records-plan.md` | `docs/completed/records/retention-and-postgres-records-plan.md` |
| `docs/plans/next/console-redesign-plan.md` | `docs/completed/console/console-redesign-plan.md` |
| `docs/plans/next/pre-deploy-audit-plan.md` | `docs/completed/audits/pre-deploy-audit-plan.md` |
| `docs/algos/box_arbitrage/next/cover-led-legging-and-requote-plan.md` | `docs/algos/box_arbitrage/completed/execution/cover-led-legging-and-requote-plan.md` |
| `docs/algos/box_arbitrage/next/depth-feed-health-plan.md` | `docs/algos/box_arbitrage/completed/depth/depth-feed-health-plan.md` |
| `docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md` | `docs/algos/box_arbitrage/completed/depth/twenty-level-sockets-metrics-and-trust-plan.md` |
| `docs/algos/box_arbitrage/next/stage-one-quote-path-and-runtime-flow.md` | `docs/algos/box_arbitrage/completed/pipeline/stage-one-quote-path-and-runtime-flow.md` |
| `docs/algos/box_arbitrage/next/quote-authority-promotion-and-deltas-plan.md` | `docs/algos/box_arbitrage/completed/pipeline/quote-authority-promotion-and-deltas-plan.md` |

## Moved on 2026-10-08

The living authorities were split by group (ALG-6, handoff §6db). Ids, section numbers and row
numbers are unchanged, so every citation resolves through this table.

| what | now in |
| --- | --- |
| decisions SAF-1 to SAF-4, SAF-6, SAF-7, CLK-1, CLK-2, CLK-5, CLK-9, RUN-*, RT-*, REC-2, REC-3, REC-4, REC-6 to REC-8, CON-1, CON-2, CON-4 to CON-8, CON-10, CON-11, AUD-*, and §20 to §22 | stay in [plans/decisions.md](plans/decisions.md) |
| decisions FEED-5 to FEED-11, FEED-14, FEED-15, ACC-1, PACE-*, ORD-4, ORD-5, ORD-7, ORD-8, UPD-1 to UPD-4, UPD-6, CLK-4 | [dhan/decisions.md](dhan/decisions.md) |
| every other decision, with §19, the operator's values (SAF-5, CLK-3, CLK-6 to CLK-8, UNI-*, FEED-1 to FEED-4, FEED-12, FEED-13, FEED-16, FEED-17, FEED-19, EVAL-*, MRG-*, PRE-*, ENT-*, EXT-*, ORD-1 to ORD-3, ORD-6, ORD-9, UPD-5, UPD-7, CHG-*, REC-1, REC-5, CON-3, CON-9, CON-12) | [algos/box_arbitrage/decisions.md](algos/box_arbitrage/decisions.md) |
| open questions, rows 22, 32, 34, 57, 58, 66, 102 | [dhan/questions.md](dhan/questions.md) |
| open questions, rows 1, 4, 5, 20, 31, 35, 46, 75 to 83, 92, 96, 100, 101, 103 to 106 | [algos/box_arbitrage/questions.md](algos/box_arbitrage/questions.md) |
| open questions, rows 114, 115, 117 | [algos/iv_blast/questions.md](algos/iv_blast/questions.md) |
| open questions, rows 23, 91, 97 to 99, 110 to 113 | stay in [the plan's §0a](plans/depth-aware-watcher-executioner-and-live-console.md) |
| the plan's §7, the exact mathematical contract (§7.1 to §7.4) | [algos/box_arbitrage/maths.md](algos/box_arbitrage/maths.md), numbers kept; the plan keeps a stub at §7 |
| answered rows 108, 109, 116, 118, 119, 120, 121 | ALG-7, ALG-8, ALG-11, ALG-6, ALG-12, ALG-13, ALG-14 |

## Moved on 2026-10-05

Grouped per algorithm and the Dhan library kept apart (ALG-6, handoff §6da). The archived history
and commit bodies keep the old paths; read them through this table.

| old path | new path |
| --- | --- |
| `docs/completed/depth/` | `docs/algos/box_arbitrage/completed/depth/` |
| `docs/completed/execution/` | `docs/algos/box_arbitrage/completed/execution/` |
| `docs/completed/margin/` | `docs/algos/box_arbitrage/completed/margin/` |
| `docs/completed/pipeline/` | `docs/algos/box_arbitrage/completed/pipeline/` |
| `docs/completed/telemetry/` | `docs/algos/box_arbitrage/completed/telemetry/` |
| `docs/reference/arbitrage-engine/` | `docs/algos/box_arbitrage/reference/arbitrage-engine/` |
| `docs/plans/next/cover-led-legging-and-requote-plan.md` | `docs/algos/box_arbitrage/next/cover-led-legging-and-requote-plan.md` |
| `docs/plans/next/depth-feed-health-plan.md` | `docs/algos/box_arbitrage/next/depth-feed-health-plan.md` |
| `docs/plans/next/quote-authority-promotion-and-deltas-plan.md` | `docs/algos/box_arbitrage/next/quote-authority-promotion-and-deltas-plan.md` |
| `docs/plans/next/stage-one-quote-path-and-runtime-flow.md` | `docs/algos/box_arbitrage/next/stage-one-quote-path-and-runtime-flow.md` |
| `docs/plans/next/twenty-level-sockets-metrics-and-trust-plan.md` | `docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md` |
| `docs/reports/2026-09-25/` | `docs/algos/box_arbitrage/reports/2026-09-25/` |
| `docs/reports/2026-09-28/` | `docs/algos/box_arbitrage/reports/2026-09-28/` |
| `docs/reports/2026-10-05/` | `docs/algos/box_arbitrage/reports/2026-10-05/` |
| `docs/reference/dhan/` | `docs/dhan/reference/` |
| `docs/manual/authentication.md` | `docs/dhan/token.md` |
| `docs/completed/pacing/` | `docs/dhan/completed/pacing/` |

## Removed

On 2026-09-24 the pre-strategy architecture, progress and session documents, the old latency
audit, and two uncited files of the TypeScript system were removed as stale, after what was still
true in them was carried into the handoff and the websocket document. §1 of the handoff lists them
and says how to read them from git history. Do not recreate them.
