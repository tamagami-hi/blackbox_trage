# Session handoff — 2026-09-18

State, decisions and open threads for `blackbox_trage`. Written to resume in a new session
without losing context. Supersedes the 2026-09-17 handoff entirely.

---

## 1. What this is

A **box-spread arbitrage engine** for Indian index options, using **Dhan (DhanHQ v2)** for
authentication, the instrument master, the live feed and (eventually) order placement. The
name is a pun: black box arbi*trage*.

A Long Box buys a guaranteed payoff: buy ITM CE + sell OTM CE + buy ITM PE + sell OTM PE at
two strikes. At expiry it is worth exactly the strike width `W` regardless of spot, so
`gross edge = (W − long_debit) × quantity`. `docs/Yes this screenshot is.md` reconstructs a
real CANBK 122.5/130 trade at ₹2,363 gross edge and documents the entry gates.

Two caveats recorded there and still unresolved:

- The engine compares debit against **undiscounted** `W`. Over ~28 DTE part of the "edge" is
  ordinary financing carry, not mispricing. The correct comparison is against `PV(W)`.
- **Margin is the real bottleneck.** Needs a background margin cache, ranking on
  `expected_net / margin` rather than `expected_net`, and peak-concurrent-margin accounting.

That document describes a **different, older implementation** (Zerodha Kite). This Rust
project is the port target; **none of the Box logic exists here yet.**

---

## 2. Environment

| | |
|---|---|
| repo | `/home/nethunter07/Learning/1. RUST/blackbox_trage` |
| remote | `github.com/tamagami-hi/blackbox_trage`, branch `main` |
| HEAD | `ea52f5b` |
| `origin/main` | `f1c7579` — **2 commits unpushed** (`b527767`, `ea52f5b`) |
| src | 27 Rust files, 3,024 lines; 12 test files |
| console | `ui/src` 10 files, `ui/tests` 10 files |
| tests | **54 Rust, 41 console**, all passing |
| lint | **0 clippy warnings** under `-D warnings`, no `allow` attributes |
| rust | 1.98.0, edition 2024 |
| known gap | `cargo fmt --check` flags one long `assert!` in `tests/dhan_api/dhan_oauth/callback.rs:16` |

Local data (all gitignored): `data/instruments/<date>.csv`,
`data/subscriptions/<date>.json`, `data/sessions/dhan_oauth.json`.

`.env` is byte-identical to the VPS copy, md5 `e3c47fc00555c38694ce7bf4b63aace6`, 13 keys.

**Trap that costs an hour.** All 13 of those variables are exported in the working shell,
and `dotenv` deliberately does not override an already-set variable. Any test of `.env`
parsing must clear them first (`env -u DHAN_... cargo run`) or it proves only that the shell
is populated. An *empty* exported variable is the nastiest case: it gets past `env::var` and
fails later in decoding, so the error looks like a parsing bug rather than precedence.

---

## 3. Conventions — hard rules

From `README.md`:

1. **No comments in source.** No `//`, `///`, `//!`, no banners, in Rust **or** TypeScript.
   The single exception is shell and config under `release_manager/`, where safety gates
   encode reasons that are expensive to rediscover mid-incident.
2. **Tests only for sensitive areas** — auth, money/quantity/strike arithmetic, order paths,
   and whether the interface can tell live data from stale. Not one test per function.
   Tests live in `tests/` and `ui/tests/`, never beside the code.
3. **Plain simple code.** No hardening for threat models that do not apply. This rule has
   teeth: see §8, where five specific hardening measures were declined under it.
4. **No leftover code.** No `allow(dead_code)`; dead code is deleted. Zero warnings is the
   standing state. Extends to config — an unused key in `paths.json` was removed for this
   reason.
5. `.env` is **operator-owned.** No script reads its contents, writes it, chmods it or
   deletes it. Editing it directly is allowed only when the operator says so.
6. **The commit message is the log.** See §11.

---

## 4. Architecture

