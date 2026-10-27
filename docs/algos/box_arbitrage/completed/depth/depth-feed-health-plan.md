# The 20-level depth feed's health and latency figures — plan, 2026-09-29

**Status: written 2026-09-29 for decision FEED-13** ("the depth feed gets latency and health
figures like the main feed's"). **Built in `d66b734`** (handoff §6bg), all but §4's stage-2 card,
which was to land with step 4b's engine flow. **Retired with the depth feed by FEED-19**
(2026-10-01, `4ffb35c`), so the card was never built; moved here from `next/` on 2026-10-27, and
kept as the record. It follows
CON-6 (only figures that inform a decision; diagnostics only when not zero; nothing computed on the
trading path) and CON-8 (atomics and pointer swaps on the hot path, views built on the background
runtime). §6 lists what the operator decides.

## 1. Today

**The main feed shows** (`ui/src/panels/FeedTelemetry.tsx`, `server/state/views.rs`):

| group | figures |
| --- | --- |
| the feed | frame age against the 40 s silence limit; bytes received; the generation; connects and drops; when the feed closes |
| in the last second | contracts updated of those subscribed; updates; the last frame's updates |
| across the universe | the oldest activity, book and spot, each as an age with how many are missing of how many tracked; sweep coverage |
| latency | frame gaps and sweep intervals, p50 and p99 (the latency panel) |
| diagnostics | malformed, unrouted, unsupported, length mismatches, unordered books, negative quantities |

**The depth feed shows** (`ui/src/panels/DepthFeed.tsx`, `server/state/depth.rs`):
- the ceiling, and the contracts wanted and placed;
- frames and bytes;
- sheds and the last shed code;
- per socket: open, contracts, connects, losses and the last error;
- the websocket budget;
- decode counters folded into the market data view (`deep_*`).

**Missing, beside the main feed:**
- the age of the last frame;
- updates a second;
- how many watched contracts have a live book;
- the oldest book's age;
- how long a new contract waits for its first book;
- connect and recovery times;
- frame gaps.

## 2. The figures

"Like the main feed's", per the operator, each one for a decision or a health check (CON-6).

| group | figure | the question it answers |
| --- | --- | --- |
| **The sockets** | per socket: its standing in the budget; the age of its last frame; connects and losses; the last recovery time (loss to first frame, as FEED-14 measures for the main feed) | Is each depth socket alive, and how fast does it come back? |
| **The last second** | contracts updated of those watched; updates (a bid or an ask packet each), in total and per socket | Is the feed moving, and on which socket? |
| **The watched contracts** | books live of those wanted (both sides arrived on the book's own depth socket's current connection, since V1); the oldest live book's age, with how many are missing; contracts waiting for their first book now | Do the boxes stage 2 needs have books, and how stale is the worst? |
| **Latency** | first book after subscribe (p50, worst); connect time (p50, worst); frame gap (p50, p99); the trading path's time to decode and apply a depth frame (p50, p99, in µs) | How long does a box wait for depth, and what does the depth feed cost the trading path? |
| **Diagnostics,** only when not zero | malformed; length mismatches; unknown segments; unordered books; unrouted; unsupported codes; the last text message | Is Dhan sending something the decoder refuses? |

- **The first-book time** is the delay the near list exists to hide. It says whether `near_percent`
  and `near_linger_ms` start the subscription early enough.
- **The decode-and-apply time** is the depth feed's own cost on the trading runtime. With the
  scan time, it is what CON-8's before-and-after measurement compares.
- **A quiet socket is not a failed one.** An illiquid option's book can stay still for minutes, and
  Dhan's pings keep the socket open. A socket carrying contracts with no frame past 40 s is shown
  as "quiet", never acted on. A lost socket is the budget's and FEED-14's business.
- **Bytes stay only in the detail,** for bandwidth questions; the key figures do not include them.

These are health and latency figures. Whether the depth feed is truer or faster than the main feed,
and whether it agrees with Dhan's quote, are the two trust metrics (FEED-12, the sockets plan's
§4). They share counters where they overlap, and are shown separately.

## 3. How they are computed

Following CON-8 from the start, so nothing new lands on the console's lock:
- **Counters on the depth path are atomics,** per socket: frames, updates, bytes, the last frame's
  time, connects, losses, and each decode fault.
- **Times are recorded where they happen,** into rings their writer owns, and read by copy:
  - the pool records when it subscribes each contract;
  - the market state records when a contract's first book is complete;
  - the link records its connect time;
  - the feed loop records each depth frame's decode-and-apply time.
- **Books live and the oldest book's age** are read from the latest published evaluation snapshot,
  which already carries the watched contracts' 20-level books (`EvaluationSnapshot.deep`). The
  background runtime reads that `Arc` and counts; the trading path does nothing extra.
- **The background runtime builds the view** once per publish interval: percentiles, ages, the
  "quiet" label, and the rows per socket.

## 4. Where they appear

The [redesign plan](../../../../completed/console/console-redesign-plan.md), §3: the Engine page's **Connections: 20-level depth**.
- **Key figures:** sockets open against the ceiling; books live of wanted; updates a second; the
  oldest book's age; the last recovery.
- **The detail:** the per-socket rows, latency and diagnostics.
- **Stage 2's card** in the engine flow shows "awaiting depth" beside the first-book time.

Until the redesign is built, the figures join today's 20-level depth panel in Master Control.

## 5. Build and guards

Step 4, with FEED-12. Guards, each watched failing with its fix undone:
- the frame age grows while a socket is silent, and resets on a frame;
- books live counts a contract only once both its sides have arrived on its socket's current
  connection, and a main-feed reconnect does not reset it (V1);
- the first-book time is measured from the subscribe, not from the connect;
- a socket carrying contracts with no frame past 40 s reads "quiet", and nothing reconnects it;
- a decode fault shows only while its counter is not zero;
- no depth-path write takes the console's lock (a test that holds the lock while the path runs).

## 6. Answered by the operator

- **F1, 2026-09-30: swap.** Step 4a (the telemetry path) is built before step 4, so these figures
  are born on it (decisions §20).
