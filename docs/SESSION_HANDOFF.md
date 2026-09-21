# Session handoff — 2026-09-21

Environment, deployment and corrections for `blackbox_trage`. Supersedes all earlier handoffs.

**Read `README.md` first** — conventions and commit discipline live there and are not repeated
here. Then `ARCHITECTURE_BUILT.md`, `ARCHITECTURE_PLAN.md`, `PROGRESS.md`. Skip
`ARBITRAGE_ALGO.md` unless asked.

---

## 0. Where progress actually stops

**One thing is left, and it is the operator's own reserved work: sending 51 pre-built subscribe
messages down an open socket, and decoding the packets that come back. Everything upstream is
built, live and verified in production.**

Live `0.1.1-dev.119.g05a65a5b7`, 2026-09-21 16:04 IST, **8 of 10 stages done**:

```
auto login           blocked  not needed; reused today's session
authenticate         done     reused today's session
token cache          done     valid for another 20h 28m
instrument download  done     /app/data/instruments/2026-09-21.csv
instrument parse     done     118884 option contracts, 23718 spot rows from 207159 CSV rows
spot master list     done     215 spot, 215 ladders, 4730 planned legs
spot prices          done     215 of 215 priced in one REST poll
ATM band             done     4730 legs across 215 of 215 chains; 4945 instruments in 51 messages
option subscribe     blocked  51 messages are built and waiting; reserved to the operator
trading engine       blocked  the strategy is not built
```

The security IDs are on disk in `data/subscriptions/<day>.json` under `planned_band`, with each
chain's step, eligible strikes and full CE/PE ladder.

**The feed is silent and that is expected.** `frames 0, bytes 0, subscribed on wire 0` with the
socket connected. `dhan_ws.rs` is 49 lines that count frame bytes; nothing transmits a subscribe
message, so Dhan sends nothing. Measured over hours with the market open.

### The REST poll — the decision that unblocked everything

**Supersedes `ARCHITECTURE_PLAN.md` §2.6**, which said a spot price only arrives over the feed
and therefore the bootstrap is two-stage. False. `POST /v2/marketfeed/ltp` takes 1000 instruments
per request at 1/second, so all 215 spots return in **one call, 23 ms**. The band no longer
depends on the reserved decoder.

That also **disproved `DH-902`** ("not subscribed to Data APIs — socket opens, no data"), a live
competing explanation for the silence. The account reads Data APIs fine.

Flow: poll 215 spots → ATM is the nearest *listed* strike → ±5 band → assemble 4,945 → batch into
51 messages → hand to the reserved layer. The decoder is still needed to *read* the legs, because
touch bid/ask exists only in the Full packet.

### Automated login — proven twice

Headed locally on 2026-09-20 (33 s at `slowMo=400`, tokenId exchanged for a 402-char token), then
on the VPS: `auto login 36013 ms`. No CAPTCHA, no device check, no page-specific selectors — the
generic "fill empty visible inputs, click the first plausible button" walk handles Dhan's real
form including its one-char-per-box TOTP split.

Four drives, all reachable from the console:

| drive | behaviour |
|---|---|
| `Scheduled` | 08:00–08:30 window, honours the `broker automated login` switch, 5 attempts/day |
| `Manual` | publishes a consent URL, 300 s deadline, skips the sidecar |
| `Automated` | forces the sidecar now, ignoring window and switch; refused while live trading is on |
| `Cached` | starts from the token already on disk, **spends no consent** |

**A token refreshes every morning, not when it expires.** `DhanSession` records `obtained_at`;
reuse happens only if minted today, or if today's window has already closed. Without that second
clause an engine starting at 10:00 would sit tokenless all day. If the window is missed the
engine does **not** log in unattended — it raises a Telegram problem once, blocks auto login with
the reason, and waits for a press.

Reproducing a headed run:

```sh
cd sidecar && PORT=8090 ADDRESS=127.0.0.1 DHAN_BROWSER_HEADED=true \
  DHAN_BROWSER_SLOW_MO_MS=400 node server.mjs      # window appears per request, not at boot
# consent: POST https://auth.dhan.co/app/generate-consent?client_id=$DHAN_CLIENT_ID
#          headers app_id / app_secret; take consentAppId
# TOTP:    ./target/debug/blackbox_trage --totp     # fetch it LAST, 30 s window
# POST http://127.0.0.1:8090/login with consentUrl, redirectUrl, accountId, totp, pin
```

