# Session handoff — 2026-09-20

State, decisions and open threads for `blackbox_trage`. Written to resume in a new session
without losing context. Supersedes all earlier handoffs.

**Read this first, then `ARCHITECTURE_BUILT.md`, `ARCHITECTURE_PLAN.md`, `PROGRESS.md`, and
`git log origin/main..HEAD` with full bodies.** Skip `ARBITRAGE_ALGO.md` unless asked.

---

## 0. Where progress actually stops

**The automated login works against the real Dhan page. That was the last assumption that
could have invalidated the design, and it held.**

Verified 2026-09-20 14:19 IST, driving the sidecar exactly as the VPS will (`server.mjs` →
`runLogin`) but headed, with the operator watching. Chrome opened
`auth.dhan.co/login/consentApp-login`, walked accountId → TOTP → PIN → authorise, and the route
interceptor caught `tokenId` at the redirect. **33 s wall clock at `slowMo=400`**, so unattended
and unthrottled it sits comfortably inside the 08:00–08:30 window. The tokenId then exchanged
through `consumeApp-consent` for a 402-character access token expiring `2026-09-21T14:19:21` —
the whole chain, not merely a tokenId appearing.

No anti-bot challenge, no CAPTCHA, no device check. `login.mjs` needed no page-specific
selectors: the generic "fill the empty visible inputs, click the first plausible button" walk
handles Dhan's real form, including its one-character-per-box TOTP split.

Reproducing it:

```sh
cd sidecar && PORT=8090 ADDRESS=127.0.0.1 DHAN_BROWSER_HEADED=true \
  DHAN_BROWSER_SLOW_MO_MS=400 node server.mjs      # window appears per request, not at boot
# mint consent: POST https://auth.dhan.co/app/generate-consent?client_id=$DHAN_CLIENT_ID
#   headers app_id / app_secret; take consentAppId
# TOTP: ./target/debug/blackbox_trage --totp        # fetch it LAST, 30 s window
# POST http://127.0.0.1:8090/login with
#   consentUrl https://auth.dhan.co/login/consentApp-login?consentAppId=<id>
#   redirectUrl $DHAN_REDIRECT_URL, accountId, totp, pin
```

Two traps that cost time. Headed Playwright wants `chromium-1243` in `~/.cache/ms-playwright`
and the cache held only `chromium_headless_shell-1243` — precisely why headless always worked
and headed failed; `npx --yes playwright@1.63.0 install chromium` inside `sidecar/` fixes it.
And `ConsentResponse.consent_status` maps to `consentAppStatus`, not `consentStatus`. Each
attempt spends one of the 25 daily consents.

### The callback route, and why a headed run ends on an error page

A headed run ends with Chrome showing "this site can't be reached" for
`https://algogon.xyz/dhan/callback`. **That screen is the success, not a fault.** `login.mjs`
matches the redirect on its route interceptor and calls `route.abort()`, which defaults to
`net::ERR_FAILED`, in the same callback where it stores the token. The browser is painting an
abort the sidecar caused deliberately.

It is not a dead backend, and that is measured rather than assumed: the live route answers in
0.1 s with HTTP 409 and the engine's own wording, `No Dhan login is in progress`, so Caddy is
proxying `/dhan/*` and the handler is running. A down engine would give a 502 from Caddy or no
connection at all. It reads 409 rather than 200 only because driving the sidecar by hand with
curl opens no gate.

**Correction to the first version of this section, which claimed the route is not served during
an automated login.** It is. `callback::begin()` runs in `interactive_login` *before* the
automated/manual branch, so the gate is armed for the whole attempt either way. The callback
simply never gets the chance, because the abort happens inside the browser first.

The gate stays armed on purpose: it is the in-attempt fallback. If `browser::drive` fails, the
code logs it and falls through to the same `candidates.recv()` loop on the same deadline, so the
consent URL published to the console lets a human finish that attempt by hand without spending
another of the 25 daily consents. One gate, one deadline, automation first and a person second.

So the edge is not in the path of a successful automated login, but it **is** in the path of that
fallback — the earlier "no dependency on Caddy, DNS or Cloudflare" line overstated it.

### Confirmed working on the live box

`0.1.1-dev.99.ge9133d9d0`, all four containers up. The two bugs fixed this session are
verified in production: `database: "ready"` with 9 tables and `0001_init` applied (was
`unreachable` with 0 tables), and the SSE heartbeat gives 6 frames in 6 s on an idle engine
with uptime advancing. Cost is negligible: engine 13.71 MiB at 0.02% CPU, 435 MiB of 930 MiB
available, swap barely touched. `bb-postgres` idles at 3.45% CPU, the only non-trivial
consumer and the thing that narrows any resize margin.

### Operator actions outstanding

