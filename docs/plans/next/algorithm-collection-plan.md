# The algorithm collection: the Dhan library, the engine, and its algorithms

**Status:** decided by the operator on 2026-10-05 and 2026-10-08 (ALG-1 to ALG-11,
[decisions.md](../decisions.md) §0). **Built so far: the kill switch above everything (§9) and the
documents' grouping.** The rest is a plan: the operator asked for the documents first and the work
later. The open questions are rows 110 to 115, 117, 119 to 121 (§8). The build order in §7 is a
proposal until the operator approves it into decisions.md §20.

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

## 2. Three layers

| layer | what it is | where it lives today | where it goes |
| --- | --- | --- | --- |
| **the Dhan library** | everything that talks to Dhan: login and sessions (both accounts), the instrument master's download and parse, the feed and order-update websockets and their budget, every REST call (orders, quotes, funds, the margin calculator, trades, the option chain), the pacer, Dhan's own limits | `src/dhan/` (6,916 of 41,450 lines of Rust) | its own crate, used by every algorithm (§3) |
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

**What it holds:** `dhan_oauth/` (consent, callback gate, session file, TOTP, sidecar client, the
helper account), `accounts.rs`, `instrument_dl.rs`, `instruments/` (master, segments, spot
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
| `feed_loop.rs`, `socket_admission.rs`, `dhan_oauth/mod.rs`, `dhan_oauth/helper.rs`, `spot_calls.rs`, `quotes.rs` | `server::state` (`EngineState`, `now_millis`, the helper's view) | a small observer the engine implements; the clock is the library's own |
| `dhan_oauth/mod.rs` | `control::Switch` (broker automated login), `pipeline::Stage`, `telegram` | the switch's value is passed in; stages and notices become events |
| `accounts.rs`, `meters.rs`, `pacing.rs`, `dhan_oauth/mod.rs` | `metrics::limits` (quotes a second, the quote guard, the 429 pause, consents a day) | these are Dhan's limits: they move into the library and `metrics` reads them from there |

**How:** first the boundary inside the crate, with a test that fails when anything under
`src/dhan/` imports `box_arbitrage`, `server`, `control`, `telegram` or `pipeline` (README rule 10:
watch it fail on today's tree); then the move to a workspace crate once the test holds. A crate
before the boundary holds would only move the knot.

## 4. The algorithm panel and the pages (ALG-4)

**Where:** Engine Master Control, the empty space to the right of the Latency panel, in the same
row.

**One row per algorithm,** in a fixed order:

| column | shows | why it informs a decision (CON-6) |
| --- | --- | --- |
| name | box arbitrage, IV blast | |
| state | off; on, paper; on, live; closing, with what it still holds; refused live (no live path built) | whether switching it changes anything now |
| open | what it holds, per mode | an algorithm holding exposure cannot be switched off (row 121) |
| P&L now | per mode, never added (REC-4) | |
| switch | on / off, with a hint | |

**The switch decides the pages.** The navigation is Engine master control, then, for every
algorithm switched on or still holding something, its own Trade Controls and Trade Telemetry:
"Box arbitrage · controls", "Box arbitrage · telemetry", "IV blast · controls" and so on. Box
arbitrage's two pages are today's pages, unchanged inside. An algorithm switched off and flat
leaves the navigation; its profile, journal and history stay.

**What the switch does (ALG-7).** Off, an algorithm is deactivated and not used: its subscription
universe is not prepared and its two pages are not made. The choice is made before the day's
universe is prepared, so **the switches are locked during the trading day** (the window is row
120) and cannot be moved while the market is open. They govern the two pages only: **Engine Master
Control, the automated login and the instrument download are the engine's** and do not depend on
any algorithm. The engine switches (engine run, auto start, automated login, Telegram updates,
live trading, kill) stay engine-wide on the Control switches panel, with the kill switch above
everything (ALG-8). An algorithm that still holds exposure cannot be switched off (row 121).

**Starting values, a build choice:** box arbitrage starts on, because that is what runs today;
every new algorithm starts off (row 119 asks whether more than one may be on). Stored with the
other switches, so a restart keeps them. Spectator
mode refuses the switch like every other change (RUN-7). Telegram does not get an algorithm command
in the first step.

**The wire:** the snapshot gains `algorithms`, one entry per algorithm, built on the background
runtime like every view (CON-8); a route `POST /api/algorithms/{key}` takes the new value; the
console types and `ui/tests/support/factories.ts` follow (README rule 13). The console's wordmark,
"Blackbox · Arbitrage Engine", becomes the collection's name.

## 5. What is shared, and how it is split

**This is the engine's arbitration of what several algorithms share, not any algorithm's rules
(ALG-10):** each algorithm brings its own rules and its own risk management, and none of box
arbitrage's govern another.

| resource | Dhan's limit | today | until the operator answers |
| --- | --- | --- | --- |
| REST, by category (PACE-1) | Order 10/s, Data 5/s, Quote 1/s with a 200 ms guard, Non-trading 20/s; quote and Non-trading shared with the helper account (ACC-1) | box arbitrage alone | box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it (row 110) |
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
| **the Dhan library** | `docs/dhan/` | `README.md`, `decisions.md`, `questions.md`, `authentication.md`, `reference/`, `completed/pacing/`; its `build-log.md` from 2026-10-08 |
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

## 7. A build order, proposed

| step | what | depends on |
| --- | --- | --- |
| 0 | **built 2026-10-08:** the kill switch above everything (§9) | ALG-8 |
| A | the algorithm panel and switch with box arbitrage alone; the navigation built from it; the lock window | rows 119 to 121 |
| B | the Dhan library's boundary inside the crate, with its guard test; then the workspace crate | nothing |
| C | the engine's arbitration: the joined subscription and its routing, the pacer's shares per algorithm, the order owner tag and the update fan-out, one algorithm live at a time | rows 110 to 113 |
| D | IV blast: its rules, then its data path, in paper | the operator's discussion (ALG-9; rows 114, 115) |
| E | IV blast live, after gates of its own | the operator |

A and B are independent. C is needed before two algorithms trade at once, not before IV blast runs
in paper beside box arbitrage. Machine learning is a separate topic (ALG-11) and has no step here.

## 8. Open questions

Answered on 2026-10-08: rows 108 (what a switch does, ALG-7), 109 (kill and live trading, ALG-8),
116 (machine learning, ALG-11) and 118 (splitting the authorities, ALG-6). Open, each with the
conservative behaviour taken meanwhile:

| rows | file | about |
| --- | --- | --- |
| 110, 111, 112, 113, 119, 120, 121 | [the plan's §0a](../depth-aware-watcher-executioner-and-live-console.md) | Dhan's limits, the account's money, two algorithms on one contract, the joined subscription, whether more than one algorithm may be on, the lock window, switching off an algorithm that holds a box |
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
connected: it is no REST poll, and a late fill is never inferred away.

**What it means for the next algorithm:** it needs no kill code. Anything it sends to Dhan goes
through the pacer, so the kill switch reaches it without its knowing.