Headed Playwright wants `chromium-1243` in `~/.cache/ms-playwright`; the cache held only
`chromium_headless_shell-1243`, which is exactly why headless always worked and headed failed.
`npx --yes playwright@1.63.0 install chromium` inside `sidecar/`.

### Why a headed run ends on an error page

Chrome shows "this site can't be reached" for `/dhan/callback`. **That screen is the success.**
`login.mjs` matches the redirect and calls `route.abort()` (default `net::ERR_FAILED`) in the
same callback where it stores the token. Not a dead backend: the live route answers in 0.1 s with
409 and the engine's own wording, `No Dhan login is in progress`.

`callback::begin()` runs **before** the automated/manual branch, so the gate is armed either way.
It never fires in the automated path because the in-browser abort beats it. It stays armed as the
in-attempt fallback: if `browser::drive` fails, the code falls through to `candidates.recv()` on
the same deadline, so a human can finish that attempt without spending another consent.

### Operator actions outstanding

1. **Populate `data/market/holidays.txt`** from NSE's list. `/app/data` has no `market/`, so the
   calendar is weekends-only and a holiday reads as a trading day.
2. **Rotate the Google OAuth client secret**, exposed in screenshots during setup.
3. **Decide whether `.kiro/settings/mcp.json` is committed.** Untracked, carries `$HOME` paths.
4. Optional: sample `docker stats bb-login` during a real login. `mem_limit` is 512 MiB, sized
   from a 167 MiB *fixture* peak; the box has ~435 MiB of 930 MiB free. Above ~350 MiB needs a look.

---

## 1. What this is

A **box-spread arbitrage engine** for Indian index options on **Dhan (DhanHQ v2)** — auth,
instrument master, live feed, eventually orders. The name is a pun: black box arbi*trage*.

A Long Box buys a guaranteed payoff: buy ITM CE + sell OTM CE + buy ITM PE + sell OTM PE at two
strikes. At expiry it is worth exactly the strike width `W`, so
`gross edge = (W − long_debit) × quantity`.

Two flaws carried from the older Zerodha Kite implementation, still unresolved: debit is compared
against **undiscounted** `W`, so over ~28 DTE part of the "edge" is financing carry and the
correct comparison is `PV(W)`; and **margin is the real bottleneck**, needing a margin cache,
ranking on `expected_net / margin`, and peak-concurrent-margin accounting.

`docs/Yes this screenshot is.md` describes that older Kite implementation. **None of the box
logic exists in this repo yet.**

---

## 2. Environment

| | |
|---|---|
| repo | `/home/nethunter07/Learning/1. RUST/blackbox_trage` |
| remote | `github.com/tamagami-hi/blackbox_trage`, branch `main` |
| `origin/main` | `05a65a5` — everything pushed, nothing outstanding |
| live | `0.1.1-dev.119.g05a65a5b7`, level with main, four containers up |
| src | 44 Rust files, 6,532 lines; 27 test files |
| console | `ui/src` 27 files, `ui/tests` 13 files |
| tests | **163 Rust, 65 console**, all passing |
| lint | 0 build warnings, 0 clippy warnings under `-D warnings`, no `allow` attributes |
| rust | 1.98.0, edition 2024 |
| fmt | `cargo fmt --check` clean; format freely |

`.env` is operator-owned, mode 600, **18 keys in both copies**. The Postgres password is 48 hex
chars and appears twice — in `POSTGRES_PASSWORD` and inside `DATABASE_URL` — because Postgres
reads the parts and the engine parses a URL. If they drift the engine reports `Unreachable` while
the database is healthy.

**Two precedence traps pointing opposite ways.** Every `.env` variable is exported in the working
shell and `dotenv` does not override an already-set variable, so a test of `.env` parsing proves
only that the shell is populated. An *empty* exported variable is worst: it passes `env::var` and
fails later in decoding, looking like a parsing bug. Conversely **`env -u VAR` does not unset the
variable for the process** — it clears it from the inherited environment, which is precisely what
*enables* dotenv to populate it from `.env`.