0. **First, press "Start a fresh login" on the console.** This needs no `.env` change and no
   restart. `POST /api/dhan/login` wakes `wait_or_request` out of its sleep-until-08:00, so the
   window does not apply — and that branch is reached even when the automatic five-a-day budget
   is spent, so only Dhan's 25/day consent cap binds. Automation resolves to `None`, which is
   recorded as `stage_blocked(AutoLogin, …)` rather than an error, and the deadline becomes
   `LOGIN_TIMEOUT` of 300 s instead of the automated 200 s. Complete phone → TOTP → PIN inside
   that; the code sits in the middle of the form, so start before fetching it.
   The point is isolation. Manual auth is already proven, so this tests **only** the production
   downstream chain — instrument master download, universe build, feed connect, pipeline — none
   of which has ever run on that box: `/app/data` holds `activity/`, `execution/` and
   `settings.json` and no `sessions/` at all. Get that working first and step 1 then tests
   nothing but the sidecar. Do both at once and a failure does not say which half broke.
1. `DHAN_BROWSER_URL` is present but **empty** in the VPS `.env`, and it is the only empty key of
   the eighteen. The headed test it was waiting on has passed, so this is the next step — but
   **run the VPS sidecar test first, by POSTing `bb-login` directly from inside the box**, the
   same call as above. Setting the variable only arms the engine's 08:00–08:30 window, so a
   failure would not surface until the next morning and would not distinguish a sidecar fault
   from a scheduler one. Then set it to `http://login:8090/login`.
   Sample `docker stats bb-login` during that run: `mem_limit` is 512 MiB, sized from a 167 MiB
   *fixture* peak, and the real page is an SPA. The box has ~435 MiB of 930 MiB free, so this is
   the first time the limit meets real pressure. A peak above ~350 MiB means it needs revisiting.
   The VPS runs `mcr.microsoft.com/playwright:v1.63.0-noble`, the same 1.63.0 proven above, and
   the image ships its own browsers, so there is no version skew to worry about.
   **The variable is only half the gate.** `interactive_login` also requires the
   `broker automated login` switch, which is `false` by default in `Settings`, and `availability()`
   reports the switch unavailable while `DHAN_BROWSER_URL` is empty. So: set the variable, restart
   the engine so Docker re-reads `env_file`, then flip the switch in the console. Setting the
   variable alone changes nothing.
2. Populate `data/market/holidays.txt` from NSE's list; absent means weekends-only, so a
   holiday currently reads as a trading day.
3. Rotate the Google OAuth client secret, exposed in screenshots during setup.
4. Decide whether `.kiro/settings/mcp.json` is committed. It is untracked and carries
   absolute paths including `$HOME`.

### Nothing is blocked on code

Phases 9–14 landed on 2026-09-20 — market calendar and session module, the ten-stage pipeline,
latency and limit metrics, five control switches, the activity journal and Postgres, and the
Engine Master Control console page. `ARCHITECTURE_BUILT.md` §9–§14 carries the reasoning.

Also closed on 2026-09-20: the Postgres credentials were added to both `.env` files with
authorisation and the stack deployed; the `database: unreachable` startup race — the engine beat
Docker's DNS and `migrate()` ran once before the loop, so it never retried — is fixed by
`ensure_schema()` retried every cycle and verified live; and the login automation above is proven
against the real page, retiring the "proven only against a four-step fixture" caveat that three
earlier handoffs carried.

What is left is **the operator actions above, then the strategy itself.**

### Login timing — decided, no longer an open question

Earlier handoffs carried this as an unresolved design question. It is resolved: **the engine
owns login timing**, gated on the window, rather than a second scheduler driving it.
Automatic logins run only inside 08:00–08:30 IST, capped at **5 per IST day**, then alert over
Telegram. Login retry has its own limit separate from the feed backoff — the shared-backoff
version would have run **~144 logins a day** against a design specifying one, which is loud to
Dhan's anti-bot and a few hundred TOTP submissions. `ARCHITECTURE_BUILT.md` §3.6.

Randomised start was deliberately **not** built: five attempts spread across thirty minutes
already has no fixed second, so a clock-derived RNG is machinery for a property continuous retry
already provides.

### Dhan login — the 401 correction, worth keeping

**Correction to every handoff before 2026-09-19.** They said
`auth.dhan.co/app/generate-consent` answers HTTP 401 and blocks all logins, automated *and*
manual, and blamed stale `app_id` / `app_secret`. All of that was wrong and the credentials never
needed re-copying. Consent minting succeeds — the live log issues a fresh `consentAppId` on
every cycle — and the full round trip works when a human drives it. There is a completed round
trip on record: `data/sessions/dhan_oauth.json`, written `2026-09-17 23:04` with a 24-hour
`expires_at`.

That misdiagnosis survived three documents. It also took the WebSocket-reset theory with it: the
resets were blamed on a revoked app, and with the 401 disproven they are unexplained again.

