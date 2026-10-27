# Retention: what goes to PostgreSQL and how long it stays — plan, 2026-09-30

**Status: decided by the operator on 2026-09-30 (REC-8), built on 2026-10-01 in `497704d`
(handoff §6bu) but for the engine's stdout and stderr capture (plan §0a row 97) and marks per box
(row 98); row 99 asks whether one charge-check row per day is enough.** Moved here from
`docs/plans/next/` on 2026-10-27, since nothing else in it is left to build. The migration
became `0004_records`, since `0003` went to REC-5. Pruning runs once a day from 15:45 IST, never in
market hours (the operator, 2026-10-01).

## 1. The rule, in the operator's words

"Every logs and audit level telemetry goes to postgres. Only the trade history and telemetry for
both live and paper and broker telemetry during live never gets deleted; all the rest are retained
up to 7 days."

**Kept forever** (answered the same day):
- the trade history: boxes, orders, fills and journal events, paper and live;
- **per-box figures:** each box's stage latencies (signal, dispatch, fill), its slippage against the
  quote, and its marks while open, paper and live;
- **the charge check's results** (CHG-4): each day's card against Dhan's Trade History;
- **raw broker messages during live:** every order-update socket message and every postback, as
  received.

**Kept 7 days:** everything else, including the daily engine figures (feed, depth, pacing, limits),
the activity log and the process's own log.

## 2. Where each stands at `130d4fe`

| data | today | the rule | gap |
| --- | --- | --- | --- |
| trade history | the journals on disk, never pruned; projected into `execution_box`, `execution_order`, `execution_fill`, `execution_event`, never deleted | forever | none |
| postbacks | `data/execution/postbacks-<day>.jsonl` on disk only, never pruned | PostgreSQL, forever | not in PostgreSQL |
| order-update socket messages | only as the fills and statuses they produce in the journal | PostgreSQL, forever (live) | the raw messages are not stored |
| per-box figures | in memory; lost on a restart | PostgreSQL, forever | not stored |
| the charge check | in memory, on the snapshot | PostgreSQL, forever | not stored |
| the activity log | `data/activity/<day>.jsonl`, 7 days, at most 20,000 records a day | PostgreSQL, 7 days | not in PostgreSQL |
| `pipeline_run`, `limit_usage` | PostgreSQL, never deleted | 7 days | nothing prunes them |
| subscriptions snapshots | on disk, 14 days (`server/engine/maintenance.rs` `DAILY_DATA`) | 7 days | 14, not 7 |
| instrument masters | on disk, 7 days | 7 days | none |
| the process's stdout and stderr | Docker's json-file log, 5 files of 10 MB | PostgreSQL, 7 days | not in PostgreSQL |

## 3. How it could be built

- **One migration** (`0003_records.sql`): `broker_message` (live only; source socket or postback,
  received time, the body as received), `box_figures` (per box: the stage latencies, slippage,
  marks), `charge_check` (per day and order), `activity_record` and `engine_log` (with a day
  column for pruning).
- **Writers on the background runtime only,** through the collector's outbox pattern: files or
  channels first, projected idempotently with cursors, so a PostgreSQL outage never touches the
  trading path (CON-8) and nothing is lost.
- **One daily prune** in `maintenance.rs`: delete rows older than 7 days from every table not kept
  forever, and set subscriptions to 7 days. The kept-forever tables have no delete path at all, so a
  test can prove none exists.
- **The process's log:** every line the engine writes to stdout and stderr goes to PostgreSQL too
  (§4 answer 1), kept 7 days, through the same background writer; Docker's own log stays as it is.
- **The files on disk stay as they are,** each kept 7 days (§4 answer 2): the activity log already
  is; postbacks, today never pruned, join the 7-day sweep; subscriptions go from 14 days to 7.

## 4. Answered by the operator, 2026-09-30

1. **"Every log" means every log:** the engine's stdout and stderr lines as well as its structured
   records.
2. **PostgreSQL is the backup, and the disk stays as it is,** each file kept 7 days.
3. **Build it in step 8, housekeeping.**

Paper has no broker, so it has no raw broker messages to keep.

**The reading taken on the execution journals:** the question was about the files PostgreSQL would
also hold, so the journals (`data/execution/execution-<day>.jsonl`) are left as they are, never
pruned. They are the trade history's source and the carry reads the newest earlier one; pruning
them at 7 days would need the operator's word.
