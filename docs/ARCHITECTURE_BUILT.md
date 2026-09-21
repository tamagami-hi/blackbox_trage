# Architecture as built

What exists and works, with the reasoning that produced it. Split out of
`ARCHITECTURE_PLAN.md` on 2026-09-20, which now carries only what is still to be built.
Sections 9–14 were added the same day as phases 9–14 landed.

Read this to understand the machine as it is. Read `ARCHITECTURE_PLAN.md` to understand
what is being added. Neither replaces `git log`, which is where the why of any individual
line lives.

Conventions are in `README.md` and bind everything here.

---

## 1. What this replaced

| before | after |
|---|---|
| three auth modes (`web`, `token_url`, `manual`) | one OAuth consent flow |
| a human completing 2FA in a browser | TOTP generated in-process from the enrolment seed |
| callback on `http://127.0.0.1:8787` | callback on the engine's own listener at `https://algogon.xyz/dhan/callback` |
| `web` mode cannot run headless | one mode, runs headless |
| console not reachable | console behind Cloudflare Access with Google sign-in |
| no order feedback | `POST /dhan/order-updates` journalling Dhan postbacks |
| no notifications | Telegram for login failures, with trade events reserved |

---

## 2. Topology

```
                    ┌─────────────────────────────────────────┐
   public           │  algogon.xyz            (Cloudflare)    │
   ───────────────► │    /                    static web/     │
                    │    /dhan/callback   ──┐  no Access      │
   Dhan servers ───►│    /dhan/order-updates┤  no Access      │
                    └───────────────────────┼─────────────────┘
                                            │
                    ┌───────────────────────┼─────────────────┐
   me only          │  console.algogon.xyz  │  (Cloudflare    │
   ───────────────► │    Access + Google    │   Access)       │
                    │    /  /api/*  /health │  /ready         │
                    └───────────────────────┼─────────────────┘
                                            ▼
                              ┌──────────────────────────┐
                              │  bb-engine  (always up)  │
                              │  axum :8081              │
                              │   API + SSE + ui/dist    │
                              │   + /dhan/* endpoints    │
                              └────────┬─────────────────┘
                                       │ HTTP, compose network
                              ┌────────▼─────────────────┐
                              │  bb-login   (always up)  │
                              │  Playwright + Chromium   │
                              │  browser per request     │
                              └──────────────────────────┘
```

Two origins, deliberately. The public hostname must stay reachable unauthenticated because
Dhan's servers call it and cannot sign in. The console hostname must never be reachable
unauthenticated. Splitting by hostname makes both true at once and keeps `/api/stream`
same-origin, so the SSE design is unaffected.

`web/` is the public face at the apex. `ui/` is the console. Different audiences, different
artifacts.

### 2.1 Console update model

Publish rate is **250 ms (4 Hz) by default**, tunable via `BLACKBOX_PUBLISH_INTERVAL_MS`. A
20 Hz console was rejected: nobody reads a screen that fast, and on two cores it spends CPU
serialising snapshots discarded by the next repaint. The engine still processes every feed
frame; only the wire is capped.

On connect the console receives a **complete snapshot immediately**, so opening the page is
never a blank wait.

Coalescing **skips** intermediate states rather than queueing them. `authenticating →
auth_failed → authenticating` inside one window shows only the last. `sequence` makes the
loss visible but cannot say what was lost. That is fine for continuously varying numbers and
wrong for **discrete events**, where the fact that a thing happened *is* the information.

So the snapshot carries a **200-entry bounded ring of events**, appended by the engine and
never overwritten by coalescing. A frame answers both questions: current state, and every
discrete thing that happened. Bounded because it is a display aid, not the audit trail.

### 2.2 Feed cadence, established

Dhan support states the WebSocket is **not tick-by-tick**: event-based snapshot data on a
second-by-second basis, during market hours only.

- Instruments update on their own events, not a synchronised wave, but none faster than ~1 Hz.
- A publish interval below 250 ms buys nothing — the source is slower than the wire.
- **Quotes can be up to a second stale.** Material for a box, where the edge is a few rupees
  against a width. `feed_age_ms` exists so a stale book is visible rather than assumed fresh.

### 2.3 Module layout

Grouped by concern, one file per concern, shallowest path that still names it — README's rule.
This is the tree as it stands, annotated with where forward work lands, because the useful
question is which existing file a change belongs in.

```
src/
  main.rs                   --dhan-login, --catalog, --totp, then server::run
  config.rs                 .env, BLACKBOX_HOME, DATABASE_URL
  control.rs                five switches over data/settings.json
  pipeline.rs               ten stages; 7-10 report blocked with a reason
  market/
    clock.rs                IST arithmetic, day numbers, ISO dates
    session.rs              login window, session, 15:45 reset, market_state
    calendar.rs             weekends + data/market/holidays.txt        file unpopulated
  metrics/
    latency.rs              256-sample ring, last/p50/p99              5 of 6 not_built
    limits.rs               the four Dhan classes + the consent cap
  storage/
    activity.rs             day-wise JSONL, severity, 7-day retention
    db.rs                   tokio-postgres, embedded migrations, 3-state health
    drain.rs                15:45 idempotent upsert of stages and limits
  telegram/
    channel.rs  notify.rs   outbound only
  dhan_api/
    dhan_oauth/             consent, callback gate, session file, TOTP,
                            browser.rs = the bb-login client
    instrument_dl.rs        master download, per-date
    instruments/            master parse, segments, spot resolution, subscription
                            authority, master list writer
    dhan_ws.rs              connects, pongs, counts frames. NO subscribe
  execution/
    postback.rs             verbatim journal
  server/
    engine.rs               supervised loop racing Wake::{Cycle,Reset,Control}
    http.rs  state.rs  report.rs
migrations/                 0001_init.sql, embedded by include_str!
```

```
ui/src/
  main.tsx  App.tsx         App is the shell
  api/client.ts             state, stream, login, control, activity
  stores/engine.ts          narrow slices; frontend latency computed here
  types/api.ts              Metric<T>, Capability, pipeline, switches
  pages/
    EngineMasterControl.tsx
  panels/                   nine panels, all reading Metric<T>
  flowchart/Flowchart.tsx   hand-authored SVG, exports edgeState
  components/
    Panel.tsx  Pill.tsx  Value.tsx  LinkStatus.tsx  Timeline.tsx
  styles/
    tokens.css  console.css  flowchart.css            imported by styles.css
ui/tests/                   mirrors ui/src/, never beside it
```

**Four modules the plan specified that were deliberately not created.** Each would have been an
abstraction with one user, which README rule 3 forbids:

- `storage/settings.rs` — switch persistence is `control.rs`'s own concern and is ~40 lines. A
  separate file would split one struct from the only code that reads it.
- `flowchart/Node.tsx` and `Edge.tsx` — nodes and edges are data in one array each. Splitting
  them adds two files and two prop interfaces to describe a `<rect>` and a `<path>`.