**To get a token right now without the sidecar:** press "Start a fresh login" on the console,
open the consent link within five minutes, complete phone → TOTP → PIN. `cargo run -- --totp`
prints the code. That yields a 24-hour token immediately.

---

## 1. What this is

A **box-spread arbitrage engine** for Indian index options, using **Dhan (DhanHQ v2)** for
authentication, the instrument master, the live feed and eventually order placement. The
name is a pun: black box arbi*trage*.

A Long Box buys a guaranteed payoff: buy ITM CE + sell OTM CE + buy ITM PE + sell OTM PE at
two strikes. At expiry it is worth exactly the strike width `W` regardless of spot, so
`gross edge = (W − long_debit) × quantity`.

Two caveats, still unresolved:

- Debit is compared against **undiscounted** `W`. Over ~28 DTE part of the "edge" is
  ordinary financing carry. The correct comparison is `PV(W)`.
- **Margin is the real bottleneck.** Needs a margin cache, ranking on
  `expected_net / margin`, and peak-concurrent-margin accounting.

`docs/Yes this screenshot is.md` describes a **different, older Zerodha Kite
implementation**. This Rust project is the port target; **none of the Box logic exists
here yet.**

---

## 2. Environment

| | |
|---|---|
| repo | `/home/nethunter07/Learning/1. RUST/blackbox_trage` |
| remote | `github.com/tamagami-hi/blackbox_trage`, branch `main` |
| `origin/main` | `e9133d9` — **everything is pushed**, nothing outstanding locally |
| live | `0.1.1-dev.87.g90951c43b`, all four containers up. **Well behind main**: the Postgres retry fix, the deploy resource report, the console redesign and the SSE heartbeat are all committed and none are on the box |
| src | 41 Rust files, 5,501 lines; 23 test files |
| console | `ui/src` 27 files, `ui/tests` 13 files |
| tests | **138 Rust, 57 console**, all passing |
| lint | **0 clippy warnings** under `-D warnings`, no `allow` attributes |
| rust | 1.98.0, edition 2024 |
| known gap | none. `cargo fmt --check` is **clean**. The eight files that carried drift were formatted by the operator running `cargo fmt` on 2026-09-20, and the reflows landed as their own `style:` commit (`165985f`) so they did not contaminate the functional diffs. The earlier standing instruction to leave that drift alone is retired; format freely |

`.env` is operator-owned, mode 600, and **both copies now declare the same 18 keys**. The VPS
copy gained `POSTGRES_DB`, `POSTGRES_USER`, `POSTGRES_PASSWORD`, `DATABASE_URL` and
`DHAN_BROWSER_URL` on 2026-09-20 with explicit authorisation. The Postgres password is 48 hex
chars generated on the VPS and appears twice — in `POSTGRES_PASSWORD` and inside `DATABASE_URL`
— because Postgres reads the parts and the engine parses a URL. If those drift the engine
reports `Unreachable` while the database is healthy.

`DHAN_BROWSER_URL` is present but **empty**, which the engine reads as automation off. The
ready-to-use value is in a comment beside it.

**Two precedence traps, and they point opposite ways.** Every `.env` variable is exported in the
working shell, and `dotenv` does not override an already-set variable — so a test of `.env`
parsing proves only that the shell is populated. An *empty* exported variable is worst: it
passes `env::var` and fails later in decoding, so it looks like a parsing bug rather than
precedence. The reverse also bites: **`env -u DHAN_API_KEY` does not unset the variable for the
process**, it clears it from the inherited environment, which is precisely what *enables* dotenv
to populate it from `.env`.

### Build tuning

`.cargo/config.toml` pins `-C target-cpu=x86-64-v3`, and `Cargo.toml` carries
`[profile.release]` with `lto = "fat"`, `codegen-units = 1`, `strip = "debuginfo"`.

**The build host is not the run host** — images are compiled on the workstation and shipped
as tarballs, so `target-cpu=native` is wrong in both directions:

```
run host    Xeon Platinum 8259CL   avx512f/vl/bw/dq, avx2, bmi2, fma
build host  Core Ultra 7 155H      avx2 yes, avx512f NO
```

`x86-64-v3` was chosen over `cascadelake` because it is a portable microarchitecture
*level* supported by Cascade Lake **and every AMD Zen**, and the best-value resize
candidates (`t3a.large`, `c6a.xlarge`) are AMD — a `cascadelake` binary would SIGILL there.
`export.sh` gates on all three pieces being wired, including `COPY .cargo` in the
Dockerfile, because a lost optimisation is not a build failure: it ships silently.

`panic = "abort"` is deliberately **not** set — it would contradict the documented property
that the HTTP server starts before authentication and never dies with it.

---

## 3. Conventions — hard rules

From `README.md`:

1. **No comments in source.** Rust *and* TypeScript. The exception is shell and config
   under `release_manager/`, where safety gates encode expensive-to-rediscover reasons.
