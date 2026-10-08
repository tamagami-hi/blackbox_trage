# Running and configuring the engine

How to start the engine and its diagnostics, the toolchain, `.env`, and the instrument master. Moved from `README.md` on 2026-09-28; kept current with the code.

## Running

```sh
cargo run                  # normal startup
cargo run -- --catalog     # build and write the subscription list, no login
cargo run -- --dhan-login  # force a fresh login
cargo run -- --totp        # print the current 2FA code and its remaining validity
cargo run -- --box-math    # print the charge card and the box arithmetic, no login
cargo run --release -- --box-scan  # benchmark a full band scan; target 5 ms on two cores
cargo run --release -- --telemetry-bench [master.csv]  # feed loop, watcher, stream, 0-2 tabs
cargo run -- --paper-box   # walk one paper box through the execution journal, no login
cargo run -- --order-reads # read today's order and trade books, needs a cached session
cargo run -- --order-stream # open the order-update socket for 15 s, needs a cached session
cargo run -- --depth-probe 51382  # Dhan's websocket budget, live, with the engine stopped
```

`--box-scan` only means something in a release build; a debug build's timings say
nothing about the deployed binary.

**`--telemetry-bench [master.csv]` measures what the console costs the trading path,** credential-free
and in-process (step 4a, CON-8). It drives the real feed loop with Full packets, four a frame, one
frame a millisecond, under the real watcher, selector and stream, on the engine's two runtimes, and
prints, for 0, 1 and 2 stream subscribers: the feed loop's time per frame, the watcher's publish
per pass, its scan, and tick to signal (p50, p99, p99.9, max).
- **With no argument** the universe is synthetic: 218 chains of 21 strikes, 4,796 legs at ATM ±5.
- **Given a day's instrument master** (a `data/instruments/<day>.csv`, or a copy of the server's),
  it is built from that master with the engine's own loader, catalog and band: the day's real
  chains, security ids, lot sizes, strike steps and nearest expiries, each chain centred on its
  ladder's middle strike, since the master carries no spot. Prices are synthetic and fair, with one
  chain in 50 mispriced so the watcher signals. The master of 2026-09-30 gives 218 chains and 4,796
  legs, NIFTY on its weekly expiry of 2026-10-06 and the rest on 2026-10-27.

It reads no credential and connects to nothing; run it with `BLACKBOX_HOME` pointing at an empty
temporary directory so the operator's settings play no part. A release build only, like
`--box-scan`.

**`--depth-probe <security_id>` is the operator's websocket diagnostic.** Its first line says to stop
the engine first: its sockets count against the same Dhan account, and a sixth drops the first,
which would be a running engine's main feed. It prints only and writes nothing.

**The security id must be a live contract in the day's instrument master.** Every socket
subscribes it and carries it through the holds, so an expired id leaves each socket carrying
nothing, which is exactly the reading the probe must not confuse with the budget. The example
used to be 43492, MAXHEALTH 29 SEP 500 PUT, which expired on 2026-09-29 and is not in the master
of 2026-09-30. 51382 is NIFTY 27 OCT 23750 CALL in that master, live until 2026-10-27; a contract
near the money gives the first-book reading a busy book, so check the day's master and pick one
there.

- It opens the main feed, the order-update socket and two 20-level depth sockets and holds a minute;
  then a third and holds again; then one more. **The main feed and every depth socket subscribe the
  security id as they open and carry it through these holds,** so a socket Dhan closes for carrying
  nothing cannot be read as the budget; the order-update socket has nothing to subscribe.
- **Every drop is classified by what ended it:** Dhan's disconnect code, a websocket close frame
  (its code labelled as the close frame's, never as Dhan's), or the stream ending. Only an 805, or a
  drop of the first socket, is the budget; any other drop stops the probe and says it was not.
- An 805 at six means Dhan counts the order-update socket among its five (plan row 58). It names the
  socket Dhan dropped and **stops there**: Dhan's annexure warns that further requests may block the
  account, so the probe causes at most one 805, and row 66 is then left for another way.
- **Six held has two readings,** which one probe cannot tell apart: Dhan does not count the
  order-update socket, or its depth sockets do not share the main feed's five. The probe prints
  both, and that the engine's budget of five is safe either way; relaxing it is the operator's call.
- It then holds one depth socket empty for five minutes, a stage of its own, by unsubscribing it
  (row 66). A close of that socket answers row 66; it is not the budget.
- Every socket's connect time is printed, and each depth socket's first bid and first ask after its
  own subscribe. The last lines are the answers to paste to the planning agent.
- It takes about eight minutes: three 60 s holds and the 300 s empty hold.

