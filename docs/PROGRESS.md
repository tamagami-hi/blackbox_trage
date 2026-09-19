# Progress log

Tracks the work in `ARCHITECTURE_PLAN.md`, with completed architecture recorded in
`ARCHITECTURE_BUILT.md`. Update the status column and the dated entries
as work lands. `git log` remains the authoritative record of *why* each change was made;
this file only answers *how much is done*.

Status: `done` · `in progress` · `blocked` · `todo`

---

## Phases

| # | Phase | Status | Notes |
|---|---|---|---|
| 0 | Subscription universe: NSE-only, front expiry, spot at top of hierarchy | **done** | 3,171 instruments, 1 connection, NIFTYFPI dropped |
| 1 | Same-origin console: engine serves `ui/dist`, SSE envelope, readiness reasons | **done** | 54 Rust tests, 41 console tests, verified in Docker |
| 1b | Console update model: recent-events ring buffer so coalescing is not lossy | **done** | 200-entry ring, rendered as a timeline |
| 1c | Subscription universe: 215 spots + flat ±5 option window, Full mode | todo | **set decided**: 4,945 instruments, 1 connection. Blocked on the reserved subscribe layer |
| 2 | Auth rewrite: one OAuth mode, callback on engine listener, TOTP in-process | **done** | seed verified; consent + callback + exchange proven by a real manual login |
| 3 | Playwright login sidecar + 08:00–08:30 IST scheduler | todo | **critical path.** 4 GiB swap added so Chromium fits |
| 4 | Access control: `console.algogon.xyz`, Cloudflare Access + Google, robots | **done** | one Google test user added; console login verified end to end |
| 5 | `POST /dhan/order-updates` postback journal | **done** | verbatim, fsync before 200, 0600 |
| 6 | Telegram notifier | **done** | bot + group configured, delivery verified end to end |
| 7 | Deploy plumbing: `web/` + Caddy routing, VPS compose, export/deploy, CI | **partial** | deployed and live at 0.1.1-dev.61; `release_manager/tests/` and CI still todo |
| 8 | Box-spread strategy | todo | after 0–7 are solid |
| 9 | Market calendar + session module, 15:45 reset | todo | weekday logic now, `market_holiday` table read |
| 10 | Pipeline stage machine, ten stages | todo | drives the console flowchart |
| 11 | Metrics: latency rings, limit consumption, poll counters | todo | last/p50/p99; four Dhan rate classes |
| 12 | Control switches with persistence | todo | live trading stays inert until 8 exists |
| 13 | Storage: hot `.bin`, activity JSONL, EOD drain, Postgres | todo | Postgres container; engine must boot without it |
| 14 | Console: Engine Master Control Page | todo | eight panels, animated flowchart, no placeholders |

---

## Done

### Phase 0 — subscription universe

- NSE-only via one `SUBSCRIBED_SEGMENTS` table; BSE and MCX fall outside it.
- Spot promoted to the top of the hierarchy: an underlying qualifies only if it resolves
  to a genuine spot instrument. A chain without one is dropped and reported, never
  approximated.
- NIFTYFPI dropped. It was the only index chain with no `INDEX` row and had been
  resolving to `NIFTYFPI-Sep2026-FUT`, a futures proxy carrying basis, whose security id
  also changes at every expiry roll.
- `IndexFuture` fallback deleted rather than left unreachable, which cascaded through
  `SpotKind`, `classify`, three `spot_segment` arms, `SpotRow.expiry`, the `as_of`
  parameter on `resolve_spots`, and `spot_index_future` across four consumers.
- Verified: 215 spot (5 index + 210 equity), 2,956 index options, 3,171 total in 33
  messages, 1 of 5 connections, 1,829 slots spare, 5 chains, all unique by
  `(segment, security_id)`, largest batch exactly 100.

### Phase 1 — same-origin console

- `tower-http` `ServeDir`/`ServeFile` mounted as the axum fallback, so API routes win and
  everything else serves the console with an `index.html` fallback for deep links.
