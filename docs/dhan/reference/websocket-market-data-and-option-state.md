# WebSocket market data and bounded option state

Date: 2026-09-21
Status: discussion context and implementation boundary; not an authorization to implement during this documentation task.

## Objective and stopping point

Connect to Dhan, subscribe to the prepared spot and option universe, decode incoming market data, and retain its latest values in bounded, typed Rust memory.

Stop when the application can correctly route and retain live spot prices and complete option quotes, including all five bid/ask depth levels, quantities, and freshness metadata. Do not implement box scanning, edge calculations, margin requests, order placement, or trading decisions in this phase.

This document supersedes the earlier startup idea of waiting for WebSocket spot prices before constructing option subscriptions. It does not supersede unrelated active work in this repository.

## Agreed startup flow

1. Authenticate with Dhan and reuse/cache credentials through the existing flow.
2. Download or reuse the daily instrument CSV and parse its instrument metadata.
3. Resolve the spot security IDs for 215 underlyings: 5 indices and 210 F&O stocks.
4. Fetch initial spot prices in one REST request for the complete spot set, using the existing retry/error handling when needed.
5. For each underlying, select its nearest non-expired expiry and determine the eligible strike nearest its REST spot price as ATM.
6. Select five eligible strikes below ATM, ATM itself, and five above. Retain both CE and PE for every selected strike.
7. Build the complete subscription universe before sending WebSocket subscriptions.
8. Establish one WebSocket connection and send the initial subscription batches: spots in Ticker mode and options in Full mode.
9. Decode updates and refresh the relevant in-memory records continuously.

| Group | Intended count |
| --- | ---: |
| Spot instruments | 215 |
| Option contracts: 215 × 11 × 2 | 4,730 |
| Combined instruments | 4,945 |

These are target counts, not hardcoded assertions about every day's CSV. Missing spot prices, missing CE/PE pairs, or ladder boundaries must produce explicit incomplete coverage rather than fabricated records.

An option security ID identifies one contract: underlying, expiry, strike, and CE or PE. Bid and ask are fields of that contract, not separate subscriptions.

“One-shot subscription” means one initial subscription phase on one connection, not one oversized message. Under the documented 100-instrument message limit, 215 Ticker instruments require 3 messages and 4,730 Full instruments require 48: 51 subscription messages total. The target fits the documented 5,000-instrument connection limit with 55 slots spare.

## Current implementation checkpoint

At inspection on the document date:

- `src/server/engine.rs::build_option_universe` fetches REST spot prices, builds option bands, and reports coverage and connection capacity.
- The selected option legs are local to this function; the future feed integration must retain/pass the actual instruments and their routing metadata, not only counts.
- `src/dhan_api/dhan_ws.rs::ws_dhan_connection` connects, counts frames/bytes, handles ping/pong, and observes closure.
- It does not send instrument subscription requests or decode market data.
- The option-subscription pipeline stage explicitly remains blocked.

Reinspect these files before implementation because another task is actively changing this repository. Do not overwrite concurrent work or assume this checkpoint remains current.

## Instrument and strike selection

Reuse the existing catalog, spot resolution, and ladder selection instead of building a competing source of truth.

- Strike intervals vary by underlying; use its CSV-derived ladder rather than a global increment.
- Existing ladder selection requires paired CE/PE contracts and selects the dominant strike scheme.
- Existing nearest-strike selection resolves an exact distance tie toward the lower strike.
- Preserve underlying, exchange segment, security ID, expiry, strike, option side, lot size, and tick size where available.
- Keep security identity distinct from an index into an in-memory array. Use exchange segment plus security ID for routing.

## Memory model

Retain current state, not an indefinitely growing tick history. A newer valid update supersedes the corresponding fields of the previous record. Instruments that did not update retain their own previous values and timestamps.

Conceptual layout, not a final Rust API:

```text
MarketState
  underlyings: contiguous collection of UnderlyingState
  routes: (exchange segment, security ID) -> InstrumentLocation

UnderlyingState
  metadata: underlying identity and selected expiry
  spot: latest spot data, source, validity, receive time
  initial ATM / subscribed-band metadata
  strikes: ordered collection of up to 11 StrikePair records

StrikePair
  strike
  call: ContractState
  put: ContractState

ContractState
  static instrument metadata
  latest quote fields
  depth: five DepthLevel records
  validity and freshness metadata

DepthLevel
  bid price, bid quantity, bid order count
  ask price, ask quantity, ask order count

InstrumentLocation
  underlying index
  spot OR (strike index, call/put)
```

