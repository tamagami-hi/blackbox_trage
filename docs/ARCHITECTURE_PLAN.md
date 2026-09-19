# Architecture plan — what is still to be built

Revised 2026-09-20. Everything that already works moved to `ARCHITECTURE_BUILT.md`; this
file carries only forward work and the decisions behind it.

Reading order for a new session: `README.md` for the rules, `ARCHITECTURE_BUILT.md` for the
machine as it is, this file for what is being added, `PROGRESS.md` for how far along,
`SESSION_HANDOFF.md` for environment and corrections, then `git log origin/main..HEAD`.

Order of work: **backend first, then the console against real fields.** Nothing renders a
number the engine did not produce.

---

## 1. The contract that governs everything here

> No placeholders. No dead static values.

Taken literally, because the console is being built before most of what it displays. Every
field on the wire is `value | null` **plus an explicit capability**, and the UI renders three
states that a naive implementation would collapse into one `0`:

| wire | capability | renders as |
|---|---|---|
| `null` | `built` | **waiting** — no data yet this session |
| `null` | `not_built` | **NOT BUILT** — dimmed, non-alarming |
| `0` | `built` | genuinely zero, and therefore meaningful |

On a trading dashboard, confusing "the feed is dead" with "we never wrote that code" is how
money is lost. So the **backend declares capability per metric** rather than the frontend
guessing. A panel never invents a number, and a stub is visibly a stub.

This is what makes it safe to build the whole page now and wire the trade half later.

---

## 2. Console: the Engine Master Control Page

The first of three pages. A navigation bar carries the page name so siblings can be added
without restructuring. Top right holds a **Spectator / Master** indicator: Spectator changes
nothing, Master has full control, and the mode is settable **only by Telegram command from
the configured group**. That needs inbound Telegram, which does not exist, so it is a future
target and the page always opens in Master.

The blueprint in `Raw/Untitled-2026-09-19-1102.excalidraw` is the information architecture.
Its prose annotations are instructions, **not UI copy** — they become `?` tooltips and switch
descriptions, never rendered labels.

### 2.1 Panels

Eight panels in two rows. Only the first is interactive; every other panel is a readout.

| panel | contents |
|---|---|
| **Control switches** | five toggles, the only place a click has consequences |
| **Limits** | the four Dhan rate classes with **consumption**, not static numbers |
| **Engine telemetry** | phase, detail, uptime, trading day, next trading day, time to next session, market state |
| **Feed telemetry** | login status, attempts/failures, feed state, staleness + stale-for, disconnects, frames, bytes/sec, postbacks, WS connections |
| **Subscription telemetry** | universe loaded FULL/PARTIAL/FAILED, expected vs subscribed for spots and options, securities updating per second, index and stock next expiry |
| **Activity log** | collapsible day groups opening into Time / Type / Context |
| **Latency universe** | six measurements, last / p50 / p99 |
| **Live flowchart** | the morning's actual sequence, animated, terminating in the trading engine |

Layout: a 12-column grid, panels weighted rather than equal — `engine telemetry` and `feed
telemetry` carry the longest strings and get more width; `control switches` and `limits` get
less. Collapses 5 → 3 → 2 → 1 across breakpoints. Full viewport width; whitespace goes
*inside* panels, not around them, because density is the point.

`Control switches` gets a visibly different treatment from the read-only panels. It is the
only region where a click does something.

### 2.2 The pipeline stage machine

The engine exposes a single scalar `Phase` today. The flowchart needs a vector, so the
snapshot gains a `pipeline` array:

```
id, label, status, started_at_ms, finished_at_ms, duration_ms, attempts, detail, capability
status: idle | running | done | failed | blocked | reset
```

Stages, matching the blueprint and the real sequence:

