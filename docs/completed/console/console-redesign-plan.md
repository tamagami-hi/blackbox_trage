# The console redesign — plan, 2026-09-29

**Status: built 2026-09-30 to 2026-10-01 but for PRE-9's per-box fill deltas and UPD-7's
box-versus-broker row, step 4c since 2026-10-29 (rows 126, 127), as
[CON-5](../../plans/decisions.md) records:** §8's items 1 and 2 with step 2 (`87ac8f6`, `5bef85e`); items 3 to 5 as step 4b (`0575e59`, `41d1166`, `0713623`,
`bdc2640`, `0c0a75c`; handoff §6bw to §6by, §6ca); item 6 done with item 1; then the operator's
revisions (§6bz to §6cd). FEED-19 (`4ffb35c`) made FEED-13's stage-2 card and the depth panels
moot, and the engine flow has 12 nodes since, not the 14 that §8 says. Moved here from
`docs/plans/next/` on 2026-10-27; the rest is as written. It was phase C of the
[roadmap](../../plans/next/audits-and-redesign-roadmap.md). The operator approved it on
2026-09-29, answering C1–C5 as recommended (decisions CON-9 to CON-12). Build step 4b, except
commits 1 and 2 of §8 (the table, the parsed postbacks), which go with step 2 (C5). It carries decisions CON-5 (the redesign), CON-6
(what stays) and CON-7 (the cuts), and reads the views that phase B builds (CON-8,
[metrics plan](../../algos/box_arbitrage/completed/telemetry/console-metrics-and-telemetry-plan.md) §5). §9 lists what the operator decides.

## 1. Rules for every page

1. **Organised by stage, in the order data flows:** Dhan's sockets, then the selector, Margin Sense,
   stage 1, stage 2, the pre-trade stage, the executioner, the broker, the collector. A reader
   follows a box from left to right and from top to bottom.
2. **Every stage says its health first:**
   - the state the engine already derives for each node (active, ready, waiting, blocked, degraded,
     halted, recovering, not built);
   - its reason in one line;
   - then at most six key figures;
   - everything else is in the stage's detail, opened on demand.
3. **Only what CON-6 keeps.** A figure is on a page because it informs a decision or a health check.
   A diagnostic appears only when it is not zero. No figure is computed in the console: every
   number is the engine's.
4. **Every table shows 8 rows, then scrolls,** with its header fixed and newest first, and a count
   of the rows it holds ("12 rows, newest first").
5. ~~A setting shows its effect beside it.~~ **Revised by the operator, 2026-10-01:** the settings
   panels hold settings only, each with its own description; every live figure lives in Live
   evaluation's cards (handoff §6cc).
6. **The page works at 375 px,** with nothing wider than the screen, and respects reduced motion.
   The e2e check keeps measuring both.
7. **The visual language stays:** the tokens in `ui/src/styles/tokens.css`, the dark theme, the
   panel and group components. New rules go in their own file under `styles/`.

## 2. The three pages