Use a `Vec<UnderlyingState>` allocated during setup. A once-allocated `Vec<StrikePair>` with at most 11 entries naturally represents short bands; `[StrikePair; 11]` with explicit occupancy is also possible. Do not invent empty contracts to satisfy a fixed length. Five-level depth fits a fixed array with explicit validity for unavailable levels.

The collection of strike pairs groups the fields used together. Incoming messages use the routing map; eventual scans traverse indexed records directly. Do not perform a security-ID search across all chains for each packet or future box leg.

Keep frequently accessed best bid/ask prices, quantities, and freshness compact. Additional depth and static metadata may be stored separately if it simplifies access. Avoid competing authoritative copies of the best quote: derive it from depth or refresh both representations together in one coherent replacement.

Respect the repository's immutable-data convention when implementing record replacement: construct the next coherent record from the prior record and decoded update, then publish it through the chosen state owner. Do not interpret this as requiring a deep clone of all 215 chains for every packet. Concurrency ownership and publication must prevent readers from observing partially replaced records.

## Fields to retain

Keep all documented market fields received for the subscribed instruments, not only fields immediately useful to a scanner. “Keep all” means retain the latest decoded values and their provenance; it does not mean retain every historical packet.

For Full option packets retain:

- LTP, last-traded quantity, and last-trade time.
- Average traded price and traded volume.
- Total buy quantity and total sell quantity.
- Open interest and the supplied daily high/low OI fields.
- Day open, close, high, and low.
- All five depth levels, each with bid/ask prices, bid/ask quantities, and bid/ask order counts.

For spot Ticker packets retain LTP and last-trade time. Preserve previous-close and previous-day OI data when those supplemental packets arrive. Model other supported supplemental packets as partial updates to the relevant instrument; they must not clear unrelated Full quote fields.

Quantity is required independently for CE bid, CE ask, PE bid, and PE ask at every strike and depth level. Distinguish displayed depth quantity, aggregate buy/sell quantity, last-traded quantity, volume, and lot size. Preserve broker units explicitly; do not silently treat quantity as lots.

Use integer types with checked conversion for quantities and counts. Use documented fixed-point integer units for calculation-facing prices and strikes, consistent with existing repository scales after inspection. Decode the broker's floating-point wire prices explicitly and reject non-finite/unusable values before conversion. Wire types and internal calculation types are separate decisions.

Zero must not mean “not received.” Retain explicit validity for absent prices, empty depth, and missing instruments. No usable bid or ask means that side is unavailable, not a zero-cost opportunity.

## Freshness and coherent updates

Retain at least instrument identity, local monotonic receive time, and connection generation with each quote/depth update. Preserve broker last-trade time separately: it is not an exchange timestamp for the current order book. Wall-clock receive time may also be retained for diagnostics.

Supplemental packets must not advance the freshness of unchanged bid/ask depth. REST-seeded spot state must remain distinguishable from a live WebSocket spot update.

Do not assume every instrument updates once per second or that all contracts arrive together. “Heartbeat” in the discussion described receive-and-react processing, not a synchronized market snapshot or WebSocket ping/pong.

After disconnect, retained prices can remain visible for diagnostics but must lose live eligibility. After reconnect/resubscribe, require new data for each contract before considering its quote fresh in the new connection generation. A connected socket or successful subscription write alone does not prove market-data coverage.

## WebSocket and decoder requirements

- Reuse `tokio-tungstenite` and the existing supervisor/authentication path.
- Send valid Dhan subscription requests for both modes in bounded batches. Report send failures and incomplete subscription progress accurately.
- Preserve the selected universe and routing table so reconnect can resubscribe the intended instruments.
- Decode binary packets using documented little-endian fields and response types. Use packet framing/lengths, not the assumption that each WebSocket message contains exactly one instrument update.
- Validate packet lengths before field reads. Handle truncated payloads, unsupported response codes, and unknown instrument identities explicitly without routing data into an arbitrary record.
- Handle Ticker, Full, and applicable supplemental packets, plus broker disconnect/error messages and WebSocket lifecycle events.
- Apply a complete decoded instrument update coherently. Missing fields in partial packets retain prior values with their original freshness.
- Retain bounded state and bounded processing queues; do not accumulate an unbounded backlog of raw frames or historical quote versions.
- Keep market-data receiving independent of UI publication frequency. The console can publish less frequently without controlling feed ingestion.