**Build tuning.** `.cargo/config.toml` pins `-C target-cpu=x86-64-v3`; `[profile.release]` has
`lto = "fat"`, `codegen-units = 1`, `strip = "debuginfo"`. The build host is not the run host, so
`native` is wrong in both directions — the workstation lacks AVX-512 the Xeon has, and the
best-value resize candidates are AMD, where a `cascadelake` binary would SIGILL. `x86-64-v3` is a
portable level supported by both. `export.sh` gates on all three pieces including `COPY .cargo`,
because a lost optimisation ships silently rather than failing. `panic = "abort"` is deliberately
**not** set: it would contradict the property that the HTTP server starts before authentication
and never dies with it.

---

## 3. Architecture

**The module tree lives in `ARCHITECTURE_BUILT.md` §2.3.** It was duplicated here and the copy
deleted rather than maintained. What this section adds is what a tree cannot express.

**Deleted, do not recover:** `src/access_token/`, `dhan_auth.rs`, `AuthMode`, `select_mode`,
`plan.rs`, `chain.rs`, `src/notify/` (now `src/telegram/`), and `dhan_oauth/window.rs` +
`instruments/trading_day.rs` (both absorbed by `market/clock.rs`, so two copies cannot disagree
about the date).

**Never created, and the plan asked for each:** `storage/settings.rs`, `flowchart/Node.tsx`,
`flowchart/Edge.tsx`, `components/Facts.tsx`, `components/Switch.tsx`. Every one would have been
an abstraction with a single user. Do not reintroduce them from the plan.

### Auth — one path

Dhan's OAuth consent flow only. The variable is who drives the browser, an actor not a mode.
`DHAN_AUTH_MODE`, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`, `DHAN_ACCESS_TOKEN` are gone.

The callback arrives on **the engine's own listener** at the path from `DHAN_REDIRECT_URL`; port
8787 is gone. Because the route is public it validates before consuming, refuses a malformed
callback without ending the login, and caps attempts at 20.

TOTP is computed in-process from `DHAN_TOTP_SECRET`, verified against RFC 6238 vectors. The form
takes **phone → TOTP → PIN**; because the code sits in the middle, the engine waits for a fresh
30-second window before invoking the browser step.

### Server

axum on `0.0.0.0:8081`. It binds `0.0.0.0` **inside its container namespace** — Caddy reaches it
as `engine:8081`, so binding loopback would break the edge. The host publish is `127.0.0.1` only.

| route | meaning |
|---|---|
| `/health` | liveness — always 200 while serving |
| `/ready` | readiness — 503 with a `reasons` array until the feed is usable |
| `/api/state` | the JSON snapshot every consumer reads |
| `/api/stream` | SSE envelope; 1 s heartbeat races `receiver.changed()` so it cannot go stale |
| `/api/dhan/login` | POST, manual drive |
| `/api/dhan/login/automated` | POST, forces the sidecar |
| `/api/dhan/login/cached` | POST, starts from the cached token, no consent |
| `/api/control/<switch>` | POST `{"value":bool}` — 200, 400, 404, or 409 |
| `/api/activity` | journalled days; `?day=YYYY-MM-DD` for one day |
| `/dhan/callback` | OAuth callback, path from `DHAN_REDIRECT_URL` |
| `/dhan/order-updates` | POST, journals postbacks verbatim |
| `/robots.txt` | disallows everything, naming ten AI crawlers |
| anything else | `ui/dist`, falling back to `index.html` |

**The HTTP server starts before authentication and never dies with it.** The deploy gate must use
`/health`, not `/ready`.

A login request interrupts a connected feed: the main loop races `cycle()` against
`wait_for_login_request()`, so a console press no longer sits queued until the feed drops.

---

## 4. Subscription model — built

```
215 spots          (5 index + 210 NSE F&O stocks)     IDX_I + NSE_EQ
4,730 option legs  (215 chains x 11 strikes x CE/PE)  NSE_FNO, front expiry
4,945 total        51 messages, 1 of 5 connections, 55 spare
```

Strike eligibility is **paired AND on-scheme** (`ARCHITECTURE_PLAN.md` §2.2). On-scheme groups on
`strike.rem_euclid(modal_gap)` and keeps the **largest remainder class** — deliberately not
`strike % step == 0`, because an adjusted ladder can outnumber the clean one and the modulo test
then keeps the wrong half. Real cases: `ULTRACEMCO` carries a parallel ladder at remainder 60,
`HINDPETRO` at 0.75, which no exchange lists.

At a ladder edge the window **truncates rather than sliding**, because a box needs strikes both
sides of ATM. No chain truncates in practice: all 215 yield the full 22 legs.

**Audited against the live master and an independent reimplementation.** Across 215 chains: no
spot outside its own ladder, no chain with fewer than 5 strikes a side, worst `|atm − spot|` is
**0.50 strike steps** — the arithmetic maximum for nearest-listed-strike.

The assembled universe is guarded against `MAX_PER_CONNECTION`. 55 spare absorbs two new F&O
names; a third exceeds 5,000 and needs a second socket that does not exist, so it blocks
`option subscribe` and alerts rather than reporting a universe it cannot send.

One underlying is excluded by name in `EXCLUDED_UNDERLYINGS` and is **not** counted as a
resolution failure — an exclusion is a decision, not a miss.

Retention: instrument masters 7 days, subscription lists 14. Masters are ~34 MiB/day, lists
~316 KiB. The engine prunes after each morning download; the deploy prunes as a backstop with
`keep_instrument_masters` kept equal to the engine's window.

`cargo run -- --catalog` rebuilds and prints this without authenticating. Numbers drift daily.

---

## 5. Dhan protocol — verified reference

Kept because the **subscribe layer and packet decoding are reserved by the operator.** A decoder
was written and deleted at their request.

```
wss://api-feed.dhan.co?version=2&token=<access_token>&clientId=<client_id>&authType=2
```

Four params. **No `api_key`, no `api_secret`** — confirmed empirically, `HTTP 101` observed
passing only client id and token.

```json
{ "RequestCode": 15, "InstrumentCount": 2,
  "InstrumentList": [ { "ExchangeSegment": "NSE_FNO", "SecurityId": "65461" } ] }