- `components/Facts.tsx` and `Switch.tsx` — the panels lay out their own rows, and a switch row
  is four lines inside `ControlSwitches.tsx`.
- `panels/TradingEngine.tsx` — the trading engine is the tenth pipeline stage and already
  renders as blocked there. A panel whose every cell reads `NOT BUILT` is a placeholder in panel
  form, which is the one thing the capability contract exists to prevent.

**`Capability` shipped with two variants, not three.** `Blocked` was in the plan and was dropped
because the pipeline already carries a blocked *status* with a reason attached. A second way to
express the same state is how two sources of truth begin.

**The engine must not gain a database dependency to boot.** `storage::db` returns a `Disabled`
or `Unreachable` handle rather than failing, and `activity.rs` never touches it.

---

## 3. Authentication

One path: Dhan's OAuth consent flow. The only variable is who drives the browser — the
sidecar normally, a human as fallback. That is an actor, not a mode.

### 3.1 One mode

`AuthMode`, `select_mode` and the whole dispatch are deleted, along with
`src/access_token/`, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`, `DHAN_ACCESS_TOKEN` and
`tests/access_token/`.

A bug disappeared with the deletion rather than needing a fix: `access_token::saved_token()`
accepted a cached token on expiry alone, never checking it belonged to the configured
`DHAN_CLIENT_ID`, and it ran *before* the OAuth path that does check. Switching accounts
would have reused the previous account's token. The surviving check validates `client_id`
**and** `api_key`.

### 3.2 TOTP in-process

`HMAC-SHA1(seed, floor(unix_time / 30))` truncated to six digits. Holding the enrolment seed
means the engine computes the code itself, offline, with no Telegram round trip and no second
failure domain.

- `DHAN_TOTP_SECRET` holds the base32 seed, owner-only.
- Never logged, never sent over Telegram, never passed to the browser container.
- Verified against the six RFC 6238 SHA-1 vectors and cross-checked against an independent
  implementation on the live seed — both produced `411394` in the same window.
- `--totp` prints the current code and remaining validity.

**Gotcha that cost an hour.** `dotenv` does not override an already-set variable. A variable
**exported empty** in the calling shell silently shadows a correct value in `.env`, and it
looks like a parsing bug rather than a precedence one. A missing variable says `Missing
DHAN_TOTP_SECRET`; an empty one passes `env::var` and fails later in decoding.

This trap also runs in reverse: `env -u DHAN_API_KEY` *enables* dotenv to populate from
`.env`, so unsetting a variable to disable a code path can arm it instead.

### 3.3 The login sequence

Dhan's form takes three inputs **in this order**, and the order is load-bearing:

1. **phone number** — `DHAN_ACCOUNT_ID`
2. **TOTP** — six digits from `DHAN_TOTP_SECRET`
3. **account PIN** — `DHAN_ACCOUNT_PIN`

The TOTP is in the middle, not at the end, so a code generated at invocation must still be
valid when the browser reaches the second field. **Rule: wait for a fresh window before
invoking.** If under 25 seconds remain, sleep to the next boundary, then generate. The seed
stays inside the engine.

Rejected: giving the sidecar the seed (moves the secret out, losing the point); passing two
consecutive codes (a guess dressed as robustness); a callback endpoint for the sidecar to
fetch a code (a route to solve what a boundary wait solves for free).

### 3.4 The callback on the engine's listener

The old `browser_callback::bind()` rejected anything that was not numeric loopback, and could
not be patched in place because the main server already holds 8081. `GET /dhan/callback` moved
onto the main router at the path from `DHAN_REDIRECT_URL`. Port 8787 is gone.

Surviving a public route, in order:

1. **Validate before consuming.** Exchange the `tokenId` first; complete the login only if the
   session matches our `client_id`. Junk costs one upstream call instead of breaking the login.
2. **Cap attempts per pending login** at 20, otherwise the endpoint is a free way to make us
   hammer `auth.dhan.co` with our own `app_secret` attached.
3. **Answer 409 plainly when no login is pending.** An operator tool, not a public API.

`callback_token()` requires exactly one nonempty `tokenId` and every other query parameter
matching `DHAN_REDIRECT_URL` exactly. `validate_session` rejects a session whose `client_id`
differs from ours, so a stranger cannot install their own Dhan session into the engine.

Three bugs were caught by tests before shipping: `parse_redirect` accepted `/dhan/{id}` because
`Url::parse` percent-encodes braces; the callback tests raced on a process-wide static; and
Telegram's `clamp` split multibyte text while still overshooting the limit.

### 3.5 The login sidecar

`bb-login`, a long-running service that launches a **browser per request** and closes it after.
Reached at `DHAN_BROWSER_URL` over the compose network. The engine passes the consent URL, the
redirect URL from `DHAN_REDIRECT_URL`, account id, a fresh TOTP and the PIN; the sidecar returns
the `tokenId` parsed off the redirect and the engine performs the exchange, so **the sidecar
never sees an access token**.

Node rather than Python: Playwright's core *is* a Node driver, so Python means three processes
where Node means two. `chromiumoxide` would drop Node and save ~50 MB but trades away
auto-waiting against a page we do not control — the wrong trade for something that must not
fail at 08:00.

Image `mcr.microsoft.com/playwright:v1.63.0-noble`, pinned, pulled on the VPS, scripts
bind-mounted from the deploy tree rather than baked in, so a selector fix is a container
restart instead of a rebuild. Dhan owns that page and can change it without notice.

**Two image findings that would each have crash-looped:**

- The image ships the **browsers** at `/ms-playwright` but **not** the `playwright` npm
  package, and `NODE_PATH` does not apply to ESM imports — so neither the obvious import nor
  the obvious fix works. The package installs once into a named volume and the mounted scripts
  are copied beside it, where Node's ESM resolver finds `node_modules` by walking up.
- `npm install --prefix /` fails outright with `Tracker "idealTree" already exists`, which is
  why the command `cd`s first.

The form loop is deliberately generic: fill empty visible inputs in DOM order from
`[account, totp, pin]`, split a value across `maxlength=1` boxes, then click any of eleven
button labels. A layout change should cost a retry, not a rewrite. On failure it returns the
last URL, page title and first twelve lines of visible text — enough to identify the field it
stuck on without managing a screenshot volume.

Resource settings, all measured rather than assumed: `shm_size: 256m` because Chromium dies on
Docker's default 64 MB `/dev/shm`; images, fonts, CSS and media blocked by route interception;
`--disable-dev-shm-usage`, `--disable-gpu`, `--disable-extensions`. **Measured peak for a
complete attempt: 167 MiB**, against the 300–500 MB the plan had assumed. `mem_limit: 512m` is
triple the measurement.

Security: the endpoint is **unauthenticated** and takes an account id, a PIN and a live TOTP.
It publishes no port, Caddy does not proxy it, and it is reachable only over the compose
network. It must stay that way. The sidecar redacts the account id in its own logs.

**Verified end to end inside the pinned image** against a four-step fixture — phone, six
single-character OTP boxes, PIN, Authorise, redirect — returning the tokenId in 5.6 s locally
and 7.6 s on the VPS. **Not yet verified against the real `auth.dhan.co`**, so whether Dhan's
page tolerates an automated browser remains open.

### 3.6 Login schedule and its budget

**Automatic logins run only inside 08:00–08:30 IST, capped at 5 per IST day, then alert over
Telegram.** `POST /api/dhan/login` forces an attempt at any hour and is uncapped.

The window matters because the engine previously had **no clock at all**: every `cycle()`
called `get_credentials()`, which ran the full consent flow whenever no session file existed,
at `LOGIN_TIMEOUT = 300s` with backoff from `RETRY_MIN = 5s` to `RETRY_MAX = 300s`, forever.
At the ceiling that is 600 s per attempt — about **144 broker logins a day against a design
that wants one**. Observed live at 02:33 IST: four consent URLs in 15m35s.

That was not theoretical. It exhausted **Dhan's hard cap of 25 consent generations**, and
`generate-consent` began answering `CONSENT_LIMIT_EXCEED`.

Two structural fixes came out of it:

- **Login timing belongs to the login, not the feed.** `cycle()` shared one backoff across
  auth, the instrument load and the socket. 5 s is the right first retry for a dropped feed
  and the wrong cadence for a broker. `get_credentials(engine, forced)` now owns its own
  schedule.
- **The budget is keyed on `window::ist_day_number`, not a counter local to the call.**
  Returning `Err` on exhaustion would bubble to the supervised loop, which retries `cycle()`
  after 5 s, which would grant a fresh five — the same bug wearing a cap. So `scheduled_login`
  never returns `Err` for exhaustion: it marks the day spent and waits for the next window.

Verified: outside the window the engine makes **zero** Dhan calls — `attempts 0`,
`consent_url null`, detail naming the wait. Forced login breaks out immediately. With the
window forced open for a test, five attempts ran and the sixth did not, proving the budget
does not reset on re-entry.

Randomised start was **not** implemented. §3.6 originally randomised a single daily login
because a fixed second is a signature; five attempts spread across thirty minutes already has
no fixed second, and a clock-derived RNG is machinery for a property continuous retry provides.

Rejected: triggering on remaining token lifetime. A Dhan token lives 24 hours, so "refresh at
six hours remaining" fires at T+18h and walks backwards six hours a day, reaching market hours
within a week. A fixed window has no drift.

`/ready` distinguishes "waiting for the next automatic Dhan login window" from "the broker
rejected authentication". Different faults, different responses.

### 3.7 Dhan returns errors with HTTP 200

`decode()` assumed errors arrive as a non-2xx status. They do not:

```json
{"errorCode":"CONSENT_LIMIT_EXCEED","errorMessage":"Consent limit Exceeded"}
```
served with **HTTP 200**. The old code saw success, failed to deserialise `ConsentResponse`,
and reported "Dhan authentication returned an invalid response" — pointing at the parser when
the API was plainly naming a quota.

`decode()` now reads the body before branching and looks for an error envelope on both paths.
Only `errorCode`, `errorType` and `errorMessage` are extracted, from parsed JSON, whitespace
collapsed, each capped at 120 characters. The raw body is never interpolated, because a test
asserts a response body cannot reach an error message — a token could be in there. The
documented envelope is confirmed as `{errorType, errorCode, errorMessage}`.

---

## 4. Access control

The console shows trade history, positions and settings, so it must not be publicly readable.
A hidden key combination does not achieve that: the bundle is downloadable and `/api/state`
answers `curl` regardless.

**Cloudflare Access on `console.algogon.xyz`, Google sign-in, single allowed email.** Zero
code in the engine. The gate covers the static assets, not only `/api` — a downloadable bundle
leaks the endpoint list and screen structure even when the data is protected.

Live: team domain `snowy-bird-5da5.cloudflareaccess.com`, GCP project `blackbox-trage`, Access
application `console` (`b71ab2ca-f4c0-4a20-836c-cb24d4c92cc9`) with one Allow policy on a
single explicit email. **Never *Email domain*** — a domain rule on `gmail.com` admits every
Google account alive.

### 4.1 Setup, with the corrections that came from doing it

Google as identity provider first; a plain Google account works, no Workspace needed.
Authorized JavaScript origin `https://<team>.cloudflareaccess.com`, redirect URI
`https://<team>.cloudflareaccess.com/cdn-cgi/access/callback`. Then Zero Trust → Integrations
→ Identity providers → Google, paste Client ID as *App ID* and the secret, and **Test** before
going further.

