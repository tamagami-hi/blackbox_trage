# CLAUDE.md

A collection of trading algorithms on Dhan (DhanHQ v2) (ALG-1); the first, and the only one built,
is box-spread arbitrage on Indian index and stock options; IV blast is next (ALG-5, not built). A
Rust 2024 engine (axum, tokio, tokio-postgres, serde) that also serves its own React 19 +
TypeScript + Zustand operator console from the same process and port. Private project, single
operator.

**`README.md` governs the rules, how context is prepared and how the docs are kept. Read it
first.** This file adds what an agent needs on top:
- where the project stands;
- which documents to load for which task;
- the architecture in one pass;
- the facts that look wrong.

Where this file and `README.md` disagree on a rule, `README.md` wins; correct this file. The
Kiro steering (`.kiro/steering/project-context.md`) includes both files rather than copying them.

## Order of authority

- **Rules and process:** `README.md`. **The project is split by what it is about** (ALG-6, 2026-10-08):
  the engine (`docs/plans/`, `docs/manual/`, `docs/completed/`), the Dhan library (`docs/dhan/`) and
  each algorithm (`docs/algos/<algo>/`). Each group has its own `decisions.md`, `questions.md` and
  `build-log.md`; **each algorithm's rules are its own** (ALG-10) and none governs another. **The kill
  switch is above everything** (ALG-8).
- **The engine,** highest first:
  1. **`docs/plans/decisions.md`, what is decided,** locked: the engine's decisions in force, **the
     map of every group's decisions file** (read the group's file for a task in it:
     `docs/dhan/decisions.md`, `docs/algos/box_arbitrage/decisions.md`), whether each is built, the
     build order (§20) and what was replaced; the operator's values (§19) are box arbitrage's.
  2. **`docs/plans/phases-5-to-8-handoff.md`, what is built:** the build log of the step in
     progress (§6ce on), what is open (§10) and the traps (§11). Closed steps' sections (§6ae to
     §6cd) are in `docs/completed/build-log/`, numbers unchanged; its §6 table maps them.
  3. **The `git log` bodies,** the design record, since the source has no comments. A later body
     that reverses an earlier one is the current decision.
  4. **`docs/plans/depth-aware-watcher-executioner-and-live-console.md`, the plan:** the open
     questions (§0a), switch authority (§12a, §12d) and the gates (§18); box arbitrage's maths is
     `docs/algos/box_arbitrage/maths.md` (the old §7).
  5. built specs, by topic: the engine's in `docs/completed/`, the Dhan library's in
     `docs/dhan/completed/`, each algorithm's in `docs/algos/<algo>/completed/`; open questions in
     the group's `questions.md` (the engine's in the plan's §0a).
  6. `docs/manual/`: the operating reference.

  **History:** everything before 2026-09-29 is in `docs/completed/history/`, word for word, section
  and row numbers unchanged. Below, "history §N" means §N of
  `docs/completed/history/handoff-to-2026-09-29.md`, and an answered "row N" is in
  `master-plan-to-2026-09-29.md` beside it. `docs/plans/assets/Pasted image.png` is a skeleton
  only; never build from it.

## Task map: what to load for which work

Always load first what `README.md` "Preparing context" lists: `README.md`, this file,
`docs/plans/decisions.md`, `git log -30`, and the handoff's §6 (the step in progress), §10 and §11. Then
add the row for the task:

