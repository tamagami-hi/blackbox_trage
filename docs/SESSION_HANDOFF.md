# Session handoff — 2026-09-17

State, decisions and open threads for `blackbox_trage`. Written to resume in a new
session without losing context.

---

## 1. What this is

A **box-spread arbitrage engine** for Indian index options, using **Dhan (DhanHQ v2)**
for authentication, the instrument master, the live feed and (eventually) order
placement. The name is a pun: black box arbi*trage*.

A Long Box buys a guaranteed payoff: buy ITM CE + sell OTM CE + buy ITM PE + sell OTM
PE at two strikes. At expiry it is worth exactly the strike width `W` regardless of
spot, so `gross edge = (W − long_debit) × quantity`. `docs/Yes this screenshot is.md`
reconstructs a real CANBK 122.5/130 trade at ₹2,363 gross edge and documents the entry
gates (gross prefilter, expected-net after fees/slippage/buffer, exit minimums).

Two caveats recorded in that doc and still unresolved:

- The engine compares debit against **undiscounted** `W`. Over ~28 DTE part of the
  "edge" is ordinary financing carry, not mispricing. The correct comparison is
  against `PV(W)`.
- **Margin is the real bottleneck.** Needs a background margin cache, ranking on
  `expected_net / margin` rather than `expected_net`, and peak-concurrent-margin
  accounting rather than summing per-trade estimates.

That document describes a **different, older implementation** (Zerodha Kite). This Rust
project is the port target; none of the Box logic exists here yet.

---

## 2. Environment

| | |
|---|---|
| repo | `/home/nethunter07/Learning/1. RUST/blackbox_trage` |
| remote | `github.com/tamagami-hi/blackbox_trage`, branch `main` |
| **27 commits ahead of `origin/main`** (`fbf7d84`) | nothing pushed this session |
| HEAD | `dafabde` |
| src | 27 files, 2,874 lines, **0 build warnings, 0 clippy warnings, no `allow` attributes** |
| tests | 33 passing |
| rust | 1.98.0, edition 2024 |

Local data (all gitignored):
`data/instruments/2026-09-17.csv`, `data/subscriptions/2026-09-17.json`,
`data/sessions/dhan_oauth.json`.

---

## 3. Conventions — hard rules

From `README.md`:

1. **No comments in Rust source.** No `//`, `///`, `//!`, no banners. The single
   exception is the shell scripts under `release_manager/`, where safety gates encode
   reasons that are expensive to rediscover mid-incident.
2. **Tests only for sensitive areas** — auth, money/quantity/strike arithmetic, order
   paths. Not one test per function or file.
3. **Plain simple Rust.** No hardening for threat models a private local project does
   not have.
4. **No leftover code.** No `allow(dead_code)` anywhere; dead code is deleted, not
   permitted. Zero warnings is the standing state.
5. `.env` is **operator-owned**. No script reads its contents, writes it, chmods it or
   deletes it. Deploy checks only that it exists.
6. **The commit message is the log.** See §11.

---

## 4. Architecture

```
src/
  main.rs                19 lines: load env, --dhan-login, --catalog, hand off to server::run
  config.rs              .env loading + BLACKBOX_HOME runtime path resolution
  access_token/          token-route fetch, expiry resolution, on-disk token cache
  dhan_api/
    dhan_auth.rs         auth mode selection + saved-token reuse
    dhan_oauth/          browser consent flow, its session file
    instrument_dl.rs     instrument master download, per-date
    dhan_ws.rs           feed socket: connects, pongs, counts frames. NO subscribe yet
    instruments/
      master.rs          CSV parse, name-based column lookup, skip counters
      segments.rs        ExchangeSegment (6 variants), exchange/segment mapping
      spot.rs            underlying → spot instrument resolution
      subscription.rs    THE subscription authority: pools, chunking, NSE filter
      master_list.rs     writes data/subscriptions/<date>.json
      trading_day.rs     IST date, ISO date validation
  server/
    mod.rs               wires state + http + engine loop; run(), catalog_only()
    engine.rs            supervised cycle, backoff 5s → 5m
    http.rs              /health /ready /api/state /api/stream
    state.rs             the snapshot every consumer reads
    report.rs            startup console listing
```