- **One-time PIN cannot be disabled per application** in the current dashboard. It has to be
  removed globally: Zero Trust → Integrations → Identity providers → delete the `Cloudflare`
  one-time-PIN provider.
- **The Google app is External + Testing with one test user.** Google has no single-user mode;
  restricting access is Cloudflare's job via the single-email Allow policy, not Google's. With
  **zero** test users, Access fails with "Failed to fetch user/group information from the
  identity provider" — that error means exactly this.
- **Cookie settings: HTTP Only on, Binding Cookie on, Same Site `Lax`.** Lax is a correction,
  not a default accepted by omission. This originally said Strict, justified as safe "because
  the cookie is set by the final redirect onto the console host itself, which is same-site".
  **That reasoning is wrong and it locked the operator out** — `ERR_TOO_MANY_REDIRECTS`, then
  `Invalid login session`. From the live cookie jar: `CF_Authorization` is issued on
  `console.algogon.xyz` with `sameSite=Strict`, and the hop back from the team domain is
  cross-site, so the browser withholds it and Access cannot see the authorisation it just
  granted. One field fixed it. **Binding Cookie stays on** — suspected and exonerated, so the
  stolen-token protection was kept rather than traded for a fix it did not provide.
- **The binding cookie does not block multiple devices.** Each browser signs in separately and
  gets its own binding. It only makes sessions fragile in browsers that block cross-site
  cookies, and `CF_Binding` is `SameSite=None`. Worth knowing, not worth disabling.
- **After any cookie-settings change, clear cookies for `algogon.xyz` *and* the team domain**
  before retesting. A stale Strict cookie reproduces the old failure and reads as the fix not
  having worked.
- **Eager redirect cookie on, Enforce cookie path off.** The eager warning concerns more than
  ten public hostnames; one sits behind Access here.
- **The app settings URL moved.** `/access/apps/configure/<id>` 404s; it is
  `/one/access-controls/apps/self-hosted/<id>/edit?tab=settings`. The dashboard SPA also
  refuses to paint its content pane in a CDP-opened tab, so it cannot be scraped from
  automation — `dash.cloudflare.com/api/v4/accounts/<id>/access/apps` returns every field, and
  where Playwright's `click` is blocked by actionability checks a JS-dispatched `.click()`
  works.