| # | stage | notes |
|---|---|---|
| 1 | `auto_login` | sidecar drives account id → TOTP → PIN |
| 2 | `authenticate` | Dhan consent exchange; 5 auto retries inside the window |
| 3 | `token_cache` | session file written |
| 4 | `instrument_download` | master CSV fetched |
| 5 | `instrument_parse` | CSV parsed to spot and option rows |
| 6 | `spot_master_list` | Eq/Spot security master list built |
| 7 | `spot_subscribe` | **215 spots, Ticker, 3 messages** — first tick captured |
| 8 | `atm_band` | ATM per chain, ±5 flat band, final F&O master list |
| 9 | `option_subscribe` | **4,730 options, Full, 48 messages** |
| 10 | `trading_engine` | gated: inert unless 1–9 are all `done` |

**One WebSocket connection, two subscription phases.** This corrects the blueprint, which
drew a "second WS conn." Stages 7 and 9 subscribe on the *same* socket — 3 messages then 48,
**51 total**, which is the number already recorded for the open. That is also what makes the
4,945-of-5,000 cap and its 55 spare meaningful; two sockets would put each comfortably under
the cap and make the spare irrelevant.

Stages 7–9 depend on the subscribe layer, which is **reserved to the operator**. They report
`blocked` with a reason. They are not faked green.

### 2.3 Animation semantics

Driven entirely by stage status, so the animation is a function of state rather than a
timeline to keep in sync.

| status | treatment |
|---|---|
| `running` | travelling sheen, pulsing status dot |
| `done` | settles to low-saturation green, prints its `duration_ms` |
| `failed` | red, prints `attempts` |
| `blocked` | flat grey, no motion |
| `reset` | dimmed outline with the reset timestamp |

Arrows animate **only on the active edge** — source `done` and target `running` — with a
`stroke-dashoffset` flow. Travelled edges go solid; untravelled stay faint.

The **trading engine box is gated**: inert unless every upstream stage is `done`, then it
becomes the densest live region on the page, streaming trade events and updating metrics as
the engine works.

**End-of-day reset at 15:45 IST** is a real event, not a UI convention. The engine drops the
feed, clears per-session counters, frees the catalog, marks every stage `reset`, and emits a
durable activity record. The page then reads as deliberately idle — resources freed — rather
than as dead.

### 2.4 Visual system

Near-black ground, chosen over the apex `#16171b` because this is a cockpit stared at for
hours while the apex is a public page. The two share a type system and diverge on ground.

```
page      #0a0b0d       panel   #12141a      nested  #171a20      header  #1d2028
text      #e8eaed       dim     #888f99      faint   #2f343c      rule    #22262d
running   #58a6ff       done    #3fb950      failed  #f85149      warn    #d29922
blocked   #6e7681       reset   #a371f7      live    #ff7b72      stale   #d29922
```

Mono with tabular numerals for all data, so live values never reflow. Inter for panel titles
and prose only. One green and one blue, used for state and never decoration.

Nine decisions that keep it dense without keeping it plain:

1. **Hairline geometry** — 1 px rules with a single-pixel top highlight at 4% white. Machined
   panels, not boxes.
2. **A faint graph-paper ground** behind panels only, 32 px dots at ~3%. Echoes the blueprint
   and costs one CSS gradient.
3. **Left-aligned panel titles**, uppercase 11 px, 0.14em tracking, with a rule running to the
   panel edge. Centred titles look drawn; left-aligned ones scan.
4. **Status as pills** — 10% tinted fill, 1 px ring at 35%, uppercase 10 px — not coloured
   words. `FULL`, `CONNECTED`, `STALE`, `LIVE` read as instrument readouts.
5. **Log rows keyed by a 2 px left border** in the severity colour, with the type token also
   coloured.
6. **Staleness as decay.** A value older than its expected interval fades toward `--dim` and
   its pill flips to `stale`. Colour doing real work.
7. **Restrained motion**, and nothing loops forever once the morning sequence is done.
8. **`prefers-reduced-motion` honoured** throughout.
9. **Numbers right-aligned in fixed-width columns** so a changing digit does not shift a row.

### 2.5 Performance rules

The requirement is a polished page that renders fast, not a heavy one.

- **No new runtime dependencies.** No chart library, no animation library.
- Flowchart is hand-authored SVG; all motion is CSS `@keyframes` and `stroke-dashoffset`, so
  animation costs **zero re-renders and no JS frame loop**.