- Absent build degrades to API-only with a log line instead of failing to start.
- SSE is now an envelope: `sequence`, `published_at_ms`, `feed_age_ms`,
  `feed_silence_limit_ms`, `publish_interval_ms`, `state`. First frame is immediate, then
  coalesced at `BLACKBOX_PUBLISH_INTERVAL_MS` (250 ms default, chosen for two cores).
- `FEED_SILENCE_LIMIT_MS` is 40 s because that is when Dhan closes a silent connection —
  the protocol's own definition, sent in the frame so the client holds no copy that drifts.
- `/health` and `/ready` split into typed liveness and readiness; readiness names each
  blocker in `reasons` and the console prints them verbatim. Readiness deliberately does
  not gate on `frames > 0`, because the subscribe layer is reserved and `frames: 0` is
  expected.
- Console at `ui/`: React 19 + Vite + TypeScript, zustand store, tests in `ui/tests/`
  mirroring `ui/src/` with an `EventSource` stub and typed payload factories.
- Three-stage Dockerfile; compose derives the published port from `BLACKBOX_HTTP_PORT` and
  binds it to `127.0.0.1` only, with `mem_limit: 512m`.

### Phase 1b — console update model

- 200-entry bounded ring of discrete events on the snapshot, appended by the engine and
  never overwritten by coalescing. Coalescing skips intermediate states, which is fine for
  a number whose latest value is all that matters and wrong for an event, where the fact
  that it happened *is* the information.
- Console renders it as a timeline, so logging in later still shows what occurred while
  nobody was watching.
- Publish default confirmed at 250 ms. 20 Hz was rejected: Dhan's own feed is
  second-by-second, so the source is slower than the wire.

### Phase 2 — auth rewrite

- One path only. `src/access_token/`, `dhan_auth.rs`, `AuthMode` and `select_mode` are
  gone, along with `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`, `TOKEN_KEY` and
  `DHAN_ACCESS_TOKEN`.
- The callback moved onto the engine's own listener at the path taken from
  `DHAN_REDIRECT_URL`, so `https://algogon.xyz/dhan/callback` works and port 8787 is gone.
- The gate validates before consuming and caps attempts at 20, so a public route cannot
  lose a login to junk or be used as an unbounded proxy to `auth.dhan.co`.
- TOTP generated in process against the RFC 6238 vectors, and cross-checked against an
  independent implementation on the live seed — both produced `411394` in the same window.
- The saved-session check verifies `client_id` *and* `api_key`, so switching accounts
  cannot reuse the previous account's token.
- **A real login has completed.** Consent → callback → token exchange → session save is
  proven end to end, not assumed: `data/sessions/dhan_oauth.json` was written
  `2026-09-17 23:04` with a 24-hour `expires_at`, and the operator confirms that clicking
  "Open the Dhan consent page" on the console completes the login. The earlier note here,
  that `auth.dhan.co/app/generate-consent` answers **HTTP 401** and blocks every login, is
  **withdrawn** — the live log mints a fresh `consentAppId` on every cycle.

### Phase 4 — access control

- Google Cloud OAuth client created; `google` registered as a Cloudflare Zero Trust
  identity provider and confirmed saved.
- Self-hosted Access application on `console.algogon.xyz`, one Allow policy on a single
  explicit email — never *Email domain*, which on `gmail.com` would admit every Google
  account alive.
- Cookie settings: HTTP Only on, Binding Cookie on, Same Site **Lax**. CORS left off
  because the console is same-origin. App Launcher left on defaults.
- Custom identity-failure text points at the Access logout endpoint, because the failure
  you actually hit is your own wrong Google account, and Access will not re-prompt when it
  already holds a valid team-domain session.
- DNS `A` `console` → origin, **Proxied** — verified resolving to Cloudflare edge IPs
  rather than the origin address.
- **Origin bypass closed.** Security group 80/443 restricted to Cloudflare's 15 published
  IPv4 ranges through a customer-managed prefix list (`cloudflare-ipv4`). Port 22 stays
  open to any address deliberately; that is safe because login is key-only.