- **The console uses a Cloudflare Origin CA certificate**, not ACME, valid to 2041, SAN
  `*.algogon.xyz` and `algogon.xyz`. A proxied record under Full (strict) cannot bootstrap
  Let's Encrypt for a *new* hostname: Cloudflare only dials the origin over HTTPS, so the
  HTTP-01 challenge cannot be delivered for a name with no certificate, and Access would
  intercept `/.well-known/acme-challenge/` anyway. The apex keeps ACME because it already
  holds a certificate.
- **An App Launcher logo must be hosted on the apex**, never the console host — the launcher
  fetches it as an anonymous `<img>` and gets a 302 to the login page.
- **Do not put Access in front of `algogon.xyz`.** `/dhan/callback` and `/dhan/order-updates`
  must stay reachable because Dhan's servers cannot sign in.

### 4.2 The origin bypass, closed

Access is enforced at Cloudflare's edge, so anyone who learned the origin IP could skip it.
`curl --resolve algogon.xyz:443:<origin-ip>` returned 200 because the security group opened
80/443 to `0.0.0.0/0`.

```
prefix list   cloudflare-ipv4   pl-0882b726aa0b855e0   IPv4, max entries 20
              all 15 published Cloudflare IPv4 ranges

sg-09235d5bae7dbf3c2 inbound
  SSH    TCP  22   0.0.0.0/0              <- open to any IP, deliberately
  HTTP   TCP  80   pl-0882b726aa0b855e0
  HTTPS  TCP  443  pl-0882b726aa0b855e0
```

Port 22 stays world-open by choice; safe because `PasswordAuthentication no`.

- **AWS refuses to convert an existing CIDR rule to a prefix-list rule** — the old rules must
  be revoked and new ones created.
- **A prefix-list rule consumes `max entries` against the rule quota, not current entries.**
  Inbound counts **41** permission entries (20 × 2 + 1) against a default 60. Raising max
  entries to 25 would cost 51. Do not add headroom casually.
- Verified three ways: the origin IP now **times out** on 80 and 443, Cloudflare still returns
  200, and SSH still connects from an arbitrary address.

`cloudflared` is better in principle — it removes the bypass class rather than narrowing it —
and is deferred, not rejected. Note the coupling: the origin now only accepts Cloudflare, so
moving a record to grey-cloud takes the site dark.

### 4.3 Crawlers

Advisory, so hygiene rather than defence.

- `web/robots.txt`: ten named AI crawlers plus `User-agent: *` / `Disallow: /`, byte-identical
  to the engine's `robots_body()`.
- `X-Robots-Tag: noindex, nofollow, noarchive, nosnippet` in the Caddy `(hardening)` snippet,
  so it covers `style.css`, `app.js`, `logo.svg` and proxied `/dhan/*` — not only the one HTML
  document a `<meta>` tag reaches.
- Cloudflare **AI bot policies Block** for Search, Agent and Training. Cloudflare's
  "recommended" default allows Search and Agent, which is backwards for a contentless clock.
- **Bot Preference Sync turned off.** It prepends a generated robots.txt and was serving
  `Content-Signal: search=yes` with `Allow: /`, contradicting the shipped `Disallow: /`.
- The list of named agents is deliberately not expanded past ten. The wildcard already
  disallows everything; a named entry only helps for a crawler that ignores the wildcard and
  honours its own token, which is exactly `Google-Extended` and `Applebot-Extended`.
- The public page carries no link to the console.

---

## 5. Order postbacks

`POST /dhan/order-updates` at the path derived from `DHAN_POSTBACK_URL`.

- Each body stored **verbatim**, appended to `data/execution/postbacks-<day>.jsonl`, 0600.
- **200 only once the bytes are durable.** A webhook reads any other status as a delivery
  failure, and this endpoint must never claim to hold something it dropped.
- Hard body-size cap; oversized bodies rejected and counted rather than truncated.
- Counters on the snapshot: stored, oversized, unwritable.
- The body is untrusted input — public and unauthenticated by necessity. **Unverified whether
  Dhan signs postbacks;** check before anything downstream trusts the contents.

---

## 6. Telegram

Outbound only, so no public endpoint and no new attack surface: the engine POSTs to
`api.telegram.org`.

Bot `@BLACKBOX_ALGO_BOT` (id `8843644590`) in supergroup `AAA_GON`,
`TELEGRAM_CHAT_ID=-1004392895692`. One real message delivered, `ok: true`.

- **A `t.me/+hash` invite link is not a chat id** and cannot be converted into one. The numeric
  id comes from `getUpdates` after the bot is in the group *and* something it can see is
  posted. Privacy mode is on, so an @-mention or `/command` is required.
- Supergroup ids are negative and `-100`-prefixed. A URL in that field is worse than an empty
  one: `Channel::from_env()` only requires both values non-empty, so a token plus a URL
  constructs successfully and then fails every send with "chat not found".
- `notify()` is a thin seam. `Channel::from_env()` requires both token and chat id non-empty
  after trimming, so a half-configured notifier stays disabled instead of failing every send.

Wired today: login failure once the daily budget is spent. Never send the access token, seed,
TOTP or PIN — Telegram history is a secondary leak path.

**The Bot API is free.** The constraints are rate limits: **20 messages per minute into one
group**, ~30/second across chats, 4,096 characters per message. Only the first could bite, and
the rule that keeps it from biting is aggregation granularity: **aggregate per box, not per
leg**, since four legs × five concurrent boxes is twenty messages from one busy moment — the
group ceiling exactly. `retry_after` is honoured on a 429 as cheap insurance; a reconnect storm
is the one source of volume nobody plans, and the alerts lost to it would be the ones that
mattered.

---

## 7. Deploy plumbing

Images are built locally and shipped as tarballs. **The VPS never compiles and never holds
source.** Non-negotiable at any instance size.

- Caddy routes `/dhan/*` to the engine at the apex and the whole of `console.algogon.xyz` to
  it, with `encode` proven safe in front of SSE — measured: no `Content-Encoding` for
  `text/event-stream`, frames 1.5 s apart with ~2 ms delay.
- **`bb-web` is restarted after `compose up`.** The Caddyfile is a bind mount, so compose sees
  no change when its contents change, and `admin off` makes `caddy reload` impossible. Without
  the restart a Caddyfile edit ships, checksums clean, and silently does nothing — observed as
  `/dhan/*` staying 404 after a successful deploy.
- **`bb-login` is restarted for the same reason**, one step worse: it copies
  `/srv/sidecar/*.mjs` at container start, so a selector fix would not apply until the next
  restart. No validation step mirroring Caddy's, because a broken script costs a retried login
  while a loaded broken Caddyfile takes the edge down.
- **Caddy refuses to start without the Origin CA pair**, so `bb_assert_origin_cert` is
  load-bearing rather than defensive.
- Deploy gate is `mode: "http"` against `/health`, not `/ready`, so a broker-side auth failure
  cannot trigger an automatic rollback.
- `export.sh` stages `web/` and `sidecar/` by **explicit extension**. `.txt` is in the web
  filter because without it `robots.txt` was committed and never shipped, and the only symptom
  was a 404 nobody looks for. The sidecar gate also checks that the playwright image tag and
  the npm pin agree, because a mismatch installs a package expecting browser revisions the
  image does not carry and the only symptom is "Executable doesn't exist" at 08:00.