- Sparklines, where wanted, are a 40-point inline `<polyline>`.
- Every panel is memoised and subscribes to a **narrow store slice**, so a feed counter
  ticking does not re-render the switch panel.
- **Cadence stays server-driven** from `BLACKBOX_PUBLISH_INTERVAL_MS`. No client polling, no
  per-tick rendering, no immediate updates. The UI is a function of the last frame received;
  CSS animation makes it look live at any cadence.
- The log table renders collapsed day groups by default, so the DOM stays small without
  virtualisation.

---

## 3. Session and market calendar

A new module generalising the existing login-window arithmetic.

| boundary | value |
|---|---|
| login window | 08:00–08:30 IST |
| market session | 09:15–15:30 IST |
| end-of-day reset | 15:45 IST |

Exposed as a `market_state` the console can render directly:

```
closed_weekend | closed_holiday | pre_open | open | post_close | reset
```

**Holidays: weekday logic now.** Saturday and Sunday are closed; a `market_holiday` table
exists and is read, and a later page will let the operator add dates. Until it is populated
the engine will treat a holiday as a trading day, which is exactly why the next item exists.

**Empirical guard.** Calendar as data, feed as verification: if the calendar says open and no
frame has arrived within a few minutes of 09:15, raise a discrepancy alert over Telegram and
mark the state uncertain on the console. That catches a stale calendar — unscheduled closures
happen — without trusting a scrape.

**There is no Dhan market-status or holiday endpoint.** Checked the v2 docs and searched;
Dhan publishes a holiday list as a marketing page, not an API. Scraping it to decide whether
to trade is not acceptable. NSE's published annual list is the seed for the table.

`Next trading day` and `time until next session` come from the same module, so they cannot
disagree with the state.

---

## 4. Latency universe

Six measurements, every one in milliseconds, each carrying **last / p50 / p99** over a
fixed-size ring — no allocation, no dependency. A last value alone is close to useless when
the question is whether the engine is fast enough.

| # | metric | source | capability now |
|---|---|---|---|
| 1 | tick arrival interval | gap between feed frames | needs the feed |
| 2 | universe scan | evaluation sweep across 215 chains | `not_built` |
| 3 | order placement | submit → broker ack | `not_built` |
| 4 | frontend update | client receive − `published_at_ms` | **available now** |
| 5 | backend | 1 + 2 + 3 | `null` until all three exist |
| 6 | overall | 1 + 2 + 3 + 4 | `null` until all four exist |

Metric 4 needs no backend work — the SSE envelope already carries `published_at_ms`, so the
client computes and displays it. Metrics 5 and 6 are computed, never guessed: if an input is
`null`, the sum is `null`.

---

## 5. Rate limits and polling metrics

The blueprint listed one REST limit. Dhan documents **four classes**, and conflating them
would misreport headroom:

| class | per second | per day |
|---|---|---|
| Order APIs | 10 | 7,000 |
| Data APIs | 5 | 100,000 |
| Quote APIs | 1 | unlimited |
| Non-trading APIs | 20 | unlimited |

Order modifications are separately capped at 25 per order. The **25/day consent cap is not in
these docs** — it is known only from `CONSENT_LIMIT_EXCEED` and stays an empirically-derived
constant.

**Market data is not polled.** The WebSocket carries it. Polling exists for orders, account
status and margin. Two metrics, as specified:

- **`order_poll`** — order-API calls, against 10/sec and 7,000/day.
- **`total_poll`** — the collective rate across every REST class the backend issues, so one
  number answers "are we near any ceiling".

Both are shown as consumption against the cap, not as a bare constant. A cap with no
consumption reading is what let the 25/day consent limit be walked into blind.

---

## 6. Control switches

Five switches. Each reports four fields so the UI can be honest about what it can offer:

```
value, available, locked, reason
```

| switch | now |
|---|---|
| Broker automated login | wirable — gates the sidecar call |
| Telegram control (inbound) | `not_built` — the notifier is outbound only |
| Telegram message updates | wirable — gates `notify()` |
| Live trading | **inert and unswitchable** until an execution path exists |
| Kill switch | pauses the engine and drops the feed; position exit unwired |

