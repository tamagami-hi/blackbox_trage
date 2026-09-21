# Architecture plan — what is still to be built

Revised 2026-09-20, three times in one day, because the day kept invalidating it. The first
revision moved everything that worked into `ARCHITECTURE_BUILT.md`. The second removed the
console, market calendar, pipeline, metrics, control and storage sections once phases 9–14
landed — they are now `ARCHITECTURE_BUILT.md` §9–§14. The third removed the module layout and
the capability contract, which had also become descriptions of code that exists.

**Everything left in this file is unbuilt.** If a section here describes something you can run,
it belongs in `ARCHITECTURE_BUILT.md` and moving it is the fix, not annotating it.

Reading order for a new session: `README.md` for the rules, `ARCHITECTURE_BUILT.md` for the
machine as it is, this file for what is being added, `PROGRESS.md` for how far along,
`SESSION_HANDOFF.md` for environment and corrections, then `git log origin/main..HEAD`.

---

## 1. The one rule this file is bound by

> No placeholders. No dead static values.

It is no longer a convention to remember — `Metric<T> { value: Option<T>, capability }` makes it
structural, and `ARCHITECTURE_BUILT.md` §2.3 and §14 carry the type and its rendering.

It is restated here for one reason. **Everything below arrives as `not_built` first.** The
console already reads 32 cells that way. So the rule for any work in this file is: a field ships
as a `Metric<T>` with `capability: not_built`, and the capability flips in the same commit that
makes the number real — never earlier, and never as a separate tidy-up commit that can be
forgotten. A cell that reads `0` must mean zero.

---

## 2. Subscription universe — Phase 1c

**Built except the subscribe layer.** The 4,945-instrument set below is assembled daily and
batched into 51 messages; the subscribe layer and packet decoding remain **reserved to the
operator**. The engine no longer counts the whole front-expiry index parse — that 3,171 figure
described a universe it never subscribed and is gone from the state, the console and the
master list.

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

**Superseded 2026-09-21.** This section said ATM needs a spot price, that a spot price only
arrives over the feed, and that the bootstrap is therefore two-stage by nature. The second
premise was wrong. `POST /v2/marketfeed/ltp` returns up to **1000 instruments per request at 1
request per second**, so all 215 spots come back in **one call, measured at 23 ms** against the
live account. Verified: 213 of 215 priced, the two misses being equities the API quoted at zero.

So the bootstrap is one-stage on the socket: poll the 215 spots over REST → ATM is the **nearest
listed strike** from that chain's actual ladder, not spot rounded to a step, because real ladders
have holes → assemble spots plus ATM ±5 into **one shot of 50 messages**. The packet decoder is
no longer on the path to *building* the universe; it is still required to *read* the option legs,
because touch bid/ask lives in the Full packet.

This also retires the pre-open drift problem. There is no need to accept the previous close from
a pre-09:15 feed when a poll at 09:16 costs one call out of an unlimited daily allowance.
Re-centring hysteresis still applies, and **unsubscribe before subscribe** still holds, because
the 55 spare slots cannot absorb a re-centring transient in the other order.

The stage formerly called `spot_subscribe` is now `spot_prices`, and neither it nor `atm_band`
is reserved any more; `option_subscribe` still is.

---

## 3. Trade execution — pipeline only

Deliberately unbuilt, and deliberately shaped so wiring it later is an implementation behind an
existing interface rather than a redesign. The state shapes, SSE fields, capability flags,
Postgres tables and the console panels that read them all exist already and report `not_built`;
`ARCHITECTURE_BUILT.md` §13 and §14 cover them.

Left for the strategy work: box enumeration, the depth gate, margin, order construction,
placement, P&L, and the box-versus-broker delta. `src/execution/` is where it lands, beside the
postback journal.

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

### 3.1 Concurrency — decided ahead of the code

Binding on the strategy work, so it is not re-litigated once there is an executor.

**Everything is tokio async, on one runtime.** No second runtime, no rayon, no dedicated worker
threads for new work. Future parallelism is tokio parallelism: `tokio::spawn` for independent
tasks, `JoinSet` when a batch has to be awaited together, and `spawn_blocking` reserved for the
two things that genuinely block — filesystem writes and CPU-bound parsing.

**A trade holds everything else.** Searching for an opportunity and placing its four legs is a
critical section: while it runs, the periodic work stands still. Concretely, a
`tokio::sync::RwLock` guarding the trade cycle — background work takes a read guard, the
executor takes the write guard. It must be `tokio::sync`, not `std::sync`, precisely because the
guard is held across awaits on order placement.

**Two things are exempt and must never take the guard**: outbound Telegram notification, and the
control switches including the kill switch. A kill switch that waits for the trade it is trying
to stop is not a kill switch. Both already run outside the engine cycle — notification through
`telegram::notify`, controls through `POST /api/control/{switch}` on the HTTP task — so the
exemption is the current shape, not new work.

**The activity journal is also exempt, deliberately.** It stays on its own thread behind a
channel, because the audit trail of a trade must be written *during* the trade. Putting it under
the guard would mean the one moment worth recording is the one moment it cannot record.

Why none of this is built yet: there is no executor to gate. A lock with a single reader and no
writer is ceremony. It lands with the strategy, in the same commit as the first order path.

---

## 4. Open questions

| question | why it matters | status |
|---|---|---|
| Does Dhan's login page tolerate an automated browser? | the sidecar is built and fixture-proven; if the real page blocks it, unattended operation is impossible and the design changes, not a number | **open, and the only one that can invalidate a design** |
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

## 6. Where the remaining work lands

The tree itself is `ARCHITECTURE_BUILT.md` §2.3, since it describes code that exists. What
belongs here is only the mapping from unbuilt work to the file that will hold it — and the
notable thing is that **nothing in this plan needs a new top-level module.**

| work | lands in | note |
|---|---|---|
| subscription universe (§2) | `dhan_api/instruments/` | rewritten against `Catalog`; `plan.rs` and `chain.rs` are deleted and must not be recovered |
| the subscribe layer | `dhan_api/dhan_ws.rs` | **reserved to the operator** — a decoder was written and deleted at their request |
| strategy and orders (§3) | `execution/` | beside the postback journal |
| the hot `.bin` log (§5) | `storage/hot.rs` | the one genuinely new file, and only once execution authors records for it |
| inbound Telegram (§5) | `telegram/` | the folder exists for this; long-polling, no route |
| market-open guard (§5) | `market/session.rs` + `telegram/` | calendar already answers the first half |
| console pages two and three | `ui/src/pages/` | `App.tsx` gains routing at page two |
| the trading engine panel | `ui/src/panels/` | arrives with execution, not before |

Two constraints that bind all of it, both already load-bearing in the code:

**A field ships as `Metric<T>` with `capability: not_built`**, flipping in the same commit that
makes it real. §1.

**The engine must not gain a dependency it cannot boot without.** `storage::db` answers
`Disabled` or `Unreachable` rather than failing, and the activity journal never touches it.
Anything new that talks to a datastore inherits that requirement — a trading engine taken down
by its logging store is a worse failure than losing logs.