- A **bind mount of a missing path silently becomes an empty directory** rather than an error,
  which is why a staged directory that is never uploaded reads as a broken image.
- `export.sh` refuses to build if the root and stack `.env.example` files declare different
  variables.
- Rollback loads `engine.tar.gz` from `backup/rollback/images/<version>/`, **not** from loaded
  Docker images — so pruning images does not remove rollback targets.
- `no-new-privileges:true` on all containers.

### 7.1 Build tuning

`.cargo/config.toml` pins `-C target-cpu=x86-64-v3`; `Cargo.toml` carries `lto = "fat"`,
`codegen-units = 1`, `strip = "debuginfo"`.

**The build host is not the run host** — images compile on the workstation and ship as
tarballs, so `target-cpu=native` is wrong in both directions:

```
run host    Xeon Platinum 8259CL   avx512f/vl/bw/dq, avx2, bmi2, fma
build host  Core Ultra 7 155H      avx2 yes, avx512f NO
```

`x86-64-v3` over `cascadelake` because it is a portable microarchitecture *level* supported by
Cascade Lake **and every AMD Zen**, and the best-value resize candidates (`t3a.large`,
`c6a.xlarge`) are AMD — a `cascadelake` binary would SIGILL there.

`panic = "abort"` rejected: it contradicts the documented property that the HTTP server starts
before auth and never dies with it.

**mimalloc is the global allocator.** Measured cost rather than assumed benefit: RSS 6,432 kB →
7,688 kB (+19.5%), binary +208,864 B. It saves nothing here; it is a forward-looking choice for
the hot path Phase 8 will instrument, and reverting is one line. Note `.cargo/config.toml` is a
rustc flag and the `cc` crate does not read `RUSTFLAGS`, so mimalloc's C compiles at baseline
x86-64.

**Do not build on the VPS.** Fat LTO is the most memory-hungry configuration on a 908 MiB box
whose swap exists for Chromium; a sustained build burns t3 credits on the host serving the
public edge; and `native` there would pin the binary to Intel.

### 7.2 Cache

**Cloudflare's Browser Cache TTL overrides origin `Cache-Control`.** At 4 hours a stale
`style.css` rendered new HTML unstyled with dead JavaScript, which looks exactly like a broken
build. Set to **Respect Existing Headers**, with `Cache-Control: no-cache` on the apex handler
and the `:8080` loopback mirror. Query-string versioning was rejected — it works once, then
becomes a maintenance trap.

### 7.3 Resource reporting

`deploy.sh` closes with a `7/7 RESOURCES` section from `lib/resources.sh` — one read-only SSH
round trip reporting RAM, swap, disk, per-container memory and Docker's own usage, all in MiB
with percentages. It exists because a deploy that only names a version answers whether it
worked and nothing about whether the box can take the next one, which is a live question at
908 MiB with Postgres now resident.

Three measurement decisions, each of which was wrong in the obvious implementation:

- **RAM from `/proc/meminfo`, not `free`.** free's column meanings shifted across procps
  versions and its `used` is derived. `MemTotal - MemAvailable` is the kernel's own estimate of
  what a new allocation can get, so it is the figure that predicts an OOM. It reads higher than
  free's `used` because it refuses to count reclaimable cache as free.
- **Per-container percentages computed locally, not taken from `docker stats {{.MemPerc}}`.**
  That field is relative to the container's own limit where one is set: `bb-login` reports
  21.65% of its 512 MiB cap, which is 12.2% of the host. Printing Docker's number would
  overstate pressure by 1.8× on the container most likely to cause trouble.
- **Docker's SI sizes converted to MiB.** Mixing a `4.309GB` images line into an otherwise
  binary report is how it gets read as GiB and the disk arithmetic lands 7% off.

Reported before the failure exits, so a box out of memory or disk is measured on the deploy that
died — the case the report most exists for. `resource_report` cannot fail its caller: every
branch returns 0, because a reporting bug that reddened a good deploy would be worse than no
report. Thresholds warn at 85% RAM, 85% disk and 25% swap; swap warns at a fraction rather than
at any use, since the 4 GiB was added as the Chromium safety net and a little in use is the
design working.

---

## 8. Infrastructure

`t3.micro`, 2 vCPU, 908 MiB usable, 23 GB, `ap-south-1b`, `43.204.232.197`, instance
`i-010fd8ef6af58338b`, security group `sg-09235d5bae7dbf3c2`.

**Decision: stay on `t3.micro` and measure before provisioning.** Measured live:

| metric | value | reading |
|---|---|---|
| load average | 0.00 | idle |
| CPU steal | 0.078% | nowhere near burst throttling |
| `bb-engine` resident | 10.76 MiB | the engine is not the constraint |
| login sidecar peak | 167 MiB | well under the 300–500 MB assumed |
| OOM kills | none | no memory pressure yet |

No CPU case exists, and the combinatorial fear does not survive arithmetic: at flat ±5 a chain
has 11 strikes, so `C(11,2) = 55` boxes per chain and **11,825 across 215** as a ceiling — 645
at the default ±1 evaluation width. Under a million operations per 250 ms cycle on a 2.5 GHz
core.

Memory is the only real constraint. A **4 GiB swapfile** at `/swapfile`, mode 600, in `fstab`
with `vm.swappiness=10`, is the safety net. Poor as steady state, right for a process that
lives seconds a day.

Instance options harvested from the console for `ap-south-1` (791 types, On-Demand Linux):

| type | vCPU | GiB | USD/mo |
|---|---|---|---|
| `t3a.small` | 2 | 2 | 8.98 |
| `t3a.medium` | 2 | 4 | **17.96** |
| `t3.medium` | 2 | 4 | 32.70 |
| `t3a.large` | 2 | 8 | **35.99** |
| `c6a.xlarge` | 4 | 8 | **68.25** |
| `c6i.xlarge` | 4 | 8 | 124.10 |

- **No 4 vCPU instance exists with 4 GiB or less**, in any architecture. Four cores means 8 GiB
  minimum.
- **`t3.medium` is poor value.** `t3a.large` gives twice the RAM for $3.29/month more.
- **`c6i.xlarge` is not the cheapest 4-core** — `c6a.xlarge` is the same specs for roughly half,
  and the `c` family is not burstable so credit throttling disappears with it.

When a resize happens: **allocate an Elastic IP first.** Stop/start discards the auto-assigned
address, and `43.204.232.197` is referenced by two Cloudflare A records, `~/.ssh/config` and
Dhan's static-IP whitelist. Dhan allows two whitelisted addresses with a six-day reset — do not
burn both. Keep the EIP associated; unassociated ones are billed. The security group needs no
change since prefix-list rules are IP-agnostic. Enable **T3 unlimited** if staying burstable.
**Leave the volume at 23 G** — EBS grows and never shrinks. Avoid Graviton: arm64 images cannot
be built on the box.

### 8.1 Host hardening