- Crawlers: `web/robots.txt` served at the apex plus `X-Robots-Tag` on every response from
  the `(hardening)` snippet, so style, script, image and proxied responses are covered and
  not only the one HTML document.
- Cloudflare AI bot policies set to **Block** for Search, Agent and Training. Bot
  Preference Sync turned **off** — it was generating a robots.txt advertising
  `search=yes` and `Allow: /`, contradicting the shipped file.
- **Login verified end to end.** The Google app is External + **Testing**, which fails with
  "Failed to fetch user/group information from the identity provider" while it has zero test
  users. Adding one test user cleared it; the console then rendered through
  Access → Google → console, and `/api/state` returns 302 unauthenticated. Testing is the
  right mode to stay in — Google has no single-user option, and restricting access is
  Cloudflare's job via the single-email Allow policy.

### Phase 5 — postbacks

- `POST /dhan/order-updates` at the path derived from `DHAN_POSTBACK_URL`, appending each
  body verbatim to `data/execution/postbacks-<day>.jsonl`, 200 only once durable.
- Size cap with oversized bodies rejected and counted rather than truncated; stored,
  oversized and unwritable counters on the snapshot.

### Phase 6 — Telegram

- `notify()` seam; `Channel::from_env()` requires both token and chat id non-empty after
  trimming, so a half-configured notifier stays disabled instead of failing every send.
- Bot `@BLACKBOX_ALGO_BOT` in group `AAA_GON`, chat id `-1004392895692`. A `t.me/+hash`
  invite link is **not** a chat id and cannot be converted into one; the numeric id came
  from `getUpdates` after the bot was @-mentioned.
- Delivery verified end to end: `ok: true`, message id returned, correct supergroup.
- Aggregation is per box, never per leg: four legs × five concurrent boxes would be twenty
  messages, exactly the per-group ceiling, from a single busy moment.

### Phase 7 — deploy plumbing (partial)

- Caddy routes `/dhan/*` to the engine at the apex and the whole of
  `console.algogon.xyz` to it as well, with `encode` proven safe in front of SSE —
  measured: Caddy sends no `Content-Encoding` for `text/event-stream`, and frames arrived
  1.5 s apart with ~2 ms delay.
- `console.algogon.xyz` uses a **Cloudflare Origin CA certificate**, not ACME, because
  Let's Encrypt cannot bootstrap a new hostname behind a proxied record under Full
  (strict): Cloudflare only dials the origin over HTTPS, so the challenge cannot be
  delivered for a name that has no certificate yet.
- `bb-web` is restarted after `compose up`, because the Caddyfile is a bind mount and
  `admin off` makes `caddy reload` impossible — a Caddyfile edit was previously a silent
  no-op.
- Deploy gate is `mode: "http"` against `/health`, not `/ready`, so a broker-side auth
  failure cannot trigger an automatic rollback.
- `export.sh` stages `web/` by explicit extension and now includes `.txt`, without which
  `robots.txt` was committed and never shipped. It also refuses to build if the root and
  stack `.env.example` files declare different variables.
- `no-new-privileges:true` on both containers.

---

## Not started

### Phase 1c — subscription universe

The set is decided; see `ARCHITECTURE_PLAN.md` §9. Implementation is not started, and the
WebSocket subscribe layer it depends on is reserved by the operator.

- [ ] include OPTSTK in the option universe — today only `ChainKind::Index` is pooled
- [ ] strike eligibility: paired (both CE and PE) **and** on-scheme (largest remainder class
      of the modal gap), so corporate-action ladders are excluded
