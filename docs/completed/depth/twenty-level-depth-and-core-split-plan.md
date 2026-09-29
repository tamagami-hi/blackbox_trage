# Twenty-level depth, two-stage evaluation, and the core split — plan, 2026-09-29

**Status: built 2026-09-29** in `43696c2` (the feed, the book, open boxes), `a9ce7c5` (two-stage
evaluation and the near watchlist) and `9d2b206` (the core split, decision 5). Handoff §6aa and
§6ac carry the numbers and the departures. Decision 11's pinning was replaced by thread priority
the same day, before the split was built (row 61, handoff §6ab), and this document already reads
that way. §1 lists every decision, marking which the operator made and which the build proposed;
§7 lists the points still to confirm. Plan §0a rows 55 to 61. It extends
[hedge-first-entries-exits-and-open-box-tracking-plan.md](../../plans/next/hedge-first-entries-exits-and-open-box-tracking-plan.md)
§5 and §10. What follows the build is
[twenty-level-sockets-metrics-and-trust-plan.md](../../plans/next/twenty-level-sockets-metrics-and-trust-plan.md):
warm sockets, failover, a ceiling that counts the order-update socket, two metrics, and the
steps to trusting the 20-level book.

## 1. Decisions

| # | decision | by |
| --- | --- | --- |
| 1 | Build the 20-level depth feed now. | operator |
| 2 | The **open boxes' legs** go on it, so open trades are tracked tick by tick. | operator (row 55) |
| 3 | **Boxes near qualifying** go on it too, for a view under the 5-level feed, with a metric for "near". | operator (row 56) |
| 4 | **Two-stage evaluation.** Boxes that qualify on the 5-level feed are evaluated again on the 20-level book, and only a box that passes both stages goes on to Dhan's quote gate. | operator |
| 5 | **The core split is approved.** Trading work and background work run in separate runtimes, each with its own threads, so each can have its own priority. | operator |
| 6 | The 20-level book is kept **separate** from the 5-level book, never merged, so the second stage is an independent read from a separate Dhan service. | build |
| 7 | **At most 3 depth connections** (150 contracts), with one websocket always left free. The order-update socket was not counted; the next plan's §3.3 proposes counting it while it is open (row 63). | build |
| 8 | **Priority for the depth feed's capacity:** open boxes first, then boxes qualifying now, then boxes near qualifying, ranked by nearness. | build |
| 9 | **"Near"** is the expected net on the 5-level depth arm divided by the entry gate. A box is watched from `watcher.near_percent` and stays for `watcher.near_linger_ms` after it was last near. Both are operator-set; with either unset, only open and qualifying boxes are watched. The operator's values (2026-09-29): 80% and 3,000 ms. | build (the values are the operator's, row 60) |
| 10 | **Stage 2 needs a 20-level book on all four legs.** A qualifying box whose legs are not yet on the depth feed waits, shown as "awaiting depth", and is not proposed. **As built:** stage 2 runs only while the profile's `twenty_level_confirmation` is on, and saved profiles load with it off. A feed that did not carry options would otherwise stop every entry, so the operator turns it on once a live run shows the feed working (row 59). | build, to confirm (§7) |
| 11 | ~~Pinning happens only on a host with at least 4 cores; raising the OS priority needs `SYS_NICE`.~~ **Replaced on 2026-09-29: no pinning.** The background runtime's threads run at nice +10 and the trading runtime's at the normal 0. No thread is raised above normal, so `SYS_NICE` is not needed, and there is no real-time scheduling. How the CPU is shared between containers is their weights (compose `cpu_shares`), the operator's deploy setting. §6 has the reasons. | operator (row 61) |

## 2. Is the 20-level feed tick by tick?

**Dhan's words:**
- The Full Market Depth page says the data is "streamed real-time via websockets".
- Dhan's announcement says it "is sent to your system in real-time as the market moves".
- The Live Market Feed page says "tick-by-tick event based". The depth page does not use those
  words.

