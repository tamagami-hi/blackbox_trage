# Twenty-level depth, two-stage evaluation, and the core split — plan, 2026-09-29

**Status: decided by the operator on 2026-09-29.** Decisions 1–4 and 6–10 are built, in
`43696c2` and `a9ce7c5` (handoff §6aa). The core split (decision 5, §6) is not built. §1 lists
every decision, marking which the operator made and which the build proposes; §7 lists the
points still to confirm. Plan §0a
rows 55 to 60. It extends
[hedge-first-entries-exits-and-open-box-tracking-plan.md](hedge-first-entries-exits-and-open-box-tracking-plan.md)
§5 and §10.

## 1. Decisions

| # | decision | by |
| --- | --- | --- |
| 1 | Build the 20-level depth feed now. | operator |
| 2 | The **open boxes' legs** go on it, so open trades are tracked tick by tick. | operator (row 55) |
| 3 | **Boxes near qualifying** go on it too, for a view under the 5-level feed, with a metric for "near". | operator (row 56) |
| 4 | **Two-stage evaluation.** Boxes that qualify on the 5-level feed are evaluated again on the 20-level book, and only a box that passes both stages goes on to Dhan's quote gate. | operator |
| 5 | **The core split is approved.** Trading work and background work run on separate cores. | operator |
| 6 | The 20-level book is kept **separate** from the 5-level book, never merged, so the second stage is an independent read from a separate Dhan service. | build |
| 7 | **At most 3 depth connections** (150 contracts), with one websocket always left free. | build |
| 8 | **Priority for the depth feed's capacity:** open boxes first, then boxes qualifying now, then boxes near qualifying, ranked by nearness. | build |
| 9 | **"Near"** is the expected net on the 5-level depth arm divided by the entry gate. A box is watched from `watcher.near_percent` and stays for `watcher.near_linger_ms` after it was last near. Both are operator-set; with either unset, only open and qualifying boxes are watched. | build (the values are the operator's) |
| 10 | **Stage 2 needs a 20-level book on all four legs.** A qualifying box whose legs are not yet on the depth feed waits, shown as "awaiting depth", and is not proposed. **As built:** stage 2 runs only while the profile's `twenty_level_confirmation` is on, and saved profiles load with it off. A feed that did not carry options would otherwise stop every entry, so the operator turns it on once a live run shows the feed working (row 59). | build, to confirm (§7) |
| 11 | **Pinning happens only on a host with at least 4 cores.** Raising the OS priority needs `SYS_NICE` in the container, which is the operator's deploy setting. | build |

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
    sequence `u32`;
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
two runtimes, each pinned to its own cores:

| runtime | cores | runs |
| --- | --- | --- |
| **trading** | 2 and 3 | the main feed and the depth feed, the market state and snapshots, the watcher, the pre-trade stage, the executioner, the order stream, and the Dhan pacer |
| **background** | 0 and 1 | HTTP and the console stream, the collector and its database, Telegram, Margin Sense's rotation, fund reads, and blocking file work |

- **Pinning:** on a host with fewer than 4 cores, both runtimes still run but nothing is pinned.
- **Priority:** raising the trading threads' OS priority needs the container started with
  `--cap-add SYS_NICE`, which is the operator's deploy setting. Without it the engine runs pinned
  but at normal priority, and says so at startup.
- **Evidence to collect:** per-thread CPU and the engine's own latency figures (scan time, gaps
  between feed frames), before and after, on the first session.

## 7. To confirm with the operator

1. **Decision 10:** should a stage-1 pass without a 20-level book **wait** (as built), or go to the
   quote on the 5-level evaluation alone? Waiting is the safer reading of "evaluate further". It
   also means entries stop if the depth feed is down or refuses options, and the console then
   says so.
2. **Decision 9's values:** `near_percent` (80% was the example) and `near_linger_ms`.
3. **Row 52** (from the hedge-first plan): the exit's own depth rule and its cover multiple.