2. **Tests only for sensitive areas** — auth, money/quantity/strike arithmetic, order
   paths, live-versus-stale detection. Tests live in `tests/` and `ui/tests/`, never beside
   the code.
3. **Plain simple code.** No hardening for threat models that do not apply. This rule has
   teeth: five specific hardening measures were declined under it (§8).
4. **No leftover code.** No `allow(dead_code)`. Extends to config — an unused key was
   removed from `paths.json` for this reason.
5. `.env` is **operator-owned.** Edit it directly only when the operator says so.
6. **The commit message is the log.**

---

## 4. Architecture

**The module tree lives in `ARCHITECTURE_BUILT.md` §2.3.** It was duplicated here and the copy
was deleted rather than maintained — two trees describing one repository is how a stale one
survives, and the built file is where a reader looking for structure will go first.

What this section adds instead is the part a tree cannot express: what used to be here.

**Deleted, do not recover:** `src/access_token/`, `dhan_auth.rs`, `AuthMode`, `select_mode`,
`plan.rs`, `chain.rs`, `src/notify/` (now `src/telegram/`), and
`dhan_oauth/window.rs` + `instruments/trading_day.rs` (both absorbed by `market/clock.rs`, so
two copies cannot disagree about the date). The strike window will be **rewritten against
`Catalog`**.

**Never created, and the plan asked for each:** `storage/settings.rs`, `flowchart/Node.tsx`,
`flowchart/Edge.tsx`, `components/Facts.tsx`, `components/Switch.tsx`,
`panels/TradingEngine.tsx`. Every one would have been an abstraction with a single user.
Reasoning in `ARCHITECTURE_BUILT.md` §2.3 — do not reintroduce them from the plan, which no
longer mentions them.

### Auth — one path

One path only: Dhan's OAuth consent flow. The only variable is who drives the browser, an
actor not a mode. `DHAN_AUTH_MODE`, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE` and
`DHAN_ACCESS_TOKEN` are gone.

The callback arrives on **the engine's own listener** at the path from `DHAN_REDIRECT_URL`;
port 8787 is gone. Because the route is public it validates before consuming, refuses a
malformed callback without ending the login, and caps attempts at 20.

TOTP is computed in-process from `DHAN_TOTP_SECRET`, verified against RFC 6238 vectors and
cross-checked against an independent implementation — both produced `411394` in the same
window. The login form takes **phone → TOTP → PIN**; because the code is in the middle the
engine waits for a fresh 30-second window before invoking the browser step.

### Server

axum on `0.0.0.0:8081`. It binds `0.0.0.0` **inside its container namespace** — Caddy
reaches it as `engine:8081` over the compose network, so binding loopback there would break
the edge. The host publish is `127.0.0.1` only.

| route | meaning |
|---|---|
| `/health` | liveness — always 200 while serving, reports `release`/`debug` and `phase` |
| `/ready` | readiness — 503 with a `reasons` array until the feed is usable |
| `/api/state` | the JSON snapshot every consumer reads |
| `/api/stream` | SSE envelope: `sequence`, `published_at_ms`, `feed_age_ms`, `feed_silence_limit_ms`, `publish_interval_ms`, `state` |
| `/api/dhan/login` | POST, forces a login and breaks the retry backoff |
| `/api/control/<switch>` | POST `{"value":bool}` — 200, 400, 404, or 409 when the switch exists but cannot move |
| `/api/activity` | GET the list of journalled days; `?day=YYYY-MM-DD` for that day's records |
| `/dhan/callback` | OAuth callback, path from `DHAN_REDIRECT_URL` |
| `/dhan/order-updates` | POST, journals postbacks verbatim |
| `/robots.txt` | disallows everything, naming ten AI crawlers |
| anything else | `ui/dist`, falling back to `index.html` |

**The HTTP server starts before authentication and never dies with it.** The deploy gate
must use `/health`, not `/ready`. `/ready` now also reports `Reset` and `Halted` as reasons,
which are legitimately not-ready without being failures.

---

## 5. Subscription model

**Live today:** NSE-only, front expiry per underlying, spot at the top of the hierarchy.
**215 spots + 2,956 index options = 3,171 instruments**, 33 messages, 1 of 5 connections.
An underlying qualifies only if it resolves to a genuine spot instrument. NIFTYFPI was
dropped for that reason — no `INDEX` row, resolving to a futures proxy carrying basis.

**Decided but not built (Phase 1c):** 215 spots in Ticker plus a flat **±5 per side** option
window in Full across all 215 chains — **4,945 instruments, 1 connection, 55 spare.** See
`ARCHITECTURE_PLAN.md` §2. Complete front-expiry chains are 29,986 contracts, over the
25,000 account ceiling, so a strike window is the only way the universe exists.

Strike eligibility is **paired AND on-scheme**. Six chains carry a second parallel ladder
from corporate actions; `HINDPETRO`'s remainder is 0.75, which no exchange lists and only a
ratio adjustment produces.

`cargo run -- --catalog` rebuilds and prints all of this without authenticating. Numbers
drift daily — re-run rather than trusting any figure written down.

---

## 6. Dhan protocol — verified reference

Kept because the **subscribe layer and packet decoding are reserved by the operator**. A
decoder was written and deleted at their request.

### Market feed

```
wss://api-feed.dhan.co?version=2&token=<access_token>&clientId=<client_id>&authType=2
```

Four params. **No `api_key`, no `api_secret`** — confirmed empirically, `HTTP 101` observed
passing only client id and token.

### Subscribe message

```json
{ "RequestCode": 15, "InstrumentCount": 2,
  "InstrumentList": [ { "ExchangeSegment": "NSE_FNO", "SecurityId": "65461" } ] }