Live trading also carries `locked` during a session, per the blueprint: it cannot be switched
off mid-session. A toggle that looks armed and does nothing is worse than an absent one, so
until execution exists it renders as unavailable rather than as off.

**Persistence.** Switch state survives restart. The kill switch in particular comes back in
the state it was left — fail-safe. Postgres holds the durable record; a local cache file is
written on every change so the engine can boot its own settings without a database.

`POST /api/control/<switch>` mutates, gated only by Cloudflare Access at the edge, the same
trust model as the existing `POST /api/dhan/login`.

---

## 7. Data layer

Three tiers, each chosen for a different constraint. **Live state is none of them** — it lives
in memory and streams over SSE, because writing 250 ms telemetry to a datastore would add I/O
to the one thing that must feel instant. The snapshot is never assembled from a query.

### 7.1 Hot path: binary append log

During market hours the trading path writes **fixed-stride little-endian records** to
`data/hot/<trading-day>.bin`, append-only under `O_APPEND`. No JSON encoding, no allocation,
no database round trip in the path that places orders.

- 1-byte type tag, `u64` microsecond timestamp, fixed payload per type.
- Buffered, with **`fsync` only on order-lifecycle records** — a few hundred a day. Everything
  else (latency samples, evaluation records) is flushed on a cadence. Paying an fsync per
  record would defeat the entire purpose; losing the last few milliseconds of *telemetry* on a
  hard kill is acceptable, losing an order record is not.
- Fixed stride means the end-of-day reader can stream it without a parser.

### 7.2 End of day: drain to Postgres

At 15:45, alongside the reset, the day's `.bin` is decoded into rows, inserted in one
transaction, and the day marked ingested. Only then is the buffer freed.

If Postgres is unreachable the `.bin` **stays on disk** and the drain retries on the next
cycle. Delayed, never lost.

### 7.3 Activity log: JSON, seven days