**So:** it is pushed in real time as the book changes, like the main feed. Whether it sends every
change, or conflates bursts, is not documented.

**The first live run measures it:**
- the updates per second per contract on the depth feed, against the main feed, for the same
  contracts;
- how often the two disagree at the touch.

Row 57 records the result.

## 3. The feed

**Protocol, from Dhan's documentation and Dhan's own Python client:**
- **URL:** `wss://depth-api-feed.dhan.co/twentydepth?token=…&clientId=…&authType=2`.
- **Subscribe:** `{"RequestCode":23,"InstrumentCount":n,"InstrumentList":[{"ExchangeSegment":"NSE_FNO","SecurityId":"…"}]}`.
  Unsubscribe is code 24. Up to 50 instruments a connection, all in one message.
- **Packets, little-endian, stacked in one message:**
  - a 12-byte header: length `i16`, response code `u8`, segment `u8`, security id `i32`,
    sequence `u32`, which Dhan labels "to be ignored";
  - then 20 levels of 16 bytes each: price `f64`, quantity `u32`, orders `u32`;
  - the bid (code 41) and the ask (code 51) come in **separate packets**, 332 bytes each;
  - a disconnect is code 50, with an `i16` reason after the header.
- **Keepalive:** Dhan pings every 10 s, and the socket closes after 40 s without a pong.
- **Segments:** "Only NSE Equity and Derivatives segments are enabled". This should include F&O
  options; the first live run confirms it.

**Connections (decision 7):**
- "If more than 5 websockets are established, then the first socket will be disconnected with
  `805`." A forum report says the main feed counts toward the five. The first socket is the
  engine's **main feed**.
- **The limit:** the engine opens at most 3 depth connections. With the main feed that makes 4,
  leaving 1 for a reconnect.
- **On an 805:** on any socket, the depth feed sheds its newest connection and backs off, so the
  main feed is never the one Dhan drops twice.
- Whether the order-update socket counts toward the five is unverified; row 58 records it.

**Subscriptions (decision 8):**
- The wanted set is rebuilt as the market moves: open boxes' legs, then qualifying boxes' legs,
  then near boxes' legs by rank, de-duplicated, up to 150 contracts.
- A contract already on a connection stays on it, so the watchlist does not churn.
- Changes go out as one subscribe and one unsubscribe message per connection.

## 4. Two-stage evaluation (decisions 4, 6 and 10)

1. **Stage 1, the 5-level feed, as today.** The watcher scans every box in the band on both
   arms. A box that clears the entry gate on the authorising arm is a **stage-1 pass**. A box at
   or above `near_percent` of its gate is **near**.
2. **Stage 2, the 20-level book.** For a stage-1 pass, the watcher walks each leg's **20-level**
   book for the box's quantity:
   - the same maths, the same `depth_pad_percent` and the same gate;
   - only a box that clears the gate there too is proposed to Dhan's quote;
   - **as built,** the proposal keeps its 5-level walk; stage 2 only lets it through or holds it
     back, and Dhan's quote re-prices every order as before.
3. **Awaiting depth.** A stage-1 pass whose legs have no 20-level book yet waits, and the
   opportunity table says "awaiting depth". Because near boxes are subscribed before they
   qualify, most boxes are already on the depth feed when they pass stage 1.
4. **Dhan's quote stays the gate** before every order, as decided.

**What stage 2 catches:**
- the 2026-09-25 dead-strike pattern, where the 5-level feed shows a touch the market no longer
  has, without spending a quote call;
- depth beyond 5 levels, for quantities that need it.

**What it does not settle:** whether Dhan's data matches the exchange (row 35). Both feeds are
Dhan's.

**The maths:**
- **As built,** the 5-level walk is untouched. `common/depth.rs` gained `walk_resting` and
  `thinned`, which walk and pad one side of a book of any length; stage 2 and the 20-level exit
  plan (`exit_math::plan_exit_deep`) use them.