## Box identity and margin requirement

A box is derived from two strikes and four option contracts; the feed does not send a “box packet.” Store the option data once per instrument and let future boxes refer to those records. Do not duplicate the same live quotes into every possible box.

A future box identity consists of underlying, expiry, lower strike, higher strike, and direction. Both strikes have CE and PE contracts. Long and short directions use the same contracts with opposite buy/sell actions.

The user also requires the margin needed for each prospective box. This is a separate broker-derived estimate, not a field present in Full market data and not equivalent to premium debit, strike width, or bid/ask quantity.

Record the future margin contract here: an optional estimate associated with the box identity and requested quantity, containing amount/currency, estimate time, source, and whether existing positions/orders were included. Unknown margin remains unknown; never default it to zero. Different directions and quantities may require different estimates.

Margin fetching, caching policy, refresh rules, affordability checks, and any broker-margin integration are future work. Do not implement them or create speculative populated box objects in this ingestion phase. The instrument state must preserve the metadata needed to form those later basket requests.

## Prior-project comparison

Read-only reference inspected: `/home/nethunter07/PROJECTS/algo_engine/backend_engine`.

- `src/oc_maker/types/chain.rs` stores `OptionTable` with `strike: Vec<f64>` and separate call/put `Block` values containing parallel vectors for bid, ask, quantities, OI, Greeks, and other fields.
- A shared index identifies the same strike across every vector.
- `src/oc_maker/table/assembler.rs::build_token_map` maps instrument tokens to call/put and vector index.
- `src/kite_broker/stream/processor/table_updater.rs` replaces indexed values, tracks changed strikes, recomputes Greeks, and clones a completed table under its update pipeline.
- That table stores best bid/ask rather than five-level depth and has table-level market-data receipt metadata.

Reuse the direct routing and changed-item concepts. Prefer grouped strike-pair records here for explicit contract ownership, per-contract freshness, and complete depth. Parallel vectors remain a valid alternative; no benchmark established either layout as universally faster. A once-allocated vector is not inherently inferior to a fixed array. Do not port the prior application's Greeks/UI pipeline into this phase.

## Future notes — explicitly not implementation scope

### Subscription band versus scan band

Subscribe ATM ±5 as a movement buffer. Future entry scans use only current ATM ±1 or ±2. Current ATM must follow spot; it is not permanently the startup ATM. When the required window exceeds the subscribed band, coverage must be marked incomplete and a later recenter/resubscription policy must handle it. Dynamic recentering is not part of this phase.

### Pair enumeration and directions

For three sorted strikes S1 < S2 < S3, unique pairs are (S1,S2), (S1,S3), and (S2,S3). Evaluate both directions for each pair; do not add reversed strike pairs.

| Contract, K1 < K2 | Long box | Short box |
| --- | --- | --- |
| K1 call | Buy at ask | Sell at bid |
| K2 call | Sell at bid | Buy at ask |
| K1 put | Sell at bid | Buy at ask |
| K2 put | Buy at ask | Sell at bid |

| Scan window | Strikes | Pairs per underlying | Directions per underlying | Pair iterations across 215 | Box evaluations across 215 |
| --- | ---: | ---: | ---: | ---: | ---: |
| ATM ±1 | 3 | 3 | 6 | 645 | 1,290 |
| ATM ±2 | 5 | 10 | 20 | 2,150 | 4,300 |

Counts assume complete windows. Both directions can be calculated in one pair-loop iteration. Eventual gross comparisons use width minus long debit, or short credit minus width; executable quantities, costs, financing, margin, and actual fills require separate treatment.

### Update-driven scanner

The preferred future scanner is update-driven with bounded batching by underlying, rather than a mandatory full-universe scan every 200 ms. Apply a received batch, mark relevant underlyings, and scan each affected underlying once using a coherent view. Do not wait for all 4,730 contracts to update together.

- Relevant price/quantity changes inside the scan window trigger an entry rescan.
- Spot movement that changes ATM triggers window selection and a rescan.
- Outside-window quotes remain current in memory without necessarily triggering an entry scan.
- Open positions require monitoring even when their legs leave the entry window.
- Validate all four legs independently for availability, age, timing spread, and quantity. Freshness thresholds remain undecided and need observed feed behaviour.
- A periodic timer can handle staleness, connection health, and position deadlines without driving all entry scans.
- Execution must not block receiving, and must revalidate quotes and prevent duplicate submissions.