```
src/
  main.rs                load env, --dhan-login, --catalog, --totp, hand off to server::run
  config.rs              .env loading + BLACKBOX_HOME runtime path resolution
  dhan_api/
    dhan_oauth/
      mod.rs             the consent flow
      callback.rs        callback + postback path derivation from the registered URLs
      totp.rs            RFC 6238 TOTP from DHAN_TOTP_SECRET
      session.rs         the session file, client_id + api_key validated on reuse
      server_callbacks.rs  the browser-facing responses
      types.rs           credentials read from the environment
    instrument_dl.rs     instrument master download, per-date
    dhan_ws.rs           feed socket: connects, pongs, counts frames. NO subscribe yet
    instruments/
      master.rs          CSV parse, name-based column lookup, skip counters
      segments.rs        ExchangeSegment, exchange/segment mapping
      spot.rs            underlying → spot instrument resolution
      subscription.rs    THE subscription authority: pools, chunking, NSE filter
      master_list.rs     writes data/subscriptions/<date>.json
      trading_day.rs     IST date, ISO date validation
  execution/postback.rs  the order side: verbatim postback journal
  notify/telegram.rs     outbound notification
  server/
    mod.rs               wires state + http + engine loop
    engine.rs            supervised cycle, backoff 5s → 5m
    http.rs              routes, SSE envelope, robots, X-Robots-Tag layer
    state.rs             the snapshot every consumer reads, incl. the 200-entry event ring
    report.rs            startup console listing
ui/src/                  the operator console, served by the engine at its own origin
web/                     the public static page: a clock, disclosing nothing
```

**Deleted and not to be recovered:** `src/access_token/` in full, `dhan_auth.rs`, `AuthMode`,
`select_mode`, `plan.rs`, `chain.rs`. The strike-window logic will be **rewritten against
`Catalog`** when needed — do not restore it from git.

### Auth — one path

There is exactly one authentication path: Dhan's OAuth consent flow. The only variable is
who drives the browser — an automation normally, a human as fallback — which is an actor,
not a mode, so there is nothing to configure. `DHAN_AUTH_MODE`, `DHAN_TOKEN_URL`,
`TOKEN_PASSCODE` and `DHAN_ACCESS_TOKEN` are gone.

The callback arrives on **the engine's own listener**, at the path taken from
`DHAN_REDIRECT_URL`. No separate callback port; 8787 is gone. Because that route is public
it validates before consuming, refuses a malformed callback without ending the login, and
caps attempts at 20 so it cannot be used as an unbounded proxy to `auth.dhan.co`.

A saved session is reused only when its recorded `client_id` **and** `api_key` match `.env`,
so switching accounts cannot send the previous account's token to the feed.

TOTP is computed in-process from `DHAN_TOTP_SECRET`, verified against the RFC 6238 vectors
and cross-checked against an independent implementation on the live seed — both produced
`411394` in the same window. The login form takes **phone → TOTP → PIN**, and because the
code sits in the middle the engine waits for a fresh 30-second window before invoking the
browser step.

### Server

axum on `0.0.0.0:8081` (`BLACKBOX_HTTP_ADDR`). It binds `0.0.0.0` **inside its container
namespace** — Caddy reaches it as `engine:8081` over the compose network, so binding
loopback there would break the edge. The host publish is `127.0.0.1` only.

| route | meaning |
|---|---|
| `/health` | liveness — always 200 while the process serves, reports `release`/`debug` |
| `/ready` | readiness — 503 with a `reasons` array until the feed is usable |
| `/api/state` | the JSON snapshot every consumer reads |
| `/api/stream` | SSE envelope: `sequence`, `published_at_ms`, `feed_age_ms`, `feed_silence_limit_ms`, `publish_interval_ms`, `state` |
| `/api/dhan/login` | POST, forces a login and breaks the retry backoff |
| `/dhan/callback` | the OAuth callback, path from `DHAN_REDIRECT_URL` |
| `/dhan/order-updates` | POST, journals postbacks verbatim, path from `DHAN_POSTBACK_URL` |
| `/robots.txt` | disallows everything, naming ten AI crawlers |
| anything else | `ui/dist`, falling back to `index.html` |

**The HTTP server starts before authentication and never dies with it.** The deploy gate
must use `/health`, not `/ready`: rolling back does not fix a missing credential.

---

## 5. Subscription model