Already correct: `PasswordAuthentication no` — which is what makes the world-open port 22
defensible — `PermitEmptyPasswords no`, `KbdInteractiveAuthentication no`, secrets 0600,
`docker.sock` `root:docker` with no TCP socket, engine as uid 10001, AppArmor enforcing 108
profiles, `unattended-upgrades` on, bounded Docker log rotation, clock synchronised via chrony
(**which TOTP depends on**), and 8080/8081 loopback-only in the iptables NAT rules rather than
merely in compose.

Fixed:

- **nginx was installed and systemd-`enabled`** with `listen 80 default_server`, sitting
  `failed` only because it lost the boot race to `docker-proxy`. A stop/start it won would have
  brought the edge up dark. **Purged**, since Caddy is the edge.
- SSH drop-in `99-blackbox-hardening.conf`: `PermitRootLogin no`, `X11Forwarding no`,
  `LoginGraceTime 30`, `AllowUsers ubuntu`. Safe to apply because `ssh.socket` is active, so a
  bad config could only affect new connections.

Declined under README rule 3, which forbids hardening a threat model that does not apply:
`read_only` and `cap_drop` on Caddy (needs `NET_BIND_SERVICE`, writes certificates — both risk
the edge for a small gain), `ufw` (the security group *is* the firewall; `DOCKER-USER` is empty
so ufw would not filter published ports, and a second layer is a second place to look during an
incident plus a lockout risk), `fail2ban` (brute force cannot succeed without passwords; 172
failed attempts in 24 h is noise), `MaxAuthTries 3` (breaks a client whose agent offers several
keys).

Observed, not a problem: the data volume root is `drwxr-xr-x` and only `root` and `ubuntu`
exist, both already privileged — worth remembering because the session file holds the access
token. `0.0.0.0:443/udp` is published for HTTP/3 but the security group has no UDP rule, so it
is unreachable rather than exposed.

### 8.2 The nginx-versus-Docker pattern, for reference

The sibling host `beonedge` runs nginx as its edge alongside 20+ containers with no contention.
Recorded because it is the correct answer whenever both are wanted on one box:

1. **Exactly one process owns 80/443.** Every container publishes `127.0.0.1:<high port>` and
   nothing else, under an allocation scheme — `4741x` production, `4742x` dev, `4743x`
   observability. Purely internal services publish nothing and talk over the Docker network.
2. **Explicit systemd ordering** — `nginx.service.d/override.conf` with `After=docker.service`,
   `Wants=docker.service`, `Restart=on-failure`. Required there because one vhost binds
   `172.17.0.1:8080`, which does not exist until Docker starts and cannot be bound early with
   `ip_nonlocal_bind=0`.
3. **Literal-IP upstreams.** nginx resolves `proxy_pass` names *at startup* and refuses to start
   on `host not found in upstream`. A container that is down then yields a transient 502 instead
   of a dead web server. Pointing `proxy_pass` at a Docker service name is the single most
   common way this pattern breaks.

For `algo_engine` the decision is **Caddy only, no nginx.** If nginx is ever wanted it goes
*behind* Caddy on a loopback port with `default_server` removed, plus that drop-in — never
competing for 80/443.

---

## 9. Market calendar and session

`src/market/` — `clock.rs`, `session.rs`, `calendar.rs`. One module owns every question about
what time it is, because the same arithmetic was previously answered in two places.

| boundary | value |
|---|---|
| login window | 08:00–08:30 IST |
| market session | 09:15–15:30 IST |
| end-of-day reset | 15:45 IST |

`MarketState` is `closed_weekend | closed_holiday | pre_open | open | post_close | reset`,
rendered directly by the console. `next_trading_day_iso` and the countdowns come from the same
module, so they cannot disagree with the state.

**`window.rs` moved out of `dhan_oauth`.** A market calendar is not an authentication concern;
it only lived there because the login window was the first thing that needed IST arithmetic.
`clock.rs` absorbed it and `instruments/trading_day.rs` as well, so two copies cannot disagree
about what day it is.

**Holidays are data, read from `data/market/holidays.txt`.** `calendar.rs` treats the file as
absent-means-weekends-only, so a missing file degrades to weekday logic rather than to a panic.
The file is **not populated** — NSE's annual list is the seed and that is an operator action.
Until it is, a holiday reads as a trading day, which is exactly why the empirical guard is
specified.

**There is no Dhan market-status or holiday endpoint.** Checked the v2 docs and searched; Dhan
publishes its holiday list as a marketing page, not an API. Scraping a page to decide whether
to trade is not acceptable.

**The reset is a real engine event, not a UI convention.** At 15:45 the run loop wakes on
`Wake::Reset(day)`, drops per-session counters, marks every pipeline stage `reset`, sweeps the
activity journal, and drains to Postgres if it is reachable. The console then reads as
deliberately idle rather than as dead.

The engine's `run()` races three sources — `enum Wake { Cycle, Reset, Control }` — because the
reset and a control change both need to interrupt a sleeping cycle. Before that, a switch
toggled at 09:00 would not have been noticed until the next cycle boundary.

---

## 10. The pipeline stage machine

`src/pipeline.rs`. The engine exposed one scalar `Phase`; the console flowchart needs a vector,
so the snapshot carries a `pipeline` array of ten stages with `status`, timings, `attempts`,
`detail` and `capability`.

`Status` is `idle | running | done | failed | blocked | reset`.

| # | stage | |
|---|---|---|
| 1 | `auto_login` | sidecar drives account id → TOTP → PIN |
| 2 | `authenticate` | Dhan consent exchange |
| 3 | `token_cache` | session file written |
| 4 | `instrument_download` | master CSV fetched |
| 5 | `instrument_parse` | CSV parsed to spot and option rows |
| 6 | `spot_master_list` | security master list built |
| 7 | `spot_subscribe` | **blocked** — subscribe layer reserved |
| 8 | `atm_band` | **blocked** — needs a first spot print |
| 9 | `option_subscribe` | **blocked** — subscribe layer reserved |
| 10 | `trading_engine` | **blocked** — the strategy is not built |

**One WebSocket, two subscription phases.** This corrects the blueprint, which drew a "second
WS conn". Stages 7 and 9 subscribe on the *same* socket — 3 messages then 48, **51 total**,
the number already on record for the open. It is also what makes the 4,945-of-5,000 cap and
its 55 spare mean anything; two sockets would put each comfortably under the cap.

Stages 7–10 return a `reserved_reason()` and report `blocked`. **They are not faked green.**
`Phase` also gained `Reset` and `Halted`, each with its own `/ready` reason, because the engine
can now be legitimately not-ready for a reason that is not a failure.

---

## 11. Metrics: latency rings and limit consumption

`src/metrics/` — `latency.rs`, `limits.rs`.

`Ring` holds 256 samples and sorts on the stack, so `last / p50 / p99` costs no allocation and
no dependency. A last value alone is close to useless when the question is whether the engine is
fast enough.