- The evaluator stays pure: the snapshot carries each watched contract's 20-level book beside its
  5-level one.

## 5. Open boxes (decision 2)

- Every open box's four legs are on the depth feed for as long as the box holds exposure.
- Exits and unwinds are still decided and confirmed as the hedge-first plan says: the Dhan
  pre-quote at 70% of the minimum hold, and Dhan's quote before sending.
- The monitor's marks use the 20-level book when every leg has one, and the 5-level book
  otherwise, and each mark says which.

## 6. The core split (decision 5)

The engine runs one tokio runtime today, with 4 worker threads shared by everything. It becomes
two runtimes of 2 workers each, unpinned, the background one at a lower priority:

| runtime | priority | runs |
| --- | --- | --- |
| **trading** | nice 0, the normal priority | the main feed and the depth feed, the market state and snapshots, the watcher, the pre-trade stage, the executioner, the order stream, and the Dhan pacer |
| **background** | nice +10 | HTTP and the console stream, the collector and its database, Telegram, Margin Sense's rotation, fund reads, and blocking file work |

**Why two runtimes at all.** Priority belongs to an operating-system thread, not to a task. In one
runtime the same worker runs a feed frame and then an HTTP response, so there is no trading
thread to give a priority to. Two runtimes are two sets of threads. The start hook that sets a
runtime's priority runs on its blocking threads too, so the journal's file work on the trading
runtime runs at trading priority.

**Why no pinning (operator, 2026-09-29, row 61).** Pinning was the first proposal: trading on
cores 2 and 3, background on 0 and 1. It was dropped because:
- the server's 4 cores are virtual, and the host moves them over its physical cores anyway;
- without kernel isolation, pinning keeps nothing else off cores 2 and 3. Postgres, the login
  browser, Caddy and the kernel still run there; it only fences the engine's own threads in;
- it wastes capacity: in a burst, trading could not use cores 0 and 1 even when they are idle.
  With priority, trading runs on any core and wins when two threads want the same one.

**Why lower the background instead of raising trading.**
- **Any thread may lower its own priority;** only raising one above normal needs `SYS_NICE`.
- **Priority only competes inside the container.**
  - The server uses cgroup v2, and each container is its own CPU group; all four had weight 100
    on 2026-09-29.
  - Linux shares the CPU between groups by weight first, then between the threads inside a group
    by priority.
  - So a thread's priority never reaches Postgres or the login browser.
- **Lowering the background to +10** gives trading about 9 to 1 when they compete (weights 1024
  and 110). Raising trading would buy nothing more, so `SYS_NICE` is not needed.
- **If the engine should also beat the other containers,** raise its weight in compose
  (`cpu_shares`). That is the operator's deploy setting, and not recommended until a session
  shows contention.

**No real-time scheduling** (`SCHED_FIFO`, `SCHED_RR`). A real-time thread runs until it yields. A
spinning worker could starve its core, including the kernel threads that deliver network packets,
and with them the feed.

**Startup.**
- One line names the layout: two runtimes of 2 workers on N cores, unpinned, trading at nice 0,
  background at nice 10.
- The values are read back from the threads, not assumed.
- If a priority cannot be set, the engine keeps running and the line says so.

**Measured on `algo_engine` at 11:00 IST on 2026-09-29,** running `0.1.1-dev.329` in market hours:
- 4 cores;
- the engine used about 55% of one core; Postgres, the login browser and Caddy were near zero;
- the load average was about 1.

So threads rarely compete today, and priority is insurance for spikes: the collector writing a
day to Postgres, a burst on the console stream, the login browser in the morning.

**Evidence to collect:** the gaps between feed frames and the scan time, before and after, on the
first sessions.

## 7. To confirm with the operator

1. **Decision 10:** should a stage-1 pass without a 20-level book **wait** (as built), or go to the
   quote on the 5-level evaluation alone? Waiting is the safer reading of "evaluate further". It
   also means entries stop if the depth feed is down or refuses options, and the console then
   says so.
