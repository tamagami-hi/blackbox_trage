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
| [plans/](#plans--active) | the project | **active** | the three living authorities (decisions, handoff, plan) for every group, and `next/` for the engine's work decided but not built |
| [manual/](#manual--the-engine-as-operated) | the project | **current** | how the engine is run, configured, deployed, reached and laid out; kept in step with the code |
| [completed/](#completed--built) | the project | **built** | the build record (`history/`, `build-log/`, `handovers/`), the engine's built specs (Telegram), the superseded handoff |
| [reports/](#reports--engine-wide-release-checks) | the project | findings | the engine-wide release checks; an algorithm's server findings are in its own folder |
| [dhan/](dhan/README.md) | **the Dhan library** | reference, built | Dhan's login, its API's facts (orders, the feed, the option chain), the pacer's built specs |
| [algos/](algos/README.md) | **the algorithms** | per algorithm | [box arbitrage](algos/box_arbitrage/README.md) (built) and [IV blast](algos/iv_blast/README.md) (decided, not built), each with its own `next/`, `completed/`, `reference/` and `reports/` |

**Moving a document.** When a plan in a `next/` folder is built, `git mv` it to the same group's
`completed/<topic>/`, update its status line and the index that lists it (this file, `dhan/README.md`
or the algorithm's front page), and name the commits in the handoff. The operator's `prompts/`
folder is untracked and is not part of this index.

## plans/ — active

The living authorities, for every group: the engine's, the Dhan library's and every algorithm's
decisions, build log and open questions (row 118 keeps them together). Their paths are cited
throughout `CLAUDE.md` and the commit history, so they do not move. On 2026-09-29 the handoff and
the plan were archived word for word in [completed/history/](#completed--built) and cut down to
what is current, and the decisions were locked in one place.

| document | what it is for |
| --- | --- |
| [decisions.md](plans/decisions.md) | **What is decided, locked.** Every decision in force by area, with its source and whether it is built; the operator's values (§19); the build order (§20); decisions replaced (§21); facts that look wrong (§22). Read whole at the start of every session. |
| [phases-5-to-8-handoff.md](plans/phases-5-to-8-handoff.md) | **What is built.** The build log of the step in progress (from §6bf), what is open (§10), the traps (§11), conventions and reporting. Its §6 table says where every closed step's sections went (`completed/build-log/`, numbers unchanged). |
| [depth-aware-watcher-executioner-and-live-console.md](plans/depth-aware-watcher-executioner-and-live-console.md) | **The plan:** the open questions (§0a), the exact maths (§7), switch authority (§12a, §12d) and the phase gates (§18). |
| `plans/assets/` | The operator's blueprint (`Pasted image.png`, a skeleton only, never built from) and the trade-controls drawing the plan's §1 cites. |

### plans/next/ — the engine's, decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [algorithm-collection-plan.md](plans/next/algorithm-collection-plan.md) | **decided 2026-10-05 (ALG-1 to ALG-6), not built; documentation only** | The collection: the Dhan library, the engine and the algorithms; the library's cut file by file; the algorithm panel on Master Control and the pages its switches make; how Dhan's shared limits, the account's money and the feed are split; where the documents go; a proposed build order. Plan §0a rows 108–118. |
| [audits-and-redesign-roadmap.md](plans/next/audits-and-redesign-roadmap.md) | **proposed 2026-09-29** | The phases: A the metrics inventory, B the telemetry path, C the console redesign, D the pre-deploy audit (AUD-1), E the later audits (AUD-2); how each runs and where it sits against the build. |
| [pre-deploy-audit-plan.md](plans/next/pre-deploy-audit-plan.md) | **phase D, approved 2026-09-29 (D1–D4); D1 answered again 2026-09-30: the candidate is cut after step 3** | The audit before any deploy past `0.1.1-dev.329` (AUD-1): the freeze, ten areas each checked against every decision in force, what is run (the sweep, the diagnostics, the operator's probe, a paper day), the reports it produces, proposed deploy criteria, and why going live is a separate list. |
| [console-redesign-plan.md](plans/next/console-redesign-plan.md) | **phase C, approved 2026-09-29 (CON-9 to CON-12); step 4b, its first two commits with step 2** | The redesign (CON-5): rules for every page; the Engine page by stage with a status strip; Trade Controls' settings in eight groups in flow order; Trade Telemetry's tables capped at 8 rows and its postbacks parsed; the engine flow in three lanes with both watcher stages and Dhan's websockets; where every panel goes; the build as step 4b. |
| [retention-and-postgres-records-plan.md](plans/next/retention-and-postgres-records-plan.md) | **decided 2026-09-30 (REC-8), not built; after the paper day** | What goes to PostgreSQL and how long it stays: the trade history, per-box figures, charge checks and live broker messages forever, the rest 7 days; where each record stands today, the gaps, a build sketch and three open questions. |
| [steps-4-to-7-handover.md](plans/next/steps-4-to-7-handover.md) | **working handover, 2026-09-30 evening; remove once steps 4a to 7 close** | The build agent's run through steps 4a, 4, 4b, 5, 6 and 7, re-split by the operator that evening (step 7, MRG-8 and UNI-4 to the planning agent; its §3): the tagged candidate that stays safe, what to load, each step with its plan's sections and the traps found tonight, how work lands, the docs numbering (§6bf on, §0a rows 91 to 119), and the prompt. |

Box arbitrage's plans moved to [its own next/](algos/box_arbitrage/README.md#next--decided-or-open-not-built)
on 2026-10-05.

## manual/ — the engine as operated

Moved out of `README.md` on 2026-09-28, which kept only the rules. Every change to a route, an
environment variable, a command, a deployment step or a module path updates these in the same
change. `authentication.md` moved to [dhan/](dhan/README.md) on 2026-10-05.

| document | what it covers |
| --- | --- |
| [running-and-configuration.md](manual/running-and-configuration.md) | Starting the engine and its diagnostics (`--box-math`, `--paper-box`, `--box-scan`, `--telemetry-bench`, `--order-reads`, and the operator's `--depth-probe`), the toolchain, `.env`, and the instrument master. |
| [containers-and-deployment.md](manual/containers-and-deployment.md) | The image and volume, the two hosts and their selectors, the release pipeline, and the public site. |
| [console-and-http.md](manual/console-and-http.md) | Every HTTP route, health and readiness, the stream envelope, access control at the edge, and building and checking the console. |
| [layout-and-tests.md](manual/layout-and-tests.md) | What lives where since the 2026-09-26 module move, and where tests live. |

## completed/ — built

The work each describes is in the code, or the record of how it got there. Built specs that belong
to one algorithm or to the Dhan library are in that group's own `completed/`.

**history/**, archived 2026-09-29 and never rewritten. Its links point at the paths of the day;
[the table below](#moved-on-2026-10-05) maps the ones that moved since.

| document | what it covers |
| --- | --- |
| [handoff-to-2026-09-29.md](completed/history/handoff-to-2026-09-29.md) | The whole handoff as it stood at `c607b36`: the working agreement, the phase record, §5a (why a paper abort releases margin), §5d (the run state and drains), §5e (Dhan's types), §6 (margin) and the dated log §6a–§6ad. "History §N" in `CLAUDE.md` and `decisions.md` means this file. |
| [master-plan-to-2026-09-29.md](completed/history/master-plan-to-2026-09-29.md) | The whole master plan as it stood at `c607b36`: the design of 2026-09-22 (§1–§20), the switch analysis (§12b, §12c) and every answered §0a row, numbers unchanged. |

**telegram/**, the engine's:

| document | what it covers |
| --- | --- |
| [telegram-notices.md](completed/telegram/telegram-notices.md) | Telegram's limits and where they are enforced, the pacer and batching, the message shape, and the catalogue of which events notify. |
| [telegram-control.md](completed/telegram/telegram-control.md) | Inbound Telegram commands: master and spectator, operator-id authority, and the TOTP gate on commands that add risk. Decided and built 2026-09-26 (handoff §6k). |

**superseded/**

| document | what it covers |
| --- | --- |
| [phases-2-to-8-handoff.md](completed/superseded/phases-2-to-8-handoff.md) | Superseded by the Phases 5 to 8 handoff, except §2 (decisions) and §4 (the console specification). |

**build-log/**, a closed step's handoff sections, moved word for word with their numbers unchanged
(2026-09-30); read one only when your task touches that step:

| document | what it covers |
| --- | --- |
| [step-1-2026-09-29.md](completed/build-log/step-1-2026-09-29.md) | §6ae–§6an: the websocket budget and its review fixes, the order-update socket, the main feed's recovery, dynamic depth sockets, the give-way reconnect, the depth probe; the docs restructure and the decisions of 2026-09-29. |
| [step-2-2026-09-30.md](completed/build-log/step-2-2026-09-30.md) | §6ao–§6az: the probe's fixes, spots by REST and the capacity guard, the broker-update bypass, the late fill, limit drains, the dead-unwind alert, the day's close, multiple boxes per underlying, the charge check, the 8-row tables, parsed postbacks, the audit fixes. |
| [step-3-2026-09-30.md](completed/build-log/step-3-2026-09-30.md) | §6ba–§6be: hedge-first entries, the drain and restart rewinds, the loss fail-safe, the retry floor and named rewinds, Quote pauses, the Telegram notices. |

**handovers/**, the working handovers of closed steps, kept as written:

| document | what it covers |
| --- | --- |
| [step-2-resume.md](completed/handovers/step-2-resume.md) | Step 2's handover: what was built when, the task text for items 1 to 9, the split between the build agent and the planning agent (§9), and the prompt that resumed the build agent. |
| [step-3-handover.md](completed/handovers/step-3-handover.md) | Step 3's handover, shared by both agents: the split (the hedge-first core and P1 to P3, F1 to F3), how work landed on `main`, the docs numbering, and the planning agent's resume notes (§8). |

## reports/ — engine-wide release checks

What was checked on `main` or a server before a release, one folder per day, newest first. A report
is never rewritten. An algorithm's findings from a trading session are in its own `reports/`.

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-01 | [pre-open-verification.md](reports/2026-10-01/pre-open-verification.md) | Written by the planning agent at 08:00 IST for the operator before the day's export and deploy: what `main` carried and what was verified. Not indexed before 2026-10-05. |
| 2026-09-30 | [pre-deploy-audit.md](reports/2026-09-30/pre-deploy-audit.md) | Closed at the step-3 candidate, by the planning agent: its reviews of the build agent's step-2 commits, the audit's findings so far (A1 postbacks, R1 false disconnects, L1 the slot lookup, all fixed), the areas read (access and secrets, operations after the server's resize, the maths) and what is left before the deploy (AUD-1). |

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
| `docs/manual/authentication.md` | `docs/dhan/authentication.md` |
| `docs/completed/pacing/` | `docs/dhan/completed/pacing/` |

## Removed

On 2026-09-24 the pre-strategy architecture, progress and session documents, the old latency
audit, and two uncited files of the TypeScript system were removed as stale, after what was still
true in them was carried into the handoff and the websocket document. §1 of the handoff lists them
and says how to read them from git history. Do not recreate them.