**Deleted this session:** `plan.rs` and `chain.rs` (540 lines) — `ChainUniverse`,
`SubscriptionPlan`, `discovery_plan`, `build_plan`, `OptionChain`, `StrikeWindow`,
`select_window`, `should_recentre`, `strike_step`, `atm_strike`. They modelled a
two-stage ATM-window plan superseded by `Catalog`/`Pool`, and assumed an `OptionChain`
shape that duplicated what `subscription.rs` computes. **The strike-window logic will be
rewritten against `Catalog` when needed** — do not try to recover it from git.

### Auth

Three modes via `DHAN_AUTH_MODE`: `web` (browser consent), `token_url` (Cal Spread route
with `x-token-passcode` header), `manual` (pasted token).

**Saved-token reuse runs before any login.** A Dhan token lasts 24h, so
`get_dhan_credentials` checks both session files first and skips both routes if one is
valid. Only `manual` is exempt — a pasted token is an instruction, not a fallback.
`--dhan-login` always forces a fresh browser login.

`DhanCredentials` is `{ client_id, access_token }`. **`api_key` was deliberately removed**
— see §6, it is not used by the feed or order endpoints.

### Server

axum on `0.0.0.0:8081` (`BLACKBOX_HTTP_ADDR`).

| route | meaning |
|---|---|
| `/health` | **liveness** — always 200 while the process serves |
| `/ready` | **readiness** — 503 until the feed is up |
| `/api/state` | JSON snapshot |
| `/api/stream` | SSE, pushes on change, sends current state immediately on connect |

**The HTTP server starts before authentication and never dies with it.** A missing
`.env` leaves the process up serving its own diagnosis. The deploy gate must use
`/health`, not `/ready`: rolling back does not fix a missing credential.

Instruments reload only when the IST trading day changes, so a feed reconnect does not
re-parse 200k CSV rows. `uptime_seconds` is computed at read time (storing it froze it).

---

## 5. Subscription model — the core of this session

### Decisions, in the order they were made

1. Two pools, strictly separate: **spot** and **index_options**.
2. **Front expiry only**, per underlying — not a global date. Indices carry weeklies and
   stocks monthlies, so each underlying resolves to its own date.
3. **NSE only.** One table drives it:
   ```rust
   const SUBSCRIBED_SEGMENTS: &[ExchangeSegment] = &[ExchangeSegment::NseFno];
   ```
   Filtering the *option* universe by segment is enough to make spot follow, because
   spot resolution already matches a row's exchange against the option segment's
   exchange. This dropped all BSE and MCX chains and made the earlier hand-written
   SENSEX50/MCXBULLDEX exclusions redundant — the exclusion machinery was then deleted.
4. **Spot follows a chain.** An index or stock with no option chain never enters the
   universe, so of 23,451 equity rows and 190 index rows in the master, only the 210 NSE
   F&O stocks and 6 option-bearing NSE indices qualify. Pinned by test.
5. **No stock option pool yet** — see §8.

### Current numbers (2026-09-17 master, 207,518 rows)

| pool | instruments | messages | detail |
|---|---|---|---|
| spot | **216** | 3 | 5 index + 210 NSE equity + 1 index-future proxy |
| index options | **3,318** | 34 | 6 chains, front expiry only |
| **total** | **3,534** | **37** | 1 of 5 connections, **1,466 slots spare** |

| segment | underlying | front expiry | contracts |
|---|---|---|---|
| NSE_FNO | BANKNIFTY | 2026-09-29 | 728 |
| NSE_FNO | NIFTYNXT50 | 2026-09-29 | 718 |
| NSE_FNO | FINNIFTY | 2026-09-29 | 520 |
| NSE_FNO | MIDCPNIFTY | 2026-09-29 | 518 |
| NSE_FNO | NIFTY | 2026-09-22 | 472 |
| NSE_FNO | NIFTYFPI | 2026-09-29 | 362 |

Segments present: `IDX_I` 5, `NSE_EQ` 210, `NSE_FNO` 3,319. All 3,534 unique by
`(segment, security_id)`; every batch ≤ 100.

Chains gain strikes through the day and front expiry rolls weekly, so these numbers
drift. Re-run `--catalog` rather than trusting them.

### The artifact

`data/subscriptions/<as-of>.json` — pre-split into 100-instrument batches using Dhan's
own field names, so a batch **is** a subscribe payload:

```json
{ "ExchangeSegment": "NSE_FNO", "SecurityId": "65461" }
```

### `--catalog`

```sh
cargo run -- --catalog
```

Downloads the master, builds the catalog, prints the table, writes the list —
**without authenticating**, because the instrument master is a public download. This is
how to inspect the subscription set without a login or a browser.