Percentiles are **nearest-rank**, `ceil(p·n/100) − 1`. The rounding form `(p·(n−1)+50)/100` was
written first and put p50 of `1..=100` at 51; a failing test caught it and the test was kept
rather than adjusted.

Six latency metrics: tick interval, universe scan, order placement, frontend update, backend
(1+2+3) and overall (1+2+3+4). Composites are computed, never guessed — if an input is `null`
the sum is `null`. **Frontend update is the only one measuring anything today**, computed
client-side over a 128-sample window from `Date.now() − frame.published_at_ms`.

**Dhan documents four rate classes, not one.** The blueprint listed a single "10/sec", which is
the order class; conflating them misreports headroom:

| class | per second | per day |
|---|---|---|
| Order | 10 | 7,000 |
| Data | 5 | 100,000 |
| Quote | 1 | unlimited |
| Non-trading | 20 | unlimited |

The **25/day consent cap is not in those docs** — it is known only from
`CONSENT_LIMIT_EXCEED` and is marked as an observed constant, not a documented one.

`exhausted` is inclusive: at 25 of 25 the limit is spent, not nearly spent. The spot poll is the
only market-data consumer, so the counters are `record_consent`, `record_rest_call` and
`record_quote_call`, reported as consumption against the cap rather than as a bare constant. A
cap with no consumption reading is what let the consent limit be walked into blind.

**Not every cap is a budget.** `LimitRow` carries `depletes`, and the 100-per-message ceiling is
the one row where it is false. Every other cap is consumed: approaching it is a warning and
reaching it is a fault. A subscribe message is batched to exactly 100 by construction, so the
inclusive `exhausted` test it shares with the budget rows is satisfied permanently, and the
console would paint a healthy invariant red. `depletes: false` suppresses the bar and the tone
while still printing the measured batch, so the row reads `100 of 100 per message` and means
"filled to the documented maximum".

**Correction.** Earlier versions of this section said market data is never polled because the
WebSocket carries it. That stopped being true when the spot bootstrap moved to
`POST /v2/marketfeed/ltp`: all 215 spots come back in one request, so `quotes_per_second` is now
measured rather than `not_built`. The feed still carries the option legs, which is where a
per-second refresh on 4,730 instruments actually matters.

---

## 12. Control switches

`src/control.rs`, persisted to `data/settings.json`. Five switches, each reporting
`value, available, locked, reason` so the UI can be honest about what it cannot offer.

| switch | state |
|---|---|
| broker automated login | wirable — gates the sidecar call |
| telegram control | `not_built` — the notifier is outbound only |
| telegram message updates | wirable — gates `notify()` |
| live trading | unavailable until an execution path exists |
| kill switch | pauses the engine and drops the feed; position exit unwired |

Live trading is `locked` during a session and renders unavailable rather than off, because a
toggle that looks armed and does nothing is worse than an absent one.

`POST /api/control/<switch>` takes `{"value": bool}` and answers 200, 400, 404 or 409 — 409
being the honest response to a switch that exists but cannot be moved right now.

**A kill switch that took 21 hours to engage** was the bug this phase caught. The control
endpoint wrote the setting and returned 200, but the run loop only re-read settings at a cycle
boundary, and outside market hours that boundary is the next morning. `control_signal` now
`notify_one`s the loop, which races it against the cycle sleep.

Persistence is a named-field struct with `#[serde(default)]` rather than a map, so an unknown
key in the file cannot silently become a switch and a missing key cannot panic a boot. State
survives restart — the kill switch in particular comes back as it was left.

---

## 13. Storage

`src/storage/` — `activity.rs`, `db.rs`, `drain.rs`. Landed as two commits because the journal
stands on its own without a database.

**Live state is not stored at all.** It lives in memory and streams over SSE; writing 250 ms
telemetry to a datastore would add I/O to the one thing that must feel instant.

**Activity journal** — `data/activity/<trading-day>.jsonl`, one file per day, which is exactly
the shape the console's collapsible day groups need. Records carry a `Severity`
(`INFO / WARN / ERROR / SUCCESS / MESSAGE`) alongside the existing domain `EventKind`, because
the blueprint's Type column is severity while `EventKind` is domain — one colours, one filters.
**Retention is 7 days**, swept at the reset. This is operational noise, not analytics material,
and it never goes to Postgres. The in-memory 200-entry ring stays as the live tail; the files
are what let a day group open after a restart.

**Postgres, not Redis, and `tokio-postgres`, not `sqlx`.** One writer; live telemetry never
touching a datastore; a 908 MiB box where Postgres wants 120–200 MiB against Chromium's
measured 167 MiB peak. Redis stays in `.devcontainer/compose.yaml` for local parity and does
not ship — it earns its place with a second process. `sqlx`'s compile-time checking needs
either a live database at build time or a committed offline cache, which is not worth the build
coupling for a handful of daily upserts.

**Migrations are embedded** via `include_str!` against a `schema_migration` table, applied at
engine startup and **retried at the top of every engine cycle** until they succeed. The
alternative — a one-shot `migrate` compose service, the pattern used on the sibling `boe_app`
stack — was rejected: embedding removes a container, removes anything for `export.sh` to stage,
and means a rollback tarball carries its own schema.

**The retry is not defensive padding; startup-only migration failed in production.** The first
deploy carrying a postgres service raced Docker's DNS for the new service, logged
`Temporary failure in name resolution`, degraded to file-only and never tried again — Postgres
healthy, engine reporting unreachable, `schema_migration` absent. `depends_on:
condition: service_healthy` is deliberately still **not** used, because it would stop the engine
booting whenever Postgres is broken, which inverts the property below. `ensure_schema()` is
guarded by a `migrated` flag so the settled path costs one atomic load, and a failed attempt
does not set it.

`Health::Ready` therefore means **connected and migrated**, not merely connected. Set by
`connect()` alone it described a TCP session, which is exactly the misleading state the 15:45
drain would have reported: DNS resolves by then, so the connection succeeds and the insert fails
on absent tables. Every drain would have failed, every day, while the console read ready.

**Correction to that reasoning.** "Removes anything to stage" was read as removing migrations
from the deploy contract, and it does not — it moves the contract from the deploy step to the
**build** step, which had no gate. The first release build after this landed failed with exit
101 because the Dockerfile copied `Cargo.toml`, `.cargo`, `src` and `tests` but not
`migrations`, so `include_str!` could not resolve. `.dockerignore` was not at fault: the file
sat in the build context, visible to Docker and invisible to the compiler — the same shape as
the `COPY .cargo` trap `export.sh` already guarded against. `export.sh` now asserts `COPY
migrations` exists, and separately that the `.sql` count in `migrations/` equals the
`include_str!` count in `db.rs`, because a second migration added to the directory and forgotten
in `MIGRATIONS` compiles clean and ships a binary whose schema silently lags the repository.

`0001_init.sql` creates `pipeline_run`, `limit_usage`, `setting_change`, `market_holiday`,
`box_candidate`, `box_order`, `box_fill` and `pnl_day`. The trade-side tables exist with no rows
because the execution path does not exist; the shapes are there so wiring it later is an
implementation rather than a migration.

