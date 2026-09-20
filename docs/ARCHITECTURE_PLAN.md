# Architecture plan — what is still to be built

Revised 2026-09-20, twice. The first revision moved everything that worked into
`ARCHITECTURE_BUILT.md`; the second removed the console, market calendar, pipeline, metrics,
control and storage sections after phases 9–14 landed the same day. They are now
`ARCHITECTURE_BUILT.md` §9–§14. What is left here is genuinely unbuilt.

Reading order for a new session: `README.md` for the rules, `ARCHITECTURE_BUILT.md` for the
machine as it is, this file for what is being added, `PROGRESS.md` for how far along,
`SESSION_HANDOFF.md` for environment and corrections, then `git log origin/main..HEAD`.

Order of work: **backend first, then the console against real fields.** Nothing renders a
number the engine did not produce.

---

## 1. The contract that governs everything here

> No placeholders. No dead static values.

Now enforced by the type rather than by discipline, and restated here because it binds every
field still to be added. `Metric<T> { value: Option<T>, capability }` crosses the wire and the
UI renders three states a naive implementation would collapse into one `0`:

| wire | capability | renders as |
|---|---|---|
| `null` | `built` | **waiting** — no data yet this session |
| `null` | `not_built` | **NOT BUILT** — dimmed, non-alarming |
| `0` | `built` | genuinely zero, and therefore meaningful |

On a trading dashboard, confusing "the feed is dead" with "we never wrote that code" is how
money is lost. So the **backend declares capability per metric** rather than the frontend
guessing. A panel never invents a number, and a stub is visibly a stub.

Anything added below must arrive as a `Metric<T>` with its capability flipped from `not_built`
in the same change that makes it real. See `ARCHITECTURE_BUILT.md` §14 for the rendering side.

---

## 2. Subscription universe — Phase 1c

**Decided, not built.** The engine currently subscribes 3,171 instruments, NSE index-only,
with no OPTSTK. The subscribe layer and packet decoding remain **reserved to the operator**.

### 2.1 The set

| pool | mode | count | detail |
|---|---|---|---|
| spots | Ticker | **215** | 5 index + 210 NSE F&O stocks |
| option legs | Full | **4,730** | 215 chains × 11 strikes × CE+PE, front expiry |
| **total** | | **4,945** | 51 messages, **1 connection**, 55 spare |

Options are **flat ±5 per side** — 5 below ATM, ATM, 5 above. Counting per side is why
oddness and centring fall out by construction rather than needing a check.

### 2.2 Strike eligibility: paired and on-scheme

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

### 2.3 Why Full mode, and why ±5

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

### 2.4 Evaluation width is independent

The console configures how many strikes either side of ATM are *evaluated*: **±1 default**, ±2,
±3 available.

| eval | strikes | boxes/chain | across 215 | drift tolerance |
|---|---|---|---|---|
| ±1 | 3 | 3 | 645 | 4 strikes |
| ±2 | 5 | 10 | 2,150 | 3 strikes |
| ±3 | 7 | 21 | 4,515 | 2 strikes |

Separating the two numbers means retuning needs **no re-subscription**, and ordinary spot
drift needs none either.

### 2.5 The 55 spare slots

The count is deterministic — exactly 11 strikes per chain — so intraday strike additions do
not consume the margin. Two things do: a **growing F&O list** (each new underlying costs 22
contracts plus a spot, so 55 absorbs two names), and **re-centring transients**. Therefore
**unsubscribe before subscribe**, never the reverse.

### 2.6 Bootstrap

ATM needs a spot price and a spot price only arrives over the feed, so this is two-stage by
nature: subscribe 215 spots in Ticker (3 messages) → take the first print per underlying → ATM
is the **nearest listed strike** from that chain's actual ladder, not spot rounded to a step,
because real ladders have holes → subscribe ATM ±5 in Full (48 messages).

Before 09:15 the feed serves the previous close, so a pre-open universe can be several strikes
off after the opening gap. Four strikes of drift at eval ±1 absorbs an index gap; a results-day
gap on one stock is not, so re-centring applies to a small subset. Hysteresis stops
re-subscribe thrash when spot sits between two strikes.

---

## 3. Trade execution — pipeline only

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

## 4. Open questions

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

## 5. Deferred, with reasons

**The `.bin` hot append log.** Specified in detail and **not built**, deliberately. It exists to
keep internal trade decisions — evaluation records, latency samples, order lifecycle — off the
database during market hours. None of those records exist yet, so writing the writer now
produces code with no caller, which README rule 4 forbids. The design stands for when execution
lands: `data/hot/<trading-day>.bin`, fixed-stride little-endian, 1-byte type tag and `u64`
microsecond timestamp, `O_APPEND`, buffered with **`fsync` only on order-lifecycle records** —
a few hundred a day — and everything else flushed on a cadence. Fixed stride is what lets the
end-of-day reader stream it without a parser. Losing the last milliseconds of *telemetry* on a
hard kill is acceptable; losing an order record is not.

One correction worth keeping: the argument that "all durable writes should be binary for
latency" does not generalise. Dhan order postbacks already journal verbatim as JSONL, and
verbatim is the *correct* shape for a webhook body in a way a fixed-stride record is not — you
cannot re-derive a field the struct did not anticipate. Binary is for records the engine
authors, not for bodies it receives.

**Rayon over the option chains.** The flat ±5 window bounds enumeration hard: `C(11,2) = 55`
pairs per chain, 11,825 across 215 as a ceiling, 645 at ±1. Under a million operations per
250 ms cycle — microseconds. The frightening ~28,000 strike pairs for NIFTY belongs to
*complete* chains, designed out in §2.3. Rayon would add synchronisation for no gain.
Instrument the hot path first; the suspicion is that packet decode and allocation dominate,
which is throughput rather than parallelism.

