# Architecture plan — autonomous operation

Agreed 2026-09-17. This is the target the repository is being moved to. It replaces the
one-shot, operator-driven engine described in `SESSION_HANDOFF.md`.

The goal is a system that logs itself in, runs unattended through a trading day, reports
what it did over Telegram, and exposes its control surface only to me. Human interaction
is designed out rather than scheduled in.

---

## 1. What this replaces

| before | after |
|---|---|
| three auth modes (`web`, `token_url`, `manual`) | one OAuth consent flow, driven by a browser automation |
| a human completing 2FA in a browser | TOTP generated in-process from the enrolment seed |
| callback on `http://127.0.0.1:8787` | callback on the engine's own listener at `https://algogon.xyz/dhan/callback` |
| `web` mode cannot run headless | `web` mode is the only mode, and runs headless |
| console not reachable | console behind Cloudflare Access with Google sign-in |
| no order feedback | `POST /dhan/order-updates` journalling Dhan postbacks |
| no notifications | Telegram for trades, end-of-day P&L, and login failures |

Nothing about the subscription model changes: NSE-only, front expiry, spot at the top of
the hierarchy, 3,171 instruments on one connection.

---

## 2. Target topology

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
                                       │ invokes once a day
                              ┌────────▼─────────────────┐
                              │  bb-login   (ephemeral)  │
                              │  Playwright + Chromium   │
                              │  exits after ~30s        │
                              └──────────────────────────┘
```

Two origins, deliberately. The public hostname must stay reachable unauthenticated
because Dhan's servers call it and cannot sign in. The console hostname must never be
reachable unauthenticated. Splitting by hostname is what makes both true at once, and it
keeps `/api/stream` same-origin for the console so the SSE design is unaffected.

`web/` keeps its job: the public face at the apex. `ui/` is the console. They are
different audiences and stay different artifacts.

### 2.1 Console update model

The publish rate is **250 ms (4 Hz) by default, tunable down to 1 Hz or 0.5 Hz** via
`BLACKBOX_PUBLISH_INTERVAL_MS`. A 20 Hz console was explicitly rejected: nobody reads a
screen that fast, and on two cores it spends CPU serialising snapshots that are discarded
by the next repaint. The engine still processes every feed frame; only the wire is capped.

On connect the console receives a **complete current snapshot immediately**, before any
state change, so opening the page is never a blank wait. That is already implemented.

The part that needs care: coalescing **skips** intermediate states rather than queueing
them. If the engine goes `authenticating → auth_failed → authenticating` inside one
250 ms window, the console sees only the last of those. `sequence` makes the loss visible
— a gap proves something was missed — but a gap cannot say *what* was missed.

That is acceptable for continuously varying numbers, where only the latest value matters,
and unacceptable for **discrete events**, where the fact that a thing happened is the
information: a login attempt, a feed disconnect, a rejected order, a postback arriving.
Those must survive a coalesced window.

**Decision: carry a bounded ring buffer of recent events on the snapshot**, appended by
the engine and never overwritten by coalescing. A frame then answers both questions — the
current state, and every discrete thing that happened since the client last saw one. The
console renders it as a timeline. This keeps the wire slow without making the record
lossy, and it means logging in later still shows what occurred while nobody was watching.

Bounded, because it is a display aid and not the audit trail: durable history belongs in
the postback journal and in Telegram, which are both append-only and survive a restart.

### 2.2 Feed cadence, established

Dhan support states plainly that the WebSocket is **not tick-by-tick**: it is *event-based
snapshot data delivered on a second-by-second basis*, accessible **during market hours**
for all supported instruments.

Three consequences:

- Each instrument updates on its own event, not in a synchronised global wave, but no
  instrument refreshes faster than roughly 1 Hz.
- A console publish interval below 250 ms therefore buys nothing — the source is slower
  than the wire. 250 ms stands as the floor worth using.
- **Quotes can be up to a second stale.** For a box that is material: the edge is a few
  rupees against a width, and a second is long enough for it to disappear. The depth gate
  and `feed_age_ms` exist precisely so a stale book is visible rather than assumed fresh.

"During market hours" is also the most likely explanation for connections being reset
immediately after a successful handshake outside them — though see §5.9, since stale app
credentials now look like a better fit.

---

## 3. Authentication

### 3.1 One mode

`AuthMode`, `select_mode` and the whole dispatch are deleted. After this there is exactly
one path — Dhan's OAuth consent flow — and the only question is who drives the browser:
the Playwright sidecar normally, a human as fallback. That is not a mode, it is an actor.

Deleted with it: `src/access_token/` in full, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`,
`DHAN_ACCESS_TOKEN`, `tests/access_token/`, and the auth-mode table in the README.