| task | read |
| --- | --- |
| building a step of the build order | its row in decisions §20, the plan it names in `docs/plans/next/`, and the handover prompt; then the rows it touches below |
| orders, the executioner, retries, rewinds, unwinds | `docs/algos/box_arbitrage/completed/execution/` (live-order-cycle, partial-entry-and-rewind-as-built, order-prices-limit-average-and-dhan-quote); `docs/dhan/reference/dhan-order-execution-api.md`; history §5c–§5e, §6h–§6j, §6p |
| margin, budgets, admission | `docs/algos/box_arbitrage/completed/margin/margin-sense-rotation-and-admission.md`, its §4 itself; history §6, §6e–§6g, §6u; `docs/algos/box_arbitrage/completed/margin/margin-checks-and-selector-interval-plan.md` (built: MRG-8 to MRG-10, UNI-4) |
| REST pacing, rate limits, a 429 | `docs/dhan/completed/pacing/`; `docs/algos/box_arbitrage/reports/2026-09-28/quote-429s-and-margin-refusal-loop.md`; history §6u, §6x |
| the watcher, the maths, thresholds, exits | `docs/algos/box_arbitrage/maths.md` (the old plan §7); `docs/algos/box_arbitrage/completed/pipeline/stage-flow-pools-and-latency-universe.md`; history §6f |
| the feed and the websocket budget | `docs/dhan/reference/websocket-market-data-and-option-state.md`; `src/dhan/sockets.rs` (two of Dhan's five); `docs/dhan/decisions.md` FEED-14, FEED-15 and box arbitrage's FEED-16, FEED-17, FEED-19; for history only, the retired 20-level depth feed: `docs/algos/box_arbitrage/completed/depth/` (the depth and core split, the sockets plan, the depth feed's health), history §6aa, handoff §6ae, §6ah–§6an |
| the console, routes, the stream | `docs/manual/console-and-http.md`; §4 of `docs/completed/superseded/phases-2-to-8-handoff.md`; the stage-flow document's telemetry layout; history §6a, §6q, §6s |
| live telemetry, marks, the manual exit | `docs/algos/box_arbitrage/completed/telemetry/`; history §6s |
| switches, run state, the day's close, the charge check | plan §12a, §12d; history §5d, §6e; `docs/algos/box_arbitrage/completed/execution/session-close-and-charges-reconciliation-plan.md`; handoff §6au, §6aw |
| Telegram | `docs/completed/telegram/`; history §6k |
| the token, the broker login service | `docs/dhan/token.md`; `docs/dhan/decisions.md` AUTH-1 to AUTH-3; `docs/dhan/build-log.md` D2, D3; `src/dhan/token/`; the engine's former login is on `algoengine-standalone`, which is never merged, cherry-picked or copied from (AUTH-3) |
| runtimes and threads | `docs/algos/box_arbitrage/completed/depth/twenty-level-depth-and-core-split-plan.md` §6; history §6ac |
| the servers and releases | `docs/manual/containers-and-deployment.md`, `release_manager/README.md` (an agent never deploys) |
| where code and tests live | `docs/manual/layout-and-tests.md`, `tests/README.md`; history §6o |
| the collection: the algorithm panel, a new algorithm, what algorithms share | `docs/plans/next/algorithm-collection-plan.md`; decisions §0 (ALG-1 to ALG-16) and §20 (steps B, then box arbitrage's 4c, then C); plan §0a rows 110–113; collection plan §4 (the algorithm panel and the per-algorithm on switch and paper \| live pair) and `docs/completed/algorithms/algorithm-panel-step-a-plan.md` (built 2026-10-22; its §7 is how it was built); `src/control/algorithms.rs`, `algorithm_refusals.rs`, `server/state/algorithms.rs`, `algorithm_views.rs`; `docs/algos/README.md` |
| the kill switch, the token, the pacer's stand | decisions ALG-8, `docs/dhan/decisions.md` (PACE-4, AUTH-1, and UPD-8 for the order-update socket); collection plan §9; `docs/dhan/build-log.md` D1, D6; `docs/dhan/token.md` |
| the Dhan library: its boundary, its crate, a new Dhan API | `docs/dhan/README.md`, `decisions.md`, `questions.md`; the collection plan §3; `docs/dhan/reference/` |
| box arbitrage (every row above that is about boxes) | `docs/algos/box_arbitrage/README.md`, `decisions.md` (its rules and values), `questions.md`, `build-log.md` |
| IV blast (a plan only, ALG-9) | `docs/algos/iv_blast/README.md`, `questions.md` and its origin document |
| a server's findings | `docs/reports/<date>/` |
| the earlier TypeScript system's formulas | `docs/algos/box_arbitrage/reference/arbitrage-engine/` (skip `ARBITRAGE_ALGO.md` unless asked) |

## Where the project stands (2026-10-29)

- **Changed on 2026-10-01 (handoff §6ce to §6ci):** the 20-level depth feed, stage 2 and the
  promotion quote are **retired** (FEED-19); the watcher finds boxes on the 5-level feed and
  **Dhan's quote decides every entry and every exit**, a manual exit included; a **helper Dhan
  account** shared the quote and Margin Sense calls (ACC-1, retired 2026-10-24); the **budget is a
  day's budget** and the account margin works in paper (MRG-11); **special holidays and trading
  days** are set on Master Control (CLK-9).
- **Changed on 2026-10-02 (handoff §6ck to §6co,
  `docs/algos/box_arbitrage/completed/execution/cover-led-legging-and-requote-plan.md`):** legs go by the **cover rule**, never
  two of one strike in flight (ENT-11, ENT-15, EXT-8); a failed leg is **retried at the cycle's
  quote prices** by the executioner, then the box is **re-quoted after every cycle** and tried again
  while its gate holds, finished below it only if that beats unwinding, else rewound (ENT-12,
  ENT-13); entries never spend the order windows the open boxes need to close (ORD-9); the
  in-flight checks read **Dhan's quote** and the fail-safe yields to a finishable box (ENT-14); **no
  entry on an underlying while one of its boxes is mid-way** (EVAL-13); after a `DH-904` the next
  order waits out the second (ORD-8). Later that day (handoff §6cq to §6ct): **the fund read waits
  until no live box is mid-way, and a failed read is tried again every 5 s** (MRG-12); it is a
  background check every minute and after every box opens or finishes (MRG-13); in paper the
  account margin adds the whole day's result (MRG-11); the unread box-versus-broker switch is
  removed, the delta decided live only (UPD-7). On 2026-10-05, after two live partial entries on
  quoted levels that never traded (handoff §6cy): **the trade proof** at Dhan's quote, off until
  set (PRE-10); **stock options out of live** unless the profile lets them in (EVAL-14); the
  quoted book and last trade journalled with every entry (PRE-11).
- **Decided on 2026-10-05, documented, nothing built (handoff §6da,
  `docs/plans/next/algorithm-collection-plan.md`):** the project is a **collection of algorithms on
  Dhan** (ALG-1); `dhan` becomes **the project's own library** (ALG-2); each algorithm prepares its
  **own subscription list**, the library keeping the download (ALG-3); **an algorithm panel** on
  Master Control, beside Latency, whose switches decide which algorithms have Trade Controls and
  Trade Telemetry pages (ALG-4); **IV blast** from the operator's `fintech_kalinga_v2`, reworked
  into this repository (ALG-5). **The docs are grouped** (ALG-6): `docs/dhan/` for the library,
  `docs/algos/<algo>/` per algorithm, the living authorities still in `docs/plans/`; the old paths
  are mapped in `docs/README.md`. The operator: "just document everything now and we will start
  working later." Open: §0a rows 110 to 113 and the groups' `questions.md`.
- **Answered and done on 2026-10-08 (handoff §6db, `docs/dhan/build-log.md` D1):** **the kill switch
  is above everything and now governs every call to Dhan and both accounts' logins** (ALG-8,
  `d5b8913`): the pacer has a stand (open, draining, halted); other callers wait rather than fail;
  the helper's loop, the console's login routes and `login()` refuse while killed; the order-update
  websocket stays connected. **An algorithm's switch deactivates it, locked while the market is
  open** (ALG-7); **IV blast is a plan only** (ALG-9); **each algorithm has its own rules and
  risk** (ALG-10), so README rules 5 and 6 are box arbitrage's alone; **machine learning is a
  separate topic, later** (ALG-11); **the living authorities are split by group** (ALG-6): decisions,
  questions, build logs. **Later that day:** **one on switch and a paper | live pair per
  algorithm, paper and live together; an algorithm is live only when Live Trading is on and its own
  mode is live** (ALG-12); **locked 08:45 to 15:45 IST** (ALG-13); **not off while it holds a box**
  (ALG-14); **an index algorithm is coming, its docs later**; the panel's layout is designed in
  collection plan §4 (ALG-15), not built. **And that day, a bug fixed (CLK-10, handoff §6de):** the
  engine opened the feed on weekends and special holidays, because the feed window never asked the
  calendar; **a non-trading day now runs nothing but the login**, and the algorithm switches are
  free on one (ALG-13 narrowed).

- **Built on 2026-10-22 (handoff §6dg, step A), and deployed on `algo_engine` that day as
  `0.1.1-dev.562` (`5f850ba`'s record):** **each algorithm has an on switch
  and a paper | live pair** on Master Control's Algorithms panel, and the top bar has a tab per
  algorithm that is on. **Live Trading is now the permit and the algorithm's mode the choice:** box
  arbitrage places real orders only while Live Trading is on **and** its mode is live
  (`Authority::of(settings, algorithm, ..)`), so **box arbitrage trades on paper until live is
  selected on its card.** The on switch is locked 08:45 to 15:45 IST on a trading day
  and refused while a box is held; with no algorithm on, the cycle logs in and parks. Telegram's
  `/live` arms the permit only (row 122, open).
- **Built on 2026-10-23 and 24, not deployed (`docs/dhan/build-log.md` D2 to D4; AUTH-2, AUTH-3):**
  **the engine has no login of its own.** It fetches the one trading account's token from the
  operator's broker login service every day, weekends included, from 08:30 IST ahead of the 08:45
  instrument download, caches it in `data/sessions/broker_dhan.json`, and stops on a 401 or a
  Cloudflare refusal until **Fetch the token now** on the console. A token Dhan refuses on the feed
  is fetched again once. **The helper account (ACC-1) is retired, and the OAuth login, the TOTP,
  the Playwright sidecar and its release, the automated login switch, `--dhan-login` and `--totp`
  are removed.** **The engine with its own login is the branch `algoengine-standalone`
  (`dbc3fec`),** which keeps the old login on purpose and is never merged, cherry-picked or copied
  from (the operator, 2026-10-29). The hand-over `docs/plans/engine-token-fetch.md` is private and
  excluded from git locally: never commit it. Each VPS `.env` needs the new keys before the next
  deploy (the operator's, rule 3). **The token configuration is checked at start** (D4,
  `5a7f70d`): every missing or invalid key is named together at start-up, in the token stage and a
  Telegram problem, with no value shown.
- **Loose ends fixed and the docs brought up to date on 2026-10-27, not deployed (handoff §6dh to
  §6dn; box arbitrage's build log B1; the Dhan library's D5):** the end-to-end check stops every
  engine and removes its home on any failure (`20f9c90`), with Playwright's
  `chromium_headless_shell-1243` installed locally; `docs/prompts/` is untracked and `.agents/`
  ignored (`12ccae1`); `@testing-library/user-event` is pinned to 14.6.1 (`d958657`);
  `console.css` is split in three under `ui/src/styles/` (`a8cc7df`); the starter profile
  proposes the decided 15:10 entry stop, 15:20 close-by and 100% pad (`f649247`); the published
  fields nobody read are cut (`ae7c2ef`, row 91, CON-7); the disconnect notice no longer promises
  20-level books (`1e35489`). In the docs: FEED-19 carried through the decisions, the manuals and
  this file, its retired rows in decisions §21 (`e048d8f`); the wrong statuses corrected and rows
  125 to 128 added (`a362d6b`); nine built or superseded plans moved from `next/` to their
  group's `completed/` (`611b9a9`); handoff §6bf to §6cd moved to
  `docs/completed/build-log/` (`c342a25`); and the retired terms swept.
- **Answered on 2026-10-29, nothing built (handoff §6dp, §6dq; box arbitrage's build log B2; the
  Dhan library's D6):** the collection's **steps B and C are approved into decisions §20, in that
  order** (ALG-16, row 125), and **neither starts until the token fetch is deployed and a paper
  day passes**, which the operator says; D and E (IV blast) stay a proposal, blocked by ALG-9 and
  rows 114, 115 and 117. **PRE-9's remainder** is per box, live only, on Trade Telemetry: each
  leg's price on Dhan's quote and on the 5-level feed, Dhan's fill, the deltas quote−fill and
  5-level−fill, and realised net against each source's predicted net (row 126). **It and UPD-7
  are step 4c, telemetry deltas, after B** (row 127), and before C since that afternoon (below).
  **Row 128 is answered:** the order-update socket stays connected under kill, even with no box
  open (UPD-8, as built in `d5b8913`). The operator keeps `f649247` and `ae7c2ef`'s wider cut.
  **The removals are for good** (§6dq): the engine's own login, the helper account and the
  20-level depth feed never come back, in code, tests, scripts, release files or docs written as
  current (AUTH-3, ACC-1, FEED-19); `src/otp.rs` and `src/dhan/sockets.rs` stay.
- **Answered on the afternoon of 2026-10-29, not deployed (handoff §6ds to §6du; box arbitrage's
  build log B3, B4; the Dhan library's D7, D8):** **the order is the token fetch deployed, then a
  paper day, then B, then 4c, then C** (ALG-16, decisions §20). The operator: "C is only needed
  before a second algorithm trades. 4c gives live evidence (quote against fill) that box arbitrage
  needs now." The deploy and the paper day are the operator's, and only the operator says when
  each has happened. **Both removal checks print nothing:** C2 drops the five test lines the
  operator kept, which guard `data/profiles.json`, and the deploy's memory report no longer names
  the removed login container in a comment (handoff §6dq). **Rows answered:** reset to saved is
  decided as built (CON-13, row 5); the order-update socket's endpoint and login are verified
  (UPD-9, row 32), and its `-unverified` label is removed in code, the constant now
  `ORDER_STREAM_URL` (D8); the idle quote poll stays (PRE-8, row 96); Margin Sense stays at 8 a
  second until a measured session and the operator's figure (MRG-8), and UNI-4 divides by Margin
  Sense's batch (rows 100, 129; the old 16 and ÷16 in decisions §21). Row 77 stays open until after
  the token deploy and a paper day. The open lists hold 9, 2, 18 and 3 rows, 32 in all.
- **Roles:** the operator and the planning agent write the context; a build agent builds from
  it; both review each build before the next step. The planning agent writes no code (SAF-7).
- **Built and in force** (decisions.md has each with its commit):
  - phases 1–8, with live execution unlocked since 2026-09-25. The Live Trading switch starts off
    and only the operator turns it on;
  - Dhan's REST quote pricing every order, in a pre-trade stage with the exact margin check;
  - REST pacing per category, with holds for refused boxes (2026-09-28);
  - the live Trade Telemetry page and a manual exit per box (2026-09-28);
  - **two runtimes,** trading and background, unpinned, the background 10 nicer (`9d2b206`);
  - **the websocket budget:** two of Dhan's five, the main feed and, while live, the order-update
    socket, counted in `dhan/sockets.rs` (FEED-15); FEED-19 retired the depth pool and
    `--depth-probe` (`4ffb35c`);
  - **the order-update socket above the feed** (UPD-3, `b5b252a`, `6706870`): an engine-level task
    that a feed reconnect and a profile apply both leave alone;
  - **the main feed's immediate recovery** (FEED-14, `4de65ec`, `b4b7ae8`): a loss reconnects at
    once, only a failed attempt or a flap waits (1 s, 2 s, then 5 s in market hours), Dhan's
    disconnect code decides the path, and the order-update socket outlives it (UPD-3);
  - **spots by REST** (FEED-16, `01c2883`, `40cf5e5`): the main feed carries legs only, and the
    spots ride the pre-trade quote at most once a selector interval; **the capacity guard**
    (FEED-17, `7486f49`): a day over one connection at ±5 runs at ±4 with an alert;
  - **broker updates bypass the pre-trade stage** (PRE-5, `f0af385`), **a late fill after a
    flat abort is unwound at once** (ENT-7, `4ba7762`), and **multiple boxes per underlying**
    (EVAL-12, `4d1461d`), which the operator's profile does not use yet;
  - built by the planning agent: **drains at limits, never MARKET** (ORD-1, `1f17775`), **the
    dead-unwind alert** (EXT-5, `7f996f5`), **the day's close**, entries stopping at the profile's
    entry stop and Dhan's square-off at 15:25 (CLK-3 to CLK-5, `b79a892`), **one 8-row table**
    (CON-11, `87ac8f6`), **parsed postbacks** (CON-12, `5bef85e`), **the charge check** against
    Dhan's Trade History (CHG-4, `3ab1d1d`), and from its audit **postbacks as evidence only**
    (UPD-6, `dcaf298`) and no disconnect counted for a feed that never opened (`7517a17`);
  - **hedge-first entries** (ENT-2, `dcbe600`): no sell before both buys fill; **the partial-entry
    fail-safe** (ENT-6): a partial entry rewound at once when unwinding its fills would lose more
    than its expected net (`6d02930`), retried only while it clears its entry gate and the retry
    share (`15254a9`), waiting out a Quote pause (`71feb70`), and rewound on a drain or the close-by
    (`db3aaee`) or after a restart (ENT-9, `11b0f8f`); every aborted entry names its reason.
- **Step 1 is built** (handoff §6ah to §6an).
- **Step 2 is built** (2026-09-30, handoff §6ao to §6az), **review pending** by the operator and
  the planning agent, whose running record is `docs/reports/2026-09-30/pre-deploy-audit.md`. It was
  split with the planning agent (`docs/completed/handovers/step-2-resume.md` §9): the build agent built items
  0, 0b, 1, 2 and 6 (§6ao to §6ar, §6av); the planning agent, which wrote code for these items only,
  built 3, 4, 5, 7, 8 and 9 (§6as to §6au, §6aw to §6ay) and its audit fixes (§6az).
- **Step 3 is built** (2026-09-30, handoff §6ba to §6bd), **review pending** by the operator and the
  planning agent, split in `docs/completed/handovers/step-3-handover.md`: the planning agent built hedge-first
  entries, P1 to P3 and ENT-9 (§6ba, §6bb); the build agent built F1 to F3, the fail-safe, the retry
  floor with named rewinds and the wait through a Quote pause (§6bc, §6bd). **The candidate is cut
  after step 3** (AUD-1, D1 as answered again on 2026-09-30), from a clean `main`. **What only the
  operator can do:** set the entry stop and close-by (15:10, 15:20).
- **Steps 4a to 8 are built** (2026-09-30 to 2026-10-01; decisions §20 names each commit),
  **review pending** by the operator and the planning agent; the build log is handoff §6bf to
  §6cd, in `docs/completed/build-log/` since 2026-10-27. Step 4b, the console redesign, is built but for PRE-9's per-box fill deltas and UPD-7's
  box-versus-broker row, step 4c since 2026-10-29 (rows 126, 127). FEED-19 retired step 7 whole
  and the depth parts of steps 4, 4b and 5 (decisions §20 and CON-5 say which).
- **Decided, not built** (each in its group's decisions file, with its open row where it has one):
  - the collection's **step B**, the Dhan library's boundary with its guard test, then its own
    crate (ALG-2), and **step C**, the joined subscription (ALG-3) and the rest of the engine's
    arbitration (rows 110 to 113), in decisions §20 since 2026-10-29 (ALG-16), B first and C
    last, with box arbitrage's step 4c between them; none starts until the token fetch is deployed
    and a paper day passes. D and E, IV blast on paper and live, stay a proposal (collection plan
    §7), blocked by ALG-9 and rows 114, 115 and 117;
  - **step 4c, telemetry deltas,** after B and before C (ALG-16): PRE-9's remainder, per box, live
    only, on Trade Telemetry, and UPD-7's live-only box-versus-broker delta;
  - REC-8's capture of the engine's stdout and stderr, and its marks per box (rows 97, 98);
  - CLK-10's weekend tasks, a future plan of the operator's;
  - AUD-2's Rust system-design and API audits, held until the engine settles.
- **Servers:**
  - `algo_engine` (console.algogon.xyz) runs `0.1.1-dev.562` (`dbc3fec`), deployed by the operator
    on 2026-10-22 at 14:18 IST (`engine-version.json`, `docker inspect` on 2026-10-24), replacing
    `0.1.1-dev.542`: step A's algorithm panel, with the engine's own login, the helper account and
    the sidecar still in it (the state kept on `algoengine-standalone`, which is never merged,
    cherry-picked or copied from). The token fetch (`cddf211` on) is not deployed; the VPS `.env`
    has the four token keys added, three of them still empty.
  - **`algo_engine` was resized on 2026-09-30:** 4 cores, 15 GiB of memory and 61 GiB of disk, from
    2 cores, 1 GiB and 20 GiB. The engine has no memory limit (the login sidecar, with its
    `mem_limit: 512m`, was removed on 2026-10-24). Limits and comments
    written for the old box no longer bind (audit report, area 9); the two runtimes of two workers
    stay until a measured paper day on this host says otherwise.
  - `algo_engine_2` (`--centrum2`, Azure Central India, user `rahul`, path contract
    `paths.centrum2.json`) was prepared on 2026-10-05 (handoff §6cu), and that afternoon ran
    `0.1.1-dev.544` (`b0d952e`) with live trading on from 14:24 to 14:26 IST (handoff §6cv to §6cx,
    `docs/algos/box_arbitrage/reports/2026-10-05/`), `box_profile_1` r3 saved and not applied.
    Nothing records it since, so its current state is unverified.
  - Check a server's version with `docker ps` or its `engine-version.json`; do not assume it.
- **Open:** each group's `questions.md` (the engine's in the plan's §0a) and the handoff's §10.

## Rules at a glance (`README.md` governs, by number)

1. Only the operator turns live trading on.
2. Never deploy.
3. `.env`, `--order-reads`, `--order-stream` and `data/` belong to the operator.
4. Never infer flatness; a refused record never mutates.
5. No broker client under `execution/`; the evaluator is pure.
6. No gross-edge gate; no age-based rejection, but for the operator's trade proof (PRE-10).
7. No invented defaults.
8. Never declare a gate closed.
9. No comments in source.
10. Test only where it matters; watch each guard fail; never weaken a failing test.
11. Keep it simple.
12. Files of 200–400 lines, 800 at most.
13. No `#[allow]`; wire every field.
14. Commit to `main`; the body is the log; the operator's identity only, with no `Co-Authored-By` or
    other attribution line.
15. Fix classes, not only instances.
16. Collect questions into the group's `questions.md` (the engine's in the plan's §0a); decisions go
    into the group's `decisions.md`, and only the operator makes them.
17. Report real numbers.
18. **Update the docs after every change lands.**

## Architecture in one pass

- **Layout:** `src/dhan/` holds every Dhan call; `src/box_arbitrage/` everything specific to box
  spreads (strategy, watcher, execution, margin, universe); `src/common/` money, fees and depth;
  `collector/`, `control/`, `market/`, `market_data/`, `metrics/`, `server/`, `storage/` and
  `telegram/` are shared. The console mirrors it under `ui/src/box_arbitrage/`, `ui/src/dhan/`
  and `ui/src/telegram/`. `docs/manual/layout-and-tests.md` has the tree.
- **Runtimes:** two tokio runtimes of two workers (`src/runtime.rs`). **Trading** runs the main feed,
  the market state, the watcher, the pre-trade stage, the executioner, the order stream and the
  pacer; **background** runs HTTP and SSE, the schedule, the collector, Telegram, Margin Sense's
  rotation and fund reads, at nice +10.
- **Websockets:** the main feed and, while live, the order-update socket; `dhan/sockets.rs` counts
  each with the 40 s window a connection lost without a clean close keeps, so Dhan's five are never
  reached. The order-update socket runs at the engine's level, above the feed's connection.
- **One account** (`dhan/accounts.rs`, AUTH-3): every REST call goes from the trading account,
  through its own pacer category; a 429 pauses that category. **The token** (`dhan/token/`) is
  fetched from the broker login service, never by a login of the engine's own.
- **Feed → Selector → Margin Sense → Watcher → pre-trade stage (Dhan's quote and exact margin) →
  Executioner.** The watcher, the selector and Margin Sense all read the feed's snapshot. The
  executioner places legs in rounds (`execution/rounds.rs`, `driver/advance.rs`) and keeps each
  entry's cycle of prices (`executioner/cycle.rs`).
  - `dhan/dhan_ws.rs` feeds `market_data/`, which publishes a snapshot. The main feed carries
    option legs only: ATM ±5, or ±4 on a day ±5 does not fit one connection (FEED-17). The universe
    also retains every leg of a box still holding exposure, outside the entry ladders.
  - **Spots come by REST** into `market_data/spots.rs` (FEED-16): the morning poll, then riding the
    pre-trade stage's quote call at most once a selector interval, else the selector's own
    `/marketfeed/ltp` call at the pacer's lowest priority.
  - Open boxes ride Dhan's quote poll; every mark and merit or manual exit is decided on it
    (`watcher/monitor.rs`), and only a drain, the close-by or the expiry guard falls back to the
    5-level book when the quote cannot be read.
  - The selector runs on its own timer (`selector.refresh_ms`), centres on the REST spots and
    publishes strike windows; a window is used only against the feed generation it was built from.
  - Margin Sense filters each window by width, in strike steps, before anything is priced.
  - The watcher evaluates both arms every pass, touch-only and depth-aware; the switch picks which
    may authorise. Thresholds are the larger of flat and per unit times quantity (history §6f).
  - `watcher.duplication` decides how many boxes an underlying may hold: `highest_expected_net`,
    the best one and none while it holds one; or `multiple_per_underlying`, every box that clears
    the gate, one per strike pair in its better direction, a pair open or in flight in either
    direction skipped before it is priced, headroom in expected-net order (EVAL-12).
  - Commands cross a 32-slot bounded channel. The pre-trade stage takes every command already
    waiting, confirms each on one Dhan quote covering the union of their contracts, measures the
    confirmed entries' exact margins together, and passes everything to the executioner in ticket
    order. A command that does not fit Dhan's per-call ceiling is carried into the next batch. It
    waits at most 2 s for the quote permit and 2 s for the margin permit, so no command sits behind
    a paused category for the whole pause.
  - **Broker updates bypass all of that** (PRE-5, `f0af385`): the order-update socket's updates
    reach the executioner on an unbounded lane of their own, served before its next priced
    command, and are never dropped for room. **Postbacks are evidence only** (UPD-6, `dcaf298`):
    journalled and shown parsed, never applied to the book.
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
- **Run state** derives from the switches, the clock and what is open. **The kill switch sits above
  all of it** (ALG-8): `server/engine/stand_down.rs` follows it and the live book into the pacer's
  stand, so a kill over a live box lets only orders and critical quotes through, and a kill over a
  flat book lets nothing through, and no token is fetched.
  - Only engine auto start acts on the clock: entries close at 15:20 and the engine switches off
    at 15:30. NSE's derivatives market has closed at 15:40 since 2026-08-03, which needs no
    change (row 67). The profile's entry stop stops entries and its close-by closes every box;
    the operator's decided day is entries stopping at 15:10 and every box closed from 15:20.
    CLK-3 is built (`b79a892`); the profile values are the operator's to set.
  - A drain exits every box; overnight carry drains only boxes expiring today; nothing is carried
    past its expiry.
  - All or none: a stranded residual is unwound without asking.
  - A leg with no broker update is governed by two shares of its expected net (poll, then
    rewind), never by a timer. Read history §5d before touching any of this.
  - A partial entry is rewound at once when unwinding its fills at the touch would lose more than
    its expected net (the fail-safe, every pass, and at Dhan's quote before a retry); it is retried
    only while it clears its entry gate and the retry share, and a retry held by a Quote pause
    waits the pause out. The Aborted record names why (`execution/rewind.rs`).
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
  - `/fundlimit` rebases the live authoritative figure in the background every minute and after
    every live box opens or any box finishes, read only once no live box is mid-way; a failed read
    is tried again every 5 s (MRG-12, MRG-13).
- **Console:** Engine Master Control, with the **Algorithms** panel beside Latency, then a tab per
  algorithm that is on, holding its Trade Controls (the runtime flowchart) and Trade Telemetry
  (ALG-4, 2026-10-22). **The trading path never takes the console's lock** (CON-8, step 4a): frames
  and captures write atomics in `server/state/wire.rs`, the watcher's pass and the
  executioner's report are `Arc`s on their own `watch` slots, events are queued; the background
  builds every view (`state/build.rs`), and one publisher serialises it once for every tab. The
  stream's envelope carries `published`, `sequence`, `feed_age_ms` and `feed_silence_limit_ms`, so
  the client can judge staleness. Money crosses the wire as decimal
  strings. Since 2026-09-28 the snapshot also moves with the market rather than with a journal
  event: `opportunities` is the current pass only, `watcher.marks` carries a mark per open box and
  the unrealised sum per mode, and `execution.exit_requested` names the boxes the operator has
  asked to close.
- **With no profile applied, the engine evaluates nothing, deliberately.** Save with
  `POST /api/profiles/{name}`, then `POST /api/profiles/{name}/apply` with
  `expected_active_revision`.

## Settled facts that look wrong: do not "fix"

The full list is `docs/plans/decisions.md` §22.


- `TICK_SIZE` in Dhan's detailed master is in paise, while `STRIKE_PRICE` is in rupees.
- STT on an option sale is 0.15% from 2026-04-01. Tariffs live in the profile; the card version
  is a fingerprint of the values.
- `Event` is externally tagged, because serde's internally tagged enums and `flatten` cannot
  carry `i128`.
- Every entry, exit and unwind follows the cover rule (ENT-11, 2026-10-02): a sell goes only once
  the long of its own option type covers it, and never two legs of one strike in flight (ENT-15).
  A failed leg is retried at the cycle's quote prices, then the box is re-quoted (ENT-12, ENT-13).
- Margin releases only on an executioner-confirmed close (history §5a has the one exception).
- The profile requires `retry_percent > confirmation_poll_percent > rewind_percent`.
- The 5-level feed and Dhan's quote are independent sources in a moving market: never check one
  for equality with the other, only measure how far apart they are (PRE-9). Dhan's quote is the
  authority before every order (FEED-19).
- Order limits come from Dhan's REST quote, never the websocket. LIMIT is the padded walk's deepest
  level; AVERAGE is the fill.

## Diagnostics

Credential-free diagnostics exercise paths no test reaches in the same order:

```sh
cargo run -- --box-math            # charge card, entry and exit fixtures, one walked box
cargo run -- --paper-box           # best single read of the execution half
cargo run --release -- --box-scan  # scan benchmark; target 5 ms on a two-core host
cargo run --release -- --telemetry-bench [master.csv]  # feed loop, watcher, stream: 0-2 tabs
```

The verification sweep is in `README.md`. Playwright is a local, undeclared install: `npm ci`
removes it, so reinstall it if it vanishes, and its headless shell must match it
(`docs/manual/console-and-http.md`). Read handoff §11 before a session of real work: clippy
caps, `#[path]` depth after splits, `git add` missing deletions, zustand selectors that
allocate, and the controlled-input trap in `TypedInput`.