- [ ] ATM as the nearest **eligible** strike from the chain's own ladder, not spot ÷ step
- [ ] median gap, never mean, and computed on eligible strikes only
- [ ] flat ±5 per side, 11 strikes, odd and ATM-centred by construction
- [ ] two-stage bootstrap: spots in Ticker, then legs in Full once a price prints
- [ ] evaluation width configurable ±1/±2/±3, independent of the subscribed window
- [ ] unsubscribe before subscribe when re-centring, so the 55-slot margin is never crossed
- [ ] hysteresis on re-centring
- [ ] depth gate: correct side per leg, `min` across four legs ≥ `lot_size × lots`
- [ ] resolve the three unverified feed questions in §5.9 before committing to one socket

### Phase 3 — login sidecar

- [ ] **decide who owns login timing first** — engine-driven or scheduler-driven. `engine.rs`
      already logs in at any hour whenever no session file exists, so a window-based scheduler
      would be a second driver. See `ARCHITECTURE_BUILT.md` §3.6
- [ ] **give login retry its own limit, separate from the feed backoff.** One backoff serves
      auth, the instrument load and the feed socket today; called from `cycle()` the sidecar
      would run ~144 logins a day against a design specifying one. See §3.6.2
- [ ] Node Playwright, Chromium only, pinned upstream image pulled on the VPS
- [ ] login script mounted from the deploy tree, not baked into a shipped tarball
- [ ] block images, fonts and media via route interception
- [ ] `--shm-size=256m` or `--disable-dev-shm-usage`; `--memory=768m`; exits after the attempt
- [ ] contract: phone + PIN + fresh TOTP + consent URL in, `tokenId` or typed failure out
- [ ] screenshot and page URL on failure
- [ ] scheduler: one unconditional login at a random moment in 08:00–08:30 IST
- [ ] retry with backoff until 09:05, then a Telegram alert
- [ ] the engine performs the token exchange; the sidecar never sees the access token

### Phase 7 — deploy plumbing, remainder

- [ ] `release_manager/tests/` shell suites
- [ ] `.github/workflows/ci.yml` covering Rust, console, shell and container
- [ ] measure peak RSS during a real login before deciding on any resize

### Phase 8 — strategy

- [ ] instrument the hot path, then decide rayon and instance size from measurement
- [ ] strike window against `Catalog`, with hysteresis
- [ ] compare against `PV(W)`, not undiscounted `W`
- [ ] margin cache; rank on `expected_net / margin`; peak-concurrent-margin accounting

---

## Log addendum — 2026-09-20

**Architecture docs split.** `ARCHITECTURE_PLAN.md` had grown to 1,044 lines mixing what works
with what is planned, and a reader could not tell which was which — several sections were
marked done inline while others silently were. Completed architecture moved to
`ARCHITECTURE_BUILT.md`; the plan now carries only forward work. Section references in this
file and in `SESSION_HANDOFF.md` were repointed, and `.kiro/steering/project-context.md` lists
the new file in the required reading.

**Design settled for the console and the data layer**, recorded in `ARCHITECTURE_PLAN.md`:

- **One WebSocket, two subscription phases.** The blueprint drew a second connection; it is the
  same socket subscribed twice — 215 spots in 3 messages, then 4,730 options in 48, totalling
  the 51 already on record. This is also what makes the 4,945-of-5,000 cap and its 55 spare
  mean anything.
- **No Dhan market-status or holiday API exists.** Checked the v2 docs and searched. Weekday
  logic now, a `market_holiday` table read from day one and operator-editable from a later
  page, plus an empirical guard: calendar says open and no frame within minutes of 09:15 raises
  a discrepancy alert. Calendar as data, feed as verification.
- **Dhan documents four rate classes, not one** — Order 10/sec and 7,000/day, Data 5/sec and
  100,000/day, Quote 1/sec, Non-trading 20/sec, plus 25 modifications per order. The blueprint's
  single "10/sec" is the order class. Market data is not polled at all; polling is orders,
  account status and margin, tracked as two metrics: order polls, and a collective total.
- **Postgres only, no Redis.** One writer, live telemetry never touching a datastore, and a
  908 MiB box where Postgres alone wants 120–200 MiB against Chromium's measured 167 MiB peak.
  Redis stays in the devcontainer for parity and does not ship. It earns its place with a second
  process, not before.