A known bug disappears with that deletion rather than needing a fix:
`access_token::saved_token()` accepted a cached token on expiry alone, never checking it
belonged to the configured `DHAN_CLIENT_ID`, and it was consulted *before* the OAuth path
that does check. Switching accounts would have reused the previous account's token. The
surviving OAuth check is the correct one; confirm it is the one left standing.

Before deleting, confirm nothing needed lives only in `access_token/expiry.rs` — the
JWT-`exp` fallback and the millisecond-versus-seconds disambiguation. The OAuth path has
its own `parse_expiry` and Dhan always states `expiryTime`, so the expectation is that
none of it is load-bearing. Verify rather than assume.

### 3.2 TOTP in-process

Dhan's second factor is a TOTP, which is `HMAC-SHA1(seed, floor(unix_time / 30))`
truncated to six digits. Holding the enrolment seed means the engine computes the code
itself, offline, indefinitely. No Telegram round trip, no human, no second failure domain.

- `DHAN_TOTP_SECRET` holds the base32 seed, owner-only like every other credential.
- Never log it, never send it over Telegram, never pass it to the browser container.
- Verified against the six RFC 6238 SHA-1 vectors, and cross-checked against an
  independent implementation on the live seed — both produced `411394` in the same window.
- `--totp` prints the current code and its remaining validity, which is how to confirm a
  seed matches the authenticator app.

**Gotcha worth knowing, cost an hour to find.** `dotenv` deliberately does not override a
variable that is already set in the environment — that is what lets a container inject
configuration directly, as the README says. The consequence is that a variable **exported
empty** in the calling shell silently shadows a correct value in `.env`, and the failure
looks like a parsing bug rather than a precedence one. The tell is the error: a missing
variable says `Missing DHAN_TOTP_SECRET`, whereas an empty one gets past `env::var` and
fails later in decoding.

### 3.3 The login sequence

Dhan's login form takes three inputs **in this order**, and the order is load-bearing for
the automation:

1. **phone number** — `DHAN_ACCOUNT_ID`
2. **TOTP** — six digits derived from `DHAN_TOTP_SECRET`
3. **account PIN** — `DHAN_ACCOUNT_PIN`

The TOTP sits in the middle, not at the end, which constrains how it is handed over. A
code generated at invocation has to still be valid when the browser reaches the second
field, several seconds later, and a 30-second window can be nearly spent when the sidecar
starts.

**Rule: wait for a fresh window before invoking.** If `seconds_remaining()` is under 20,
sleep to the next boundary, then generate. That guarantees the sidecar receives a code with
at least 20 seconds left, which is ample for one form field, and it keeps the seed inside
the engine. `seconds_remaining()` exists for exactly this.

The alternatives were considered and rejected: giving the sidecar the seed would move the
secret out of the engine and lose the whole point; passing two consecutive codes is a guess
dressed as robustness; and a callback endpoint for the sidecar to fetch a fresh code adds a
route to solve a problem that waiting for a boundary solves for free.

### 3.3 The callback moves onto the engine's listener

`browser_callback::bind()` parses the redirect host as an `IpAddr` and rejects anything
that is not `http://127.0.0.1` or `http://[::1]`. Verified against the new URL:

```
$ DHAN_REDIRECT_URL="https://algogon.xyz/dhan/callback" blackbox_trage --dhan-login
Error: Automatic Dhan callback requires a numeric loopback address
```

It cannot be patched in place either — the main server already holds 8081, so a second
listener on the same port is impossible. `GET /dhan/callback` moves onto the main router,
and the login task waits on a slot the handler fills. Port 8787 disappears entirely.

Two properties of the old design are worth carrying over:

- The old code bound its listener *before* generating a consent, so a port clash was
  discovered without burning a consent. The equivalent now is to refuse to start a login
  unless the route is actually being served.
- `callback_token()`'s checks stay as they are: exactly one nonempty `tokenId`, and every
  other query parameter matching `DHAN_REDIRECT_URL` exactly. Only the host restriction
  is relaxed.

### 3.4 Surviving a public callback

Once the route is public, anyone can call it. What is *not* at risk: `validate_session`
already rejects a session whose `client_id` differs from ours, so a stranger cannot
install their own Dhan session into the engine.