**The empirical market-open guard.** Calendar as data, feed as verification: if the calendar
says open and no frame has arrived within a few minutes of 09:15, raise a discrepancy alert over
Telegram and mark the state uncertain on the console. Specified, unbuilt, and it is what covers
an unpopulated holiday file and unscheduled closures without scraping a page. It needs the feed
to be subscribed before it can mean anything.

**`cloudflared`** instead of security-group ranges — strictly better in principle, deferred.

**Instance resize** — deferred, though Postgres landing narrows it. §8 of
`ARCHITECTURE_BUILT.md` carries the priced options and the Elastic IP prerequisite. The
measurement that decides it is peak RSS with Postgres and a real Chromium login running
together.

**Inbound Telegram** — needed for Spectator/Master and for command-driven control. Use
long-polling rather than a webhook so no route is exposed. Note that a command path can trigger
logins, and forced logins are uncapped, so it must gate on a numeric user id rather than chat
membership.

**`overflow-checks` in the release profile** — out of scope so far.

---

## 6. Module layout

Grouped by concern, one file per concern, shallowest path that still names it — README's rule.
The tree below is what **exists now**, annotated with what is still to be added to it, because
the interesting question is no longer where a new module goes but which existing file a
forward change lands in.

### 6.1 Backend — `src/`, Rust only

```
src/
  config.rs                 .env, BLACKBOX_HOME, DATABASE_URL
  control.rs                five switches; live trading stays unavailable until §3
  pipeline.rs               ten stages; 7-10 report blocked with a reason
  market/
    clock.rs                IST arithmetic, day numbers, ISO dates
    session.rs              login window, session, 15:45 reset, market_state
    calendar.rs             weekends + data/market/holidays.txt        ← file unpopulated
  metrics/
    latency.rs              256-sample ring, last/p50/p99              ← 5 of 6 not_built
    limits.rs               the four Dhan classes + the consent cap
  storage/
    activity.rs             day-wise JSONL, severity, 7-day retention
    db.rs                   tokio-postgres, embedded migrations, degraded mode
    drain.rs                15:45 upsert of stages and limits
                            ← hot.rs joins here when execution exists (§5)
  telegram/
    channel.rs  notify.rs   outbound only                              ← inbound is §5
  dhan_api/
    dhan_oauth/             auth only, now that window.rs has left
    instruments/            ← subscription universe work lands here (§2)
    dhan_ws.rs              ← the subscribe layer is reserved to the operator
  execution/
    postback.rs             journal                                    ← order paths are §3
  server/
    engine.rs               Wake::{Cycle,Reset,Control}
    http.rs  state.rs  report.rs
migrations/                 embedded by include_str!, applied at startup
```

Two notes that are design, not layout, and that bind anything added:

**Capability is enforced by the type.** `Metric<T> { value: Option<T>, capability }`
serialising to `{"value": null, "capability": "not_built"}`. You cannot emit a bare number
without declaring whether it means anything, which is what makes §1's contract structural
rather than a convention someone forgets. `Capability` shipped with two variants, not three —
`Blocked` was dropped because the pipeline already carries a blocked *status* with a reason, and
a second way to say the same thing is how two sources of truth start.

**The engine must not gain a database dependency to boot.** `storage::db` returns a `Disabled`
or `Unreachable` handle rather than failing, and `activity.rs` never touches it.

### 6.2 Frontend — `ui/`, served by axum

`tower-http` `ServeDir` with an `index.html` fallback as the axum fallback, so API routes win
and everything else serves the console. An absent build degrades to API-only.

```
ui/src/
  main.tsx  App.tsx         App is the shell               ← gains routing at page two
  api/client.ts             state, stream, login, control, activity
  stores/engine.ts          narrow slices; frontend latency computed here
  types/api.ts              Metric<T>, Capability, pipeline, switches
  pages/
    EngineMasterControl.tsx                                ← two more pages to come
  panels/                   nine panels, all reading Metric<T>
  flowchart/Flowchart.tsx   hand-authored SVG, exports edgeState
  components/
    Panel.tsx  Pill.tsx  Value.tsx  LinkStatus.tsx  Timeline.tsx
  styles/
    tokens.css  console.css  flowchart.css                 imported by styles.css
ui/tests/                   mirrors ui/src/, never beside it
```

`Flowchart.tsx` stayed one file. The plan called for `Node.tsx` and `Edge.tsx`; the nodes and
edges are data in one array each and splitting them into components would add two files and two
prop interfaces to describe a `<rect>` and a `<path>`. `Facts.tsx` and `Switch.tsx` likewise did
not appear — the panels lay out their own rows, and the switch row is four lines inside
`ControlSwitches.tsx`. README rule 3: no abstraction until something concrete needs it.

A `TradingEngine.tsx` panel was planned and **not built**. The trading engine is the tenth
pipeline stage and already renders as blocked there; a whole panel whose every cell reads
`NOT BUILT` is a placeholder in panel form, which is the one thing §1 forbids. It arrives with
execution.

---

## 7. Conventions this plan is bound by

From `README.md`, applying to TypeScript as well as Rust:

1. No comments in source. `release_manager/` shell is the sole exception.
2. Tests only where a silent failure is expensive — auth, money/quantity/strike arithmetic,
   order paths, and whether the interface can tell live data from stale. Tests live in `tests/`
   and `ui/tests/`, never beside the code they cover.
3. Plain, simple code. No hardening for threat models that do not apply.
4. No leftover code. No `allow(dead_code)`. Zero warnings is the standing state.
5. `.env` is operator-owned. No script reads, writes, chmods or deletes it.
6. The commit message is the log.