2. ~~**Decision 9's values:** `near_percent` (80% was the example) and `near_linger_ms`.~~
   **Answered 2026-09-29:** 80% and 3,000 ms, set by the operator in the profile (row 60).
3. ~~**Row 52** (from the hedge-first plan): the exit's own depth rule and its cover multiple.~~
   **Answered 2026-09-29:** approved, with `exit_depth_cover` at 2.

Rows 57, 58 and 60, and the new rows 62–66, are carried by
[twenty-level-sockets-metrics-and-trust-plan.md](../../plans/next/twenty-level-sockets-metrics-and-trust-plan.md) §9.

## Appendix. The proposal as first written (hedge-first plan §10, 2026-09-29)

Moved here when it was built. Kept as written; the sections above say what was built.

The operator's idea, 2026-09-29, asked about rather than decided:
- the opportunity table shows boxes near qualifying, not only those qualifying now;
- those boxes' legs go on the 20-level depth websocket, for a tick-by-tick view below the
  5-level feed.

**Dhan's limits:**
- 50 instruments a 20-level connection (1 at 200 levels). Subscribe with code 23, unsubscribe
  with 24, all 50 in one message.
- Bids and asks arrive as separate packets: a 12-byte header, then 20 levels of 16 bytes each
  (price f64, quantity u32, orders u32).
- "Only NSE Equity and Derivatives segments are enabled", which should include F&O options.
  Unverified.
- "If more than 5 websockets are established, then the first socket will be disconnected with
  `805`."
  - A forum report (madefortrade.in, not Dhan staff) found a fifth connection dropping the first,
    so the market feed very likely counts toward the five.
  - The **first** socket is the main feed. Going over the limit would cut the engine's main feed.

**Capacity, conservatively:**
- 1 main feed, plus at most 3 depth connections, with 1 connection always free for a reconnect.
- That is 150 contracts at 20 levels.
- Open boxes come first: eight boxes are 32 contracts.
- The rest, about 118 contracts, is 29 or more candidate boxes. Boxes on one underlying share
  strikes, so more fit.
- Whether the order-update socket counts is unknown; the first live run checks it.

**A metric for "near" (proposed):**
- **Nearness:** the depth arm's expected net at the box's quantity, divided by its entry gate
  (the larger of the flat gate and the per-unit gate times the quantity).
  - **Shown** in the opportunity table at `near_percent` of the gate or above (operator-set, for
    example 80%).
  - **Eligible** only if Margin Sense admits it and it is not refuted or held.
  - **Ranked** by nearness.
- **Watching:** the top-ranked boxes whose legs fit the spare capacity are watched on 20 levels.
- **Hysteresis,** so subscriptions do not churn every pass: a box leaves only after staying below
  `near_percent` minus a margin for a set time. Both are operator-set.
- **Each row shows** its nearness and whether it is on the 20-level feed.

**What it would buy:**
- **An independent read before spending a quote.** The 20-level feed comes from a separate Dhan
  service.
  - A box whose 20-level book disagrees with the main feed at the touch is held back without
    spending one of the 1.2 s quote calls.
  - That is the 2026-09-25 dead-strike pattern, caught before the gate.
  - Counting such disagreements also gives row 35 real numbers.
- **Depth beyond 5 levels,** for quantities the 5-level walk cannot fill. It matters little at one
  lot today.
- **Continuity:** a watched box that qualifies and is entered is already on the depth feed as an
  open box.

**What it costs:**
- a second binary parser;
- a connection manager with priorities (open boxes, then candidates);
- subscribe and unsubscribe traffic as the watchlist moves;
- the evaluator reading two books for watched boxes.

**What it does not do:** settle whether Dhan's data matches the exchange (row 35). Both feeds are
Dhan's. Dhan's REST quote stays the gate before every order.

**Assessment:** worth building. Do it after the open-box depth feed, reusing that feed's parser
and connection manager. Keep a hard ceiling of 3 depth connections until a live run shows what
counts toward the five.