What is at risk is the login itself. The old slot was capacity-1 `try_send`, first
arrival wins — so junk arriving mid-login makes the real callback get 409 and the login
fails for no visible reason.

Mitigation, in order:

1. **Validate before consuming.** Exchange the `tokenId` first; complete the login only
   if the resulting session matches our `client_id`. Junk costs one upstream call instead
   of breaking the login.
2. **Cap attempts per pending login,** otherwise the endpoint is a free way to make us
   hammer `auth.dhan.co` with our own `app_secret` attached.
3. **Answer 409 plainly when no login is pending.** This is an operator tool, not a
   public API; there is no value in being coy.
4. **Open question:** does Dhan's `consentApp-login` round-trip a `state` parameter? If
   it does, a nonce is cleaner than exchange-then-validate. Unverified.

### 3.5 The login sidecar

A separate container, invoked for a login and then gone. Chromium is 300–500 MB resident,
which cannot share a 1 GB box with the engine as a long-lived service. Thirty seconds a
day, then the memory returns.

The engine generates the TOTP and passes the six digits to the sidecar at invocation. The
seed never leaves the engine; the sidecar only ever holds a phone number, a PIN, and a
code that dies in thirty seconds. That is the security property worth designing around.

Tooling note: the Rust `playwright` crate is a thin wrapper that still downloads and
shells out to the Node driver, and it is barely maintained. The realistic choices are
official Playwright (Node or Python) inside the sidecar, or `chromiumoxide` for native
Rust over CDP. Playwright is preferred: its auto-waiting is worth real money against a
page we do not control.

**Runtime: Node, not Python.** Playwright's core *is* a Node driver; the Python binding
ships that same driver and talks to it over a pipe. Python therefore means three processes
— interpreter, Node driver, browser — where Node means two, plus an IPC bridge and a
slower cold start for no benefit. `chromiumoxide` would drop Node entirely and save
perhaps 50 MB, but it trades away auto-waiting against a page we do not control, which is
the wrong trade for something that runs once a day and must not fail at 08:00.

The language is the small variable, though. Chromium dominates everything: roughly
300–500 MB resident against Node's ~40 MB. What actually matters:

- **Install Chromium only** — `playwright install --with-deps chromium`. The official
  images bundle all three browser families and run 1.5–2 GB.
- **Do not bundle the image into the release tarball.** Pin an upstream Playwright image
  and pull it on the VPS, mounting the login script from the deploy tree — the same
  pattern already used for Caddy, which is pulled rather than shipped. The script is one
  file; shipping a 1.5 GB tarball on every deploy to send it is absurd.
- **Block images, fonts and media** via route interception. On a login page this is the
  single largest saving in both time and memory, and it costs three lines.
- **`--disable-dev-shm-usage`, or `--shm-size=256m` on the container.** Docker's default
  `/dev/shm` is 64 MB and Chromium crashes against it. This is the most commonly hit
  gotcha in containerised Playwright and the failure looks like a mysterious browser
  disconnect rather than a resource error.
- `--disable-gpu` and `--disable-extensions`. Avoid `--single-process`, which saves memory
  and breaks unpredictably. Avoid `--no-sandbox` unless the container makes it necessary;
  it is the standard reflex and it removes a real boundary around a page we do not
  control.

Cold start is then dominated by Chromium launch (~1 s) and the login itself, so runtime
choice is worth a few hundred milliseconds out of several seconds. It is the right call,
just not the one that decides whether this fits on the box.

Sidecar contract:

- input: phone number, PIN, a fresh TOTP, and the consent URL
- output: the `tokenId` from the redirect, or a typed failure
- on failure: a screenshot and the page URL, so a DOM change is diagnosable
- resource cap: `--memory=768m`
- the engine performs the token exchange; the sidecar never sees the access token

### 3.6 Schedule

**One unconditional login per day, at a random moment inside 08:00–08:30 IST.**

The randomisation is deliberate: a login arriving at exactly the same second every day is
a signature. A random offset within the window looks like a person.

Explicitly rejected: triggering on remaining token lifetime. A Dhan token lives 24 hours
from generation, so a "refresh at six hours remaining" rule fires at T+18h and walks
backwards six hours every day, reaching market hours inside a week. A fixed window has no
drift. Worst case the previous token expires a few minutes before the new one is minted,
which is irrelevant against a 09:15 open.

- Window 08:00–08:30 leaves 45 minutes of margin before the open for retries.
- Retry with backoff until 09:05, then alert over Telegram. The failure must be known
  more than an hour before the open, not at 09:14.
