# Session handoff — 2026-09-19

State, decisions and open threads for `blackbox_trage`. Written to resume in a new session
without losing context. Supersedes all earlier handoffs.

**Read this first, then `ARCHITECTURE_BUILT.md`, `ARCHITECTURE_PLAN.md`, `PROGRESS.md`, and
`git log origin/main..HEAD` with full bodies.** Skip `ARBITRAGE_ALGO.md` unless asked.

---

## 0. Where progress actually stops

**Nothing is blocked. Both items recorded as blockers in every earlier handoff are
resolved.** What remains is unbuilt work, which is a different thing and should not be
carried forward as a fault to diagnose.

### Console access — resolved, verified end to end

Adding `flight.of.falcon.07@gmail.com` as a test user on the Google Audience page cleared
it (`1 user (1 test, 0 other) / 100 user cap`). Verified by driving a browser through the
whole chain: `console.algogon.xyz` → Cloudflare Access → Google → **the console rendered**,
showing engine phase, the subscription universe panel, feed counters, the Dhan login panel
and the event timeline. The gate also covers the API — `/api/state` returns 302
unauthenticated, not 200.

### Dhan login — works manually; the 401 was stale

**Correction to every earlier note.** They said `auth.dhan.co/app/generate-consent` answers
HTTP 401 and blocks all logins, automated *and* manual, and blamed stale `app_id` /
`app_secret`. All of that is wrong now and the credentials never needed re-copying.

Consent minting succeeds. The live container log shows four distinct consent URLs issued in
fifteen minutes, each a fresh `consentAppId`:

```
Open this Dhan login URL in your browser:
https://auth.dhan.co/login/consentApp-login?consentAppId=dca42422-012f-480a-a2f1-3eded8f8104f
Callback will arrive at https://algogon.xyz/dhan/callback
engine cycle failed: Dhan browser login timed out after five minutes
retrying in 5s
```

And the full round trip works when a human drives it. Operator-confirmed: clicking **Open
the Dhan consent page** on the console completes the login. There is a completed round trip
on record locally — `data/sessions/dhan_oauth.json`, written `2026-09-17 23:04` with a
24-hour `expires_at` — so consent → callback → token exchange → session save is proven, not
assumed. The engine's five-minute timeout and its retry backoff are the supervised design
working.

### The only gap: the automated login does not exist yet

"The automated Playwright login is not working" means **it was never built**, not that
there is a broken implementation to debug. There is no `playwright`, `chromium` or headless
browser reference anywhere in `src/` — Phase 3 is `todo` in `PROGRESS.md` and always has
been. So an unattended cycle publishes a consent URL, nobody opens it, and it times out
after five minutes.

Confirmed on the live box: the `blackbox_engine_data` volume has **no `data/sessions/`
directory at all** — only `execution/postbacks-2026-09-18.jsonl` — so the deployed engine
has never held a token. It is waiting for a browser that does not exist yet.

Two consequences:

- **Phase 3 is the critical path.** Everything downstream — the feed, the universe, the
  strategy — waits on it, and it is a build task, not a debugging task.
- **Feed work does not have to wait.** Press "Start a fresh login" on the console, open the
  consent link within five minutes, complete phone → TOTP → PIN. `cargo run -- --totp`
  prints the code. That yields a 24-hour token immediately.

One caveat for whoever builds Phase 3: driving the console with a CDP-attached Chromium
this session only ever *opened* the consent page — the Dhan credential and TOTP fields were
never filled — so whether Dhan's login page tolerates automation is **still unverified**.
Do not read the timeouts above as evidence either way.

### Why login attempts appear at 02:33, not 08:00–08:30

The 08:00–08:30 IST window is **Phase 3's scheduler, which does not exist**. Nothing in the
shipped code consults the clock before logging in. `src/server/engine.rs` is an unconditional
supervised loop: every `cycle()` opens with `Phase::Authenticating` and calls
`get_credentials()`, which returns a saved session if one is valid and otherwise runs the
full consent flow with `LOGIN_TIMEOUT = 300s`. On failure the backoff doubles from
`RETRY_MIN = 5s` to `RETRY_MAX = 300s` and the loop repeats forever.