**Live today:** NSE-only, front expiry per underlying, spot at the top of the hierarchy.
**215 spots + 2,956 index options = 3,171 instruments** in 33 messages, 1 of 5 connections.
An underlying qualifies only if it resolves to a genuine spot instrument; a chain without
one is dropped and reported, never approximated. NIFTYFPI was dropped for exactly that
reason — it had no `INDEX` row and was resolving to a futures proxy carrying basis.

**Decided but not built (Phase 1c):** 215 spots in Ticker plus a flat **±5 per side**
option window in Full across all 215 chains — **4,945 instruments, 1 connection, 55 spare.**
Full detail and the measurements behind it are in `ARCHITECTURE_PLAN.md` §5. The short
version: complete front-expiry chains are 29,986 contracts, over the 25,000 account ceiling,
so a strike window is the only way the universe exists at all.

Strike eligibility is **paired AND on-scheme** — both CE and PE present, and on the chain's
own ladder, keeping the largest remainder class of the modal gap. Six chains carry a second
parallel ladder left by corporate actions; `HINDPETRO`'s remainder is 0.75, which no
exchange lists and only a ratio adjustment can produce.

`cargo run -- --catalog` rebuilds and prints all of this without authenticating, because the
instrument master is a public download. Numbers drift daily — re-run it rather than trusting
any figure written down.

---

## 6. Dhan protocol — verified reference

Kept intact because the **subscribe layer and packet decoding are reserved by the operator**
and this is what they will need. A decoder was written and deleted at their request.

### Market feed

```
wss://api-feed.dhan.co?version=2&token=<access_token>&clientId=<client_id>&authType=2
```

Four params. **No `api_key`, no `api_secret`.** Confirmed empirically — `HTTP 101` observed
repeatedly passing only client id and token.

### Subscribe message

```json
{ "RequestCode": 15, "InstrumentCount": 2,
  "InstrumentList": [ { "ExchangeSegment": "NSE_FNO", "SecurityId": "65461" } ] }
```

**Request codes:** 11 connect, 12 disconnect, 15/16 Ticker sub/unsub, 17/18 Quote, 21/22
Full, 23/24 20-level depth.
**Response codes:** 1 Index, 2 Ticker, 4 Quote, 5 OI, 6 PrevClose, 7 MarketStatus, 8 Full,
50 Disconnect.

### Binary packets — little endian