- `POST /api/dhan/login` forces a login on demand, for testing and recovery.
- Run every day including holidays. It is cheap, and it keeps the path exercised.
- The consent URL is published as `login.consent_url` on the state snapshot so the
  console can offer a link when automation fails. Since the console sits behind Access,
  that link is protected — which matters, because a consent URL is a capability.

`/ready` gains a reason distinguishing "waiting for login" from "the broker rejected
authentication". They are different faults with different responses.

---

## 4. Access control and privacy

The console shows trade history, positions and settings. It must not be publicly
readable. A hidden key combination does not achieve that: the bundle is downloadable and
`/api/state` answers `curl` regardless of what the page does.

**Decision: Cloudflare Access on `console.algogon.xyz`, Google sign-in, single allowed
email.** Zero code in the engine, and the console is never served to an unauthenticated
request.

The hidden gesture may still exist as the entry point so there is no visible login UI,
but it is decoration over a real gate, never the gate itself.

Non-negotiable: **the gate covers the static assets, not only `/api`.** A downloadable
bundle leaks the endpoint list and screen structure even when the data is protected.

### 4.1 Cloudflare dashboard walkthrough

Google as an identity provider, first. No Google Workspace account is needed — a plain
Google account works, and the Access policy is what restricts who gets in.

1. **Google Cloud Console** → create a project → **APIs & Services** → **Credentials**.
2. **Configure Consent Screen** → *Get started* → app name and support email → Audience
   type **External** → contact information → accept the data policy → **Create**.
3. On the OAuth overview, **Create OAuth client** → Application type **Web application**
   → name it.
4. **Authorized JavaScript origins**: `https://<team-name>.cloudflareaccess.com`
5. **Authorized redirect URIs**:
   `https://<team-name>.cloudflareaccess.com/cdn-cgi/access/callback`
6. Open the client and copy the **Client ID** and **Client secret**.
7. **Cloudflare dashboard** → **Zero Trust** → **Integrations** → **Identity providers**
   → **Add new identity provider** → **Google**. Paste the Client ID (shown as *App ID*)
   and Client secret. Optionally enable **PKCE**. **Save**.
8. **Test** next to Google, on the same page, before going further.

The team name is chosen on first entry to Zero Trust and becomes
`<team-name>.cloudflareaccess.com`. The Free plan covers 50 users.

Then the application:

9. **DNS** → add an `A` record `console` → the origin IP, **Proxied** (orange cloud).
   **SSL/TLS** mode must be **Full (strict)**; on *Flexible*, Cloudflare speaks plain
   HTTP to an origin that redirects to HTTPS, which is an infinite redirect loop that
   looks like the site being down.
10. **Zero Trust** → **Access controls** → **Applications** → **Add an application** →
    **Self-hosted**.
11. Name it, set a session duration, and set the public hostname to
    `console.algogon.xyz`. Leave the path empty so the whole host is covered.
12. Select **Google** as the only identity provider and turn **off** One-time PIN, so
    email OTP is not a second way in. Optionally enable **Apply instant authentication**
    to skip Cloudflare's own login page and go straight to Google.
13. Add a policy: Action **Allow**, Include → **Emails** → my Google address.
    Use an explicit email, **not** *Email domain*. A domain rule on `gmail.com` would
    admit every Google account on earth.
14. Do **not** put Access in front of `algogon.xyz`. `/dhan/callback` and
    `/dhan/order-updates` must stay reachable, because Dhan's servers cannot sign in.

### 4.2 Closing the origin bypass

Access is enforced at Cloudflare's edge, so anyone who learns the origin IP can skip it
entirely. This is already true today: `curl --resolve algogon.xyz:443:<origin-ip>` returns
200 because the security group opens 80/443 to `0.0.0.0/0`. Two fixes:

