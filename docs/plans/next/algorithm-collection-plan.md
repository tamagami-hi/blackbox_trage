# The algorithm collection: the Dhan library, the engine, and its algorithms

**Status:** decided by the operator on 2026-10-05, 2026-10-08 and 2026-10-29 (ALG-1 to ALG-14
and ALG-16, with ALG-15 the planning agent's design for the operator's review;
[decisions.md](../decisions.md) §0). **Built so far: the kill switch above everything (§9,
`d5b8913`), the documents' grouping, and step A, the algorithm panel, built 2026-10-22 (§4;
`5c661ef`, `b73f800`, `90dfd0a`, `5a7febc`, `a8b99f2`; handoff §6dg; its
[plan](../../completed/algorithms/algorithm-panel-step-a-plan.md)).** **Steps B and C were
approved into decisions.md §20 on 2026-10-29, in that order** (ALG-16, row 125), with box
arbitrage's step 4c between them since that afternoon, and none starts until the token fetch is
deployed and a paper day passes; **D and E stay a proposal,**
blocked by ALG-9 and rows 114, 115 and 117. The rest is a plan: the operator asked for the
documents first and the work later. The open questions are rows 110 to 115, 117 and 122 (§8).

**Read with:** [decisions.md](../decisions.md) §0, §1, §14 and §17 (the engine's), the Dhan
library's [decisions](../../dhan/decisions.md) and [front page](../../dhan/README.md); the algorithms' [index](../../algos/README.md) and IV blast's
[front page](../../algos/iv_blast/README.md); `docs/manual/layout-and-tests.md` for what lives
where in the source today.

## 1. What the operator decided

| id | in the operator's words |
| --- | --- |
| ALG-1 | "this is going to be a collection of various algos. all related to dhan." Box arbitrage is the first, and today the only one. |
| ALG-2 | "dhan is going to be our custom made library which will be used with various algos." |
| ALG-3 | "subscription list is going to be prepared per algo and won't be in dhan library logic, but it will contain the downloading of the subscription." |
| ALG-4 | "there is a blank space in here so i am thinking of making a panel with switches to on and off various algos, these switches are the one that's going to make the trade control and trade telemetry pages." The space is on Engine Master Control, beside the Latency panel. |
| ALG-5 | IV blast, from the operator's `fintech_kalinga_v2`, is the next algorithm: "old project is going to get a major change and will be integrated in the current repo." |
| ALG-6 | "rearrange the docs as well to make new room for this iv blast algo", then "group the docs per algo and keep dhan seperately. (work only in the docs part)", then on 2026-10-08 "categorized and split according to the what we are doing". Done: §6. |
| ALG-7 | on 2026-10-08: "Switching off an algo means it will be deactivated and won't be used. this happens before the subscription universe is prepared. these switching between algo's won't be able to execute between the trading session or while market is open. these switches will algo govern the next two pages except the master control page. automated login and instrument download is a part of the master control page. the trade controls and trade telemetry is going to be governed by the type of algo running which is governed by various switches (one algo per switch)." |
| ALG-8 | "live trading and kill stays and govern's at the top level. they also govern any algo or login attempts or anything like that. kill switch is at the top of the chain and live trading is only specific to live trading. currently kill switch doesn't govern the automated login behaviour of the helper account. both the logins should be governed by the kill switch. and even after the kill switch is engaged i was noticing rest polls and api calls to the broker, which should't happen." Built: §9. |
| ALG-9 | "IV-Blast currently keep it as plan only we will discuss the specifics later." |
| ALG-10 | "box-arbitrage is a seperate algo with different sets of rules and regulations and as we add other algo's they will bring in theor own rules and risk managements. so don't let the rules of one algo bring in or govern the making of other algo." |
| ALG-11 | "ML to be discussed and brought in later. (this is a seperate topic and don't blend in with the other algo's." |
| ALG-12 | on 2026-10-08: "yes only one algo per switch. like arbitrage gets a dedicated switch, iv-blast gets a dedicated switch. then i have an index algo prepared as well and i will provide the context and docs later. and yes you can do paper and live together the default behaviour that you are thinking. but i would like to have a dedicated switch for the paper and live as well per algo. since you proposed the idea you are required to see through it and decide how the layout and all is going to be." Designed: §4. |
| ALG-13, ALG-14 | "2. default, 3. default. i agree with your proposal." (the lock window 08:45 to 15:45 IST; an algorithm holding a box cannot be switched off) |

## 2. Three layers

| layer | what it is | where it lives today | where it goes |
| --- | --- | --- | --- |
| **the Dhan library** | everything that talks to Dhan: the token from the broker login service (one account, AUTH-3), the instrument master's download and parse, the feed and order-update websockets and their budget, every REST call (orders, quotes, funds, the margin calculator, trades, the option chain), the pacer, Dhan's own limits | `src/dhan/` (6,916 of 41,450 lines of Rust) | its own crate, used by every algorithm (§3) |
| **the engine** | what every algorithm runs inside: the two runtimes, the server and the console's shell, the switches and the run state, the clock and the trading calendar, Telegram, storage and the collector, the split of Dhan's shared limits between algorithms, the one feed subscription built from every algorithm's list | `src/main.rs`, `runtime.rs`, `server/`, `control/` (switches, authority), `market/`, `market_data/`, `telegram/`, `collector/`, `storage/`, `metrics/` | stays in the crate; loses what is box arbitrage's (§5) |
| **an algorithm** | its subscription list, its evaluation, its execution and journal, its admission and budget, its profile, its views and console pages, its notices | `src/box_arbitrage/` (16,127 lines), `ui/src/box_arbitrage/`, and box-specific parts still inside the engine (§5) | `src/<algo>/` and `ui/src/<algo>/`, one folder each; IV blast in `src/iv_blast/` and `ui/src/iv_blast/` |

**The subscription list (ALG-3).** The library downloads and parses the instrument master and
knows how to subscribe: the pool, Dhan's per-message and per-connection limits
(`dhan/instruments/subscription.rs`), the sockets. Which instruments to subscribe is each
algorithm's: box arbitrage's is `src/box_arbitrage/universe/` already (the catalog, the ATM
ladders, the day's band in `fit.rs`, the saved list). The engine joins every switched-on
algorithm's list into the one main-feed subscription (FEED-15: one connection, 5,000 instruments),
deduplicated, and routes each instrument's frames to every algorithm that asked for it. What
happens when the joined list does not fit is row 113.

## 3. The Dhan library

**What it holds:** `token/` (the token fetched from the broker login service, its cache and its
stop; the engine's own login and the helper account were removed on 2026-10-24, AUTH-3),
`postback_route.rs`, `accounts.rs`, `instrument_dl.rs`, `instruments/` (master, segments, spot
resolution, the subscription pool and limits), `dhan_ws.rs`, `feed_loop.rs`, `feed_packets.rs`,
`sockets.rs`, `socket_admission.rs`, `order_stream.rs`, `orders/` (the wire, replies, reads,
updates, the desk), `quotes.rs`, `funds.rs`, `margin_calculator.rs`, `trades.rs`, `pacing.rs`,
`meters.rs`, `rate_limit.rs`, `usage.rs`, the spot polls. New for IV blast: the Option Chain API
([reference](../../dhan/reference/option-chain-api.md)).

**What it must stop knowing.** Measured on `da77943`, `src/dhan/` reaches up into the rest of the
crate in these places; each is a cut the extraction makes:

| file | reaches for | the cut |
| --- | --- | --- |
| `dhan_ws.rs` | `box_arbitrage::watcher::launch` (it starts and restarts the watcher), `server::engine` (execution channels, recovery), `server::state`, `pipeline::Stage`, `telegram` | the feed publishes frames and its connection events; the engine starts each algorithm and maps events to stages and notices |
| `order_stream.rs` | `box_arbitrage::execution` (`Exposure`, `Mode`: whether anything live is open) | the engine passes in whether the socket is needed; updates are fanned out by owner (§4) |
| `margin_calculator.rs` | `box_arbitrage::strategy::box_math` (`BOX_LEGS`, `Direction`, `Role`), `control::profiles::ProductKind` | it takes a list of legs, any length; the box's four legs are box arbitrage's |
| `orders/request.rs` | `box_math::ExitReason`, `control::profiles` (`OrderType`, `ProductKind`, `Validity`) | the library owns Dhan's wire enums; each algorithm's profile maps onto them |
| `orders/venue.rs` | `box_arbitrage::execution::venue` (it implements box execution's `Venue`) | the implementation moves into box arbitrage; the library offers the desk |
| `feed_loop.rs`, `socket_admission.rs`, `token/mod.rs`, `token/engine.rs`, `spot_calls.rs`, `quotes.rs` | `server::state` (`EngineState`, `now_millis`, `TokenRequest`) | a small observer the engine implements; the clock is the library's own |
| `token/engine.rs` | `control::Switch` (kill), `pipeline::Stage`, `telegram` | the kill switch's value is passed in; stages and notices become events |
| `accounts.rs`, `meters.rs`, `pacing.rs` | `metrics::limits` (quotes a second, the quote guard, the 429 pause) | these are Dhan's limits: they move into the library and `metrics` reads them from there |

**How:** first the boundary inside the crate, with a test that fails when anything under
`src/dhan/` imports `box_arbitrage`, `server`, `control`, `telegram` or `pipeline` (README rule 10:
watch it fail on today's tree); then the move to a workspace crate once the test holds. A crate
before the boundary holds would only move the knot.

## 4. The algorithm panel and the pages (ALG-4, ALG-7, ALG-12 to ALG-15)

**The planning agent's design, under the operator's delegation (ALG-15).** It stands until the
operator overrules it and is reviewed when step A is built. **Built for box arbitrage on 2026-10-22**
(step A, handoff §6dg); where the build differs, the
[step A plan's §7](../../completed/algorithms/algorithm-panel-step-a-plan.md#7-as-built-2026-10-22)
says so: chiefly, the snapshot's `live_refusal` is `mode_refusal`.

### 4.1 What the operator decided, in one rule

Each algorithm has **an on switch and a mode of its own**: **on** (ALG-7: deactivated when off;
locked from 08:45 to 15:45 IST, ALG-13; not off while it holds exposure, ALG-14) and **mode**, a
**mutually exclusive pair, paper | live**, exactly one selected (ALG-12, the operator's refinement:
"dedicated switches per algo, and mutually exclusive subswitches for live v/s paper"). More than one algorithm may be on at once, paper and live together. **An algorithm
places real orders only when the kill switch is off, Live Trading is on and its own mode is
live; otherwise it trades on paper** (ALG-8, ALG-12). Kill is above all of it.

| level | switch | where | decides |
| --- | --- | --- | --- |
| 1 | **kill** | Control switches | everything: no call to Dhan, no token fetch (ALG-8) |
| 2 | **engine run**, auto start | Control switches | whether the engine opens anything, for every algorithm |
| 3 | **Live Trading** | Control switches | whether *any* algorithm may be live; its hint now reads "permits live for every algorithm whose own mode is live" |
| 4 | **on** (per algorithm) | Algorithms panel | whether the algorithm is used at all, its universe prepared, its pages made |
| 5 | **mode, paper / live** (per algorithm) | Algorithms panel | whether this algorithm's new entries are real, given 1 to 3 |

### 4.2 The panel

**Where:** Engine Master Control, a `span-3` panel placed immediately after the Latency panel in the
12-column grid, filling the blank space beside it (the Control switches panel is also `span-3`).
Titled **Algorithms**, tone `control`. It grows downward with the number of algorithms (box
arbitrage now; IV blast and the operator's index algorithm to come) and stacks full width under
900 px like every panel (`console.css` breakpoints), checked at 1024, 1440 and 375 px by the layout
checks in `ui/scripts`.

**One card per algorithm, not a table row,** because each carries two switches, a mode and a state.
In a fixed order (box arbitrage, then in the order they were added):

```
BOX ARBITRAGE                                        running · paper
  algorithm        [ on  ]   ?     locked 08:45–15:45 IST
  mode             (paper) ( live )   ?   paper: Live Trading is off
  holds            2 boxes paper · 1 live
  P&L now          paper +₹1,240.00 · live −₹310.50
  pages            Trade controls · Trade telemetry
```

- **The on switch** reuses the console's existing switch row (`SwitchList`'s `.switch`, the `Hint`,
  the `toggle` button), so it looks and behaves like the Control switches. **The mode is a
  segmented pair,** two buttons in a `role="radiogroup"` with exactly one selected; **`live` is
  drawn as a dangerous one** (`data-danger`), like Live Trading and kill. While the algorithm is
  off, the pair is disabled and neither is selected.
- **The state word** (top right) is derived from the engine, never typed: `off`, `running · paper`,
  `running · live`, `armed · paper (Live Trading is off)`, `closing · N open` (a drain or the day's
  close), `halted` (kill), `locked` is not a state but a reason shown beside the switch.
- **Holds and P&L** show paper and live apart, never added (REC-4); a zero reads "flat".
- **The pages row** links to that algorithm's Trade controls and Trade telemetry and is absent
  while it is off.
- **A switch that cannot move says why,** in its tooltip and as the muted line beside it, with the
  exact text of the refusal the route would send:

| switch | refused when | text |
| --- | --- | --- |
| on | in the lock window, on a trading day | "locked from 08:45 to 15:45 IST on a trading day: choose the day's algorithms outside it" |
| on (turning off) | it holds exposure | "holds N box(es), M live: close them first" (ALG-14) |
| on | kill is engaged, or spectator | "the kill switch is engaged" / the spectator banner's text (RUN-7) |
| mode, either | the algorithm is off | "switch the algorithm on first" |
| mode → live | no live path is built for it | "no live path is built for IV blast" (like `live_execution_built` today) |
| mode → live | another algorithm's mode is live | "box arbitrage is live: only one algorithm at a time for now (rows 110, 111)" |
| mode → live | kill is engaged, or spectator | as above |

**Selecting paper is never refused** while the algorithm is on and the kill switch is off: it is
the safe direction, and a live box still open stays live and is closed on Dhan (ORD-6).

### 4.3 Rules the switches obey

1. **Live never defaults on** (SAF-1). Turning an algorithm on starts it in **paper**; **turning it
   off also resets its mode to paper.** Both persist across a restart, like every switch, so a restart
   keeps what the operator set.
2. **`live` may be selected while Live Trading is off.** The algorithm still trades on paper and
   its state reads `armed · paper (Live Trading is off)`; turning Live Trading on then makes it
   live, and only then. A selected `live` counts for the one-live-at-a-time guard whether or not
   Live Trading is on. **Paper next to live is the point:** while one algorithm is live, another
   may run on paper for analysis, on its own budget and journal.
3. **The mode moves at any time,** like Live Trading today: a box stays on the venue it opened on
   (ORD-6), so selecting paper never abandons a live box and selecting live never sends an open
   paper box to Dhan.
4. **The on switch moves only outside 08:45 to 15:45 IST on a trading day** (ALG-13); on a weekend
   or a holiday it is free all day (CLK-10). The server refuses inside the window, the panel only
   shows the reason.
5. **The first start after the build:** every algorithm's mode starts at paper, whatever Live
   Trading holds from the last run (it persists today, `data/settings.json`). **Box arbitrage will
   therefore trade on paper after that deploy until `live` is selected on its card.** This is the
   safe direction and is stated here so it is not a surprise; box arbitrage's on switch starts on,
   because it runs today.
6. **Kill.** Engaging it halts every algorithm together; the cards read `halted`, and no switch
   moves but kill itself (and lifting it).

### 4.4 The pages

The top navigation shrinks to **one tab per active surface**: `Engine master control`, then one tab
for **each algorithm that is on** (named by the algorithm). Inside an algorithm's tab a second,
smaller toggle picks its **Trade controls** or **Trade telemetry**. With three algorithms the bar
holds four tabs, not seven buttons. Box arbitrage's two pages are today's pages, unchanged inside
(the engine flow stays on its Trade controls only, CON-9). The header's `mode` label reads
"<algorithm> · controls". An algorithm that is off has no tab; its profile, journal and history
stay. Each algorithm's page shows its **own** effective mode (paper or live) in its header, from the
same field the panel uses, so the two can never disagree.

**Profiles:** the existing `/api/profiles*` routes stay box arbitrage's; a new algorithm's are
`/api/algorithms/{key}/profiles*`, its own namespace and its own revisions.

### 4.5 The wire and the engine

- **Settings** (`data/settings.json`): `algorithms: { "<key>": { "on": bool, "mode": "paper" |
  "live" } }`, `serde(default)` to off and paper, except box arbitrage's `on`, which defaults on.
  The mode reuses `box_arbitrage::execution::records::Mode`.
- **Snapshot:** `algorithms`, one entry per algorithm, built on the background runtime like every
  view (CON-8): `key`, `label`, `on`, `live`, `mode` (`paper`, `live`), `effective` (`off`, `paper`, `armed`, `live`), `state`,
  `holds` (`paper`, `live`), `pnl` (decimal strings, per mode), `pages`, `on_refusal` and
  `live_refusal` (the texts above, or none). The console types and `ui/tests/support/factories.ts`
  follow (README rule 13).
- **Routes:** `POST /api/algorithms/{key}/on` with `{"value": bool}` and `POST
  /api/algorithms/{key}/mode` with `{"mode": "paper" | "live"}`; 200 with the new view, 409 with
  the refusal's text, 423 in spectator (RUN-7).
- **Authority:** each algorithm gets its own `Authority`, `live_permitted = Live Trading && live
  switch && on`, published by `publish_authority()` (today's single `Authority` is box
  arbitrage's). Its executioner follows its own receiver exactly as `session.follow` does now.
- **Telegram:** unchanged in the first step; `/kill`, `/live` and the rest stay engine-wide, so
  `/live on <code>` arms only Live Trading, the permit: **an algorithm's mode is chosen on the
  console** (row 122). Every notice names its algorithm.
- **The wordmark** "Blackbox · Arbitrage Engine" becomes the collection's name.

### 4.6 Step A, concretely

The first build is the panel with **box arbitrage alone**: one card, both switches, the routes, the
settings, the per-algorithm `Authority`, the navigation built from `snapshot.algorithms`, and the
migration of rule 5. IV blast and the index algorithm add a card each when they exist; neither
needs a change to the panel.

## 5. What is shared, and how it is split

**This is the engine's arbitration of what several algorithms share, not any algorithm's rules
(ALG-10):** each algorithm brings its own rules and its own risk management, and none of box
arbitrage's govern another.

| resource | Dhan's limit | today | until the operator answers |
| --- | --- | --- | --- |
| REST, by category (PACE-1) | Order 10/s, Data 5/s, Quote 1/s with a 200 ms guard, Non-trading 20/s; one account since 2026-10-24 (ACC-1, the helper, retired) | box arbitrage alone | box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it (row 110) |
| the Option Chain API | one unique request every 3 s | unused | IV blast's, when built; which pacer category carries it is `-unverified` |
| websockets (FEED-7) | five per account | the main feed, the order-update socket while live | one main feed and one order-update socket for every algorithm, never more |
| the main feed (FEED-15, FEED-17) | 5,000 instruments a connection | box arbitrage's band | the joined list; row 113 decides who gives way |
| order updates | one socket carries every order of the account | box arbitrage's | fanned out by owner: every order's `correlationId` (30 characters at most, `dhan/orders/request.rs`) starts with its algorithm's tag; today's box ids (`<day>-<seq>-e<leg>`) keep their shape and an unknown tag is reported, never applied |
| the account's money | one margin, one `/fundlimit` | box arbitrage's budget or the account margin (MRG-11, MRG-13) | each algorithm has its own budget and risk limits, set by the operator with no default (SAF-6, ALG-10); **at most one algorithm live at a time** until rows 110 and 111 are answered |
| broker positions | Dhan nets per contract and product | box arbitrage's | an entry on a contract another algorithm holds or has in flight is refused (row 112) |
| Telegram | 20 messages a minute to the group | box arbitrage's notices | one outbox for all; each notice names its algorithm |

**Box arbitrage's parts inside the engine** move into `src/box_arbitrage/` when the second algorithm
needs the room, not before (README rule 11): the profile schema and its validation
(`control/profiles.rs`, `control/validation.rs`), the box views in `server/state/`
(`watcher_views.rs`, `opportunities.rs`, `execution*.rs`, `missed.rs`, `gaps.rs`, `charges.rs`), the
execution routes, and the journal directory `data/execution/` (box arbitrage keeps that path; a new
algorithm journals under `data/<algo>/`).

## 6. Where the documents go (ALG-6), done 2026-10-05 and 2026-10-08

| group | folder | holds |
| --- | --- | --- |
| **the engine and the project** | `docs/plans/` (its `decisions.md` with the map of every group's file, the handoff, the plan with the engine's §0a, `next/`), `docs/manual/`, `docs/completed/` (history, build-log, handovers, superseded, telegram), `docs/reports/` (the engine-wide release checks) | what the engine decides and has built, how it is run, the build record |
| **the Dhan library** | `docs/dhan/` | `README.md`, `decisions.md`, `questions.md`, `token.md` (was `authentication.md`), `reference/`, `completed/pacing/`; its `build-log.md` from 2026-10-08 |
| **each algorithm** | `docs/algos/<algo>/` | `README.md`, `decisions.md`, `questions.md`, `build-log.md`, `next/`, `completed/<topic>/`, `reference/`, `reports/<date>/` |

- **Box arbitrage's documents moved** (2026-10-05) into `docs/algos/box_arbitrage/`: the five built
  topics (execution, margin, pipeline, telemetry, depth), its five plans from `plans/next/`, the
  earlier TypeScript system's reference, and the reports of 2026-09-25, 2026-09-28 and 2026-10-05.
- **The living authorities were split by group** (2026-10-08, row 118 answered): `decisions.md`
  into three files by what each row is about, every id and section number unchanged (161 rows, none
  lost or altered, checked); the plan's §0a into a `questions.md` per group, row numbers unchanged;
  and each group's build log from now on in its own `build-log.md`. The handoff stays the engine's
  and box arbitrage's log to 2026-10-08, since commit bodies and the archive cite its section
  numbers.
- **Links were rewritten** in every document but `docs/completed/history/`, which is never
  rewritten; its old paths resolve through the table in `docs/README.md`.

## 7. The build order: B and C approved, D and E proposed

**The operator, 2026-10-29 (ALG-16, answering row 125):** "B and C go into §20 as approved, in
that order. Neither starts until the token fetch is deployed and a paper day passes. D and E stay
a proposal, blocked by ALG-9 and rows 114, 115 and 117." **That afternoon:** "The order is:
deploy the token fetch, then a paper day, then B, then 4c, then C." "C is only needed before a
second algorithm trades. 4c gives live evidence (quote against fill) that box arbitrage needs now."
[Decisions §20](../decisions.md#20-build-order) holds B, box arbitrage's 4c and C in that order;
the operator says when the precondition holds.

| step | what | depends on |
| --- | --- | --- |
| 0 | **built 2026-10-08:** the kill switch above everything (§9) | ALG-8 |
| A | the algorithm panel with box arbitrage alone: the on switch and the paper \| live pair, the routes, the settings, the per-algorithm authority, the navigation, the migration (§4.6); **built 2026-10-22 (handoff §6dg, [algorithm-panel-step-a-plan.md](../../completed/algorithms/algorithm-panel-step-a-plan.md) §7)** | ALG-12 to ALG-15 (all answered or designed) |
| B | the Dhan library's boundary inside the crate, with its guard test; then the workspace crate; **approved into decisions §20 on 2026-10-29, not started** | the token fetch deployed and a paper day passed (ALG-16) |
| C | the engine's arbitration: the joined subscription and its routing, the pacer's shares per algorithm, the order owner tag and the update fan-out, one algorithm live at a time; **approved into decisions §20 on 2026-10-29, after B and box arbitrage's 4c, not started** | B and 4c (decisions §20), and the same precondition (ALG-16); rows 110 to 113 |
| D | IV blast: its rules, then its data path, in paper; **a proposal** | the operator's discussion (ALG-9; rows 114, 115 and 117) |
| E | IV blast live, after gates of its own; **a proposal** | the operator (ALG-9; rows 114, 115 and 117) |

A and B are independent. C is needed before two algorithms trade at once, not before IV blast runs
in paper beside box arbitrage. Decisions §20 also places box arbitrage's step 4c, the telemetry
deltas, after B and before C (ALG-16). Machine learning is a separate
topic (ALG-11) and has no step here.

## 8. Open questions

Answered on 2026-10-08: rows 108 (what a switch does, ALG-7), 109 (kill and live trading, ALG-8),
116 (machine learning, ALG-11), 118 (splitting the authorities, ALG-6), 119 (several algorithms on
at once, a paper | live mode each, ALG-12), 120 (the lock window, ALG-13) and 121 (an algorithm holding a
box, ALG-14). Answered on 2026-10-29: row 125 (this build order, ALG-16, §7). Open, each with the
conservative behaviour taken meanwhile:

| rows | file | about |
| --- | --- | --- |
| 110, 111, 112, 113 | [the plan's §0a](../depth-aware-watcher-executioner-and-live-console.md) | Dhan's limits, the account's money, two algorithms on one contract, the joined subscription (until 110 and 111 are answered, at most one algorithm has its mode on live) |
| 122 | [the plan's §0a](../depth-aware-watcher-executioner-and-live-console.md) | a Telegram command for an algorithm's mode (step A's `/live on` arms the permit only) |
| 114, 115, 117 | [IV blast's questions](../../algos/iv_blast/questions.md) | what it trades, its risk, the old project's data (all deferred, ALG-9) |

## 9. The kill switch above everything, built 2026-10-08 (ALG-8)

The operator saw API calls after engaging the kill switch, and the helper account's login was
outside its reach. The cause: the main loop halted and dropped the cycle (the feed, the watcher, the
selector, Margin Sense, the fund read and the spot calls abort with it), but three tasks start
outside the cycle and never read Kill (the helper's login loop, the charge check, the order-update
socket), and a kill over live boxes leaves the whole cycle running through the drain.

**The fix** (`d5b8913`, [PACE-4 and AUTH-1](../../dhan/decisions.md)): every Dhan REST call takes a
pacer permit, so the pacer has a *stand*, followed from the switch and the live book by
`server/engine/stand_down.rs`: *Open*; *Draining* (kill over a live box: only orders and critical
quotes); *Halted* (kill, nothing live: nothing). Other callers wait rather than fail, so they resume
where they stopped. Both accounts' logins are refused while killed, in the helper's loop, both
console routes and `login()`. **Left alone, on purpose:** the order-update websocket stays
connected: it is no REST poll, and a late fill is never inferred away. The operator confirmed it
on 2026-10-29, even with no box open (UPD-8, row 128). **Since 2026-10-24** there
is one account and no login (AUTH-3): kill stops the token fetch, by both console routes and the
engine's own fetch.

**What it means for the next algorithm:** it needs no kill code. Anything it sends to Dhan goes
through the pacer, so the kill switch reaches it without its knowing.