**The websocket budget it measures.** Dhan allows five. Fixed are the main feed, two warm base depth
sockets and, while live trading is on, the order-update socket. The depth pool grows into whatever
is free — three depth sockets in live, four in paper — opening the next one box short of what the
open ones carry, at 96 contracts wanted with two open and 146 with three, and closing a dynamic
socket once it has emptied. Any 805 gives one up for the session. When the main feed or the
order-update socket must reconnect and the five are in use, a depth socket gives way first, dynamic
before base; a close that does not confirm in two seconds counts as held and the next one gives way;
only when nothing is left does the feed wait out a 40 s window, measured on the monotonic clock so a
step of the system clock cannot shorten it. The engine never opens a sixth.

**Spots by REST, and the day's band** (FEED-16, FEED-17). The main feed carries option legs and
the contracts of boxes still held, never a spot: 218 chains at ATM ±5 are 4,796 instruments, 204
under the 5,000 one connection holds.
- **The morning poll** prices every spot once, by REST (`/marketfeed/ltp`), at the feed phase, and
  the band is centred on it. A poll that fails is tried again on the engine's next cycle, with its
  backoff, without downloading the master again; each failure is a Telegram problem.
- **After that, the spots ride the quote calls:** once `selector.refresh_ms` has passed since they
  last arrived, they go into the pre-trade stage's next `/marketfeed/quote` call as their own
  segments, beside the boxes' contracts. The stage keeps room for them (195 boxes and 218 spots make
  998 of Dhan's 1,000), and they ride at most once an interval because every instrument in that
  call comes back with full depth, which the confirmation then parses.
- **When no quote call carried them in an interval,** the selector sends its own `/marketfeed/ltp`
  call for all of them, at the pacer's lowest priority, so an order confirmation waiting for the
  Quote bucket always goes first.
- **If Dhan refuses a quote carrying the spots,** they stop riding for the rest of the day, with
  one event and one Telegram problem, and the selector's own call carries them. The day's reset,
  or a restart, lets them ride again. A 429, a timeout or a dropped connection does not stop the
  riding; a refusal does: any other error status, 5xx included, or an answer that does not decode.
- **The capacity guard:** if a day's universe does not fit one connection at ±5, the engine builds
  it at ±4 for that day, says so in a Telegram problem and an event, and labels the console's band
  "ATM ±4". If ±4 does not fit either, nothing is subscribed that day, one alert says why, and the
  band is not tried again until the day's reset, the kill switch or a login from the console. The
  day's list in `data/subscriptions/` is rewritten at ±4 on a narrowed day.

**Two runtimes, and one line at startup.** The engine runs no single shared runtime. `main` builds
two multi-thread tokio runtimes of two workers each and drives itself with the background one:

| runtime | threads | priority | runs |
| --- | --- | --- | --- |
| `trading` | `trading-0`, `trading-1` | the nice the process started at | the main feed and the 20-level depth pool, the market state and snapshots, the watcher, the pre-trade stage, the executioner, the order stream, the Dhan pacer's scheduler |
| `background` | `background-0`, `background-1` | 10 nicer | HTTP and the console stream, the day schedule, the collector, Telegram, Margin Sense's rotation, the fund read, and the ledger's blocking file read |

Neither is pinned to a core, deliberately: on a virtual host pinning fences the engine's own
threads in without keeping anything else out, and it wastes idle cores in a burst. Priority does
the same job without either cost. Only the background threads are changed, and only downward,
which needs no capability; nothing is raised and there is no real-time scheduling. The threads are
named, so `top -H -p $(pgrep -x blackbox_trage)` shows which is which, and
`/proc/<pid>/task/*/stat` field 19 is each one's nice value.

The first line of a normal start names the layout, with both nice values **read back from the
threads** rather than assumed:

```
Two runtimes of 2 workers on 4 cores, unpinned: trading at nice 0, background at nice 10
```

A value that did not take is named instead of hidden — "background at nice 0, not the 10 asked
for" — and the engine keeps running either way. The gap is what matters, not the absolute numbers:
start the process niced and both move together, keeping the same ratio. How the CPU is shared
between **containers** is their weights, not this, and that is the operator's deploy setting.

`--catalog` needs no credentials and no browser. The instrument master is a public
download, so the subscription set can be inspected before anything connects.

`--box-math` needs nothing at all. It prints the versioned charge card head by head, the
entry and exit fixtures with their verdicts, and one depth-walked box priced both long and
short, checking the fast five-level walk against a deliberately slow unit-by-unit oracle
before it prints. The charge rates are the published statutory rates, held in the profile
and **not** confirmed against a Dhan contract note, which is why the card prints that
warning under its version and why nothing may be priced from them yet. The version is a
fingerprint of the values, so two cards with the same version carry the same rates.

`--paper-box` needs nothing either. It drives one paper box from durable intent through
dispatch, paper fills, establishment, a converged exit and settlement, then a second box
that only half fills, aborts with residual exposure, and is unwound flat at a recorded loss. Every record is fsynced before the
leg it authorises, and the run finishes by replaying the file it just wrote and checking
the reconstruction against the state built as the records landed. It writes to a scratch
file, never to `data/execution/`. The fill model consumes resting depth at arrival with no
latency and no haircut, so it is optimistic and uncalibrated; every record it writes is
stamped `paper` so a simulated fill can never read as broker-confirmed.