---

## 6. Dhan protocol — verified reference

All confirmed from the DhanHQ v2 docs this session, and where noted against live
behaviour.

### Market feed

```
wss://api-feed.dhan.co?version=2&token=<access_token>&clientId=<client_id>&authType=2
```

Four params. **No `api_key`, no `api_secret`.** Confirmed empirically —
`HTTP 101 Switching Protocols` observed repeatedly passing only client id and token.

### Depth feeds (no `version` param)

```
wss://depth-api-feed.dhan.co/twentydepth?token=&clientId=&authType=2
wss://full-depth-api.dhan.co/twohundreddepth?token=&clientId=&authType=2
```

NSE Equity and Derivatives only.

### Subscribe message

```json
{ "RequestCode": 15, "InstrumentCount": 2,
  "InstrumentList": [ { "ExchangeSegment": "NSE_FNO", "SecurityId": "65461" } ] }
```

No credentials in the message.

**Request codes:** 11 connect, 12 disconnect, 15/16 Ticker sub/unsub, 17/18 Quote,
21/22 Full, 23/24 20-level depth.

**Response codes:** 1 Index, 2 Ticker, 4 Quote, 5 OI, 6 PrevClose, 7 MarketStatus,
8 Full, 50 Disconnect.

### Binary packets — little endian

8-byte header: code `u8`, message length `i16`, segment `u8`, security id `i32`.
The length field exists so **several packets can arrive in one frame** — the reader must
walk the buffer, not decode once.

| packet | bytes | payload |
|---|---|---|
| Ticker (2) | 16 | LTP f32, LTT i32 |
| OI (5) | 12 | OI i32 |
| PrevClose (6) | 16 | close f32, prev OI i32 |
| Quote (4) | 50 | LTP, LTQ i16, LTT, ATP, volume, total sell/buy, O/C/H/L |
| Full (8) | 162 | Quote fields + OI + OI high/low + O/C/H/L + **5×20-byte depth** |
| Disconnect (50) | 10 | reason code i16 |

Depth entry (20 bytes): bid qty i32, ask qty i32, bid orders i16, ask orders i16,
bid price f32, ask price f32.

**Segment codes** (byte 3) — note 6 is unassigned, so it is a lookup table not an
ordinal: `IDX_I 0, NSE_EQ 1, NSE_FNO 2, NSE_CURRENCY 3, BSE_EQ 4, MCX_COMM 5,
BSE_CURRENCY 7, BSE_FNO 8`. This validated the existing `segments.rs` table exactly.
The `code()`/`from_code()` methods were **deleted** as dead — restore them with a test
when the decoder is built.

### Limits

| | market feed | 20-level depth |
|---|---|---|
| per JSON message | 100 | 50 (all in one) |
| per connection | 5,000 | 50 |
| connections per user | 5 (= 25,000) | **not documented** |

### Keepalive

Server pings every 10 s; client must pong. **40 s of silence closes the connection.**
`dhan_ws.rs` answers `Ping` with `Pong` explicitly.

### Orders

Every endpoint uses only `Content-Type` and `access-token` headers, with `dhanClientId`
in the body. **No api_key.** Order placement/modify/cancel **require static IP
whitelisting** — the user has already configured this in the Dhan dashboard for the AWS
VPS. Whitelisting is per-account.

### Data entitlement

**`DH-902`** = "user has not subscribed to Data APIs". Live data requires an active Data
API subscription. Symptom: socket opens fine, then no data. Worth confirming before
blaming code. Currently `frames: 0` is expected and benign — we never send a subscribe.

### Decision: no 20-level depth

Box pricing needs level-1 touch bid/ask only, which the **Full packet already carries**
alongside LTP and OI, at 5,000 per connection. 20-level depth would need 67 connections
for 3,318 options against a ceiling of 5. It only becomes viable *after* a strike-window
trim, when ~40 live legs fit under the 50-per-connection cap — an execution-sizing
optimisation, not a strategy requirement.

**Feed plan: spots in Ticker mode, index option legs in Full mode.**

---

## 7. Deployment

### VPS `algo_engine`

`ssh algo_engine` → `ubuntu@ip-172-31-8-30`, **43.204.232.197**, **ap-south-1b (Mumbai)**,
t3.micro, **908 MiB RAM**, 23 GB disk, Ubuntu 26.04, passwordless sudo, Docker 29.8.0 +
Compose v5.5.1, `ubuntu` in docker group.