- **Three storage tiers.** Binary `.bin` append log on the hot path for near-zero latency with
  fsync only on order records; drained to Postgres at 15:45 and freed; day-wise activity JSONL
  kept 7 days and deleted. Postgres holds complete orders and their telemetry indefinitely,
  because tuning the engine from history is the reason to store anything. **Ticks are never
  stored** — 4,945 securities at 1 Hz is ~111 million rows a day.
- **Postgres unreachable must not stop the engine.** It runs, serves from memory, keeps writing
  files, and reports storage degraded. Settings load from Postgres if it answers and from a
  local cache if it does not, so the kill switch survives a restart either way.
- **No placeholders, enforced by the type.** Every optional reading crosses the wire as
  `{value, capability}`, so a panel cannot print a zero it invented and a stub is visibly a
  stub. This is what makes it safe to build the whole page before the trade half exists.

---

## Log addendum — 2026-09-19

Deployed. Live at **0.1.1-dev.61.gb382b735b**, both containers up, rollback targets kept for
0.1.1-dev.48/.59/.60. The bundle carried `no-new-privileges` on both services, the
`x86-64-v3` tuned binary with fat LTO, the `console.algogon.xyz` block on its Origin CA
certificate, `Cache-Control: no-cache`, and all five `web/` files.

Two blockers stood at the time of writing. **Both are now closed, and neither was what it
looked like.**

The Google OAuth app was **External + Testing with zero test users**, so Cloudflare Access
failed with "Failed to fetch user/group information from the identity provider". Adding one
test user fixed it, and the console was then driven end to end through Access → Google →
rendered console. Google has no single-user mode, so one test user is the minimum; keeping
the app in Testing is correct, because restricting access is Cloudflare's job via the
single-email Allow policy, not Google's.

The Dhan item was a **misdiagnosis that survived three documents**. `generate-consent` was
recorded as answering HTTP 401 with stale `app_id` / `app_secret`. It does not: the live log
issues a fresh `consentAppId` every cycle, and a manual click on "Open the Dhan consent page"
completes the whole round trip. The credentials were never re-copied. What remains is
**Phase 3 being unbuilt** — no `playwright` or `chromium` reference exists anywhere in
`src/` — so an unattended cycle publishes a consent URL that nobody opens and times out
after five minutes. Confirmed on the live box: the `blackbox_engine_data` volume holds no
`data/sessions/` directory at all, only `execution/postbacks-2026-09-18.jsonl`.

The correction matters in two directions. Phase 3 is now the critical path and it is a build
task, not a debugging task. And the theory that a revoked app explained the WebSocket resets
loses its basis, so those resets are unexplained again.

One thing Phase 3 must not assume: whether Dhan's login page tolerates an automated browser
is **still unverified**. The CDP-attached Chromium used this session only opened the consent
page — the credential and TOTP fields were never filled — so the timeouts are not evidence
either way.

Host hardening completed after a full audit: nginx was installed and systemd-**enabled**
with `listen 80 default_server`, failing only because it lost the boot race to
`docker-proxy` — a latent outage for the next stop/start, now purged. SSH tightened, 4 GiB
swap added so Chromium fits, `no-new-privileges` on both containers. Five further measures
were declined with reasons under README rule 3.

The instance resize was deliberately **not** bought. Measured load 0.00, CPU steal 0.078%,
engine resident 10.76 MiB. There is no CPU case, and no 4 vCPU instance exists with 2 GiB in
any architecture. Peak RSS during a real login is the measurement that would justify one.

One cache bug cost real time and is worth remembering: Cloudflare's **Browser Cache TTL
overrides origin `Cache-Control`**. At 4 hours it meant a stale `style.css` rendered new HTML
unstyled with dead JavaScript, which looks exactly like a broken build. Now set to Respect
Existing Headers.

---

## Open questions