```

**Request codes:** 11 connect, 12 disconnect, 15/16 Ticker, 17/18 Quote, 21/22 Full,
23/24 20-level depth.
**Response codes:** 1 Index, 2 Ticker, 4 Quote, 5 OI, 6 PrevClose, 7 MarketStatus, 8 Full,
50 Disconnect.

### Binary packets — little endian

8-byte header: code `u8`, message length `i16`, segment `u8`, security id `i32`. The length
field exists so **several packets arrive in one frame** — walk the buffer, do not decode
once.

| packet | bytes | payload |
|---|---|---|
| Ticker (2) | 16 | LTP f32, LTT i32 |
| OI (5) | 12 | OI i32 |
| PrevClose (6) | 16 | close f32, prev OI i32 |
| Quote (4) | 50 | LTP, LTQ i16, LTT, ATP, volume, total sell/buy, O/C/H/L |
| Full (8) | 162 | Quote fields + OI + OI high/low + O/C/H/L + **5×20-byte depth** |
| Disconnect (50) | 10 | reason code i16 |

Depth entry (20 bytes): bid qty i32, ask qty i32, bid orders i16, ask orders i16, bid price
f32, ask price f32.

**Segment codes** (byte 3) — 6 is unassigned, so it is a lookup table not an ordinal:
`IDX_I 0, NSE_EQ 1, NSE_FNO 2, NSE_CURRENCY 3, BSE_EQ 4, MCX_COMM 5, BSE_CURRENCY 7,
BSE_FNO 8`. `code()`/`from_code()` were deleted as dead — restore with a test when the
decoder is built.

### Limits, keepalive, cadence

| | market feed | 20-level depth |
|---|---|---|
| per JSON message | 100 | 50 |
| per connection | 5,000 | 50 |
| connections per user | 5 (= 25,000) | not documented |

Server pings every 10 s; client must pong. **40 s of silence closes the connection** —
which is where `FEED_SILENCE_LIMIT_MS` comes from.

Dhan support states the feed is **not tick-by-tick**: event-based snapshot data delivered
**second-by-second**, and only **during market hours**. So a publish interval below 250 ms
buys nothing, and **quotes can be a second stale** — material for a box whose edge is a few
rupees against a width.

### Orders and entitlement

Every endpoint uses only `Content-Type` and `access-token`, with `dhanClientId` in the body.
**No api_key.** Order placement **requires static IP whitelisting**, already configured;
two addresses allowed, six-day reset. **`DH-902`** = "not subscribed to Data APIs" — socket
opens, no data.

### Decision: no 20-level depth

Box pricing needs level-1 touch bid/ask, which the **Full packet already carries**.
20-level caps at 50 per connection, so 4,730 legs would need 95 against a ceiling of 5.
**Feed plan: spots in Ticker, option legs in Full.**

---

## 7. Deployment and the edge

### VPS `algo_engine`

`ssh algo_engine` → `ubuntu@ip-172-31-8-30`, **43.204.232.197**, `ap-south-1b`, `t3.micro`,
2 vCPU, **908 MiB RAM + 4 GiB swap**, 23 GB disk (15 G free), Ubuntu 26.04.1, kernel
7.0.0-1012-aws, passwordless sudo. Instance `i-010fd8ef6af58338b`, security group
`sg-09235d5bae7dbf3c2`.

Mumbai matters: a US region adds ~200 ms, longer than the opportunities targeted. **908 MiB
cannot release-build this tree** — and with `lto = "fat"` it is further out of reach, which
is why the VPS never compiles and never holds source.

### Pipeline — `release_manager/`

```
export.sh          BUILD  here     docker build, docker save | gzip, bundle + manifest
deploy.sh          SHIP   here     validate, preflight, rsync, invoke remote script
<stack>_deploy.sh  RUN    the VPS  every docker command lives here
provision.sh       once per host   creates the tree from the contract
status.sh          read-only       local vs live
rollback.sh        wrapper         invokes the VPS-native rollback
```

`stacks/algo_engine/paths.json` is the **sole path authority**. rsync uses `--checksum` and
**no `--delete`**, which is what makes `.env` and the Origin CA pair safe to leave there.

**Never deploy unilaterally.** The operator runs deployment with you, not for you.

### Current state — deployed and clean

```
live version   0.1.1-dev.99.ge9133d9d0   active
rollbacks      tarball archives retained; four older engine images pruned, ~258 MB
containers     bb-engine, bb-web, bb-login, bb-postgres all up (postgres healthy)
/health        {"alive":true,"profile":"release","phase":"authenticating"}
storage        activity journal ok; database "ready", 9 tables, 0001_init applied
resources      RAM 435/930 MiB free · engine 13.71 MiB at 0.02% CPU · bb-postgres 3.45% idle
```

`bb-postgres` idling at 3.45% CPU is the only non-trivial consumer and the thing that narrows
any resize margin.

`deploy.sh` now closes with a `7/7 RESOURCES` section, so those figures come out of every
deploy rather than being gathered by hand. It prints before the failure exits too, because a box
out of memory or disk is exactly the failure worth measuring.

Pruning old engine images reclaimed **~258 MB, not the ~800 MB the `SIZE` column implied** —
`docker images` reports each image's full size including shared layers, so summing them
overcounts. Rollback capability was unaffected because it comes from the tarball archives, not
from images on the host.

### The edge

`https://algogon.xyz` — Caddy, automatic Let's Encrypt, `www` 301s to apex, HSTS, strict
CSP. Serves `web/` statically and reverse-proxies **only** `/dhan/*`, because Dhan's servers
call those and cannot authenticate.