```

**Request codes:** 11 connect, 12 disconnect, 15/16 Ticker, 17/18 Quote, 21/22 Full, 23/24 depth.
**Response codes:** 1 Index, 2 Ticker, 4 Quote, 5 OI, 6 PrevClose, 7 MarketStatus, 8 Full,
50 Disconnect.

Binary, **little endian**. 8-byte header: code `u8`, message length `i16`, segment `u8`, security
id `i32`. The length field exists because **several packets arrive in one frame** — walk the
buffer, do not decode once.

| packet | bytes | payload |
|---|---|---|
| Ticker (2) | 16 | LTP f32, LTT i32 |
| OI (5) | 12 | OI i32 |
| PrevClose (6) | 16 | close f32, prev OI i32 |
| Quote (4) | 50 | LTP, LTQ i16, LTT, ATP, volume, total sell/buy, O/C/H/L |
| Full (8) | 162 | Quote fields + OI + OI high/low + O/C/H/L + **5×20-byte depth** |
| Disconnect (50) | 10 | reason code i16 |

Depth entry (20 bytes): bid qty i32, ask qty i32, bid orders i16, ask orders i16, bid price f32,
ask price f32.

**Segment codes** (byte 3) — 6 is unassigned, so it is a lookup table not an ordinal:
`IDX_I 0, NSE_EQ 1, NSE_FNO 2, NSE_CURRENCY 3, BSE_EQ 4, MCX_COMM 5, BSE_CURRENCY 7, BSE_FNO 8`.
`code()`/`from_code()` were deleted as dead — restore with a test when the decoder is built.

**Limits.** Market feed: 100 per message, 5,000 per connection, 5 connections (= 25,000).
20-level depth: 50 and 50. Server pings every 10 s and the client must pong; **40 s of silence
closes the connection**, which is where `FEED_SILENCE_LIMIT_MS` comes from.

Dhan support states the feed is **not tick-by-tick**: event-based snapshots delivered
second-by-second, only during market hours. So a publish interval below 250 ms buys nothing, and
**quotes can be a second stale** — material for a box whose edge is a few rupees against a width.

**Orders.** Only `Content-Type` and `access-token`, with `dhanClientId` in the body. No api_key.
Placement **requires static IP whitelisting**, already configured; two addresses, six-day reset.

### Market quote REST — used for the spot bootstrap

```
POST https://api.dhan.co/v2/marketfeed/ltp
headers: access-token, client-id, Content-Type: application/json
body:    { "IDX_I": [13,25,27], "NSE_EQ": [11536] }
reply:   { "data": { "NSE_EQ": { "11536": { "last_price": 4520 } } }, "status": "success" }
```

**1000 instruments per request, 1 per second.** Siblings `/marketfeed/ohlc` and `/marketfeed/quote`
exist; the latter carries full depth, OI and volume. Measured: 215 instruments in 23 ms.

Deliberately **not** used for the option legs — 4,730 is 5 calls and 5 seconds a cycle, and touch
bid/ask exists only in the Full packet. Documented caps: `Data 5/s 100,000/day · Quote 1/s
unlimited · Non-trading 20/s unlimited`.

**No 20-level depth.** Box pricing needs level-1 touch bid/ask, which the Full packet already
carries. 20-level caps at 50 per connection, so 4,730 legs would need 95 against a ceiling of 5.
**Feed plan: spots in Ticker, option legs in Full.**

---

## 6. Deployment and the edge

`ssh algo_engine` → `ubuntu@ip-172-31-8-30`, **43.204.232.197**, `ap-south-1b`, `t3.micro`,
2 vCPU, **908 MiB RAM + 4 GiB swap**, 23 GB disk, Ubuntu 26.04.1, passwordless sudo.

Mumbai matters: a US region adds ~200 ms. **908 MiB cannot release-build this tree**, and with
`lto = "fat"` it is further out of reach — which is why the VPS never compiles and never holds
source.

```
export.sh          BUILD  here     docker build, docker save | gzip, bundle + manifest
deploy.sh          SHIP   here     validate, preflight, rsync, invoke remote script
<stack>_deploy.sh  RUN    the VPS  every docker command lives here
provision.sh       once per host   creates the tree from the contract
status.sh          read-only       local vs live
rollback.sh        wrapper         invokes the VPS-native rollback
```

`stacks/algo_engine/paths.json` is the **sole path authority**. rsync uses `--checksum` and **no
`--delete`**, which is what makes `.env` and the Origin CA pair safe to leave there. `deploy.sh`
closes with a `7/7 RESOURCES` section, printed even on failure exits.

**Never deploy unilaterally.** The operator runs deployment with you, not for you.

```
live version   0.1.1-dev.119.g05a65a5b7   active, level with main
containers     bb-engine, bb-web, bb-login, bb-postgres all up (postgres healthy)
/health        {"alive":true,"profile":"release","phase":"feed_connected"}
pipeline       8 of 10 done; option subscribe and trading engine blocked by design
universe       4,945 in 51 messages, 55 spare
feed           connected, 0 frames, 0 bytes, 0 on the wire
storage        activity journal ok; database "ready", 9 tables, 0001_init applied
resources      RAM 435/930 MiB free · engine 13.71 MiB at 0.02% CPU · bb-postgres 3.45% idle
```

`bb-postgres` at 3.45% idle is the only non-trivial consumer and the thing that narrows any
resize margin.

**The edge.** `https://algogon.xyz` — Caddy, `www` 301s to apex, HSTS, strict CSP. Serves `web/`
statically and reverse-proxies **only** `/dhan/*`, because Dhan's servers call those and cannot
authenticate. `https://console.algogon.xyz` — console and whole API behind **Cloudflare Access**
with Google sign-in and a single-email Allow policy; verified that `/api/state` also 302s, so the
gate covers the API and bundle, not just the HTML.

