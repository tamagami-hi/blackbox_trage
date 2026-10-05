# The algorithm collection: the Dhan library, the engine, and its algorithms

**Status:** decided by the operator on 2026-10-05 (ALG-1 to ALG-6, [decisions.md](../decisions.md)
§0), **nothing built**. Documentation only: the operator asked for the documents now and the work
later. The open questions are the plan's §0a rows 108 to 118. The build order in §7 is a proposal
until the operator approves it into decisions.md §20.

**Read with:** [decisions.md](../decisions.md) §0, §1, §12, §14 and §17; the Dhan library's
[front page](../../dhan/README.md); the algorithms' [index](../../algos/README.md) and IV blast's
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
| ALG-6 | "rearrange the docs as well to make new room for this iv blast algo", then "group the docs per algo and keep dhan seperately. (work only in the docs part)." Done the same day: §6. |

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
| open | what it holds, per mode | an algorithm cannot leave while it holds something (row 108) |
| P&L now | per mode, never added (REC-4) | |
| switch | on / off, with a hint | |

**The switch decides the pages.** The navigation is Engine master control, then, for every
algorithm switched on or still holding something, its own Trade Controls and Trade Telemetry:
"Box arbitrage · controls", "Box arbitrage · telemetry", "IV blast · controls" and so on. Box
arbitrage's two pages are today's pages, unchanged inside. An algorithm switched off and flat
leaves the navigation; its profile, journal and history stay.

**What the switch does to the algorithm** is row 108. Until the operator answers: off stops the
algorithm's new entries and keeps closing what it holds, as `engine run` does today; its pages stay
until it is flat; it never abandons a position. The engine switches (engine run, auto start,
automated login, Telegram updates, live trading, kill) stay engine-wide on the Control switches
panel (row 109).

**Starting values, a build choice:** box arbitrage starts on, because that is what runs today;
every new algorithm starts off. Stored with the other switches, so a restart keeps them. Spectator
mode refuses the switch like every other change (RUN-7). Telegram does not get an algorithm command
in the first step.

**The wire:** the snapshot gains `algorithms`, one entry per algorithm, built on the background
runtime like every view (CON-8); a route `POST /api/algorithms/{key}` takes the new value; the
console types and `ui/tests/support/factories.ts` follow (README rule 13). The console's wordmark,
"Blackbox · Arbitrage Engine", becomes the collection's name.

## 5. What is shared, and how it is split

| resource | Dhan's limit | today | until the operator answers |
| --- | --- | --- | --- |
| REST, by category (PACE-1) | Order 10/s, Data 5/s, Quote 1/s with a 200 ms guard, Non-trading 20/s; quote and Non-trading shared with the helper account (ACC-1) | box arbitrage alone | box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it (row 110) |
| the Option Chain API | one unique request every 3 s | unused | IV blast's, when built; which pacer category carries it is `-unverified` |
| websockets (FEED-7) | five per account | the main feed, the order-update socket while live | one main feed and one order-update socket for every algorithm, never more |
| the main feed (FEED-15, FEED-17) | 5,000 instruments a connection | box arbitrage's band | the joined list; row 113 decides who gives way |
| order updates | one socket carries every order of the account | box arbitrage's | fanned out by owner: every order's `correlationId` (30 characters at most, `dhan/orders/request.rs`) starts with its algorithm's tag; today's box ids (`<day>-<seq>-e<leg>`) keep their shape and an unknown tag is reported, never applied |
| the account's money | one margin, one `/fundlimit` | box arbitrage's budget or the account margin (MRG-11, MRG-13) | each algorithm has its own budget with no default (SAF-6); **at most one algorithm live at a time** until rows 110 and 111 are answered |
| broker positions | Dhan nets per contract and product | box arbitrage's | an entry on a contract another algorithm holds or has in flight is refused (row 112) |
| Telegram | 20 messages a minute to the group | box arbitrage's notices | one outbox for all; each notice names its algorithm |

**Box arbitrage's parts inside the engine** move into `src/box_arbitrage/` when the second algorithm
needs the room, not before (README rule 11): the profile schema and its validation
(`control/profiles.rs`, `control/validation.rs`), the box views in `server/state/`
(`watcher_views.rs`, `opportunities.rs`, `execution*.rs`, `missed.rs`, `gaps.rs`, `charges.rs`), the
execution routes, and the journal directory `data/execution/` (box arbitrage keeps that path; a new
algorithm journals under `data/<algo>/`).

## 6. Where the documents go (ALG-6), done 2026-10-05

| group | folder | holds |
| --- | --- | --- |
| **the project** | `docs/plans/`, `docs/manual/`, `docs/completed/` (history, build-log, handovers, superseded, telegram), `docs/reports/` (the engine-wide release checks) | the living authorities (decisions, the handoff, the plan and its §0a), the engine as operated, the build record, the release checks |
| **the Dhan library** | `docs/dhan/` | its front page, `authentication.md` (from `docs/manual/`), `reference/` (from `docs/reference/dhan/`, with the new Option Chain page), `completed/pacing/` (from `docs/completed/`) |
| **each algorithm** | `docs/algos/<algo>/` | its front page, `next/`, `completed/<topic>/`, `reference/`, `reports/<date>/` |

- **Box arbitrage's documents moved** into `docs/algos/box_arbitrage/`: the five built topics
  (execution, margin, pipeline, telemetry, depth), its five plans from `plans/next/`, the earlier
  TypeScript system's reference, and the reports of 2026-09-25, 2026-09-28 and 2026-10-05.
- **The living authorities stay project-wide** in `docs/plans/` (row 118): they hold the engine's
  and the Dhan library's decisions beside box arbitrage's, and `CLAUDE.md`, the Kiro steering,
  commit bodies and the archived history cite their paths. An algorithm's decisions are a section
  of decisions.md with its own prefix (IVB- for IV blast).
- **Links were rewritten** in every document but `docs/completed/history/`, which is never
  rewritten; its old paths resolve through the table in `docs/README.md`.

## 7. A build order, proposed

| step | what | depends on |
| --- | --- | --- |
| A | the algorithm panel and switch with box arbitrage alone; the navigation built from it; row 108's answer | row 108 |
| B | the Dhan library's boundary inside the crate, with its guard test; then the workspace crate | nothing |
| C | the engine's arbitration: the joined subscription and its routing, the pacer's shares per algorithm, the order owner tag and the update fan-out, one algorithm live at a time | rows 109 to 113 |
| D | IV blast's data path in paper: the option chain or the feed with IV computed locally, the spot, its subscription list | row 114 |
| E | IV blast's rules, in paper, with its own journal, profile, pages and notices | rows 114 to 116 |
| F | IV blast live, after gates of its own | the operator |

A and B are independent. C is needed before two algorithms trade at once, not before IV blast runs
in paper beside box arbitrage.

## 8. Open questions

Rows 108 to 118 of the plan's §0a, each with the conservative behaviour taken meanwhile: what the
switch does (108); live and kill, engine-wide or per algorithm (109); Dhan's limits (110); money
(111); two algorithms on one contract (112); the joined subscription when it does not fit (113);
what IV blast trades (114); naked shorts (115); machine learning (116); the old project's data
(117); splitting the living authorities per algorithm (118).