- restrict the security group to [Cloudflare's ranges](https://www.cloudflare.com/ips/),
  keeping 22 as it is; or
- run `cloudflared` and close inbound 80/443 completely, so the origin has no reachable
  ports at all.

The tunnel is strictly better and removes the whole bypass class rather than narrowing
it. Note the coupling either way: once the origin only accepts Cloudflare, moving a
record to grey-cloud takes the site dark.

Verification: from an incognito window, `console.algogon.xyz` must prompt for Google and
admit only my address; a second Google account must be refused; and
`curl --resolve console.algogon.xyz:443:<origin-ip>` must not return the console.

### 4.3 Crawlers

Advisory, so hygiene rather than defence — the real protection is §4.1.

- `robots.txt` with `User-agent: *` / `Disallow: /` on the console host.
- `X-Robots-Tag: noindex, nofollow` from Caddy.
- Name the AI agents explicitly: `GPTBot`, `ClaudeBot`, `Google-Extended`, `CCBot`,
  `PerplexityBot`, `Bytespider`, `Amazonbot`, `meta-externalagent`.
- Enable Cloudflare's AI scraper block.
- The public page must not link to the console.

`ui/index.html` already carries `<meta name="robots" content="noindex, nofollow">`.

---

## 5. Subscription universe

**Decided.** This is the set the engine subscribes to; the strategy's evaluation window is a
separate, narrower number.

### 5.1 The set

| pool | mode | count | detail |
|---|---|---|---|
| spots | Ticker | **215** | 5 index + 210 NSE F&O stocks, fixed, no changes |
| option legs | Full | **4,730** | 215 chains × 11 strikes × CE+PE, front expiry |
| **total** | | **4,945** | 54 messages, **1 connection**, 55 spare |

Options are **flat ±5 per side**: 5 strikes below ATM, ATM, 5 above — 11 strikes, always
odd, ATM always the centre at 09:15. Counting per side rather than per total is why
oddness and centring fall out by construction instead of needing a check.

### 5.2 Strike eligibility: paired and on-scheme

A strike enters the window only if it satisfies **both** rules. Verified against the
2026-09-17 master; neither rule costs a single slot, because every one of the 215 chains
still has at least 11 eligible strikes.

**Paired.** The strike must carry both a CE and a PE. A box needs a call and a put at each
of `K1` and `K2`, so a one-legged strike cannot form one and would waste a subscription
slot. 30 strikes across 6 chains are unpaired, and they are **interior**, not at the ladder
edge — `MPHASIS 2338` and `ULTRACEMCO 11360` both sit one strike from the middle. A window
taken over listed strikes rather than eligible ones would silently subscribe up to three
dead legs on `ULTRACEMCO`.

**On-scheme.** The strike must belong to the chain's own strike ladder. Six chains carry a
second, parallel ladder left behind by a corporate action, and it is not a data fault. Three
independent proofs:

- The off-scheme strikes exist **only in the front expiry**. `ULTRACEMCO` has 23 of them on
  2026-09-29 and zero on 2026-10-27 and 2026-11-23, because an adjustment touches contracts
  that existed at the time while later expiries are listed clean.
- Within a chain every off-scheme strike shares **one constant remainder** — a uniformly
  shifted ladder, not scattered noise:

  | chain | modal step | off-scheme remainder | count |
  |---|---|---|---|
  | ULTRACEMCO | 100 | 60 | 16 |
  | INDUSTOWER | 5 | 1 | 22 |
  | KALYANKJIL | 10 | 5 | 18 |
  | HINDPETRO | 10 | **0.75** | 12 |
  | TECHM | 20 | — | 3 |
  | MPHASIS | 50 | — | 1 |

- `HINDPETRO`'s remainder is **0.75**. No exchange lists strikes at 75-paisa increments;
  that value is only reachable by a ratio adjustment.

This also answers how these names trade F&O normally with a leg missing: the clean ladder is
fully paired and that is where trading happens. An adjustment rewrites **existing open
contracts**, not the whole grid, so a one-sided adjusted contract exists wherever only that
side had open interest.

Pairing alone is insufficient. Of the 72 off-scheme strikes, only 29 are unpaired — the
other 43 are paired and would pass a pairing filter, including all 12 of `HINDPETRO`'s. They
are excluded anyway because adjusted contracts accrue no new open interest, so they would
fail the depth gate later after spending a slot, and because interleaving two ladders
corrupts any step calculation: `ULTRACEMCO`'s raw gap histogram reads 100×77, 200×18, 60×7,
40×7, where the 60s and 40s are the two ladders crossing.

Implementation: group eligible strikes by `strike % modal_gap` and keep the **largest**
remainder class. That survives the case where adjusted strikes outnumber clean ones, which
a plain `strike % step == 0` test would not.

Checked and clear: lot size is identical on both ladders — `ULTRACEMCO` is 50 either way —
so there is no quantity mismatch hazard in a box that mixed them.

One residual case is not a corporate action. `PAYTM 1220 CE` is unpaired on an otherwise
clean ladder, and its security id is `100611` while the neighbouring 1200 and 1240 pairs are
`135920`–`135923`, a consecutive block. So 1220 was inserted later and alone — either a
genuine one-sided on-demand strike or a propagation lag in the master. The pairing rule
handles it either way, which is the point of having both filters rather than reasoning about
causes at runtime.

### 5.3 Why Full mode

Bid, ask and their quantities exist only in the Full packet's depth array. Ticker (16
bytes) is LTP and timestamp; Quote (50 bytes) carries volume and *aggregate* buy/sell
totals but no touch prices. Full (162 bytes) carries five depth levels of 20 bytes — bid
qty, ask qty, bid orders, ask orders, bid price, ask price — where level 1 is the touch and
the remaining four let a fill larger than one lot be priced.