So the engine attempts a login **whenever it has no valid token on disk, at any hour**. The
attempt count is just uptime arithmetic — 4 consent URLs in 15m35s is three completed
five-minute timeouts plus 5 + 10 + 20 s of backoff, exactly what the log shows. With a valid
session file, `saved_credentials()` short-circuits and no consent URL is published at all, so
this noise means precisely "no token on disk" and nothing more.

**This is an unresolved design question for Phase 3, not a bug.** A scheduler firing at
08:00–08:30 would be a *second* driver of logins alongside a retry loop that already demands
one at boot. Two ways out, and the plan does not yet say which:

- **engine-driven** — the engine invokes the sidecar when it needs a token, and the window
  becomes an ordinary restart schedule rather than a login trigger. Keeps one driver.
- **scheduler-driven** — the sidecar owns login timing, and the engine's loop must tolerate
  being tokenless outside the window instead of burning a five-minute consent every cycle.

Pick one before writing the sidecar; retrofitting is worse.

**And do not wire the sidecar into `cycle()` where `get_credentials()` sits.** One backoff
currently serves auth, the instrument load and the feed socket. 5 s is the right first retry
for a dropped feed and the wrong cadence for a broker login. At the ceiling each attempt
costs 300 s of `LOGIN_TIMEOUT` plus 300 s of `RETRY_MAX`, so a sidecar called from there
would run **~144 automated Dhan logins a day against a design that specifies one** — loud to
Dhan's anti-bot, a few hundred TOTP submissions, and repeated 300–500 MB Chromium launches on
a 908 MiB box. Login retry needs its own limit, separate from the feed backoff.
`ARCHITECTURE_BUILT.md` §3.6 has the reasoning.

Still outstanding, unrelated: rotate the Google OAuth client secret, which appeared in full
in screenshots during setup.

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
| `origin/main` | `b382b73` — **3 commits unpushed**: `26555eb` clock halved, `cadc55f` handoff docs, plus this correction |
| live | `0.1.1-dev.61.gb382b735b` — `26555eb` is committed but **not deployed** |
| src | 27 Rust files, ~3,024 lines; 12 test files |
| console | `ui/src` 10 files, `ui/tests` 10 files |
| tests | **54 Rust, 41 console**, all passing |
| lint | **0 clippy warnings** under `-D warnings`, no `allow` attributes |
| rust | 1.98.0, edition 2024 |
| known gap | `cargo fmt --check` flags one long `assert!` in `tests/dhan_api/dhan_oauth/callback.rs:16` |

`.env` is byte-identical to the VPS copy, 13 keys, mode 600.

**Trap that costs an hour.** All 13 of those variables are exported in the working shell,
and `dotenv` does not override an already-set variable. Any test of `.env` parsing must
clear them first (`env -u DHAN_... cargo run`) or it proves only that the shell is
populated. An *empty* exported variable is worst: it passes `env::var` and fails later in
decoding, so it looks like a parsing bug rather than precedence.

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

```
src/
  main.rs                load env, --dhan-login, --catalog, --totp, hand off to server::run
  config.rs              .env loading + BLACKBOX_HOME runtime path resolution
  dhan_api/
    dhan_oauth/          consent flow, callback + postback path derivation, TOTP,
                         session file (validates client_id AND api_key on reuse)
    instrument_dl.rs     instrument master download, per-date
    dhan_ws.rs           feed socket: connects, pongs, counts frames. NO subscribe yet
    instruments/         master parse, segments, spot resolution, subscription authority,
                         master list writer, IST trading day
  execution/postback.rs  verbatim postback journal
  notify/telegram.rs     outbound notification
  server/                http (routes, SSE envelope, robots, X-Robots-Tag), engine
                         supervision with 5s->5m backoff, state snapshot + 200-entry
                         event ring, startup report
ui/src/                  operator console, served by the engine at its own origin
web/                     public static page: a clock, disclosing nothing
```