Uses a **Cloudflare Origin CA certificate** (SAN `*.algogon.xyz` + apex, valid to 2041), not
ACME. Let's Encrypt cannot bootstrap a new hostname behind a proxied record under Full (strict):
Cloudflare only dials the origin over HTTPS, so the challenge cannot be delivered for a name with
no certificate yet.

**Caddy refuses to start without that pair**, which makes `bb_assert_origin_cert` load-bearing —
without it a deploy would restart `bb-web` into a dead config and take the edge down, `/dhan/*`
included. `bb-web` is restarted after `compose up` because the Caddyfile is a bind mount and
`admin off` makes `caddy reload` impossible. `encode zstd gzip` is safe in front of SSE: measured,
Caddy sends no `Content-Encoding` for `text/event-stream`.

DNS is **Cloudflare, proxied** for apex, `www` and `console`. SSL/TLS must stay **Full (strict)**.

---

## 7. Security posture

| layer | state |
|---|---|
| origin bypass | **closed** — SG 80/443 restricted to Cloudflare's 15 IPv4 ranges via prefix list `pl-0882b726aa0b855e0` |
| SSH | port 22 open to any IP by choice; `PasswordAuthentication no`, key-only, `PermitRootLogin no`, `AllowUsers ubuntu` |
| console | Cloudflare Access + Google, one email, Same Site **Lax**, binding cookie |
| containers | `no-new-privileges` on both; engine runs as uid 10001 |
| host | nginx purged, AppArmor enforcing, unattended-upgrades on |
| secrets | `.env`, `origin.key`, `origin.pem` all 0600; no Docker TCP socket |
| crawlers | apex `robots.txt` + `X-Robots-Tag`; Cloudflare AI bots Block ×3 |