Spots stay in Ticker because ATM only needs a last price.

20-level depth stays rejected: it caps at 50 instruments per connection, so 4,730 legs
would need 95 connections against a ceiling of 5.

### 5.4 Evaluation width is independent

The console configures how many strikes either side of ATM the strategy *evaluates*:
**±1 by default, ±2 optionally, ±3 available.** Boxes are formed from strike pairs inside
that set.

| eval | strikes | boxes per chain | across 215 | drift tolerance |
|---|---|---|---|---|
| ±1 | 3 | 3 | 645 | 4 strikes |
| ±2 | 5 | 10 | 2,150 | 3 strikes |
| ±3 | 7 | 21 | 4,515 | 2 strikes |

Keeping the two numbers separate means retuning the console needs **no re-subscription**,
and ordinary spot drift needs none either. Drift tolerance is the gap between subscription
and evaluation width — how far ATM can walk before evaluation reaches past subscribed
strikes. At the default ±1 that is 4 strikes, roughly 0.84% on NIFTY and over 5% on a
median stock.

This also settles the rayon question for now: 645 boxes per cycle at 4 Hz is arithmetic
one core will not notice.

### 5.5 Why ±5 flat, measured

Complete front-expiry chains for all 215 are impossible, not merely expensive:

| | underlyings | strikes | contracts |
|---|---|---|---|
| indices | 5 | 1,478 | 2,956 |
| stocks | 210 | 13,530 | 27,030 |
| **total** | **215** | **15,008** | **29,986** |

With spots that is 30,201 instruments — over the 25,000 account ceiling by 5,201, and
needing 7 connections against a cap of 5. Even stripping the spots and maxing all five
connections leaves 4,986 contracts short. A strike window is the only way this universe
exists at all.

Flat scaling, all 215:

| flat | options | +spots | conn | spare | index share | NIFTY cov | IDEA cov |
|---|---|---|---|---|---|---|---|
| ±4 | 3,870 | 4,085 | 1 | 915 | 90 | 0.8% | 26.7% |
| **±5** | **4,730** | **4,945** | **1** | **55** | 110 | 1.1% | 33.3% |
| ±6 | 5,590 | 5,805 | 2 | 4,195 | 130 | 1.3% | 40.0% |
| ±8 | 7,310 | 7,525 | 2 | 2,475 | 170 | 1.7% | 53.3% |

±5 is the widest flat window that fits one connection. ±6 crosses 5,000, and that is a
code cost rather than a quota cost: the engine opens one socket today, so a second means a
connection pool, per-socket subscribe sequences and independent backoff, with the failure
mode that one socket dies and half the universe goes stale while `/ready` still reports
connected. Not worth paying for strikes that go almost entirely to chains that cannot
trade a box — at ±8 the five indices are 170 of 7,310 contracts, 2.3%.

A per-underlying percentage band was evaluated and rejected. It is genuinely more
efficient — `[4,10]` per side reaches ±1.8% index coverage in 3,990 contracts, better than
flat ±8 at 7,310 — because strike step is not proportional to price, ranging from 0.138%
of strike on NIFTYNXT50 to 6.667% on IDEA, a 48× spread. It was rejected because one flat
number is simpler to reason about and to configure, and because the intended evaluation
width of ±1 makes the extra index depth unnecessary: ±5 already gives four strikes of
drift. Revisit if index re-centring turns out to be frequent in practice.

### 5.6 The 55 spare slots

The count is deterministic — exactly 11 strikes per chain regardless of how many NSE
lists — so intraday strike additions do **not** consume the margin. Two things do:

- **A growing F&O list.** Each new underlying costs 22 contracts plus one spot, so 55
  spare absorbs two new names. NSE revises the list monthly, and the catalog is rebuilt
  each trading day, so this surfaces at startup rather than mid-session.