`https://console.algogon.xyz` — the console and whole API, behind **Cloudflare Access** with
Google sign-in and a single-email Allow policy. Verified: `/` returns 302 to the Access
login, and `/api/state` returns 302 too — so the gate covers the API and bundle, not just
the HTML. Access is working end to end — verified through Access → Google → rendered console.

Uses a **Cloudflare Origin CA certificate** (SAN `*.algogon.xyz` + `algogon.xyz`, valid to
2041), not ACME. Let's Encrypt **cannot bootstrap a new hostname** behind a proxied record
under Full (strict): Cloudflare only dials the origin over HTTPS, so the challenge cannot be
delivered for a name with no certificate yet, and Access would intercept
`/.well-known/acme-challenge/` anyway.

**Caddy refuses to start at all without that pair** —
`open /etc/caddy/origin.pem: no such file or directory` — which makes
`bb_assert_origin_cert` load-bearing, not defensive. Without it a deploy would restart
`bb-web` into a dead config and take the whole edge down, `/dhan/*` included.

`encode zstd gzip` is safe in front of SSE: measured, Caddy sends no `Content-Encoding` for
`text/event-stream` and frames arrived 1.5 s apart with ~2 ms delay.

`bb-web` is restarted after `compose up`, because the Caddyfile is a **bind mount** and
`admin off` makes `caddy reload` impossible.

DNS is **Cloudflare, proxied** for apex, `www` and `console`. SSL/TLS must stay **Full
(strict)**.

---

## 8. Security posture

| layer | state |
|---|---|
| origin bypass | **closed** — SG 80/443 restricted to Cloudflare's 15 IPv4 ranges via prefix list `pl-0882b726aa0b855e0` |
| SSH | port 22 open to **any IP by choice**; safe because `PasswordAuthentication no`, key-only, `PermitRootLogin no`, `AllowUsers ubuntu`, `LoginGraceTime 30` |
| console | Cloudflare Access + Google, one explicit email, Same Site **Lax**, binding cookie |
| containers | `no-new-privileges` on both; engine runs as uid 10001 |
| host | nginx **purged**, AppArmor enforcing 108 profiles, unattended-upgrades on, 0 pending security updates |
| secrets | `.env`, `origin.key`, `origin.pem` all 0600; `docker.sock` `root:docker`, no TCP socket |
| crawlers | apex `robots.txt` + `X-Robots-Tag` on every response; Cloudflare AI bots Block ×3, Bot Preference Sync **off** |

Declined under README rule 3, recorded in `ea52f5b`: `read_only` and `cap_drop` on Caddy,
`ufw`, `fail2ban`, `MaxAuthTries 3`. Under key-only auth most harden a threat that cannot
succeed.

**A prefix-list rule consumes `max entries` against the rule quota, not current entries** —
inbound reads 41 permission entries (20 × 2 ports + 1 SSH) against a default 60. Do not
raise `max entries` casually.

**Still outstanding:** rotate the Google OAuth client secret, which appeared in full in
screenshots during setup.

---

## 9. Open threads

### Blocking