Declined under README rule 3, recorded in `ea52f5b`: `read_only` and `cap_drop` on Caddy, `ufw`,
`fail2ban`, `MaxAuthTries 3`. Under key-only auth most harden a threat that cannot succeed.

**A prefix-list rule consumes `max entries` against the rule quota, not current entries** —
inbound reads 41 permission entries against a default 60. Do not raise `max entries` casually.

---

## 8. Open threads

### Reserved by the operator — do not build

**The WebSocket subscription layer and packet decoding.** §5 has everything needed. The work is
now much smaller than it was: 51 pre-built messages, no ATM logic, no sequencing, no bootstrap.

### Next, in order

1. The **subscribe layer + decoder** — the only thing between here and live data.
2. **Populate `data/market/holidays.txt`**; absent means weekends-only.
3. **Rotate the Google OAuth client secret.**
4. The operator's **other two console pages**, which they are designing.
5. The **empirical market-open guard** — calendar says open, no frame near 09:15, alert over
   Telegram. Specified, unbuilt, and needs a subscribed feed to mean anything.
6. The **strategy**: box enumeration, depth gate, margin, order construction, P&L.
   `ARCHITECTURE_PLAN.md` §3, with the concurrency policy in §3.1 binding on it.
7. `release_manager/tests/` shell suites and a CI workflow.

### Deferred with reasons

**Instance resize.** Load 0.00, CPU steal 0.078%, no OOM in days — the box is idle, so there is
no CPU case. Chromium's peak is measured at 167 MiB, not the 300–500 MB assumed. Postgres wanting
120–200 MiB is what narrows the margin; the measurement that decides it is peak RSS with Postgres
and a login running together. **Elastic IP is required first**, because stop/start discards
`43.204.232.197`, referenced by two Cloudflare A records, `~/.ssh/config` and Dhan's whitelist.

**The hot `.bin` append log** — designed in full, not written, because the trade records it would
carry do not exist and a writer with no caller is dead code.

Also deferred: `cloudflared` instead of SG ranges, rayon, `PV(W)` versus undiscounted `W`, the
margin cache, inbound Telegram, `overflow-checks` in release.

### Latent risks, currently zero occurrences

- `parse_lot_size` returns `0` on unparseable input rather than skipping the row. A zero lot size
  would silently produce zero-quantity orders once execution exists.
- `last_prices` **bails** above 1,000 instruments instead of chunking. Fine at 215.
- The quote cap is 1/second and one call happens per cycle; rapid cycle restarts could put two
  within a second and earn a 429.
- A partial spot poll still builds the band from what priced. Reported via `BandReport.unpriced`,
  not fatal — halting a day because one stock is untradeable seemed worse.

---

## 9. Corrections worth not re-litigating