**`Health` is a three-state enum, not a bool** — `Disabled` when `DATABASE_URL` is empty,
`Unreachable`, `Ready`. Empty configuration is a deliberate choice and must not read as a
fault.

**Postgres being unreachable does not stop the engine.** It runs, serves the console from
memory, keeps writing the journal, and reports storage degraded. A trading engine taken down by
its logging store is a worse failure than losing logs. `drain()` upserts the day's pipeline
stages and limit rows at 15:45 and is idempotent on `(trading_day, stage)`, so a retry after an
outage cannot double-count.

**Ticks are never stored.** 4,945 securities at one snapshot per second over 6h15m is roughly
**111 million rows a day**.

A live-database test caught the one real bug: `SystemTime` maps to Postgres `TIMESTAMP`, not
`DATE`, so a `trading_day` bind failed with `error serializing parameter 0`. Fixed by using
`time::Date` under the `with-time-0_3` feature.

**Deployment exists but is not deployed.** `compose.algo_engine.yml` carries a
`postgres:17-alpine` service with **no `ports:`**, reachable only as `postgres:5432` on an
`internal: true` network, `no-new-privileges`, data checksums, a `pg_isready` healthcheck and a
named volume. `POSTGRES_PASSWORD` and `DATABASE_URL` were added to the VPS `.env` on 2026-09-20
and the service is **live and healthy**. The password is 48 hex chars, generated on the VPS, and
appears twice — in `POSTGRES_PASSWORD` and inside `DATABASE_URL` — because Postgres reads the
parts while the engine parses a URL. Hex rather than base64 so the URL needs no
percent-encoding; if the two ever drift the engine reports `Unreachable` against a healthy
database.

---

## 14. Console: the Engine Master Control Page

`ui/src/pages/EngineMasterControl.tsx` with nine panels under it. The blueprint at
`Raw/Untitled-2026-09-19-1102.excalidraw` is the information architecture; its prose
annotations were instructions, **not UI copy**.

Panels: control switches, limits, engine telemetry, feed telemetry, subscription telemetry,
activity log, latency universe, live pipeline, and the login card. Only the switches are
interactive; everything else is a readout. Layout is a 12-column grid weighted by string
length, not by equality.

**`Value.tsx` is the no-placeholder contract in one component.** It takes a `Metric<T>` and
renders three states apart: `NOT BUILT` for `capability: "not_built"`, a dimmed em dash for
`value: null` with the capability present, and the number otherwise. Loaded against the live
engine the page showed **32 NOT BUILT cells and 11 waiting cells** — the honest picture, since
nothing about profit, orders or arbitrage legs exists yet. On a trading dashboard, confusing
"the feed is dead" with "we never wrote that code" is how money is lost.

Visual system: near-black `#0a0b0d` ground — chosen over the apex's `#16171b` because this is a
cockpit stared at for hours while the apex is a public page — mono with tabular numerals for
all data so live values never reflow, status as tinted pills rather than coloured words, log
rows keyed by a 2 px severity border, and a 32 px dot ground behind panels costing one CSS
gradient.

Performance: **no chart library and no animation framework.** The flowchart is hand-authored
SVG, all motion is CSS, so animation costs zero re-renders and no JS frame loop. Cadence stays
server-driven from `BLACKBOX_PUBLISH_INTERVAL_MS`; the UI is a function of the last frame
received and CSS makes it look live at any cadence. Bundle is 217 kB JS and 11 kB CSS.

Three things rendering found that reading would not have:

- The flowchart SVG filled its twelve-column panel and was **magnified 2.4×**, so 9.5 px node
  labels painted at 23 px. `.flow` is capped at 820 px with the pipeline in a two-column body.
- `.grid` needed `align-items: start`; stretching panels to the tallest in the row left voids.
- `Live pipeline` needed span 12, not 5, or the ten stage rows wrapped their labels.

Two regressions were caught by tests that already existed, and in both cases the reflex was to
weaken the assertion: `SubscriptionTelemetry` initially dropped the per-underlying chain list
and the dropped-underlying sentence that `App.test.tsx` asserts on, and `LinkStatus` lost the
error span that is the only surface showing why the stream is down. Both were restored instead.

Deferred deliberately: **no routing** — the page is mounted directly, because the other two
pages are still being designed and a router for one page is scaffolding. The
Spectator/Master indicator needs inbound Telegram and does not exist, so the page always opens
in Master.

`ui/scripts/` holds the three Playwright harnesses this work is verified with, run as
`npm run shot`, `npm run align` and `npm run labels`. `align.mjs` is the one that matters: it
asserts the grid rules mechanically — zero row raggedness, every row flush to the content edge,
one gutter width, and no near-miss between left edges or between right edges — so the next layout
change is checked by measurement rather than by eye. `labels.mjs` exists because a fixed label
column silently truncated two labels once.

---

## 15. Tooling traps worth not rediscovering

- **`pkill -f` kills the agent's own shell** when the pattern also appears in its command line.
  Use `[p]attern`. This has cost time twice, once producing a wrong measurement that looked
  like a 33% memory improvement.
- **Measure with an explicit pid** from `$!`, and print `comm` and thread count, rather than
  matching a pattern.
- `objdump -d | grep -cw vfmadd` returns 0 even when FMA is present, because `-w` cannot match a
  prefix of `vfmadd213sd`.
- The Cloudflare dashboard and Angular Material make **programmatic clicks silent no-ops**.
  Prefer an API; where a click is unavoidable, dispatch `.click()` in page context rather than
  through Playwright's actionability checks.
- The binary contains 35,466 zmm references in `aws_lc_*_avx512` and `crc32fast`. They are
  CPUID-dispatched and harmless on AMD.
- **A file in the Docker build context is not a file the compiler can see.** `include_str!`
  resolves against the build stage's filesystem, so a path that exists in the repository and is
  not excluded by `.dockerignore` still fails to compile unless something `COPY`s it. Cost one
  broken release build; `export.sh` now gates on it.
- **A Rust test file at the top level of `tests/` is its own integration-test crate.** Cargo
  auto-discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper — `tests/pipeline/stages.rs`, not
  `tests/pipeline.rs`.
- **`env -u DHAN_API_KEY` does not unset the variable for the process** — it clears it from the
  inherited environment, which is precisely what *enables* dotenv to populate it from `.env`.
  The precedence trap in reverse.
- `SystemTime` binds to Postgres `TIMESTAMP`, not `DATE`. A `DATE` column wants `time::Date`
  under `tokio-postgres`'s `with-time-0_3` feature.
- **`axum::extract::Query` needs the `query` feature**, which is not enabled here. `RawQuery`
  plus a small helper avoids pulling it in for one endpoint.
- `npm install --prefix /` fails with `Tracker "idealTree" already exists`.
- The Playwright container image ships browsers at `/ms-playwright` but **not** the `playwright`
  npm package, and `NODE_PATH` does not apply to ESM imports.