8-byte header: code `u8`, message length `i16`, segment `u8`, security id `i32`. The length
field exists so **several packets can arrive in one frame** — the reader must walk the
buffer, not decode once.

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
BSE_FNO 8`. This validated `segments.rs` exactly. `code()`/`from_code()` were deleted as
dead — restore them with a test when the decoder is built.

### Limits and keepalive

| | market feed | 20-level depth |
|---|---|---|
| per JSON message | 100 | 50 |
| per connection | 5,000 | 50 |
| connections per user | 5 (= 25,000) | not documented |

Server pings every 10 s; client must pong. **40 s of silence closes the connection** —
which is where `FEED_SILENCE_LIMIT_MS` comes from. `dhan_ws.rs` answers `Ping` with `Pong`.

### Cadence — established

Dhan support states the WebSocket is **not tick-by-tick**: it is event-based snapshot data
delivered **second-by-second**, and only **during market hours**. So a publish interval
below 250 ms buys nothing, and **quotes can be up to a second stale** — which for a box is
material, since the edge is a few rupees against a width.

### Orders

Every endpoint uses only `Content-Type` and `access-token`, with `dhanClientId` in the body.
**No api_key.** Order placement/modify/cancel **require static IP whitelisting**, already
configured for this VPS. Whitelisting is per-account, two addresses allowed, six-day reset.

### Data entitlement

**`DH-902`** = "user has not subscribed to Data APIs". Symptom: socket opens, no data
arrives. Currently `frames: 0` is expected and benign — no subscribe is ever sent.

### Decision: no 20-level depth

Box pricing needs level-1 touch bid/ask, which the **Full packet already carries**. 20-level
depth caps at 50 instruments per connection, so 4,730 legs would need 95 connections against
a ceiling of 5. **Feed plan: spots in Ticker, option legs in Full.**

---

## 7. Deployment and the edge

### VPS `algo_engine`

`ssh algo_engine` → `ubuntu@ip-172-31-8-30`, **43.204.232.197**, `ap-south-1b`,
`t3.micro`, 2 vCPU, **908 MiB RAM + 4 GiB swap**, 23 GB disk (19 G free), Ubuntu 26.04.1,
kernel 7.0.0-1012-aws, passwordless sudo, Docker + Compose, `ubuntu` in the docker group.
Instance `i-010fd8ef6af58338b`, security group `sg-09235d5bae7dbf3c2`.

Mumbai matters: a US region adds ~200 ms round trip, longer than the opportunities this
strategy targets. **908 MiB cannot release-build this tree** — images are built locally and
shipped as tarballs; the VPS never compiles and never holds source.

### Pipeline — `release_manager/`

```
export.sh          BUILD  here     docker build, docker save | gzip, bundle + manifest
deploy.sh          SHIP   here     validate, preflight, rsync, invoke remote script
<stack>_deploy.sh  RUN    the VPS  every docker command lives here
provision.sh       once per host   creates the tree from the contract
status.sh          read-only       local vs live
rollback.sh        wrapper         invokes the VPS-native rollback
```

`stacks/algo_engine/paths.json` is the **sole path authority**. `export.sh` is the only
script that advances the version. rsync uses `--checksum` and **no `--delete`**, so nothing
removes a remote file it did not place — which is what makes `.env` and the Origin CA pair
safe to leave there.

**Never deploy unilaterally.** The operator runs deployment with you, not for you.

### Current state

- live: **`0.1.1-dev.48.gbf4f77638`**, both containers up
- staged: `0.1.1-dev.56.gb527767cd` — **stale**, because `ea52f5b` changed the compose file
  afterwards. Re-export before deploying.
- `.env` present at `/home/ubuntu/blackbox_trage/algo_engine/.env`, 0600
- Origin CA pair present alongside it, both 0600
- engine reports `phase: "auth failed"` — see §8's blocking item

### The edge

`https://algogon.xyz` — Caddy in the deployed stack, automatic Let's Encrypt, `www` 301s to
apex, HSTS + strict CSP. Serves `web/` statically and reverse-proxies **only** `/dhan/*` to
the engine, because Dhan's servers call those and cannot authenticate.

`https://console.algogon.xyz` — the console and the whole API, behind **Cloudflare Access**
with Google sign-in and a single-email Allow policy. Uses a **Cloudflare Origin CA
certificate** (SAN `*.algogon.xyz` + `algogon.xyz`, valid to 2041) rather than ACME, because
Let's Encrypt cannot bootstrap a new hostname behind a proxied record under Full (strict) —
Cloudflare only dials the origin over HTTPS, so the challenge cannot be delivered for a name
that has no certificate yet. **Not yet deployed**; the Caddyfile block exists and ships with
the next release.

DNS is **Cloudflare, proxied**, for apex, `www` and `console`. SSL/TLS mode must stay
**Full (strict)**.

`encode zstd gzip` is safe in front of SSE — measured: Caddy sends no `Content-Encoding`
for `text/event-stream`, and frames arrived 1.5 s apart with ~2 ms delay.

`bb-web` is restarted after `compose up`, because the Caddyfile is a **bind mount** and
`admin off` makes `caddy reload` impossible. Without it a Caddyfile edit ships, checksums
and silently does nothing.

---

## 8. Security posture

| layer | state |
|---|---|
| origin bypass | **closed** — SG 80/443 restricted to Cloudflare's 15 IPv4 ranges via prefix list `pl-0882b726aa0b855e0` |
| SSH | port 22 open to **any IP by choice**; safe because `PasswordAuthentication no`, key-only, `PermitRootLogin no`, `AllowUsers ubuntu` |
| console | Cloudflare Access + Google, one explicit email, Same Site Strict, binding cookie |
| containers | `no-new-privileges` on both; engine runs as uid 10001 |
| host | nginx **purged**, AppArmor enforcing, unattended-upgrades on, 0 pending security updates |
| secrets | `.env`, `origin.key`, `origin.pem` all 0600; `docker.sock` `root:docker`, no TCP socket |
| crawlers | apex `robots.txt` + `X-Robots-Tag` on every response; Cloudflare AI bots Block ×3 |