- **Re-centring transients.** Subscribing a shifted window before unsubscribing the old
  one would briefly need up to 22 extra slots for that chain. **Unsubscribe first, then
  subscribe.**

The existing startup report already prints connections required plus spare or overflow
against a single connection, so drift past the limit is caught on the next run rather
than discovered as a second connection.

### 5.7 Bootstrap sequence

ATM needs a spot price and a spot price only arrives over the feed, so this is inherently
two-stage:

1. Subscribe the 215 spots in Ticker — 3 messages.
2. Take the first print per underlying.
3. ATM is the **nearest listed strike** to spot, taken from that chain's actual strike
   ladder rather than by rounding spot to a step, because real ladders have holes.
4. Select ATM ±5 and subscribe in Full — 48 messages.

Before 09:15 the feed serves the previous close, so a universe seeded pre-open can be
several strikes off after the opening gap. With four strikes of drift at eval ±1 an
ordinary index gap is absorbed; a results-day gap on a single stock is not, so re-centring
applies to a small subset and costs a handful of messages, not a rebuild. Hysteresis stops
re-subscribe thrash when spot sits between two strikes.

### 5.8 The depth gate

A long box at `K1 < K2` is: buy `C(K1)`, sell `C(K2)`, buy `P(K2)`, sell `P(K1)`. The side
that matters differs per leg:

- **buy** legs need **ask** depth — `C(K1)`, `P(K2)`
- **sell** legs need **bid** depth — `C(K2)`, `P(K1)`

Gate: the minimum across those four of the correct-side quantity at the touch must be at
least `lot_size × lots`. Lot size varies per underlying and is already parsed onto
`OptionContract`. This matters because a box needs all four legs or none — a partial fill
leaves naked directional risk, which is the one outcome this strategy exists to avoid.

Most of the 210 stocks will probably fail this gate. IDEA at ₹15 with ₹1 strikes gives a
box width of ₹1 against four bid-ask spreads. That can only be measured live, so plan for
a working set: subscribe broad, record which names ever presented a fillable four-leg box,
and reallocate slots to the names that actually trade.

### 5.9 Unverified, each affecting the design

**Blocking, observed live:** `auth.dhan.co/app/generate-consent` answers **HTTP 401** with
the credentials currently in `.env`, so no login can complete — automated or manual. The
likely cause is that generating the new API key left the old `app_id`/`app_secret` stale.
This also fits the WebSocket resets better than the market-hours theory: a revoked app
would fail the feed handshake the same way, immediately after a successful upgrade.
Re-copy the key and secret for `arbitrage_algo` from the Dhan dashboard before anything
else is diagnosed.

- Can Ticker and Full subscriptions coexist on one connection? Request codes 15 and 21 are
  separate messages; whether one socket accepts both is undocumented here. If not, spots
  need their own connection — harmless at 215, and it would raise the option pool's margin
  from 55 to 270.
- Is there a rate limit on subscribe *messages*? 51 arrive back to back at the open.
- Does 5,000 count distinct instruments or subscriptions, and does re-subscribing a
  security in a different mode replace it or duplicate it?

---

## 6. Order postbacks

`POST /dhan/order-updates` is registered with Dhan and currently has no handler.

- Store each body **verbatim**, appended to `data/execution/postbacks-<day>.jsonl`.
- Answer 200 only once the bytes are durable. A webhook reads any other status as a
  delivery failure, and this endpoint must never claim to hold something it dropped.
- Hard body-size cap, with an oversized body rejected and counted rather than truncated.
- Counters on the state snapshot: stored, oversized, unwritable.
- Treat the body as untrusted input. It is public and unauthenticated by necessity.
  **Unverified: whether Dhan signs postbacks.** Check before anything downstream trusts
  the contents.

---

## 7. Telegram

Outbound only, so no public endpoint and no new attack surface: the engine POSTs to
`api.telegram.org`. Bot token and chat id in `.env`.

Built now as a thin `notify()` seam with real events wired as they appear. Trades and
end-of-day P&L do not exist yet.

- login failure after the retry window is exhausted
- feed disconnects that outlast a threshold
- trades, once orders exist
- end-of-day P&L capture

Never send the access token, seed, TOTP or PIN. Telegram history is a secondary leak path.

If commands to the bot are wanted later, use long-polling rather than a webhook so no
route is exposed.

### 7.1 Cost and limits

**The Bot API is free.** No monthly fee, no per-message charge, unlimited bots and
messages. The only costs are the ones already being paid: the server, and outbound egress
of a few kilobytes per message, which is negligible against AWS's free allowance.