Mumbai matters: a US region adds ~200 ms round trip, longer than the opportunities this
strategy targets. **908 MiB cannot release-build this tree** — images are built locally
and shipped as tarballs; the VPS never compiles.

### Pipeline — `release_manager/`

```
export.sh          BUILD  here     docker build, docker save | gzip, bundle + manifest
deploy.sh          SHIP   here     validate, preflight, rsync, invoke remote script
<stack>_deploy.sh  RUN    the VPS  every docker command lives here
provision.sh       once per host   creates the tree from the contract
status.sh          read-only       local vs live
rollback.sh        wrapper         invokes the VPS-native rollback
```

`deploy.sh` runs **no** docker command against the VPS. `export.sh` is the only script
that advances the version (from `Cargo.toml`). Nothing writes to git.

**`stacks/algo_engine/paths.json` is the sole path authority** — no script derives a
remote path. Triple-bound before upload: must validate as this stack's contract, match
the digest in its own manifest, and be byte-identical to the tracked file.

Deploy root `/home/ubuntu/blackbox_trage`, stack `algo_engine`, container `bb-engine`,
volume `blackbox_engine_data`, image `blackbox-engine-engine`.

`gzip -n` for reproducible archives. Checksums verified three times: locally, remotely
after upload, and again inside the VPS script. rsync uses `--checksum` and **no
`--delete`** (except scoped to `web/`).

### Current VPS state

- `bb-web` (Caddy) running — **started manually**, not yet through the pipeline
- **`.env` ABSENT** → deploy will refuse. Place at
  `/home/ubuntu/blackbox_trage/algo_engine/.env`, `DHAN_AUTH_MODE=token_url`
  (web mode cannot work headless)
- no engine version deployed yet

### Public edge

**`https://algogon.xyz` is live** — Caddy in the deployed stack, automatic Let's Encrypt
(cert to 2026-12-14), `www` 301s to apex, HSTS + strict CSP (`script-src 'self'`).
Content in `web/` is versioned with the release. Compose also publishes
`127.0.0.1:8080` serving the same root, which is how `bb_check_web` verifies the edge
with no DNS or open port.

DNS: **Cloudflare proxied** — NS `danica`/`garrett.ns.cloudflare.com`, edge IPs
`104.21.79.34` / `172.67.141.135`, `Server: cloudflare` + `CF-RAY` confirmed. SSL mode
must stay **Full (strict)**; Flexible would cause an infinite redirect loop against
Caddy's HTTP→HTTPS redirect.

