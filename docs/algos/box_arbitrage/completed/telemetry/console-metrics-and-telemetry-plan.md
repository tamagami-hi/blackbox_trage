# Console metrics and the telemetry path — inventory and plan, 2026-09-29

**Status: built in step 4a, 2026-09-30** (`68ac8ff` and `32abcad` the benchmark, `934ae78` the cuts
of §4, `e19503f` the telemetry path of §5; handoff §6bf has the figures before and after). Phase A of
the [roadmap](../../../../plans/next/audits-and-redesign-roadmap.md), read from `main` at `b07f8f8`; the
operator approved §4 and §5 as recommended on 2026-09-29 (M1–M3; decisions CON-6, CON-7, CON-8).
§3's groups are the redesign's categories (step 4b). Where the build went differently: the
inventory's 24 did not list `evaluation.sequence`, which stayed (plan §0a row 91) until it was cut
on 2026-10-27 with the latency rows' `p95` and `max` (handoff §6dl), and rare
transitions (a connect, a loss, a stage) still update through the console's lock. The operator wants no resource spent on a figure that
informs nothing, because the engine is moving to sub-millisecond work (decision CON-5). This
document says what the console receives today, what it costs, who reads it, and what to keep.

## 1. How a figure reaches the console today

- **One value holds everything the console shows:** `EngineState.sender`, a
  `watch::Sender<Snapshot>` (`server/state/mod.rs`). The `Snapshot` has 33 top-level sections;
  the twenty main views alone carry 345 fields.
- **Every change goes through `EngineState::update`,** which calls `send_modify`. Each call takes
  the watch's write lock; bumps the sequence, the timestamps and the phase label; copies any new
  events into the activity journal; and wakes every subscriber.
- **Writers on the trading runtime, and how often:**

  | writer | where | how often | what it does inside the lock |
  | --- | --- | --- | --- |
  | `feed_frame` | `dhan/dhan_ws.rs` | **every main-feed frame** (the host measured about 1,400 updates a second on 2026-09-25) | frame and byte counts, last frame time, a frame-interval sample, sweep samples, coverage |
  | `feed_snapshot` | `dhan/dhan_ws.rs` | **every snapshot capture**, up to one per 2 ms | 11 capture statistics, and `frame_interval_p50()`, which **copies a 256-sample ring and sorts it** (`metrics/latency.rs`) |
  | `depth_frame` | `dhan/depth_ws.rs` | **every 20-level frame** | frame and byte counts |
  | `watcher_evaluated` | the watcher's publish closure, `watcher/launch.rs` | **every watcher pass** | builds up to 8 proposals with formatted rupee strings, exit signals and a mark per open box; the opportunity table through `opportunities::Streaks` (its own mutex, a `BTreeMap` keyed by three `String`s, a `format!` per row); the missed boxes (another mutex) |
  | the executioner's `publish` | `execution/executioner/publish.rs` | every command | execution tallies |

- **The reader:** each console tab's stream (`server/http/stream.rs`, background runtime) wakes on
  every change and sends at most every 250 ms (`DEFAULT_PUBLISH_INTERVAL_MS`). Each send:
  - clones the whole `Snapshot` **while holding the watch's read lock**;
  - rebuilds the engine report's nodes;
  - serialises everything to JSON, once per tab.

**The consequence.** The console's cost lands on the trading path.
- Every frame and every pass takes the lock the console reads through.
- While a tab clones the snapshot, the feed and the watcher wait to write their counters.
- Work nobody needs runs inside that lock: the p50 sort on every capture feeds a field no one reads
  (§2).
- Two tabs double the reading; the trading path pays for both.

This has not been measured. Phase B measures it before and after.

## 2. Published, and read by nobody

Checked on 2026-09-29: neither the console (`ui/src`, excluding type files) nor any view the server
builds from them (the engine report's nodes, the stream frame) reads these 36 fields. Tests may. (`StalenessView.oldest_at_ms`, listed here at first, is never
published: it is `skip_serializing` and the basis of the age shown. Corrected 2026-09-29.)
They also fall foul of README rule 13 ("wire every field to a real reader").

| view | fields no one reads |
| --- | --- |
| `EvaluationView` (snapshot capture) | `captures`, `deferred_captures`, `full_copies`, `buffer_allocations`, `buffer_reclamations`, `idle_buffers`, `copied_contracts`, `tracked_contracts`, `capture_us`, `newest_update_age_us`, `frame_interval_p50_us`; also `unpriced_underlyings`, `excluded_strikes` |
| `WatcherView` | `coalesced`, `heartbeats`, `newest_update_age_us`, `exit_signals`, `skipped_stopped`, `entries_drained`, `margin_unmeasured`, `margin_oldest_ms`, `committed_reservations`, `held_overnight`, `expiring_open`, `entries_after_close_by` |
| `BoxMarkView` | `closing_credit`, `exit_charge_estimate`, `profit_target`, `convergence_threshold`, `minimum_exit_net` |
| `MarketDataView` | `depth_unordered`, `negative_quantity`, `deep_packets` |
| `CollectorView` | `projections`, `projected_at_ms` |
| others | `ProposalView.exit_charge_estimate` |