`--order-wire` was removed on 2026-09-25. It printed the four `POST /orders` bodies to be
diffed against one hand-placed one-lot order, and the operator ruled that out: the strategy
scans 215 chains and exits within seconds, so no hand order resembles its trades. The first
live session is the capture instead.

`--order-reads` needs a session already on disk and places nothing. Static IP whitelisting
covers order placement only — fetching order or trade details needs none — so these reads
work on a live account before any order exists. It prints what `GET /orders`, `GET /trades`
and the per-order lookups actually returned, and measures the one thing that blocks fill
accounting: whether `exchangeTradeId` can deduplicate a fill. The vendor's own sample gives
it the same value as `exchangeOrderId`, so on that evidence it cannot.

## Toolchain and verification

The engine builds with **Rust 1.98** (edition 2024), the same toolchain the image's
`rust:1.98-slim-bookworm` stage uses; the console builds with Node 24. Use the same
version locally: an older clippy fires lints this code does not trip on 1.98, and
`-D warnings` turns them into failures. `.cargo/config.toml` compiles for
`x86-64-v3`, so the binary needs a host with AVX2.

Run the whole sweep at every boundary:

```sh
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
node --test tests/sidecar/*.test.mjs
cd ui && npm run typecheck && npm test && npm run build
```

## Configuration

Configuration lives in `.env`. Paths resolve at runtime against `BLACKBOX_HOME`, which
defaults to the current working directory — so `cargo run` from the repository root finds
`.env`, `data/` and `ui/dist` as expected, and a container sets `BLACKBOX_HOME=/app`. A
missing `.env` is not an error: environment variables injected directly take precedence
anyway, which is how the container is configured.

`.env.example` lists every variable the engine reads, with the reasoning for each. Beyond
the Dhan credentials in [authentication.md](../dhan/authentication.md):

| variable | purpose |
| --- | --- |
| `BLACKBOX_HTTP_PORT`, `BLACKBOX_HTTP_ADDR` | the one listener; keep the port line above the address line, because the dotenv reader expands `${…}` only from what it has already read |
| `BLACKBOX_PUBLISH_INTERVAL_MS` | the stream's publish cap, default 250 |
| `DATABASE_URL` | PostgreSQL for the Collector and the end-of-day drain; empty runs file-only and reports storage as degraded |
| `POSTGRES_DB`, `POSTGRES_USER`, `POSTGRES_PASSWORD` | the deployed stack's database container |
| `TELEGRAM_BOT_TOKEN`, `TELEGRAM_CHAT_ID` | outbound notices; both empty disables them |

With no profile applied the engine connects, subscribes and captures, but evaluates
nothing: every threshold is an operator decision and none has a default. Save one with
`POST /api/profiles/{name}`, then activate it with `POST /api/profiles/{name}/apply`
carrying `expected_active_revision`.

## Non-trading days

**A non-trading day runs nothing but the login** (CLK-10). Saturday and Sunday are non-trading
unless a special trading day is set for that date on Master Control; a special holiday set there
(or in `holidays.txt`) makes a weekday the same. On such a day the engine logs both accounts in
inside the 08:00-08:30 window and then parks: **no instrument download, no spot poll, no feed, no
websocket subscription, no Margin Sense, no evaluation.** The pipeline shows the reason ("today is
not a trading day (closed, weekend) ... the next session is ...") and a change to the calendar
wakes it at once, so a special trading day added that morning starts the engine without a restart.
A login window that passes with no login is reported as a problem only on a trading day; on any
other day the engine waits quietly for the next window. Weekend tasks are a future plan; until they
exist nothing else runs.

## Instrument master

The instrument master is saved per date as `data/instruments/<YYYY-MM-DD>.csv`, using
the IST trading day. If today's file is already there it is reused and no download
happens, so repeated restarts cost nothing. The same date drives the option-chain expiry
filter, so the file and the chains can never disagree about which day it is.

A daily sweep, once a day from 15:45 IST and never in market hours, keeps seven days of
instrument masters, subscription lists, activity logs, postbacks, raw order-update socket
messages and charge checks (REC-8). The execution journals (`data/execution/execution-<day>.jsonl`)
are never swept: a journal can still hold a box that carries into the next day.

With `DATABASE_URL` set, the collector (background runtime) also copies those files into
PostgreSQL every 30 s: `broker_message`, `charge_check` and `box_figures` (each box's stage times,
slippage against its quoted walk, the sources it was priced on and Margin Sense's estimate) are kept
forever and have no delete path; `activity_record`, `pipeline_run` and `limit_usage` lose rows older
than seven days in the same after-hours sweep.