The constraints are rate limits, not money:

| limit | value |
|---|---|
| messages per minute into one group | **20** |
| messages per second across all chats | ~30 |
| characters per message | 4,096 |

Only the first one could realistically bite, and only if the notifier fired once per
event. It will not: messages are **selective by design**, one per decision worth reading.

The rule that keeps it that way is aggregation granularity. A box is four legs, so a
message per leg makes one trade four messages and five concurrent boxes twenty — at the
group ceiling from a single busy moment. **Aggregate per box, not per leg**, and a busy
minute is a handful of messages rather than dozens.

`retry_after` is still honoured on a `429`, as cheap insurance rather than an expected
path. A reconnect storm is the one source of volume nobody plans, and the alerts lost to
it would be exactly the ones that mattered.

Telegram's Paid Broadcasts tier raises the ceiling to 1,000 per second for a per-message
fee in Stars. Irrelevant here, and recorded only so nobody mistakes it for a requirement.

---

## 8. Infrastructure

Current: `t3.micro`, 2 vCPU, 1 GB, 24 GB, `ap-south-1b`, `43.204.232.197`.

- 1 GB cannot host the engine plus Chromium. **`t3.medium` (2 vCPU / 4 GB)** is the
  sensible step: same region, same x86, so nothing about the build changes.
- Resize in place — stop, change instance type, start. Same EBS volume. EBS can be grown
  live and never shrunk. 24 GB is adequate; 40 GB gp3 gives headroom for postback
  journals and logs.
- Stop/start changes the public IP, which breaks Dhan's static-IP whitelist for order
  placement. Deferred deliberately: paper trading for at least a week does not exercise
  order placement, and Dhan allows two whitelisted addresses with a reset available after
  six days. Revisit before going live; an Elastic IP is the cheaper long-run answer.
- `t3` is burstable. Sustained CPU at the open will throttle unless unlimited mode is on.
  If the hot path turns out to be CPU-bound, move to `m6i`/`c6i`, which are not
  burstable.
- Avoid Graviton for now: arm64 images cannot be built on the box, so it would mean
  cross-building under QEMU.

Images are built locally and shipped as tarballs. The VPS never compiles and never holds
source. That is unchanged and non-negotiable at 1–4 GB.

---

## 9. Deferred, with reasons

**Rayon over the option chains.** Do not commit yet. Today only 5 index chains are
subscribed — 2,956 options — and the 210 stock spots have no option pool. Box enumeration
is combinatorial in strikes: NIFTY's 472 contracts are roughly 236 strikes, about 28,000
strike pairs, perhaps 150,000 pairs across all five chains per evaluation. That is simple
arithmetic and one core will likely absorb it at 4 Hz, where rayon would add
synchronisation for no gain. It becomes real if stock chains are added: 26,500 contracts
at front expiry. Instrument the hot path first and let the measurement decide both rayon
and the instance size. The suspicion is that packet decode and allocation dominate, not
the box maths.

**The WebSocket subscribe layer and packet decoding** remain reserved by the operator. A
decoder was written and deleted at their request; §6 of `SESSION_HANDOFF.md` holds the
verified protocol reference.

**Two known flaws in the strategy itself,** carried over from the Kite implementation and
still unresolved: debit is compared against undiscounted `W` rather than `PV(W)`, so part
of the apparent edge over ~28 DTE is ordinary financing carry; and margin is the real
bottleneck, needing a margin cache, ranking on `expected_net / margin`, and
peak-concurrent-margin accounting.

**The strike window.** ±10 was suggested — 42 instruments per chain against 3,318 today.
It needs live spot prices, so it is a two-stage flow with hysteresis to stop re-subscribe
thrash. Rewrite it against `Catalog`; do not recover the deleted `plan.rs`.

---

## 10. Conventions this plan is bound by

From `README.md`, unchanged and applying to TypeScript as well as Rust:

1. No comments in source. `release_manager/` shell is the sole exception.
2. Tests only where a silent failure is expensive — auth, money/quantity/strike
   arithmetic, order paths, and whether the interface can tell live data from stale.
   Test code lives in `tests/` and `ui/tests/`, never beside the code it covers.
3. Plain, simple code. No hardening for threat models that do not apply.
4. No leftover code. No `allow(dead_code)`; dead code is deleted. Zero warnings is the
   standing state.
5. `.env` is operator-owned. No script reads, writes, chmods or deletes it.
6. The commit message is the log. `git log` is the only place reasoning lives.