| page | answers | for |
| --- | --- | --- |
| **Engine** (today's Engine Master Control) | Is every stage healthy, and what is each doing now? | watching the engine run |
| **Trade Controls** | What will the engine do, and what is it doing with these settings? | changing how it trades |
| **Trade Telemetry** | What traded, and how did it go? | reviewing outcomes |

## 3. The Engine page

```
┌ STATUS ─────────────────────────────────────────────────────────────────────────────────┐
│ engine: running · NSE 09:15–15:40 · entries stop 15:10 · close-by 15:20 · live: OFF     │
│ websockets ■ main ■ depth ■ depth □ □ (3 of 5)   P&L now: paper +₹1,234 · live ₹0   ⚠ 0 │
└─────────────────────────────────────────────────────────────────────────────────────────┘
┌ CONTROL ──────────────────────┐ ┌ CONNECTIONS ──────────────────────────────────────────┐
│ switches · website mode       │ │ the budget: five slots, each open, held (with seconds │
│ Dhan session · Telegram       │ │ left) or free                                         │
│ start of day (a stepper)      │ │ main feed · 20-level depth · order updates            │
└───────────────────────────────┘ └───────────────────────────────────────────────────────┘
┌ ENGINE FLOW (§6) ───────────────────────────────────────────────────────────────────────┐
└─────────────────────────────────────────────────────────────────────────────────────────┘
┌ STAGES: one card per stage, in flow order ──────────────────────────────────────────────┐
│ selector · Margin Sense · stage 1 · stage 2 · pre-trade · executioner · broker ·        │
│ collector and Telegram                                                                  │
└─────────────────────────────────────────────────────────────────────────────────────────┘
┌ REST PACING ──────────┐ ┌ LATENCY ───────────────┐ ┌ DIAGNOSTICS (only when not zero) ──┐
└───────────────────────┘ └────────────────────────┘ └────────────────────────────────────┘
┌ ACTIVITY (8 rows, filter by type) ──────────────────────────────────────────────────────┐
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

**The status strip** stays at the top on every screen size:
- the engine's state and run state;
- the market session (NSE 09:15–15:40), the entry stop and the close-by;
- Live Trading on or off;
- the kill switch when engaged;
- the websocket budget as five slots;
- P&L now per mode;
- the count of open alerts.

**Sections:**

| section | key figures | detail on demand |
| --- | --- | --- |
| **Control** | the six switches (one component, shared with Trade Controls: RUN-6); master or spectator; the Dhan session and when it expires; Telegram control | login attempts and errors; the start-of-day stepper (login, universe, feed, subscribe) with each stage's time |
| **Connections: the budget** | five slots: main feed, order updates (live), depth base 1 and 2, dynamic depth; each open, held with its seconds left, or free; waits today | the 40 s rule and its evidence |
| **Connections: main feed** | connected; last frame age; updates a second; disconnects today; the last recovery time (FEED-14) | subscriptions and coverage (spots, contracts, books live); the generation |
| **Connections: 20-level depth** | sockets open of the ceiling; contracts wanted and placed; updates a second; the depth feed's health (FEED-13) | per socket: contracts, connects, losses, last error; sheds |
| **Connections: order updates** (live only) | open; last update age; updates today | reconnects |
| **Stage cards** | see §6's nodes: each card is a node, with its state, reason and figures | the node's full facts |
| **REST pacing** | each category's use against its cap this second; pauses and 429s today | the per-day limits |
| **Latency** | tick to signal; scan time; stage 2's walk; Dhan's quote round trip; order to acknowledgement; order to first fill; feed recovery. Each p50 and p99, computed off the trading path (CON-6) | samples |
| **Diagnostics** | appears only when a counter is not zero: malformed, unrouted, unordered, negative quantities, deep packets refused | the counters |
| **Activity** | the log, 8 rows, filtered by type | the full day's journal on request |

## 4. Trade Controls

**Left: the settings, regrouped by stage, in flow order.** The profile bar, the Run switches and Save
and Apply stay at the top. Each group shows the live figure it governs.

| group | settings | the live figure beside it |
| --- | --- | --- |
| **1. Universe and selector** | box around ATM; selector refresh, and its minimum once UNI-4 is built; minimum days to expiry; lots per box; long and short boxes | windows complete; eligible underlyings |
| **2. Margin and budget** | entered trade budget; authoritative source; increase with profit, decrease with loss; Margin Sense refresh; margin pad; funds | headroom; the table measured, stale and unmeasured; the oldest measurement |
| **3. Watcher, stage 1 (5 levels)** | authorising arm (quantity awareness); entry gate, safety buffer, entry and exit slippage, **each with its per-unit rate on the same row**; depth pad; heartbeat; duplication (one or multiple per underlying, EVAL-12) | both arms' evaluated, qualified and best net; boxes thinned by the pad |
| **4. Watcher, stage 2 (20 levels)** | 20-level confirmation; "20-level decides" (EVAL-9 step 2, once built); near share; near linger | passed, awaiting depth, short; metric 1 (is the depth feed real time) and metric 2 (does it agree with Dhan's quote), from FEED-12 |
| **5. Entries and orders** | order type and allowance; validity; product; buy first and the buy-to-sell gap, until hedge-first replaces them (ENT-2); retry share; retry attempts; confirmation poll; rewind; order stream tail (the box-versus-broker delta switch is removed, UPD-7) | refusals at Dhan's quote; retries and rewinds today |
| **6. Exits** | minimum hold, and the pre-quote share under it (EXT-6); convergence floor and fraction; profit capture fraction; minimum capture ratio; minimum exit net, with its per-unit rate; floor basis; exit depth cover (EXT-7); expiry safety | exits waiting on the hold; the fastest round trip |
| **7. The trading day** | entry stop (CLK-3, once built); close-by; at the close-by (carry overnight or close) | boxes held overnight; expiring open; entries tried after the close-by (CON-7) |
| **8. Charges** | the statutory charges card | the reconciliation against Dhan's charges (CHG-4, once built) |

**"Per unit" stops being its own group:** each threshold's flat value and per-unit rate sit on one
row, since the engine uses the larger of the two (EVAL-3).

**Right: the engine flow (§6), and the stage cards beneath it,** as the engine report is today.

**Wide, below:** live evaluation, regrouped by stage:
- stage 1's arms;
- stage 2's counts;
- admission (headroom and holds);
- the pre-trade stage's refusals;
- in flight;
- proposals;
- exit signals.

The execution book follows.

## 5. Trade Telemetry

The first two panels keep their design (the operator, 2026-09-29): counts and rates, and profit and
loss. **Every table on the page follows rule 4: 8 rows, then a scrollbar.**

| panel | tables |
| --- | --- |
| trading day, journal | unchanged |
| counts and rates | per underlying, sent and settled (8 rows) |
| profit and loss | realised per day (8 rows); the box-versus-broker delta, live only, once built (UPD-7) |
| missed with quantity awareness | first seen, box, touch net, depth net (8 rows) |
| qualifying now | the current pass (8 rows) |
| open trades, completed trades, failed trades | one row per box (8 rows); a row opens to its orders per leg and its timeline, as today |
| broker postbacks | **parsed** (below; 8 rows) |
| collector | projected and notified |

**Postbacks, parsed.**
- **Today** the table shows the time received, the order id, the correlation id and the status.
  Everything else is the raw body, in a `<pre>` behind a disclosure.
- **New:** the collector (`collector/postbacks.rs`) parses each body into typed fields, and the
  table shows them as columns:

  | column | from |
  | --- | --- |
  | received | the receipt time |
  | box and leg | the correlation id, matched to the box's intent and leg through the journal |
  | contract | symbol, strike, option type and expiry (`tradingSymbol`, `drvStrikePrice`, `drvOptionType`, `drvExpiryDate`) |
  | side | `transactionType` |
  | status | `orderStatus` |
  | filled | `filled_qty` of `quantity` |
  | price | `price`; the average when present |
  | error | `omsErrorDescription` when present |

- **Parse tolerantly.** No live body has been captured yet, so every field is optional, and the
  field names are Dhan's documented ones. A body that does not parse shows "unreadable" with its
  size.
- **The raw body stays one click away** (question C4): it is the only evidence of what Dhan sent.

**Large days.** At several hundred rows a table still renders in full inside its scroll box. Past
about a thousand, rows are rendered as they scroll into view. That is noted, not built, until a day
needs it.

## 6. The engine flow

**Today's flow has ten nodes and one watcher:**
- the nodes are session, feed, selector, Margin Sense, watcher, executioner, broker, collector,
  database, Telegram (`server/state/runtime/`, `ui/src/box_arbitrage/flowchart/`);
- it shows neither the two stages nor the 20-level depth feed nor the order-update socket.

**The new flow has three lanes:**

```
DHAN'S WEBSOCKETS   [ main feed ]      [ 20-level depth: 2 base + dynamic ]      [ order updates · live ]
                         │ 5-level          ▲ watchlist        │ 20-level              │ broker updates
                         │ books            │ + open legs      │ books                 │ (bypass, PRE-5)
                         ▼                  │                  ▼                       ▼
DECISIONS  [session] → [selector] → [Margin Sense] → [stage 1] ──passes──▶ [stage 2] → [pre-trade] → [executioner]
                                                        ▲  ◀──────── refutations ────────┘              │
                                                        └───── outcomes · pairs handed back ────────────┘
OUTCOMES                                        [Dhan orders] ◀── orders ── executioner ──▶ [collector] → [database]
                                                                                                        → [Telegram]
```

**Nodes:**

| node | new? | state from | card figures |
| --- | --- | --- | --- |
| session | — | the login and the cached session | valid until; attempts |
| main feed | renamed from feed | connected, frame age, recovering | updates a second; frame age; disconnects; last recovery |
| 20-level depth | **new** | its sockets against the ceiling | sockets; wanted and placed; updates a second |
| order updates | **new** | open while live; not in use in paper | last update age; updates today |
| selector | — | windows complete | band; windows; recentres |
| Margin Sense | — | the table's warmth and headroom | measured of keys; stale; unmeasured; headroom |
| stage 1 | split from watcher | passes and run state | arms' qualified; near; scan time |
| stage 2 | **new** | confirmation on or off; waiting | passed; awaiting depth; short |
| pre-trade | **new** | its quote and margin permits; pauses | quoted; refused on price; unquoted; margin unmeasured |
| executioner | — | as today | open; unresolved; awaiting unwind |
| Dhan orders | renamed from broker | live or paper | orders today |
| collector, database, Telegram | — | as today | as today |

**Edges** carry live counts that pulse as they rise, as today:
- main feed to selector and stage 1: frames;
- selector to Margin Sense: windows;
- Margin Sense to stage 1: affordable widths;
- stage 1 to the depth feed: the watchlist;
- the executioner to the depth feed: open legs;
- the depth feed to stage 2: 20-level books;
- stage 1 to stage 2: passes;
- stage 2 to pre-trade: proposals and exits;
- pre-trade to the executioner: confirmed commands;
- pre-trade to stage 1: refutations;
- order updates to the executioner: broker updates;
- the executioner to stage 1: outcomes and pairs handed back;
- the executioner to Dhan orders: orders (live only);
- the executioner to the collector: journal;
- the collector to the database and Telegram, as today.

**One flow, not two.** The Engine page today also draws a 1,880-px SVG of the boot sequence (the live
pipeline). The proposal (question C1) is:
- the new flow, full width on the Engine page, and in the right column on Trade Controls;
- the boot sequence becomes the start-of-day stepper in Control.

**The server builds the new nodes** in `server/state/runtime/`, from counters phase B already
publishes. The console lays them out in `runtimeLayout.ts`, rewritten for three lanes, and stacks
the lanes at 375 px.

## 7. Where today's panels go

| today | page | new home |
| --- | --- | --- |
| Control switches | Engine | Control |
| Limits | Engine | REST pacing |
| Engine telemetry | Engine | the status strip |
| Feed telemetry | Engine | Connections: main feed |
| 20-level depth, with the websocket budget | Engine | Connections: the budget and 20-level depth |
| Subscription universe | Engine | Connections: main feed, detail |
| Dhan login | Engine | Control |
| Latency universe | Engine | Latency, the lean set of §3 |
| Live pipeline (the boot SVG) | Engine | the start-of-day stepper (C1) |
| Arbitrage engine (configurations, trade telemetry, P&L, running now, margin) | Engine | **removed** (C2): it repeats Trade Telemetry and Trade Controls; P&L now and headroom move to the status strip |
| Telegram control | Engine | Control |
| Logs and recent activity | Engine | Activity |
| Profile, Actions, Run | Trade Controls | unchanged, at the top |
| Entry, Execution, Exits, Statutory charges | Trade Controls | the eight groups of §4 |
| Engine flow, Engine report | Trade Controls | the new flow (§6) and the stage cards |
| Live evaluation, the execution book | Trade Controls | regrouped by stage (§4) |
| Trading day, Journal, Counts and rates, Profit and loss, Qualifying now, the trade tables, Broker postbacks | Trade Telemetry | kept; tables capped; postbacks parsed (§5) |

## 8. Build

Step 4b, after phase B (4a), which builds the views these pages read. One commit each, each with its
guards watched failing:
1. **The table:** one shared component with the 8-row cap, a fixed header, the row count and newest
   first. Every table in the console moves to it (C3).
2. **Postbacks parsed:** the collector's typed fields, the correlation-to-leg match, the new
   columns, the raw body behind a toggle.
3. **The engine flow:** the new runtime nodes and edges on the server; the three-lane layout; the
   stacked lanes at 375 px. **Built** (handoff §6bw): at 375 px the flow scrolls inside its panel
   rather than stacking, as it did before.
4. **The Engine page:** the status strip, the sections of §3, the stage cards; the Arbitrage engine
   panel and the boot SVG go (C1, C2). **Built** (handoff §6bx), with the operator's simplification of
   the 20-level depth panel and the node cards (2026-10-01).
5. **Trade Controls:** (**built**, handoff §6by, §6ca) the eight groups, per-unit rates on their thresholds' rows, live evaluation by
   stage.
6. **Trade Telemetry:** the remaining tables on the shared component.

**The e2e check** (`npm run e2e`) is updated with each commit. It keeps Save to Apply, the
reconnect, both viewports and reduced motion. Its node count (`nodes.length === 10` today) becomes 14.

**Early option (C5):** commits 1 and 2 touch neither the trading path nor phase B's views, so they
could ship with step 2, ahead of the rest.

## 9. Answered by the operator, 2026-09-29

All five as recommended:
- **C1:** one engine flow on both pages; the boot sequence becomes a start-of-day stepper (CON-9).
- **C2:** the "Arbitrage engine" panel is removed; P&L now and headroom go to the status strip
  (CON-10).
- **C3:** every table in the console is capped at 8 rows (CON-11).
- **C4:** the raw postback body stays one click away (CON-12).
- **C5:** the table and the parsed postbacks are built early, with step 2.
