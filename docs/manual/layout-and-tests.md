# Repository layout and where tests live

What lives where since the 2026-09-26 module move (handoff §6o maps the old paths). Moved from `README.md` on 2026-09-28. **A module added, moved or removed is recorded here in the same change.**

## Layout

```
src/
  config.rs       .env loading and BLACKBOX_HOME path resolution
  box_arbitrage/  everything specific to the box-spread algorithm
    strategy/     box arithmetic: box_math.rs for entry, exit_math.rs for the exit policy,
                  reasons and economics; the selector, thresholds, reports
    watcher/      snapshot evaluation, both measurement arms, scheduling, and the monitor that
                  marks every open box on Dhan's quote; near.rs how near a pass came to the gate,
                  pending.rs the checks on a box still entering (on Dhan's quote) and its
                  re-quote request, duplication.rs how many boxes an underlying may hold, which
                  strike pairs are taken and which underlyings have a box mid-way
    execution/    the order side: the durable journal, its reducer, paper fills, the Executioner, day carry;
                  rounds.rs the cover rule and which legs a round places, driver/advance.rs
                  placing rounds, executioner/cycle.rs an entry's cycle of quote prices, its
                  retries and re-quotes, share.rs an unfinished entry's completion net and the
                  fail-safe's rewind loss, rewind.rs why a partial entry is rewound
    margin/       budget, admission, Margin Sense, the exact stage with margin/batch.rs quoting
                  every waiting command in one call, margin/retry.rs deciding a re-quote at
                  Dhan's quote (the gate holds, finish, or rewind), margin/funds.rs the
                  fund-limit rebase, read every minute and after every box event once no live
                  box is mid-way, a failed read retried every 5 s, margin/proof.rs the trade
                  proof at Dhan's quote (PRE-10)
    universe/     which securities box arbitrage watches: the catalog of underlyings and front
                  expiries, the ATM strike ladders, fit.rs the day's band (±5, or ±4 when ±5
                  overflows one connection), the saved subscription list, the loader
  collector/      shared: journal to PostgreSQL projection, the Telegram outbox, the trade history read
  common/         shared by every algorithm: money, exchange charges (fees), order-book depth walking
  control/        persisted switches, run-state authority, the profile schema, immutable revisions
  dhan/           everything that talks to Dhan
    token/        the token from the broker login service: its config, the request, the
                  replies, the cache, the 08:30 plan and the stop on a refusal
    postback_route.rs  the validated path Dhan posts order updates to
    instruments/  instrument master parsing, segments, spot resolution, and the feed's
                  subscription pool and per-message and per-connection limits
    orders/       the /orders wire: typed requests, reply parsing, recovery reads, the order desk
    dhan_ws.rs    live feed socket, snapshot capture, watcher supervision; feed_loop.rs
                  the work each frame does, which --telemetry-bench drives too
    order_stream.rs  the order-update socket, open while the engine trades live or a live
                  order works
    sockets.rs    the main feed and the order-update socket counted against Dhan's five;
                  socket_admission.rs reserves a slot before either connects
    feed_packets.rs  binary feed packet decoding
    accounts.rs   the one trading account's turn at the pacer for the quote and Margin
                  Sense's estimate calls, and the quote poll's 1.2 s window
    trades.rs     the Trade History read the charge check compares against
    usage.rs      each REST category's grants and 429s, counted a second and a day, for the
                  Limits panel
    dhan_rest_polls.rs  the spot price poll; spot_calls.rs the selector's own spot call when no
                  quote call carried the spots in an interval
    quotes.rs     the quote read every order is confirmed against
    funds.rs      the /fundlimit read
    margin_calculator.rs  the /margincalculator/multi client
    instrument_dl.rs  instrument master download
    pacing.rs     the single pacer every Dhan REST call asks first, and its stand (open,
                  draining, halted) that the kill switch sets (PACE-4); meters.rs holds its
                  per-second windows and per-category meters, rate_limit.rs the typed refusal
                  that tells Dhan's HTTP 429 apart from any other failure
  market/         clock, trading calendar, session windows
  market_data/    retained option state (state/), routing, coverage, the published snapshot,
                  and spots.rs, the spot desk: every spot's latest REST price and when it
                  arrived
  metrics/        latency.rs the latency rings; limits.rs Dhan's documented rate limits and
                  the Limits view of each category's use; leads.rs signed leads, which the
                  margin gap's ring keeps
  otp.rs          RFC 6238 codes, for the token API seed and the Telegram command gate
  pipeline.rs     the nine startup stages and their statuses
  runtime.rs      the two tokio runtimes, trading and background: their named threads, the
                  background one's lower priority, and the startup line read back from them
  server/         HTTP, SSE, engine supervision, and the state every consumer reads;
                  engine/order_updates.rs runs the order-update socket above the feed's
                  connection, engine/session.rs the session it follows,
                  engine/stand_down.rs sets the pacer's stand from the kill switch and the
                  live book, engine/recovery.rs what follows a feed ending and how long it
                  waits, engine/execution.rs the day's execution bootstrap,
                  engine/universe.rs the day's catalog and market and whether its band
                  failed for good,
                  state/wire.rs holds what the trading path writes without the console's
                  lock (atomics, sample rings, the watcher's, the executioner's and the
                  selector's slots), state/watcher_pass.rs and state/execution_pass.rs
                  hand a pass and a report over, state/build.rs builds every view from
                  them, state/later.rs queues events off the trading path, state/hub.rs
                  is the one serialised frame every tab is sent,
                  state/watcher_views.rs holds the evaluation, proposal and mark views,
                  state/opportunities.rs the boxes qualifying on the current pass,
                  state/missed.rs the boxes missed lately, state/gaps.rs the margin gap
                  (Margin Sense's estimate against the exact figure), state/funds.rs the
                  fund read's view, state/charges.rs the charge check's,
                  state/market_calendar.rs the special holidays and sessions (CLK-9),
                  state/telegram.rs the website's mode and the Telegram view,
                  state/algorithms.rs an algorithm switch's decision and what it holds,
                  state/algorithm_views.rs each algorithm's card (ALG-4),
                  state/runtime/ the engine flow's 12 nodes (feed_node.rs the main feed,
                  stages.rs the order updates and the pre-trade stage, nodes.rs the other
                  nine, routes.rs the edges and which are in use),
                  state/sockets.rs Dhan's five-websocket budget and the session channel;
                  bench/ the credential-free --telemetry-bench
  storage/        activity journal, end-of-day drain, retention, PostgreSQL and its migrations
  telegram/       outbound notices and inbound operator commands
data/
  instruments/    instrument master CSV per date (gitignored)
  subscriptions/  the subscription master list per date (gitignored)
  sessions/       saved tokens (gitignored, owner-only)
  execution/      execution journals, order postbacks and the Collector's cursors, per day (gitignored)
  activity/       the activity journal, per day
  market/         holidays.txt, the trading calendar's holidays
  settings.json   the five persisted control switches, each algorithm's on and mode, the
                  website's mode and switch locks
  profiles.json   saved profile revisions and which one is active
migrations/       PostgreSQL schema, compiled into the binary
tests/            mirrors src, for the sensitive areas only
ui/src/           the operator console, served by the engine at its own origin
  box_arbitrage/  the Trade Controls and Trade Telemetry pages, their controls, telemetry
                  tables, runtime flowchart, profile store and box types; telemetry/Running.tsx
                  is the running P&L per mode, telemetry/ExitNow.tsx the two-step manual exit,
                  telemetry/newest.ts the newest-first and largest-first table ordering
  dhan/           the Dhan token panel
  telegram/       the Telegram panel: website mode and authenticator enrolment
  styles/         one stylesheet per concern, imported in order by ui/src/styles.css;
                  console.css the grid, panels, facts, pills and switches, tables.css the
                  console's tables and bars, controls.css its fields, buttons, hints and
                  the reduced-motion and narrow-screen rules (split on 2026-10-27)
  the rest        shared: App, api client, components, the engine store, generic panels,
                  among them panels/Algorithms.tsx, the algorithm panel, and
                  panels/MarketCalendar.tsx; types/api.ts re-exports the box arbitrage
                  types, types/collector.ts, types/feed.ts and types/metrics.ts
ui/tests/         console tests mirroring ui/src; support/factories.ts re-exports the feed and
                  metrics factories of support/feed.ts
ui/scripts/       e2e, screenshot and layout checks, driven by a local Playwright install
release_manager/  build, ship and deploy for both hosts
docs/             grouped by what it is about (ALG-6); docs/README.md indexes it
  plans/          the engine's: decisions (with the map of every group's file), the handoff, the
                  plan and its §0a, and next/ for work not yet built
  manual/         the engine as operated: running, configuration, deployment, routes, layout
  completed/      the engine's built record: history, build-log, handovers, telegram, algorithms,
                  console, records, audits, superseded
  reports/        the engine-wide release checks
  dhan/           the Dhan library: decisions, questions, build-log, token.md, reference/
                  (Dhan's order API, feed and option chain), completed/pacing/
  algos/<algo>/   one folder per algorithm (box_arbitrage, iv_blast): decisions, questions,
                  build-log, next/, completed/, reference/, reports/
web/              the public static page served by Caddy at algogon.xyz
Dockerfile        console build, Rust release build, then a bare runtime layer
compose.yaml      engine service, its data volume, and a loopback-only port, for local use
```

## Where tests live

Every test in this repository lives in a dedicated test folder, never beside the code it
covers.

- Rust tests are in `tests/`, mirroring `src/`, attached with
  `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file. The `../`
  depth is relative to that file's own nesting — `../tests/` from `src/x.rs`,
  `../../tests/` from `src/a/b.rs`. One source file may attach several test modules under
  different names when it carries several concerns.
- Console tests are in `ui/tests/`, mirroring `ui/src/`. Vitest is configured to discover
  tests only under `tests/`, so a test file placed beside a component would not run.
- Shared fixtures live in a `support/` directory in each: `tests/support/` for Rust,
  `ui/tests/support/` for the console, which holds the `EventSource` stub and the typed
  payload factories.