Do not implement scanning, candidate enumeration, edge/fee calculations, position monitoring, execution, performance benchmarking infrastructure, or a 200 ms scanner timer as part of this plan's ingestion scope.

## Completion evidence for the eventual ingestion implementation

- Valid subscription batches cover the selected spot and option instruments with correct modes.
- Decoder fixtures demonstrate correct Ticker, Full, depth quantities/order counts, and supplemental-field handling, including malformed/truncated packets and multiple framed packets where supported.
- Updates reach the correct underlying, strike, and CE/PE side without changing unrelated records.
- Repeated updates replace retained state without memory growth proportional to runtime.
- Unreceived and disconnected records cannot appear fresh; supplemental updates cannot falsely refresh depth.
- Reconnection restores subscriptions and invalidates old connection-generation eligibility.
- Actual subscription transmission and observed quote coverage are reported separately from planned counts.
- No trading or margin API calls are introduced.

## Verified protocol facts

Carried here on 2026-09-24 from the retired `docs/SESSION_HANDOFF.md` §5, and checked against
`dhan_ws.rs`, `feed_packets.rs`, `instruments/subscription.rs` and `dhan_rest_polls.rs` that day.
The code is the authority for the layout; this section keeps the reasons the code cannot carry.

- **Connect:** `wss://api-feed.dhan.co?version=2&token=…&clientId=…&authType=2`. Four
  parameters, no API key or secret; `HTTP 101` was observed with only the client id and token.
- **Framing:** binary, little endian, an 8-byte header (code `u8`, length `i16`, segment
  `u8`, security id `i32`). **Several packets can arrive in one frame**, which is why the
  length exists: walk the buffer, never decode once. Full is 162 bytes with five 20-byte depth
  levels; Ticker 16, Quote 50, OI 12, PrevClose 16, Disconnect 10.
- **Segment codes are a lookup, not an ordinal:** 6 is unassigned.
- **Limits:** 100 instruments per subscribe message, 5,000 per connection, 5 connections.
  The server pings every 10 s and **40 s of silence closes the connection**, which is where
  `FEED_SILENCE_LIMIT_MS` comes from; the engine also sends its own keepalive every 15 s.
- **The feed is not tick-by-tick.** Dhan support states it sends event-based snapshots about
  once a second during market hours, so a quote can be a second stale and a publish interval
  under 250 ms buys nothing.
- **Twenty-level depth is not used for the universe.** It caps at 50 instruments per connection,
  so the 4,730 legs would need 95 connections against a ceiling of 5, and the Full packet's five
  levels already carry the touch. From 2026-09-29 it carried only open boxes' legs and boxes near
  the gate, on sockets of its own (decisions FEED-2 to FEED-4), and, since FEED-19 on 2026-10-01,
  it is not used at all. Option legs ride in Full; since
  2026-09-30 no spot rides the feed at all (FEED-16).
- **The spot bootstrap is REST:** `POST /v2/marketfeed/ltp`, 1,000 instruments per request,
  one request a second; 215 instruments measured at 23 ms. It is deliberately not used for
  the option legs, which would cost five calls and five seconds a cycle and carry no bid/ask.
  From 2026-09-30 the spots stay on REST all day: they ride the pre-trade stage's
  `/marketfeed/quote` call at most once a selector interval, or the selector sends its own
  `/marketfeed/ltp` call (FEED-16).

## References

- [Dhan v2 live market feed: subscription, response framing, Ticker and Full fields](https://dhanhq.co/docs/v2/live-market-feed/), inspected during this discussion. Recheck the official protocol when implementing; do not infer a fixed market-update cadence from the transport heartbeat.
- Existing code: `src/dhan_api/dhan_ws.rs`, `src/dhan_api/feed_packets.rs`, `src/dhan_api/dhan_rest_polls.rs`, `src/dhan_api/instruments/`, and `src/server/engine/`.
- [Local box strategy definitions](../../algos/box_arbitrage/reference/arbitrage-engine/box-arbitrage.md).
- [Local market-data and margin reference](../../algos/box_arbitrage/reference/arbitrage-engine/market-data-calculations-and-margin.md). These strategy references are not evidence that their described execution machinery exists in this Rust engine.

No session-handoff material is needed for this plan.