Also unread by the console, but read by the engine report's cards: `watcher.evaluations`,
`last_sequence`, `last_scan_us`, `margin_keys`, `margin_measured`, `margin_stale`, `margin_failed`,
`margin_last_failure`; the selector's `recentres`, `eligible_underlyings`, `incomplete_windows`,
`pairs`, `selector_rebuilds`; `execution.orders_today`, `awaiting_unwind`, `unwinds_accepted`;
`collector.rows_written`, `notices_sent`; `feed.frames`.

## 3. What the console shows, by what it is for

The fields the console reads fall into these groups. They are also the redesign's categories
(phase C).

| group | today's pages and panels | the decision or health check it serves |
| --- | --- | --- |
| **Engine and session** | Master Control: engine, market, switches, login, storage | Is the engine running, in which state, with a session? |
| **Websockets** | Master Control: the budget, the depth feed | Which of Dhan's five are open, held or waiting? |
| **Main feed** | Master Control: feed, subscriptions, the pipeline | Is the feed live, and covering the band? |
| **20-level depth** | Master Control: depth; Trade Controls: the stage-2 line | Is the depth feed live for the open and near boxes? |
| **Selector** | Trade Controls: the engine report | Are the windows complete? |
| **Margin Sense and budget** | Trade Controls: live evaluation, the budget ledger | Is there headroom, and is the table measured? |
| **Watcher, stage 1 and 2** | Trade Controls: live evaluation; Master Control: trading engine | What qualifies, what is held back, and why? |
| **Pre-trade stage** | Trade Controls: live evaluation (refusals) | What did Dhan's quote refuse? |
| **Executioner and P&L** | Trade Telemetry; Trade Controls: the execution book | What is open, what closed, what it made? |
| **REST pacing** | Master Control: limits | Is any category paused, or near its cap? |
| **Latency** | Master Control: latency | How fast is tick to signal, and order to fill? |
| **Collector and Telegram** | Trade Telemetry: collector; Master Control: Telegram | Are outcomes reaching the database and the operator? |
| **Activity** | Master Control: the activity log | What happened, and when? |

## 4. Proposed rules for what stays (the operator decides)

1. **A figure stays only if it informs a decision or a health check the operator acts on.**
   Otherwise it goes: from the engine, not only from the page.
2. **A diagnostic stays only as a near-free counter:**
   - an atomic increment on the hot path, nothing more;
   - shown only when it is not zero (decoder faults, unrouted packets, unordered books);
   - so it costs nothing while all is well, and speaks when something is wrong.
3. **A percentile or a formatted string is never computed on the trading path.**
4. **Of the 36 fields no one reads (§2):**
   - **drop 24:**
     - the 11 capture statistics, with the p50 sort behind them;
     - `unpriced_underlyings` and `excluded_strikes`;
     - the watcher's `coalesced`, `heartbeats`, `newest_update_age_us`, `exit_signals`,
       `skipped_stopped`, `entries_drained` and `committed_reservations`;
     - the collector's `projections` and `projected_at_ms`;
     - `exit_charge_estimate` on proposals and on marks;
   - **surface 12** that do inform a decision:
     - `held_overnight`, `expiring_open` and `entries_after_close_by`, for the day's close;
     - `margin_unmeasured` and `margin_oldest_ms`, for Margin Sense;
     - the mark's `profit_target`, `convergence_threshold`, `minimum_exit_net` and
       `closing_credit`, which say how close a box is to exiting, in the open-box row's detail;
     - `depth_unordered`, `negative_quantity` and `deep_packets`, as diagnostics under rule 2;
   - the operator may move any of them from one list to the other.

## 5. Phase B: the telemetry path (proposed)

1. **The trading path never takes the console's lock.**
   - Per-frame and per-capture figures become atomic counters in one shared `Arc`, written with
     relaxed ordering. A frame costs a few increments.
   - Per-pass outcomes (the watcher's evaluation, the executioner's tallies) are handed over as an
     `Arc` of the raw numbers on their own `watch` slots: a pointer swap, with no strings built and
     no mutex taken.
   - Latency samples go into per-stage rings owned by their writer, read by copy.
2. **The background runtime builds the console's view,** once per publish interval (250 ms): it
   reads the counters and the slots, computes percentiles, formats money and builds the tables.
3. **The stream serialises once per interval for every tab,** and sends the same bytes to each. A
   second tab costs nothing more on the trading path.
4. **Events** (the activity log) are rare and stay as they are, but they are appended off the
   trading path's critical section.
5. **Measured before and after,** on the host:
   - the feed loop's time per frame;
   - the watcher's scan and tick-to-signal times;
   - with zero, one and two console tabs open.

   The figures go in the build's handoff section.

**Where it sits:** after step 1 lands, because it touches the same feed loop. It comes before the
redesign (4b), which reads the views it builds (roadmap).

## 6. For the operator

- **M1:** the rules of §4, 1–3?
- **M2:** §4.4's drop and surface lists, or changes to them?
- **M3:** phase B as proposed, before the redesign?

Once these are answered, phase C, the page map for the redesign, is written from what survives.