**Deleted, do not recover:** `src/access_token/`, `dhan_auth.rs`, `AuthMode`, `select_mode`,
`plan.rs`, `chain.rs`. The strike window will be **rewritten against `Catalog`**.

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
| `/dhan/callback` | OAuth callback, path from `DHAN_REDIRECT_URL` |
| `/dhan/order-updates` | POST, journals postbacks verbatim |
| `/robots.txt` | disallows everything, naming ten AI crawlers |
| anything else | `ui/dist`, falling back to `index.html` |

**The HTTP server starts before authentication and never dies with it.** The deploy gate
must use `/health`, not `/ready`.

---

## 5. Subscription model

**Live today:** NSE-only, front expiry per underlying, spot at the top of the hierarchy.
**215 spots + 2,956 index options = 3,171 instruments**, 33 messages, 1 of 5 connections.
An underlying qualifies only if it resolves to a genuine spot instrument. NIFTYFPI was
dropped for that reason — no `INDEX` row, resolving to a futures proxy carrying basis.

**Decided but not built (Phase 1c):** 215 spots in Ticker plus a flat **±5 per side** option
window in Full across all 215 chains — **4,945 instruments, 1 connection, 55 spare.** See
`ARCHITECTURE_PLAN.md` §9. Complete front-expiry chains are 29,986 contracts, over the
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

### Current state — deployed and healthy

```
live version   0.1.1-dev.61.gb382b735b   active
previous       0.1.1-dev.60.g3f7cf7ac2
rollbacks      0.1.1-dev.48, 0.1.1-dev.59, 0.1.1-dev.60
containers     bb-engine, bb-web both up
/health        {"alive":true,"profile":"release","phase":"authenticating"}
memory         433 Mi used, 475 Mi available, 4 GiB swap at 0 B
```

`26555eb` (clock halved) is committed but **not yet deployed** — it needs `export.sh` then
`deploy.sh`.

### The edge

`https://algogon.xyz` — Caddy, automatic Let's Encrypt, `www` 301s to apex, HSTS, strict
CSP. Serves `web/` statically and reverse-proxies **only** `/dhan/*`, because Dhan's servers
call those and cannot authenticate.

`https://console.algogon.xyz` — the console and whole API, behind **Cloudflare Access** with
Google sign-in and a single-email Allow policy. Verified: `/` returns 302 to the Access
login, and `/api/state` returns 302 too — so the gate covers the API and bundle, not just
the HTML. Blocked only by §0.1.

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

**None.** Both items carried as blockers in earlier handoffs are closed — see §0. The
Google test user fixed console access, and Dhan consent works when a human drives it. What
looks like a Dhan failure on the live box is an unbuilt Phase 3, not a fault.

### Reserved by the operator — do not build

**The WebSocket subscription layer and packet decoding.** §6 has everything needed.

### Next, in order

1. **Phase 3: Playwright login sidecar + 08:00–08:30 IST scheduler.** The critical path.
   Unverified going in: whether Dhan's login page tolerates an automated browser at all.
   Nothing this session tested that — the CDP browser only opened the consent page.
2. Deploy `26555eb` (committed, not shipped; live is `0.1.1-dev.61.gb382b735b`).
3. Rotate the Google OAuth client secret.
4. Phase 1c: the ±5 universe, once the operator's subscribe layer exists.
5. Measure **peak RSS during a real login** — that, not core count, decides any resize.
6. `release_manager/tests/` shell suites and a CI workflow.

A manual login is available at any time to unblock feed work; it does not need to wait for
step 1. See §0.

### Deferred with reasons

**Instance resize.** Measured: load 0.00, CPU steal **0.078%**, engine resident 10.76 MiB,
no OOM in 3.5 days. The box is idle, so there is no CPU case. The constraint is Chromium's
300–500 MB, mitigated with 4 GiB swap rather than bought. Harvested pricing and the
no-4-vCPU-under-8-GiB finding are in `ARCHITECTURE_BUILT.md` §8.

**Elastic IP** — required *before* any resize, because stop/start discards
`43.204.232.197`, which is referenced by two Cloudflare A records, `~/.ssh/config`
(`HostName 43.204.232.197`) and Dhan's static-IP whitelist.

Also deferred: `cloudflared` instead of SG ranges, rayon (645 boxes per cycle), `PV(W)`
versus undiscounted `W`, the margin cache, and `overflow-checks` in the release profile.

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