| question | why it matters | status |
|---|---|---|
| Does Dhan's login page tolerate an **automated browser**? | Phase 3 rests entirely on it, and nothing has tested it. The CDP browser used this session only opened the consent page; credential and TOTP fields were never filled | **open, gates Phase 3** |
| Who owns login timing — the engine's retry loop or the 08:00–08:30 scheduler? | they are two independent drivers. `engine.rs` already demands a token at boot at any hour, so a scheduler on top means either the engine invokes the sidecar on demand, or the loop must tolerate being tokenless outside the window | **open, decide before writing Phase 3** |
| Should login retry share the feed's backoff? | it does today. One backoff serves auth, the instrument load and the socket, so a sidecar called from `cycle()` would run ~144 Dhan logins a day against a design specifying one | **no — needs its own limit, §3.6.2** |
| What causes the WebSocket resets? | the stale-app-credentials theory is withdrawn now the 401 is disproven, and market hours never fit well either | open again |
| Does `consentApp-login` round-trip a `state` parameter? | a nonce would be cleaner than exchange-then-validate | unverified |
| Does Dhan sign order postbacks? | decides whether anything downstream may trust the body | unverified |
| Is the Data API subscription active? | `DH-902` means the socket opens and no data arrives | unverified |
| Can Ticker and Full subscriptions share one connection? | if not, spots need their own socket and the option margin rises from 55 to 270 | unverified |
| Is there a rate limit on subscribe messages? | 51 messages go out back to back at the open | unverified |
| Does the 5,000 cap count instruments or subscriptions? | decides whether a mode change on a security double-counts | unverified |

Resolved since the last entry: Dhan's second factor **is** a TOTP, confirmed by generating
`411394` from the enrolment seed and matching an independent implementation. And
`generate-consent` does **not** answer 401 — consent minting and the full manual login round
trip both work, so the app credentials in `.env` are current and were never the problem.

---

## Log

**2026-09-17** — Phase 0 and Phase 1 landed. Architecture for phases 2–7 agreed and
recorded in `ARCHITECTURE_PLAN.md`: one OAuth mode, self-generated TOTP, a Playwright
sidecar on a randomised morning schedule, Cloudflare Access with Google on a separate
console hostname, postback journalling, and outbound Telegram. `token_url` and `manual`
are to be deleted once the automated login is proven, not before.

Two refinements after that: the console publishes at 250 ms and a 20 Hz stream was
rejected, with a recent-events ring buffer added as Phase 1b so coalescing cannot hide a
discrete event from someone who logs in later. And the Telegram Bot API was confirmed
free — the only real constraint is 20 messages per minute into one group, which makes
batching a design requirement of the notifier rather than an optimisation.

**2026-09-17 (later)** — Subscription universe settled as Phase 1c: 215 spots in Ticker
plus a flat ±5 option window in Full across all 215 chains, 4,945 instruments on one
connection. Measured first: complete front-expiry chains are 29,986 contracts, which
exceeds the 25,000 account ceiling and needs 7 connections against a cap of 5, so a strike
window is the only way the universe can exist. ±5 is the widest flat window that still fits
one socket. A per-underlying percentage band is more efficient and was rejected for
simplicity, recorded with its numbers in case index re-centring proves frequent. The
evaluation window is a separate console setting, defaulting to ±1, which leaves four
strikes of drift tolerance and incidentally settles the rayon question — 645 boxes per
cycle is nothing.

**2026-09-18** — Structural rebuild landed across three commits.

`9cf326b` collapsed authentication to one OAuth path. `src/access_token/`, `dhan_auth.rs`,
`AuthMode` and `select_mode` are gone, along with `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`,
`TOKEN_KEY` and `DHAN_ACCESS_TOKEN`. The callback moved onto the engine's own listener at
the path taken from `DHAN_REDIRECT_URL`, so `https://algogon.xyz/dhan/callback` works and
port 8787 is gone. The gate validates before consuming and caps attempts at 20, so a public
route cannot lose a login to junk or be used as an unbounded proxy to `auth.dhan.co`. TOTP
is generated in process against the RFC 6238 vectors. Also added the 200-entry event ring,
`POST /dhan/order-updates`, the Telegram seam and `POST /api/dhan/login`.

