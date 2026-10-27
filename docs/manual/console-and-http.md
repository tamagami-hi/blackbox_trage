# The console and the HTTP surface

Every route, the stream envelope, access control, and how the console is built and checked. Moved from `README.md` on 2026-09-28. **A route added or changed is recorded here in the same change.**

## Console and HTTP surface

The engine serves its API and its React console from the same process, on one port, so
the browser talks to a single origin and no CORS or second web server is involved.

| route | meaning |
| --- | --- |
| `/health` | liveness — always 200 while the process serves, and reports `release` or `debug` |
| `/ready` | readiness — 503 with a `reasons` array until the engine has a usable feed |
| `/api/state` | the JSON snapshot every consumer reads |
| `/api/stream` | server-sent events: a frame within moments of connecting, then on change, at most once a publish interval, and a heartbeat when idle; every tab receives the same bytes |
| `/api/dhan/token` | POST, fetches the token from the broker login service now, clearing a stop left by a refusal, and breaks the retry backoff; 409 while the kill switch is engaged (AUTH-1) or a fetch is in progress |
| `/api/dhan/token/cached` | POST, starts from the cached token without asking the service; 409 when none is cached |
| `/api/control/{switch}` | POST, sets one persisted switch; the SSE frame carries the result back |
| `/api/algorithms/{key}/on` | POST `{"value": bool}`, switches one algorithm on or off (ALG-7, ALG-12): 200 with its `on` and `mode`, 409 with the refusal's text (the kill switch; 08:45 to the day's reset on a trading day, ALG-13; "holds N box(es), M live: close them first", ALG-14), 404 for an unknown key. Off returns its mode to paper. A choice already in force answers 200 and writes nothing |
| `/api/algorithms/{key}/mode` | POST `{"mode": "paper" \| "live"}`, sets one algorithm's mode at any hour: 409 while it is off or the kill switch is on, and for live while another algorithm's mode is live or no live path is built. Live places real orders only while Live Trading is on; otherwise the algorithm is armed and trades on paper |
| `/api/profiles` | GET, the saved profile names and their revisions |
| `/api/profiles/{name}` | GET the latest saved revision; POST saves a new one without activating it |
| `/api/profiles/{name}/apply` | POST, activates an exact revision, carrying the revision it expects to replace |
| `/api/activity` | GET, the day's activity journal |
| `/api/trades?day=YYYY-MM-DD` | GET, one day's trade cycles read from the execution journal, today when `day` is absent; a journal that will not replay reports its damage rather than an empty day |
| `/api/execution/{intent}/unwind` | POST, asks the Executioner to offset a box's residual legs; the SSE frame carries the result back |
| `/api/execution/{intent}/exit` | POST, asks the Executioner to close one open box by hand: 202 `{"requested":true}`, or 409 with the reason when the kill switch is on, a request already stands, or no executioner is running. The Executioner accepts it only for an `Open` box with no exit in flight, publishes the intent in `execution.exit_requested`, and clears it when the box leaves `Open`; the watcher then prices a forced `MANUAL` exit at the profile's order type, never at market |
| `/dhan/order-updates` | POST, journals Dhan order postbacks verbatim, at the path taken from `DHAN_POSTBACK_URL`; the trade day's `postbacks.rows` read each body into `box_intent`, `leg`, `contract`, `side`, `status`, `quantity`, `filled`, `price`, `average` and `error`, each optional, beside the raw `body` |
| `/robots.txt` | disallows everything, naming the AI crawlers that ignore wildcards |
| anything else | the built console from `ui/dist`, falling back to `index.html` |

The HTTP server starts **before** authentication and never dies with it, so a missing
credential leaves the process up serving its own diagnosis. The deploy gate must use
`/health`, not `/ready`: rolling a release back does not fix a missing credential, so a
configuration fault must not trigger an automatic rollback.

`/health` and `/ready` answer deliberately different questions. Liveness asks whether the
process is responding; readiness asks whether it holds market data worth reading.
`/ready` names each blocker in `reasons`, and the console prints them verbatim rather
than inventing its own diagnosis.