`data/activity/<trading-day>.jsonl` — one file per day, which is exactly the shape the
console's collapsible day groups need. Events carry a **severity** (`INFO / WARN / ERROR /
SUCCESS / MESSAGE`) alongside the existing domain kind, because the blueprint's Type column is
severity while today's `EventKind` is domain. Both are useful: one colours, one filters.

**Retention seven days, then deleted.** This is operational noise, not analytics material, and
it does not go to Postgres. The in-memory 200-entry ring stays as the live tail; the files are
what let a day group open after a restart.

### 7.4 What Postgres holds

Only records that genuinely warrant tracking — **complete orders and their telemetry, from
open to close, plus realised profit and loss.** Kept indefinitely, because tuning the engine's
configuration from history is the entire reason to store it.

```
setting          key, value jsonb, updated_at            switches, kill switch
pipeline_run     trading_day, stage, status, started_at, finished_at, attempts
latency_minute   trading_day, minute, metric, p50, p99, count      rolled up, never raw
limit_usage      trading_day, limit_key, used             consents, orders, polls
market_holiday   day, description                         operator-editable
```
Trade side — tables and types now, rows when execution exists:
```
box_candidate    trading_day, at, underlying, k1, k2, width, debit, edge, verdict
box_order        box_id, leg, side, security_id, qty, submitted_at, acked_at, status
box_fill         order_id, price, qty, at
pnl_day          trading_day, gross, net, margin_peak, boxes_attempted, boxes_closed
```

**Ticks are never stored.** 4,945 securities at one snapshot per second over 6h15m is roughly
**111 million rows a day** — it does not fit a 23 GiB volume, let alone indefinitely. If tick
history is wanted for tuning, the useful version is per-second data **only for securities
involved in an evaluated or attempted box**, which is a tiny fraction and the only rows worth
querying. Full-universe capture is a separate architecture: partitioned tables with rollups,
or Parquet in object storage.

### 7.5 Degraded operation

**Postgres being unreachable must not stop the engine.** It runs, serves the console from
memory, keeps writing `.bin` and activity files, and reports storage as degraded on the
console. A trading engine taken down by its logging store is a worse failure than losing logs.

The same applies at boot: settings load from Postgres if it answers and from the local cache
file if it does not.

### 7.6 Why not Redis

**Postgres alone.** Redis stays in the devcontainer for local parity and does not ship.

- **There is exactly one writer** — the engine. The "simultaneous access" concern is
  concurrency *inside* one process, which a connection pool handles.
- **Live telemetry does not go through a datastore at all**, so there is no cache to warm and
  no read pressure to relieve.
- Redis solves cross-process shared state, cache pressure and pub/sub fan-out. The sidecar is
  stateless request/response; one operator watching one dashboard is not cache pressure.
- **Memory is the binding constraint.** 908 MiB total, ~400 MiB available, Chromium already
  peaking at 167 MiB. Postgres tuned down wants 120–200 MiB. Redis with AOF on top is what
  turns tight into swap thrashing.

Redis earns its place when a separate analytics or backtest worker appears, when more than one
engine runs, or when aggregate queries grow worth caching.

**Honest cost: adding Postgres is what finally forces the resize deferred in
`ARCHITECTURE_BUILT.md` §8.** Either accept the squeeze with swap as the buffer, move Postgres
off-box, or take `t3a.large` at about $3/month over `t3.medium`.

---

## 8. Postgres deployment

A compose service on the VPS, following the pattern already proven on the sibling `boe_app`
stack:

- `postgres:17-alpine`, matching the devcontainer, pinned — never `:latest`, because a
  rollback must name a precise image.
- **No `ports:`.** Reachable only as `postgres:5432` on an `internal: true` network, so the
  database has no route off-host. The engine joins both networks.
- `no-new-privileges:true`, `init: true`, bounded json-file logging.
- Named volume for `/var/lib/postgresql/data`. Not `read_only` — Postgres needs writable
  storage.
- Healthcheck `pg_isready -U $POSTGRES_USER -d $POSTGRES_DB`.
- A **one-shot `migrate` service** gated on `postgres: service_healthy`, so a single
  `compose up -d` always runs migrations before the engine serves.
- Tuned small for the box: modest `shared_buffers`, low `max_connections`.

Two build consequences worth stating before they bite:

- `sqlx` with compile-time-checked queries needs its **offline query cache committed**, or the
  Docker build cannot compile without a live database.
- **Migrations become part of the deploy contract** — `export.sh` must stage them and the
  deploy must gate on them, the same way it now gates on the sidecar scripts and the
  playwright pin.

---

## 9. Subscription universe — Phase 1c

**Decided, not built.** The engine currently subscribes 3,171 instruments, NSE index-only,
with no OPTSTK. The subscribe layer and packet decoding remain **reserved to the operator**.

### 9.1 The set

| pool | mode | count | detail |
|---|---|---|---|
| spots | Ticker | **215** | 5 index + 210 NSE F&O stocks |
| option legs | Full | **4,730** | 215 chains × 11 strikes × CE+PE, front expiry |
| **total** | | **4,945** | 51 messages, **1 connection**, 55 spare |

Options are **flat ±5 per side** — 5 below ATM, ATM, 5 above. Counting per side is why
oddness and centring fall out by construction rather than needing a check.

### 9.2 Strike eligibility: paired and on-scheme

A strike enters only if it satisfies **both**. Verified against the 2026-09-17 master; neither
rule costs a slot, because all 215 chains still have at least 11 eligible strikes.

**Paired** — must carry both CE and PE. 30 strikes across 6 chains are unpaired and they are
*interior*, not at the ladder edge, so a window over listed strikes would silently subscribe
dead legs.

**On-scheme** — must belong to the chain's own ladder. Six chains carry a parallel ladder left
by a corporate action. Three independent proofs it is not a data fault:

- Off-scheme strikes exist **only in the front expiry** — `ULTRACEMCO` has 23 on 2026-09-29
  and zero later, because an adjustment touches contracts that existed at the time.
- Within a chain every off-scheme strike shares **one constant remainder**:

  | chain | modal step | remainder | count |
  |---|---|---|---|
  | ULTRACEMCO | 100 | 60 | 16 |
  | INDUSTOWER | 5 | 1 | 22 |
  | KALYANKJIL | 10 | 5 | 18 |
  | HINDPETRO | 10 | **0.75** | 12 |

- `HINDPETRO`'s remainder is **0.75**. No exchange lists 75-paisa increments; only a ratio
  adjustment reaches that value.

Pairing alone is insufficient: of 72 off-scheme strikes only 29 are unpaired, so 43 would pass
a pairing filter. They are excluded anyway because adjusted contracts accrue no new open
interest and would fail the depth gate after spending a slot, and because interleaving two
ladders corrupts any step calculation — `ULTRACEMCO`'s raw gap histogram reads 100×77, 200×18,
60×7, 40×7, the two ladders crossing.

Implementation: group eligible strikes by `strike % modal_gap` and keep the **largest**
remainder class. That survives adjusted strikes outnumbering clean ones, which
`strike % step == 0` would not. Lot size is identical on both ladders, so a mixed box carries
no quantity mismatch.

### 9.3 Why Full mode, and why ±5

Bid, ask and their quantities exist only in the Full packet's depth array. Ticker is LTP and
timestamp; Quote carries volume and aggregate totals but no touch prices. Spots stay in Ticker
because ATM needs only a last price. 20-level depth caps at 50 instruments per connection, so
4,730 legs would need 95 connections against a ceiling of 5.

Complete front-expiry chains are impossible, not merely expensive: 29,986 contracts, over the
25,000 account ceiling, needing 7 connections against 5. A strike window is the only way this
universe exists.

| flat | options | +spots | conn | spare |
|---|---|---|---|---|
| ±4 | 3,870 | 4,085 | 1 | 915 |
| **±5** | **4,730** | **4,945** | **1** | **55** |
| ±6 | 5,590 | 5,805 | 2 | 4,195 |

±5 is the widest flat window fitting one connection. ±6 crosses 5,000, and that is a code cost
rather than a quota cost — a second socket means a connection pool, per-socket subscribe
sequences and independent backoff, with the failure mode that one socket dies and half the
universe goes stale while `/ready` still reports connected.

A per-underlying percentage band is genuinely more efficient — strike step ranges from 0.138%
of strike on NIFTYNXT50 to 6.667% on IDEA, a 48× spread — and was rejected for simplicity.
Revisit if index re-centring proves frequent.

### 9.4 Evaluation width is independent

The console configures how many strikes either side of ATM are *evaluated*: **±1 default**, ±2,
±3 available.

| eval | strikes | boxes/chain | across 215 | drift tolerance |
|---|---|---|---|---|
| ±1 | 3 | 3 | 645 | 4 strikes |
| ±2 | 5 | 10 | 2,150 | 3 strikes |
| ±3 | 7 | 21 | 4,515 | 2 strikes |

Separating the two numbers means retuning needs **no re-subscription**, and ordinary spot
drift needs none either.

### 9.5 The 55 spare slots

The count is deterministic — exactly 11 strikes per chain — so intraday strike additions do
not consume the margin. Two things do: a **growing F&O list** (each new underlying costs 22
contracts plus a spot, so 55 absorbs two names), and **re-centring transients**. Therefore
**unsubscribe before subscribe**, never the reverse.

### 9.6 Bootstrap

ATM needs a spot price and a spot price only arrives over the feed, so this is two-stage by
nature: subscribe 215 spots in Ticker (3 messages) → take the first print per underlying → ATM
is the **nearest listed strike** from that chain's actual ladder, not spot rounded to a step,
because real ladders have holes → subscribe ATM ±5 in Full (48 messages).

Before 09:15 the feed serves the previous close, so a pre-open universe can be several strikes
off after the opening gap. Four strikes of drift at eval ±1 absorbs an index gap; a results-day
gap on one stock is not, so re-centring applies to a small subset. Hysteresis stops
re-subscribe thrash when spot sits between two strikes.

---

## 10. Trade execution — pipeline only

Deliberately unbuilt, and deliberately shaped so wiring it later is an implementation behind
an existing interface rather than a redesign. Built now: the state shapes, the SSE fields, the
capability flags, the Postgres tables, and the console panels that read them — all reporting
`not_built`.

Left for the strategy work: box enumeration, the depth gate, margin, order construction,
placement, P&L, and the box-versus-broker delta.

**The depth gate**, specified but unbuilt: a long box at `K1 < K2` is buy `C(K1)`, sell
`C(K2)`, buy `P(K2)`, sell `P(K1)`. Buy legs need **ask** depth, sell legs need **bid** depth.
The gate is the minimum across those four of the correct-side quantity at the touch, at least
`lot_size × lots`. A box needs all four legs or none — a partial fill leaves naked directional
risk, the one outcome this strategy exists to avoid.

Most of the 210 stocks will probably fail it. IDEA at ₹15 with ₹1 strikes gives a box width of
₹1 against four bid-ask spreads. Measurable only live, so plan for a working set: subscribe
broad, record which names ever presented a fillable four-leg box, reallocate slots to the names
that trade.

**Two known flaws carried from the Kite implementation**, still unresolved: debit is compared
against undiscounted `W` rather than `PV(W)`, so part of the apparent edge over ~28 DTE is
ordinary financing carry; and margin is the real bottleneck, needing a margin cache, ranking on
`expected_net / margin`, and peak-concurrent-margin accounting.

---

## 11. Open questions

| question | why it matters | status |
|---|---|---|
| Does Dhan's login page tolerate an automated browser? | the sidecar rests on it; the fixture proves mechanics, not tolerance | **open, gates Phase 3** |
| Can Ticker and Full coexist on one connection? | the whole 4,945-on-one-socket plan | unverified |
| Is there a rate limit on subscribe *messages*? | 51 go out back to back at the open | unverified |
| Does 5,000 count instruments or subscriptions? | decides whether a mode change double-counts | unverified |
| Does Dhan sign order postbacks? | whether anything downstream may trust the body | unverified |
| Does `consentApp-login` round-trip a `state` parameter? | a nonce would beat exchange-then-validate | unverified |
| What causes the WebSocket resets? | the revoked-app theory died with the 401 | open again |

---

## 12. Deferred, with reasons

**Rayon over the option chains.** The flat ±5 window bounds enumeration hard: `C(11,2) = 55`
pairs per chain, 11,825 across 215 as a ceiling, 645 at ±1. Under a million operations per
250 ms cycle — microseconds. The frightening ~28,000 strike pairs for NIFTY belongs to
*complete* chains, designed out in §9.3. Rayon would add synchronisation for no gain.
Instrument the hot path first; the suspicion is that packet decode and allocation dominate,
which is throughput rather than parallelism.

**`cloudflared`** instead of security-group ranges — strictly better in principle, deferred.

**Instance resize** — deferred until Postgres or a measured login forces it; §8 of
`ARCHITECTURE_BUILT.md` carries the priced options and the Elastic IP prerequisite.

**Inbound Telegram** — needed for Spectator/Master and for command-driven control. Use
long-polling rather than a webhook so no route is exposed. Note that a command path can trigger
logins, and forced logins are uncapped, so it must gate on a numeric user id rather than chat
membership.

**`overflow-checks` in the release profile** — out of scope so far.

---

## 13. Module layout

Grouped by concern, one file per concern, shallowest path that still names it — README's rule.
Order of work is backend to exhaustion, then the console against real fields.

### 13.1 Backend — `src/`, Rust only

```
src/
  config.rs                 .env loading, BLACKBOX_HOME               exists
  market/
    mod.rs
    clock.rs                IST arithmetic, day numbers, ISO dates
    session.rs              login window, market session, 15:45 reset, market_state
    calendar.rs             weekend logic + market_holiday lookup
  pipeline.rs               the ten stages, status, timings, EOD reset
  metrics/
    mod.rs
    latency.rs              fixed-size ring, last/p50/p99
    limits.rs               consumption against the four Dhan classes + consents
  control.rs                five switches: value, available, locked, reason
  storage/
    mod.rs
    hot.rs                  binary append log, fsync policy
    activity.rs             day-wise JSONL, severity, 7-day retention
    drain.rs                15:45 .bin -> Postgres, retry when unreachable
    db.rs                   pool, migrations, degraded mode
    settings.rs             switch persistence, Postgres + local cache fallback
  dhan_api/                 unchanged except where noted                exists
    dhan_oauth/             window.rs folds into market/, leaving auth only
  execution/                postback journal today; order paths later    exists
  notify/                   telegram                                     exists
  server/
    engine.rs               supervised loop, now driving pipeline stages exists
    http.rs                 + /api/control/*, /api/activity             exists
    state.rs                snapshot; splits if it outgrows one file     exists
    report.rs                                                            exists
migrations/                 plain SQL, staged by export.sh
```

Three notes that are design, not layout:

**`window.rs` moves out of `dhan_oauth`.** A market calendar is not an authentication concern;
it only lives there because the login window was the first thing that needed IST arithmetic.
`market/clock.rs` absorbs it and `instruments/trading_day.rs`, so the two cannot disagree about
what day it is.

**Capability is enforced by the type, not by discipline.** Every optional reading crosses the
wire as:

```rust
struct Metric<T> { value: Option<T>, capability: Capability }
enum Capability { Built, NotBuilt, Blocked }
```

serialising to `{"value": null, "capability": "not_built"}`. You cannot emit a bare number
without declaring whether it means anything, which is what makes §1's contract structural
rather than a convention someone forgets.

**The engine must not gain a database dependency to boot.** `storage::db` returns a degraded
handle when Postgres is unreachable; `hot.rs` and `activity.rs` never touch it.

### 13.2 Frontend — `ui/`, served by axum

Already mounted: `tower-http` `ServeDir` with an `index.html` fallback as the axum fallback, so
API routes win and everything else serves the console. An absent build degrades to API-only
rather than failing to start. That stays.

```
ui/src/
  main.tsx                                                              exists
  api/client.ts             + control mutations, activity fetch         exists
  stores/engine.ts          narrow selectors per panel                  exists
  types/api.ts              Metric<T>, Capability, pipeline, switches   exists
  pages/
    EngineMasterControl.tsx the page; two more to come
  panels/
    ControlSwitches.tsx
    Limits.tsx
    EngineTelemetry.tsx
    FeedTelemetry.tsx
    SubscriptionTelemetry.tsx
    ActivityLog.tsx
    LatencyUniverse.tsx
    TradingEngine.tsx       reads not_built until execution exists
  flowchart/
    Flowchart.tsx           hand-authored SVG, no library
    Node.tsx
    Edge.tsx
  components/
    Panel.tsx  Facts.tsx  Pill.tsx  Switch.tsx  Value.tsx
  styles/
    tokens.css              the palette in §2.4
    panels.css
    flowchart.css
ui/tests/                   mirrors ui/src/, never beside it
```

`Value.tsx` is the whole no-placeholder contract in one component: it takes a `Metric<T>` and a
formatter, and renders the number, a waiting dash, or a `NOT BUILT` pill. Every panel uses it,
so no panel can accidentally print a zero it invented.

`App.tsx` becomes a shell holding the navigation bar and the Spectator/Master indicator, with
the page beneath it, so adding the next two pages is routing rather than restructuring.

---

## 14. Conventions this plan is bound by

From `README.md`, applying to TypeScript as well as Rust:

1. No comments in source. `release_manager/` shell is the sole exception.
2. Tests only where a silent failure is expensive — auth, money/quantity/strike arithmetic,
   order paths, and whether the interface can tell live data from stale. Tests live in `tests/`
   and `ui/tests/`, never beside the code they cover.
3. Plain, simple code. No hardening for threat models that do not apply.
4. No leftover code. No `allow(dead_code)`. Zero warnings is the standing state.
5. `.env` is operator-owned. No script reads, writes, chmods or deletes it.
6. The commit message is the log.