- **Spot resolution must not trust names.** `CHOLAFIN` resolved to `19257` and `MOTHERSON` to
  `25510`, both **series D1 debentures** with ISINs carrying the `08` debt marker, which Dhan
  quotes at zero forever. Their equity twins are `685` and `4204`. Both CHOLAFIN rows carry the
  *identical* `SYMBOL_NAME`, and the master's `EQUITY` bucket holds 4,316 government bonds, so
  417 NSE equity symbol names map to more than one security id. Stocks now resolve by
  `UNDERLYING_SECURITY_ID` off their own option rows — present and unique for all 210. The name
  fallback prefers series `EQ`.
- **`UNDERLYING_SECURITY_ID` is authoritative for stocks and wrong for indices.** `BANKNIFTY` →
  `26009` addresses no `INDEX` row, and `BANKEX` → `12` collides with "NIFTY ALPHA 50". Indices
  keep name matching, which is unambiguous there — one exact candidate each.
- **`feed.subscribed` is wire state, not intent.** It reported 3,171 beside 0 frames and 0 bytes
  because `set_catalog` wrote catalog intent into a field named `subscribed`. That one number made
  "are we receiving data?" ambiguous three separate times.
- **Writes that feed a later stage must be atomic.** The 34 MiB instrument master used a plain
  write, so an interrupted transfer left a file `try_exists` accepted and the parser read short —
  silently shrinking the universe, since it only bails at *zero* options. Now tempfile + fsync +
  atomic persist with a 1 MiB floor, matching the session file.
- **`ConsentResponse.consent_status` maps to `consentAppStatus`**, not `consentStatus`.
- **A Rust test file at the top level of `tests/` becomes its own integration-test crate.** Cargo
  auto-discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper.
- **`SystemTime` binds to Postgres `TIMESTAMP`, not `DATE`.** A `DATE` column wants `time::Date`
  under `tokio-postgres`'s `with-time-0_3`; without it every bind fails with
  `error serializing parameter 0`.
- **`axum::extract::Query` needs the `query` feature**, which is not enabled. `RawQuery` plus a
  small helper avoids pulling it in for one endpoint.
- **The Playwright image ships browsers but not the `playwright` npm package**, and `NODE_PATH`
  does not apply to ESM imports — so neither the obvious import nor the obvious fix works.
- **`pkill -f` matching a pattern that also appears in the agent's own command line kills the
  agent's shell.** Use `[p]attern`.
- **Cloudflare Access Same Site must be Lax, never Strict.** Strict locked the operator out
  entirely. `CF_Authorization` is issued on `console.algogon.xyz`, and the return hop from the
  team domain is cross-site, so the browser withholds it. Binding Cookie was suspected and
  exonerated — it stays on. After any cookie change, clear cookies for `algogon.xyz` *and* the
  team domain before retesting.
- **Cloudflare's Browser Cache TTL overrides origin `Cache-Control`.** It was 4 hours, so Caddy's
  `no-cache` never reached browsers and a stale `style.css` looked exactly like a broken build.
  Now **Respect Existing Headers**.
- **The Cloudflare dashboard SPA will not paint its content pane in a CDP-opened tab.** Use the
  API instead; where a click is unavoidable dispatch `.click()` in page context.

---

## 10. Environment notes

Browser automation lives outside the repo at `~/.local/share/bbt-console-setup/` — a CDP-driven
Chromium on port 9222 with a profile signed into Cloudflare, AWS (`rahu1kumar`, 580983240483),
Google Cloud and Telegram Web. Launch with
`chromium --remote-debugging-port=9222 --user-data-dir=<profile>` via `setsid`, connect with
`chromium.connectOverCDP`. A separate Playwright MCP profile lives at
`~/.cache/kiro-playwright/blackbox-profile` and needs Google Chrome installed, because
Playwright MCP defaults `channel = "chrome"`.

Telegram: bot `@BLACKBOX_ALGO_BOT` (id `8843644590`) in supergroup `AAA_GON`, chat id
`-1004392895692`, delivery verified end to end. Cloudflare team domain
`snowy-bird-5da5.cloudflareaccess.com`, account `0091c287e0bc94f858f107b82ebd4b9d`.

`.kiro/settings/` is **write-denied to the agent**.