**None on code.** Phases 9–14 landed; `ARCHITECTURE_BUILT.md` §9–§14 has the reasoning.
What remains is one unverified assumption and four operator actions — see §0.

### Reserved by the operator — do not build

**The WebSocket subscription layer and packet decoding.** §6 has everything needed.

### Next, in order

1. **Ship the Postgres retry fix, or restart `bb-engine`.** The live engine has no schema and
   its 15:45 drain writes nothing until one of those happens. See §0.
2. **Verify the sidecar against the real `auth.dhan.co`.** The fixture proves mechanics only.
   This is the only open item that can invalidate a design rather than a number, and it needs
   `DHAN_BROWSER_URL` set first.
3. **Rotate the Google OAuth client secret.**
4. **Populate `data/market/holidays.txt`** from NSE's list. Absent means weekends-only, so a
   holiday currently reads as a trading day.
5. The operator's **other two console pages**, which they are designing.
6. The **empirical market-open guard** — calendar says open, no frame near 09:15, alert over
   Telegram. Specified, unbuilt, and it needs a subscribed feed to mean anything.
7. Phase 1c: the ±5 universe, once the operator's subscribe layer exists.
8. `release_manager/tests/` shell suites and a CI workflow.

A manual login is available at any time to unblock feed work; it does not need to wait for
step 1. See §0.

### Deferred with reasons

**Instance resize.** Measured: load 0.00, CPU steal **0.078%**, engine resident 10.76 MiB,
no OOM in 3.5 days. The box is idle, so there is no CPU case. Chromium's peak is now
**measured at 167 MiB**, not the 300–500 MB assumed, with 4 GiB swap behind it. Postgres
wanting 120–200 MiB is what narrows the margin; the measurement that decides a resize is peak
RSS with Postgres and a login running together. Harvested pricing and the
no-4-vCPU-under-8-GiB finding are in `ARCHITECTURE_BUILT.md` §8.

**Elastic IP** — required *before* any resize, because stop/start discards
`43.204.232.197`, which is referenced by two Cloudflare A records, `~/.ssh/config`
(`HostName 43.204.232.197`) and Dhan's static-IP whitelist.

**The hot `.bin` append log** — designed in full, not written, because the trade records it
would carry do not exist and a writer with no caller is dead code. `ARCHITECTURE_PLAN.md` §5.

Also deferred: `cloudflared` instead of SG ranges, rayon (645 boxes per cycle), `PV(W)`
versus undiscounted `W`, the margin cache, inbound Telegram, and `overflow-checks` in the
release profile.

---

## 10. Corrections worth not re-litigating

- **Cloudflare Access Same Site must be Lax, never Strict.** Strict locked the operator out of
  the console entirely: `ERR_TOO_MANY_REDIRECTS` first, then `Invalid login session` once
  partial cookies existed. The earlier note claimed Strict was safe "because the cookie is set
  by the final redirect onto the console host itself, which is same-site". That is wrong. Read
  from the live cookie jar: `CF_Authorization` is issued on `console.algogon.xyz` with
  `sameSite=Strict`, and the return hop from `snowy-bird-5da5.cloudflareaccess.com` is
  cross-site, so the browser withholds it and Access cannot see the authorisation it just
  granted. One field, Strict to Lax, fixed it. **Binding Cookie was suspected and exonerated
  — it stays on**, so the stolen-token protection was not traded away for a fix it did not
  provide. After any cookie-settings change, clear cookies for `algogon.xyz` *and* the team
  domain before retesting; a stale Strict cookie reproduces the old failure and reads as the
  fix not having worked.
- **Diagnosing Access: check the origin first, then stop.** The apex proxies to the same Caddy
  but sits outside Access, so `https://algogon.xyz/` returning 200 with 0 redirects rules out
  the whole origin path in one request, including the Flexible-SSL loop the Caddyfile warns
  about. Everything left is then provably in the Access handshake. Note an unauthenticated
  probe never reaches the origin at all, which is why a post-auth-only loop looks like an
  origin fault and is not one.
- **Tool calls kill the process group.** `pkill -f` matching a pattern that also appears in
  the agent's own command line kills the agent's shell. Use `[p]attern`, and never put the
  literal path in the same command.
- **4 vCPU with ≤4 GiB does not exist** in any architecture — checked across all 791
  instance types in `ap-south-1`. Four cores means 8 GiB minimum.
- **`c6a.xlarge` is the cheapest 4-core, not `c6i.xlarge`** (~half the price), and
  `t3a.large` gives 8 GiB for $3.29/month more than `t3.medium`'s 4 GiB.
- **Cloudflare's Browser Cache TTL overrides origin `Cache-Control`.** It was 4 hours, so
  Caddy's `no-cache` never reached browsers and a stale `style.css` rendered the new HTML
  unstyled with dead JS — which looked exactly like a broken build. Now set to **Respect
  Existing Headers**, and the edge cache was purged. Caddy sends `no-cache` on the apex and
  on the `:8080` loopback mirror.