**Outstanding: the origin is bypassable.** `curl --resolve algogon.xyz:443:43.204.232.197`
returns 200, so SG 80/443 being open to `0.0.0.0/0` lets anyone skip Cloudflare. Restrict
to [Cloudflare's ranges](https://www.cloudflare.com/ips/), keep 22 as-is. Note the
coupling: after that, switching a record to grey-cloud takes the site dark.

---

## 8. Open decisions and next steps

### Waiting on the user

1. **Frontend stack.** Recommended and provisionally agreed: **Preact + htm, vendored**
   (not CDN — the CSP is `script-src 'self'`, and vendoring keeps it strict and
   checksummed). No build step, keeps `export.sh` unchanged. `web/` is currently the
   static landing page; a live-SSE version was written and **deliberately reverted** so
   the decision stays open. The user was going to send their decision.
2. **Strike window half-width.** ±10 suggested — 42 instruments per chain, 378 total for
   6 chains versus 3,318 today. Needs live spot prices, so it is a two-stage flow:
   subscribe spots → read prices → subscribe legs centred on them, with hysteresis to
   stop re-subscribe thrash.

### Reserved by the user — do not build

**The WebSocket subscription layer and packet decoding.** The user explicitly reserved
this. A `feed_packet.rs` decoder was written and **deleted** at their request. §6 has
everything needed when they get there.

### F&O stock chains — the hard constraint

NSE stock chains at front expiry are **26,500 contracts**, above the entire 25,000
account ceiling on their own. A strike window is not an optimisation there, it is the
only way they can exist. At ±5 across 210 NSE underlyings ≈ 9,200, which fits alongside
the index pool. This is the discussion the user deferred.

### Operational

- `.env` on `algo_engine`, then `./release_manager/deploy.sh --engine`
- restrict SG 80/443 to Cloudflare ranges
- confirm Data API subscription is active (DH-902 risk)
- **Cloudflare Access before exposing `/api`** — `/api/stream` has no authentication;
  order: close origin bypass → Access policy → proxy `/api` in Caddy → flip
  `health.mode` to `http` in `paths.json`
- nothing pushed; 27 commits ahead of `origin/main`

---

## 9. The sibling repo

`/home/nethunter07/PROJECTS/algo_index_engine` — copied from this repo because the base
(login, instrument filter, subscription) is the same.

**It is a separate entity with its own strategy and its own Dhan login. Nothing is
synced between them.** No git remote is configured, deliberately.

| | |
|---|---|
| VPS | `ssh beonedge` → `beonedge@beonedge-vps`, **no passwordless sudo** |
| deploy root | `/srv/dev_stack/ALGO_INDEX_ENGINE/index_engine` |
| stack / image / container | `index_engine` / `algo-index-engine` / `aie-engine` |
| volume | `algo_index_engine_data` |
| web | **none** — 80/443/8080 are taken by BOE_APP's nginx. Engine publishes `127.0.0.1:47601` only |
| health | `http` against that port |

Identity was fully retargeted so the two cannot collide on the shared workstation docker
daemon. `BLACKBOX_HOME` / `BLACKBOX_HTTP_ADDR` were left unchanged deliberately.
Provisioned on beonedge; `.env` not placed. The user has since committed their own work
there (`d8073e3`).

---

## 10. Corrections worth not re-litigating

Things I got wrong this session, already resolved — recorded so they are not rediscovered
as open questions:

- **DNS was never broken.** I claimed a Namecheap WHOIS hold; that was a cached answer
  from an earlier hold that had already cleared. The user was right.
- **The security group was never blocking 80/443.** My TCP probe conflated "nothing
  listening" with "filtered". Proven when Let's Encrypt validated on the first attempt.
- **`xdg-open` works fine.** I blamed a missing `DISPLAY` for the browser not opening;
  the shell has `DISPLAY=:0` and Wayland with Brave as default. The actual cause is that
  **my tool calls kill the process group**, so the engine dies before a login can land.
  The engine must be run from the user's own terminal for browser auth.
- **`main.rs` was corrupted** with a stray `no ` line during a comparison; restored from
  git, verified building.
- **`api_key` removal was correct**, though challenged. Verified against the docs: it
  appears in no feed, depth or order endpoint, only as the `app_id` header in the OAuth
  consent flow, which already reads it from `Config`. Restoring it to `DhanCredentials`
  would reintroduce a dead field needing an `allow` attribute.

## 11. Commit messages are the project log

This is the convention that makes the no-comments rule survivable, and it must continue.

**Because the source carries no comments, `git log` is the only place the reasoning
lives.** A terse commit permanently destroys the "why" behind a change. Every commit this
session was written so that reading the history explains the codebase.

### The shape

Subject: `type(scope): imperative summary`, under ~70 characters. Types used:
`feat`, `fix`, `refactor`, `style`, `docs`, `build`, `chore`.

Body carries what a comment would have:

- **Why**, not just what — the constraint, bug or limit that forced the change.
- **What was verified**, with real numbers and observed output. Never "should work".
- **Tradeoffs taken**, and what was deliberately *not* done, so the next person does not
  assume it was an oversight.
- **Corrections** to earlier assumptions, so a wrong belief does not outlive the commit
  that disproved it.

### Why it matters here specifically

Three concrete cases from this session where the commit is the only record:

- `295f360` explains that SENSEX50 and MCXBULLDEX were dropped **to fit one connection**,
  that MCXBULLDEX is a commodity index whose ATM would have been centred on a futures
  proxy, and that spare capacity went 165 → 1,466 slots. None of that is inferable from
  the diff.
- `6c493e6` records that `plan.rs` and `chain.rs` were deleted because they assumed an
  `OptionChain` shape duplicating `subscription.rs`, and that **a strike window should be
  rewritten against `Catalog` rather than recovered from git**. Without that, someone
  finds 540 deleted lines and tries to restore them.
- `a5883f0` explains that `env!("CARGO_MANIFEST_DIR")` is compile-time, that the release
  binary literally contained the build path, and that this is why a missing `.env` is now
  tolerated. The diff alone looks like an arbitrary loosening of a check.

`git blame` on any line should lead to a commit that answers why the line is that way.

### Test

Write the body for someone reading `git log` in six months with no memory of the session.
If a change needs an explanation to be safe to touch, that explanation goes in the commit
— not in a comment, and not in a chat log that will be lost.