An SSE frame is an envelope, not a bare snapshot:

```json
{ "published": 12, "sequence": 41, "published_at_ms": 1789000000000, "feed_age_ms": 120,
  "feed_silence_limit_ms": 40000, "publish_interval_ms": 250, "heartbeat_ms": 1000,
  "state": { } }
```

The client needs these to judge whether what it shows is still true. `published` numbers
the frames the engine has published, one numbering for every tab, so a frame a slow tab missed
counts as a gap. `sequence` advances on every change to the console's own state (a phase, a
switch, a connect, an event); since step 4a (CON-8) the per-frame and per-pass figures (frames,
coverage, the watcher's pass, the executioner's tallies, the latency rings) move without it,
because the trading path writes them without the console's lock, and the frame is built from
both.

**One publisher builds every frame** (`server/http/stream.rs`), on the background runtime: once a
publish interval while anything has changed, else once a heartbeat, and only while a tab is
connected. It builds the view once (`server/state/build.rs`: the counters, the watcher's and the
executioner's latest reports, the latency percentiles, the formatted money) and serialises it
once, and every tab is sent the same bytes, so a second tab adds a copy of the bytes to its own
connection and nothing to the trading path. `/api/state` builds the same view on request.
`feed_age_ms` is absent until the first frame arrives, which is not the same as a fresh
one. `feed_silence_limit_ms` is 40 s because that is when Dhan closes a silent
connection — the protocol's own definition of a dead feed, not a threshold invented
here — and it travels in the frame so the console holds no copy that can drift.

An idle engine publishes only at `heartbeat_ms`, once a second, so the console calls the
stream silent after three of whichever is longer, the publish interval or the heartbeat, and
re-checks on its own clock rather than only when a frame arrives. A stream that stops
without an error event therefore turns stale instead of freezing on its last reading.

Three parts of the snapshot move with the market rather than with a journal event, added on
2026-09-28:

- `opportunities` is the **current watcher pass only** — `qualifying`, `pass_at_ms`, `rows`, and
  an `empty_reason` naming why nothing qualifies when there are no rows. It is replaced every
  pass, including a pass that qualifies nothing, so a row never survives the pass it left.
- `watcher.marks` carries one row per open box each pass (`rows`), the counts `priced` and
  `unpriced`, and `unrealised` per mode. A row is either priced — unrealised net, realisable net,
  remaining edge, closing credit, the gap to the profit target, the thresholds, time held and the
  age of its oldest leg's book — or it carries `unpriced_reason` and no figures. A mode's
  `unrealised` is `null` when any of its marks is unpriced, rather than a partial sum.
- `execution.exit_requested` lists the intents an operator has asked to close by hand.
- `charges` is the charge check against Dhan's Trade History (CHG-4): the day, when it was checked,
  the live orders, how many were compared and how many wait, each head (engine, Dhan, difference,
  `matches`, the implied rate) and the last failure; `null` until the first check.

The REST pacing work of 2026-09-28 added these:

- `execution.entries_unquoted` and `execution.exits_unquoted` count the entries and exits that
  never reached Dhan's quote — the call was answered HTTP 429, or its category was paused, or the
  stage's 2 s wait for a quote permit ran out. They sit beside `entries_refused_quote` and
  `exits_refused_quote`, which stay what they always were: Dhan's prices refusing the box. The
  console shows both in the execution book, so Dhan refusing the call reads apart from Dhan's
  prices refusing the trade.
- `execution.entries_margin_unmeasured` counts the entries held back because their **exact**
  pre-trade margin could not be measured at all — a 429, a paused category, no permit within 2 s, a
  timeout, an error, or no cached session. Added 2026-09-28: such an entry used to go out on Margin
  Sense's one-lot estimate, and is now refused and held instead, in paper and live alike, until the
  pause ends after a 429 and for 60 seconds after any other failure. It renders in the execution
  book's Refused group on Trade Controls, beside the two above.
- `limits.throttled` is one row per REST category — `category`, `today` (the 429s counted since
  midnight) and `pauses` (whether a 429 pauses that category; Order does not) — and
  `limits.throttle_pause` says in words how long a pause lasts and that the duration is our own,
  not Dhan's. A 429 in the pre-trade stage is also one activity note naming the category, the
  pause and that evidence string; a 429 on Margin Sense's rotation or the fund read keeps its own
  existing failure note, which names the status but not the pause. Nothing about a 429 goes to
  Telegram.
- The `quotes_per_second` limit row's `window` reads **per 1.2 s**, not per second. Dhan counts a
  call when it processes it, so the pacer adds a 200 ms guard to the one-second window and the
  console reports what is enforced rather than what is documented.
- The watcher's admission counts gained `exact_above_headroom`: boxes held back because an exact
  pre-trade margin already measured for that box at that quantity exceeds the headroom left, so
  they are blocked before they are priced and cost neither a quote nor a margin call.

The 20-level depth work of 2026-09-29 added these:

- The main feed's recovery (FEED-14): `lost_at_ms` stamps a loss, `retrying` says the engine is
  reconnecting rather than waiting, and `recoveries`, `last_recovery_ms` and
  `slowest_recovery_ms` time each one from the loss to the first frame on the new connection. Feed
  telemetry's "recovery" line reads them.
- `feed.depth` is the 20-level depth feed:
  - `ceiling`, the connections this mode allows: 3 while live trading is on, since the order-update
    socket takes Dhan's fifth, 4 in paper, one fewer after each 805; `max_connections` is 4, the
    absolute ceiling;
  - `sockets`, how many the pool has planned, and `base_sockets`, the two that are fixed and warm;
  - `next_socket_at`, the contracts wanted that would open another: 96 with two open, 146 with
    three, one box short of what the open ones carry (FEED-7);
  - `wanted` and `placed`, the contracts asked for and those on a connection;
  - `frames` and `bytes`;
  - `shed` and `last_shed_code`;
  - `last_text`, the last text message Dhan sent on a depth socket;
  - `connections`, one row per connection: `open`, `instruments`, `connects`, `losses`,
    `last_error`.

  Master Control shows it in the "20-level depth" panel.
- `feed.sockets` is Dhan's websocket budget, all five counted in one place (FEED-7):
  - `ceiling` 5, `counted` what the engine believes Dhan counts now, and `waits`, the reconnects
    that had to wait for a slot;
  - `held_millis` 40,000 with `held_evidence`
    `dhan-ping-timeout-40s-documented-unverified`: how long a socket lost without a clean close
    keeps counting, because Dhan may still hold it open;
  - `gave_way`, the depth sockets asked to close so the main feed or the order-update socket could
    reconnect, with `giving_way` naming the slots doing so now, and `unconfirmed_closes`, the closes
    that did not confirm inside `CLOSE_WAIT_MILLIS` and so count as held instead;
  - `rows`, one per socket — the main feed, each depth slot, then the order update socket — each
    with `socket`, `standing` (`closed`, `connecting` while its handshake runs, or `open`),
    `held_ms_left` for a lost connection still counted, and `counts`, which is **2** for a slot
    reopened inside its own window, since Dhan may count both.

  Master Control's "Dhan's websocket budget" group reads them.
- `feed.market_data` gained `deep_packets`, `deep_routed`, `deep_unrouted`, `deep_malformed`,
  `deep_unordered` and `deep_books`, the 20-level books held, and `deep_superseded`: sides of a book
  replaced by a newer side of the same book while the main feed's frame loop was away. Each packet is
  a whole side, so nothing is lost when one is superseded.
- Each `watcher.marks` row gained `book`, "20-level depth" or "5-level feed": the book its figures
  were walked on.
  - A mark uses the 20-level books only when all four legs have one live, and its exit signal uses
    the same walk.
  - Dhan's quote still confirms every exit.
- `watcher.deep_passed`, `deep_awaiting` and `deep_short` count the latest pass's stage-2 results.
  They are zero while the profile's `twenty_level_confirmation` is off.
- `opportunities` gained `near`, the rows only near qualifying, counted apart from `qualifying`.
  Each row gained `share_of_gate_percent`, its expected net as a share of its entry gate. Near rows
  carry the status `near`; stage 2 adds `awaiting depth` and `short at 20 levels`.
- The profile's `watcher` gained `twenty_level_confirmation` (off for saved profiles),
  `near_percent` and `near_linger_ms` (set together or not at all). Trade Controls shows them in
  the entry panel's "20-level depth" group.
- Since 2026-09-30 (EVAL-9 step 2) the `watcher` also carries `twenty_level_decides`, off for saved
  profiles and refused unless `twenty_level_confirmation` is on: a box with four live 20-level
  books is then decided on them alone, and Dhan's quote still gates the order. Trade Controls shows
  it as "20-level decides", locked while confirmation is off.
- `evaluation.selector_interval_ms` and `selector_cover_ms` (UNI-4): the interval the selector
  runs at, the larger of its setting and Margin Sense's cover of the boxes the last re-centre
  added; Trade Controls explains it under "selector refresh".

The spots by REST and the capacity guard of 2026-09-30 (FEED-16, FEED-17) changed these:

- `feed.market_data.spot_quotes` is now the **REST store's** age: `age_ms` from the oldest spot's
  arrival, `tracked` the spots the day carries and `missing` those with no price yet. No spot rides
  the main feed, so the feed's own `spots_live` and `catalog.spot_messages` are gone. Subscription
  telemetry's "spots priced by REST" line and the selector node's **"oldest spot"** fact read it.
- `metrics.latency.quote_call` and `metrics.latency.quote_call_with_spots` time Dhan's quote round
  trip without and with the spots riding, so what riding costs a confirmation can be read off the
  first live session. The latency panel shows both under "Pre-trade quote".
- `catalog.strikes_per_side` is the day's band: the plan's 5 when the catalog loads, then the band
  the day was built at, 4 on a day FEED-17 narrows. Subscription telemetry labels its band row with
  it ("ATM ±4 band"). On a day over one connection even at ±4, `planned_total` carries the ±4 figure
  and the panel says nothing is subscribed today.
- The profile's `watcher.duplication` accepts `multiple_per_underlying` since EVAL-12 (`4d1461d`),
  and the entry panel's "duplication" choice offers it. `watcher.duplicate_pair_taken` counts the
  boxes a pass held back because their strike pair is open or in flight in either direction; Live
  evaluation's "In flight" group shows it.

The depth feed's health figures of 2026-09-30 (FEED-13, step 4) added these, all written by the
depth path into `state/depth_cells.rs` and built with the view, never under the console's lock:

- `feed.depth` gained the key figures: `updates_last_second` (bid and ask packets, every socket),
  `contracts_updated_last_second` (each watched contract once a second), `books_live` and
  `books_waiting` (watched contracts with both sides arrived on their socket's current connection,
  and those still waiting for a first book), `oldest_book_age_ms` (the oldest live book, aged from
  the latest evaluation snapshot to now), and `last_recovery_ms` (the latest loss to first frame
  on any depth socket).
- `feed.depth.latency` holds five spreads in µs, each `p50`, `p99`, `worst` and `samples`:
  `first_book` (a contract's own subscribe to its second side), `connect`, `frame_gap` (between
  frames on one connection), `decode` (the link's decode and hand-over) and `apply` (the frame
  loop's take and apply).
- Each `feed.depth.connections` row gained `frames`, `bytes`, `frame_age_ms`,
  `updates_last_second`, `last_recovery_ms` and `quiet`: open, carrying contracts, and nothing
  heard for more than 40 s. A quiet socket is shown and never acted on; the link has no silence
  timeout.
- `feed.market_data` gained `deep_length_mismatch`, `deep_unknown_segment` and `deep_unsupported`,
  split out of `deep_malformed` and `deep_unrouted`, which now counts only packets for nothing
  watched.

Master Control's "20-level depth" panel leads with the key figures, then the connections, a row
per socket, the latency, and the packets; each decode fault and the last text message show only
once there is one.

The first of the two trust metrics (FEED-12, metric 1: is the 20-level feed real time?) added
`feed.depth.real_time`, counted since the engine started and not at the day's reset, for the
contracts on the depth feed whose 20-level book and main-feed book are both live:

- `compared`, those contracts now; `depth_updates_last_second` and `main_updates_last_second`, a
  bid or ask packet on the one and a packet carrying the book on the other;
- `depth_touches` and `main_touches`, changes of the best bid or ask price on each feed;
  `matched`, the touches both showed;
- `missed_by_depth` and `missed_by_main`: each feed keeps its last 16 touches a side, and a touch
  that leaves them unmatched was missed by the other feed. Matching keeps the order, so a price
  seen again after both feeds moved past it is a new touch, not an old one;
- `lead_us`, the 20-level feed's lead on the touches both showed, `p50` and `p90` in µs, negative
  when it is behind.

Trade Controls' entry panel shows the summary under the "20-level confirmation" switch, and the
Engine report's Feed card carries every figure with the first book, the connect times, the
reconnects and the depth sockets open, held for the 40 s window, or given up. Each says why
while it has no figure.

The second trust metric (FEED-12, metric 2: how far does the 20-level book sit from Dhan's
quote?) is `feed.depth.at_quote`, counted since the engine started, at every call of the shared
quote poll (commands and carried legs alike). Since 2026-10-01 (PRE-9) it measures gaps and never
checks the two for equality: they are independent streams in a moving market.

- `compared`, the contracts in a quote call that had a live 20-level book, the answer's else the
  send's; `touch_gap`, how far that book's best bid and best ask each sat from the quote's, as
  `p50`, `p90` (rupee strings such as "₹0.05") and `samples` (sides); `deep_age_ms`, the book's
  age at the call as a `Lead` (p50, p90, samples); `net_gap`, for each entry both priced, the
  20-level net less the quote's (negative when the 20-level book was the less generous);
- for entries only, the 20-level verdict at send against the quote's: `both_passed`,
  `both_refused`, `deep_passed_quote_refused` (the count that matters before trusting the book
  alone), `deep_refused_quote_passed`, and `not_comparable` without four live books;
- `last_disagreement`: the contract, both touches as decimal strings (null for an empty side),
  and when.

Trade Controls' "20-level depth" group shows the summary line, and Live evaluation's group
"20-level book at Dhan's quote" every figure; each says why before a quote call has covered a
20-level book.

**Cut on 2026-10-27** (rule 13, CON-6, CON-7 as amended, row 91): published fields nothing read
left the engine, the console's types and the test factories together. They are the latency rows'
`p95` and `max` (the panel shows last, p50, p99 and samples; `--box-scan` still prints its own);
`evaluation.sequence`; the snapshot's `updated_at_ms` and `as_of`; `catalog.spot_index` and
`spot_equity`; `watcher.proposals`, the count beside `proposals_detail`, and
`watcher.budget_since_ms`; each `proposals_detail` row's `contract_ids`;
`profiles_view.saved_revision` and `applied_at_ms`; the tariff card's `brokerage_per_order` string
(`brokerage_per_order_paise` stays); `token.requested_at_ms`, `completed_at_ms` and
`cached.expires_at_ms`; and `market.tradeable`, `token_fetch_at`, `engine_stops_at`,
`next_trading_day` and `holidays_configured`. A field comes back only with its reader.

Money crosses the wire as decimal strings and is added in paise, never as a float.

`BLACKBOX_PUBLISH_INTERVAL_MS` caps how often the stream publishes, defaulting to 250 ms.
The engine still processes every feed frame; only the wire is rate-limited. The default
is chosen for the two-core deployment target rather than for a workstation.

`/api/state` and `/api/stream` have **no authentication in the engine**. Access control
lives at the edge: `console.algogon.xyz` sits behind Cloudflare Access with Google sign-in
and a single-email Allow policy, `console.gtsalgoresearch.online` behind Access with
Google sign-in, and the container publishes its port on `127.0.0.1` only. Every response
carries `X-Robots-Tag: noindex, nofollow, noarchive, nosnippet`, but that is hygiene
rather than protection — a gate has to cover the static assets too, not only `/api`,
because a downloadable bundle leaks the endpoint list even when the data behind it is
protected.

Because Access is enforced at Cloudflare's edge rather than on the box, anyone who
learned the origin IP could once bypass it. That is closed: the security group now
admits 80/443 only from Cloudflare's published ranges, via a customer-managed prefix
list. Port 22 stays open to any address deliberately, which is safe because
`PasswordAuthentication` is off and login is key-only.

`/dhan/order-updates` is the exception (and `/dhan/callback` was, until the engine's own login was
removed on 2026-10-24): Dhan's servers call them and
cannot authenticate, so they must stay reachable. On `algo_centrum` they live on the
public apex, which is why that console has its own hostname rather than a path rule on
the same one. `algo_centrum_2` owns no apex, so its callbacks sit on the console hostname
and the exception is a second Cloudflare Access application scoped to `/dhan` with a
Bypass policy. Without it Dhan's postbacks to that host are refused; see
`Caddyfile.centrum2`.

The engine also records a bounded ring of discrete events — phase changes, token fetches,
disconnects, postbacks — on the snapshot. Coalescing skips intermediate states rather than
queueing them, which is fine for a number whose latest value is all that matters and wrong
for an event, where the fact that it happened *is* the information. The ring is what lets
the console show what occurred while nobody was watching.

## Building and developing the console

```sh
cd ui
npm ci
npm run build      # writes ui/dist, which the engine then serves
npm test           # vitest
npm run typecheck
npm run dev        # port 5179, proxying /api, /health and /ready to the engine
```

The end-to-end check boots the real debug binary in a temporary `BLACKBOX_HOME` on a
random port, with no credentials, and drives the console in Chromium:

```sh
cargo build && (cd ui && npm run build && npm run e2e)
```

It must never be pointed at a real `data/`. Playwright is a local install that is not
declared in `package.json`, so `npm ci` removes it; reinstall it when it goes missing. Its
headless shell must match the linked package's revision: Playwright 1.63.0 needs
`~/.cache/ms-playwright/chromium_headless_shell-1243`, and a missing one fails the launch with
"Executable doesn't exist". `ui/node_modules/.bin` has no `playwright` link, so install it with the
package's own CLI, without `--with-deps` or sudo:

```sh
(cd ui && node node_modules/playwright/cli.js --version)
(cd ui && PLAYWRIGHT_SKIP_BROWSER_GC=1 node node_modules/playwright/cli.js install --no-remove chromium-headless-shell)
```

A failed run still stops every engine it booted and removes its temporary home.

The top bar chooses the page without a router: Engine Master Control, then one tab per algorithm
that is on, built from the snapshot's `algorithms` (ALG-4, 2026-10-22). An algorithm's tab opens its
Trade Controls, and its Trade Telemetry sits beside it while the tab is open; box arbitrage's are the
live engine flowchart's page and the telemetry page. The header names the algorithm, the page and
the algorithm's effective mode (`paper`, `armed`, `live`). A frame with no `algorithms`, from an
older engine, keeps the three pages under a box arbitrage tab. The **Algorithms** panel on Master
Control, beside Latency, holds a card per algorithm: its on switch, its paper | live pair, its
state word, what it holds and its P&L per mode, and the engine's reason when a switch cannot move.

The engine serves `ui/dist` when it exists and says it is serving the API only when it
does not, so the console is optional to the process rather than a startup dependency.

`npm run dev` reads `BLACKBOX_HTTP_ADDR` from the repository `.env`, expanding
`${BLACKBOX_HTTP_PORT}` the way Compose does, so the port comes from the same file as
everything else. A wildcard bind is rewritten to `127.0.0.1` for the proxy target,
because nothing can dial `0.0.0.0`. Without a usable address the dev server still starts
and reports that it is not proxying. Since dev proxies the same relative paths the engine
serves in production, application code never contains an absolute URL.