`e0bff43` put the login panel, event timeline and postback counters on the console, and
fixed a measured 45 second delay between pressing the login button and the engine acting —
the backoff sleep now races the request.

`1399c34` added `/robots.txt` naming ten AI crawlers plus an `X-Robots-Tag` layer on every
response. Hygiene only; the real gate is Access on a separate hostname.

Three bugs were caught by tests before they shipped: `parse_redirect` accepted
`/dhan/{id}` because `Url::parse` percent-encodes braces; the callback tests raced on a
process-wide static; and Telegram's `clamp` split multibyte text while still overshooting
the limit.

Two findings, neither a code problem. Dhan's own support page establishes the feed is
**second-by-second snapshot data, not tick-by-tick**, and only served during market hours —
so a publish interval under 250 ms is pointless and quotes can be a second stale. And a
forced login returned **HTTP 401** from `generate-consent`, which looked like the blocking
item: the app credentials in `.env` appeared stale after the new API key was generated.
**Superseded on 2026-09-19 — this was wrong.** Consent minting succeeds and a manual login
completes the full round trip; the credentials were never stale. See the 2026-09-19 addendum.

Reserved and untouched: the WebSocket subscribe layer and packet decoding. Phase 1c is
therefore specified but not built.

**2026-09-18 (later)** — Phase 4 completed and the edge finished. Google OAuth client,
Cloudflare `google` identity provider, a self-hosted Access application on
`console.algogon.xyz` with a single-email Allow policy, and the `console` DNS record
proxied. Caddy now routes that hostname to the engine on a **Cloudflare Origin CA
certificate**, because Let's Encrypt cannot bootstrap a new hostname behind a proxied
record under Full (strict) — Cloudflare only dials the origin over HTTPS, so an HTTP-01
challenge cannot be delivered for a name with no certificate yet. The apex keeps ACME,
which works because it already holds a certificate.

The origin bypass is closed: security group 80/443 restricted to Cloudflare's 15 published
IPv4 ranges via a customer-managed prefix list. Verified three ways — direct hits on the
origin IP now time out on both ports, Cloudflare still returns 200, and SSH still connects.
Port 22 remains open to any address by choice.

The public page was replaced with a clock that discloses nothing. The old one named the
strategy, both exchanges, the broker, the region and the feed; and the disclosure was not
only in the HTML — `app.js` carried 09:15/15:30 market-hours constants, so stripping the
text alone would still have published an Indian cash-equities session clock.

Telegram went from seam to working: bot in the group, numeric supergroup chat id resolved
from `getUpdates` because a `t.me/+hash` invite link cannot be converted into one, and one
real message delivered.

Host hardening after a full audit. nginx was installed and systemd-**enabled** with
`listen 80 default_server`, sitting in `failed` state only because it lost the boot race to
`docker-proxy` — a latent outage for the next stop/start. Purged, since Caddy is the edge.
SSH gained `PermitRootLogin no`, `X11Forwarding no`, `LoginGraceTime 30` and
`AllowUsers ubuntu`, validated before applying and proven with fresh connections. A 4 GiB
swapfile was added with `vm.swappiness=10` so Chromium's 300–500 MB has somewhere to go on
a 908 MiB box with no swap. `no-new-privileges:true` on both containers.

Declined deliberately, each with a reason recorded in `ea52f5b`: `read_only`, `cap_drop`,
`ufw`, `fail2ban` and `MaxAuthTries`. Under key-only auth most of those harden a threat
that cannot succeed, and README rule 3 forbids that.

Instance resize deferred. Measured on the live box: load 0.00, CPU steal 0.078%, engine
resident 10.76 MiB, 19 G disk free, no OOM events in 3.5 days. The box is idle, so there is
no CPU case — and the console's own instance-type data shows no 4 vCPU option exists with
2 GiB at all. Decision: measure peak RSS during a real login first, with swap as the
interim safety net.