Declined deliberately under README rule 3, each recorded in `ea52f5b`: `read_only` and
`cap_drop` on Caddy, `ufw`, `fail2ban`, `MaxAuthTries 3`. Under key-only auth most of those
harden a threat that cannot succeed.

**Still outstanding:** rotate the Google OAuth client secret, which appeared in full in
screenshots during setup.

---

## 9. Open threads

### Blocking

**`auth.dhan.co/app/generate-consent` answers HTTP 401.** No login can complete, automated
or manual. Most likely the `app_id`/`app_secret` in `.env` went stale when the new API key
was generated. Re-copy them from the Dhan dashboard before diagnosing anything else. This
also fits the WebSocket resets better than the market-hours theory.

### Reserved by the operator — do not build

**The WebSocket subscription layer and packet decoding.** §6 has everything needed.

### Next, in order

1. Re-export and deploy; verify the console behind Access, the Origin CA handshake, and
   whether `/robots.txt` is served byte-identically to `web/robots.txt`.
2. Resolve the 401 so a real login can happen.
3. Phase 3: the Playwright login sidecar and the 08:00–08:30 IST scheduler.
4. Phase 1c: the ±5 universe, once the operator's subscribe layer exists.
5. Measure peak RSS during a real login — that, not core count, decides any resize.
6. `release_manager/tests/` and a CI workflow.

### Deferred with reasons

Instance resize (measure first — the box is idle at 0.078% CPU steal), `cloudflared`
instead of SG ranges, Elastic IP (required *before* any resize), rayon (645 boxes per cycle),
`PV(W)` versus undiscounted `W`, and the margin cache.

---

## 10. Corrections worth not re-litigating

- **DNS was never broken** in the earlier session; the WHOIS hold was a cached answer.
- **The security group was never blocking 80/443** — a TCP probe conflated "nothing
  listening" with "filtered".
- **`api_key` removal from `DhanCredentials` was correct.** It appears in no feed, depth or
  order endpoint, only as the `app_id` header in the consent flow, which reads it from
  `Config`.
- **Tool calls kill the process group.** `pkill -f` matching a pattern that also appears in
  the agent's own command line kills the agent's shell. Use the `[p]attern` bracket trick,
  and never put the literal path in the same command.
- **4 vCPU with 2 GiB does not exist** in any architecture — checked across all 791
  instance types in `ap-south-1`. Four cores means 8 GiB minimum.
- **`c6i.xlarge` is not the cheapest 4-core**; `c6a.xlarge` is the same 4/8 for about half
  the price. And `t3a.large` gives 8 GiB for $3.29/month more than `t3.medium`'s 4 GiB.
- **The console's AI "Search → Block" setting is not the robots.txt `search` signal.** Bot
  Preference Sync was independently serving `Allow: /` while the Block policies were active.
- **AWS will not convert a CIDR security-group rule into a prefix-list rule** — revoke and
  recreate.
- **A prefix-list rule consumes `max entries` against the rule quota**, not current entries:
  41 of 60 used at max 20 across two ports.
- **`t.me/+hash` is an invite link, not a chat id**, and cannot be converted into one.
- **Caddy's "Clear" button clears the whole token group**, not just typed filter text. It
  silently removed a security-group rule's `0.0.0.0/0` source during editing; only a
  pre-save assertion caught it.

---

## 11. Commit messages are the project log

Because the source carries no comments, `git log` is the only place the reasoning lives. A
terse commit permanently destroys the "why".

Subject: `type(scope): imperative summary`, under ~70 characters. Types in use: `feat`,
`fix`, `refactor`, `style`, `docs`, `build`, `chore`.

The body carries what a comment would have:

- **why**, not just what — the constraint, bug or limit that forced the change
- **what was verified**, with real numbers and observed output, never "should work"
- **tradeoffs taken**, and what was deliberately *not* done, so the next reader does not
  assume an oversight
- **corrections** to earlier assumptions, so a disproven belief does not outlive it

Write it for someone reading `git log` in six months with no memory of the session. Recent
examples worth reading as models: `ea52f5b` (records five declined hardening measures with
reasons, plus host changes that are not in any diff), `6769632` (explains the ACME
circularity that forced Origin CA), and `b527767` (a shipped reference file that had been
lying since the auth collapse, and the build gate added so it cannot recur).