- **Brave has its own DoH resolver.** It alone failed to resolve `console.algogon.xyz`
  while `dig`, curl and every other browser succeeded. Fix in `brave://net-internals/#dns`
  → Clear host cache, or change the provider in `brave://settings/security`.
- **AWS will not convert a CIDR security-group rule into a prefix-list rule** — revoke and
  recreate. The console's *Preview changes* shows it as four atomic actions.
- **Cloudflare's "Clear" button clears an entire token group**, not just typed filter text.
  It silently removed a security-group rule's `0.0.0.0/0` source mid-edit; only a pre-save
  assertion caught it before SSH would have been cut off.
- **The AI "Search → Block" policy is not the robots.txt `search` content signal.** Bot
  Preference Sync was independently serving `Allow: /` while Block was active.
- **`t.me/+hash` is an invite link, not a chat id**, and cannot be converted into one.
  Supergroup ids are negative and `-100`-prefixed.
- **A Rust test file at the top level of `tests/` becomes its own integration-test crate.**
  Cargo auto-discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails
  to compile there. It must sit one directory deeper — `tests/pipeline/stages.rs`, not
  `tests/pipeline.rs`.
- **`SystemTime` binds to Postgres `TIMESTAMP`, not `DATE`.** A `DATE` column wants
  `time::Date` under `tokio-postgres`'s `with-time-0_3` feature; without it every bind fails
  with `error serializing parameter 0`.
- **`axum::extract::Query` needs the `query` feature**, which is not enabled. `RawQuery` plus a
  small helper avoids pulling it in for one endpoint.
- **`npm install --prefix /` fails** with `Tracker "idealTree" already exists`.
- **The Playwright image ships browsers but not the `playwright` npm package**, and `NODE_PATH`
  does not apply to ESM imports — so neither the obvious import nor the obvious fix works.
- **The Cloudflare dashboard SPA will not paint its content pane in a CDP-opened tab.** Use
  `dash.cloudflare.com/api/v4/accounts/<id>/access/apps` instead, and where a click is
  unavoidable dispatch `.click()` in page context rather than through Playwright's actionability
  checks.
- **`objdump -d | grep -cw vfmadd` returns 0 even when FMA is present**, because `-w`
  cannot match a prefix of `vfmadd213sd`. That false zero nearly produced a wrong
  conclusion about codegen.
- **The release binary contains AVX-512 and that is fine.** 35,466 zmm references live in
  `aws_lc_0_45_0_aes_gcm_*_avx512` and `crc32fast`, selected by CPUID at runtime, present
  regardless of `target-cpu` and never chosen on AMD. The property that matters is that
  LLVM emits none for our crate.
- **Google has no single-user mode.** Restricting to one person is Cloudflare Access's job.
- **Angular Material and Cloudflare's newer UI resist programmatic clicks.** The Google
  "Add users" dialog and the PKCE toggle are both shadow-DOM no-ops. Drive by keyboard or
  do them by hand.

---

## 11. Commit messages are the project log

Because the source carries no comments, `git log` is the only place reasoning lives.

Subject: `type(scope): imperative summary`, under ~70 characters. Types: `feat`, `fix`,
`refactor`, `style`, `docs`, `build`, `chore`.

The body carries **why** (the constraint that forced it), **what was verified** with real
numbers, **tradeoffs** and what was deliberately not done, and **corrections** to earlier
assumptions.

Models worth reading: `ea52f5b` (five declined hardening measures with reasons, plus host
changes absent from any diff), `6769632` (the ACME circularity that forced Origin CA),
`b527767` (a shipped reference file that had been lying since the auth collapse, plus the
build gate added so it cannot recur), and `3f7cf7a` (a three-layer cache bug and the
finding that Caddy will not start without its certificates).

### Environment notes for the next session

Browser automation lives outside the repo at `~/.local/share/bbt-console-setup/` — a
CDP-driven Chromium on port 9222 with a persistent profile already signed into Cloudflare,
AWS (`rahu1kumar`, 580983240483), Google Cloud (`blackbox-trage` /
`igneous-future-509016-v2`) and Telegram Web. Helper scripts there cover AWS console frame
traversal, Cloudflare forms, page screenshots and instance-type harvesting. Launch with
`chromium --remote-debugging-port=9222 --user-data-dir=<profile>` detached via `setsid`, and
connect with `chromium.connectOverCDP`.

Telegram: bot `@BLACKBOX_ALGO_BOT` (id `8843644590`) in supergroup `AAA_GON`, chat id
`-1004392895692`, delivery verified. Cloudflare team domain
`snowy-bird-5da5.cloudflareaccess.com`, account `0091c287e0bc94f858f107b82ebd4b9d`.
