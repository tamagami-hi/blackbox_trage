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

### 3.1 One mode — **done, `9cf326b`**

`AuthMode`, `select_mode` and the whole dispatch are deleted. After this there is exactly
one path — Dhan's OAuth consent flow — and the only question is who drives the browser:
the Playwright sidecar normally, a human as fallback. That is not a mode, it is an actor.

Deleted with it: `src/access_token/` in full, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE`,
`DHAN_ACCESS_TOKEN`, `tests/access_token/`, and the auth-mode table in the README.

A known bug disappeared with that deletion rather than needing a fix:
`access_token::saved_token()` accepted a cached token on expiry alone, never checking it
belonged to the configured `DHAN_CLIENT_ID`, and it was consulted *before* the OAuth path
that does check. Switching accounts would have reused the previous account's token.
**Confirmed:** the surviving check is the OAuth one, and it validates `client_id` *and*
`api_key`.

**Confirmed on deletion:** nothing load-bearing lived only in `access_token/expiry.rs`. The
OAuth path has its own `parse_expiry` and Dhan always states `expiryTime`, so neither the
JWT-`exp` fallback nor the millisecond-versus-seconds disambiguation was needed.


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

#### 3.6.1 Unresolved: who owns login timing

This schedule was written as if it were the only thing that triggers a login. It is not.
`src/server/engine.rs` already drives logins on its own and **consults no clock at all**:
every `cycle()` opens with `Phase::Authenticating` and calls `get_credentials()`, which runs
the full consent flow whenever no valid session file exists, with `LOGIN_TIMEOUT = 300s` and
a backoff doubling from `RETRY_MIN = 5s` to `RETRY_MAX = 300s`, forever.

Observed live at 02:33 IST: four consent URLs minted in 15m35s — three completed five-minute
timeouts plus 5 + 10 + 20 s of backoff. Nothing was wrong; the engine simply had no token and
no notion of the hour.

So adding a window-based scheduler creates **two independent login drivers**. Decide which
owns timing before writing the sidecar:

- **Engine-driven.** The engine invokes the sidecar when it needs a token. The window
  degrades to an ordinary restart or warm-up schedule rather than a login trigger. One
  driver, and the randomisation argument above has to move to whatever schedules the
  restart.
- **Scheduler-driven.** The sidecar owns timing, and the engine's loop must tolerate being
  tokenless outside the window instead of burning a five-minute consent every cycle — which
  means a real change to `cycle()`, not a configuration value.

Either is defensible. What is not defensible is shipping both and discovering at 09:14 that
they raced.

#### 3.6.2 The sidecar must not be invoked from `cycle()` as it stands

The naive wiring is to call the sidecar where `get_credentials()` is called. Do not. **One
retry loop currently serves two unrelated concerns.** `cycle()` performs auth, then the
instrument load, then `ws_dhan_connection()`, and all three failure modes share one backoff.
Five seconds is the right first retry for a dropped feed. It is the wrong cadence for a
broker login, and today they are the same number.

`backoff` resets to `RETRY_MIN` only on `Ok(())` or an explicit login request, so repeated
auth failure does climb to the ceiling — but the ceiling is the problem, not the ramp. At
steady state each attempt costs `LOGIN_TIMEOUT` 300s plus `RETRY_MAX` 300s of backoff:

```
600s per attempt  ->  6 per hour  ->  ~144 automated Dhan logins per day
```

against a design that specifies **one**. That is the number to weigh, and it is an argument
on three fronts at once:

- **Anti-bot exposure.** §3.6 randomises the daily login because a fixed second is a
  signature. An automated attempt every ten minutes, all night, is a far louder signature
  than the one this rule was written to hide.
- **TOTP throttling.** Every attempt consumes a fresh code. A few hundred failed second-factor
  submissions a day is exactly the shape of traffic a broker throttles or locks.
- **Memory.** Chromium's 300–500 MB is the reason the 4 GiB swap exists on a 908 MiB box. One
  at a time is survivable; overlapping launches are not, and a launch that outlives the
  300-second cycle timeout would overlap unless the sidecar is killed with the attempt, not
  merely told to exit after it.

So whichever owner is chosen in §3.6.1, **login retry needs its own limit, separate from the
feed backoff** — a daily attempt ceiling, or a minimum interval measured in hours, or a
requirement that unattended retries stop outside the window and wait for
`POST /api/dhan/login`. The current single-backoff shape cannot express any of those.

Note this is latent, not live: nothing spawns a browser today. There is no `Command::new`,
`std::process` or `tokio::process` anywhere in `src/`, no browser crate in `Cargo.toml`, and
the VPS stack has two services, `engine` and `web`. The failures in the event ring are the
engine timing out on a consent nobody opened — no automation ran, so nothing was retried.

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

**Completed 2026-09-18.** Team domain `snowy-bird-5da5.cloudflareaccess.com`, GCP project
`blackbox-trage`, OAuth client `cloudflare-access`, Access application `console` on
`console.algogon.xyz` with one Allow policy on a single explicit email. Corrections to the
walkthrough above, all found by doing it:

- **Step 12 is wrong for the current dashboard.** There is no per-application identity
  provider selector on the Additional settings page, so One-time PIN cannot be disabled per
  app. It has to be removed globally: Zero Trust → Integrations → Identity providers →
  delete the `Cloudflare` one-time-PIN provider.
- **Step 9 is necessary but not sufficient.** A proxied record under SSL/TLS Full (strict)
  cannot obtain a Let's Encrypt certificate for a *new* hostname — see §7 of the Caddyfile
  comment block and the Origin CA note in §4.2's sibling discussion. Cloudflare only dials
  the origin over HTTPS, so the HTTP-01 challenge cannot be delivered for a name that has
  no certificate yet, and Access would intercept `/.well-known/acme-challenge/` even if it
  could. The console therefore uses a **Cloudflare Origin CA certificate**, valid to 2041,
  with SAN `*.algogon.xyz` and `algogon.xyz`. The apex keeps ACME because it already holds
  a certificate and renewal works once one exists.
- **Cookie settings:** HTTP Only on, Binding Cookie on, Same Site **Lax**.
  Lax is not a default accepted by omission, it is a correction. This originally said Strict,
  on the reasoning that Strict is safe because the cookie is set by the final redirect onto
  the console host itself, which is same-site. **That reasoning is wrong and it locked the
  operator out.** Strict produced `ERR_TOO_MANY_REDIRECTS`, then `Invalid login session` once
  partial cookies existed. Verified from the live cookie jar: `CF_Authorization` was issued on
  `console.algogon.xyz` with `sameSite=Strict`, and the hop back from
  `snowy-bird-5da5.cloudflareaccess.com` is cross-site, so the browser withholds it and Access
  cannot see the authorisation it just granted. Changing the one field to Lax fixed it
  immediately. Binding Cookie stays **on** — it was suspected and exonerated, so the
  stolen-token protection was kept rather than traded away for a fix it did not provide.
- **Eager redirect cookie on, Enforce cookie path off.** The eager warning concerns more than
  ten public hostnames; one sits behind Access here. Scoping the JWT to a path would only add
  a way for `/api/*` to disagree with `/`.
- **The app settings URL moved.** `/access/apps/configure/<id>` now 404s; it is
  `/one/access-controls/apps/self-hosted/<id>/edit?tab=settings`. The dashboard SPA also
  refuses to paint its content pane in a CDP-driven tab, so this page cannot be read by
  automation in a tab the agent opened — the account API at
  `dash.cloudflare.com/api/v4/accounts/<id>/access/apps` returns every field instead, and
  Playwright's own `click` is blocked by actionability checks where a JS-dispatched `.click()`
  works.
- **The custom block page text applies to *identity* failure**, not the non-identity one —
  the latter offers only default-or-redirect and is unreachable without device, IP or
  country rules. Point it at
  `https://<team>.cloudflareaccess.com/cdn-cgi/access/logout`, because the failure actually
  hit is your own wrong Google account, and Access will not re-prompt while it holds a valid
  team-domain session. It renders as plain text, so the URL is not clickable.
- **An App Launcher logo must be hosted on the apex**, never on the console host. The
  launcher page lives on the team domain and fetches the URL as an ordinary anonymous
  `<img>`; pointed at the Access-protected host it receives a 302 to the login page and
  renders broken — intermittently, since `CF_Authorization` is scoped per application
  hostname.

### 4.2 Closing the origin bypass — **done 2026-09-18**

Access is enforced at Cloudflare's edge, so anyone who learned the origin IP could skip it
entirely. That was true until now: `curl --resolve algogon.xyz:443:<origin-ip>` returned
200 because the security group opened 80/443 to `0.0.0.0/0`.

Closed by restricting the security group to [Cloudflare's ranges](https://www.cloudflare.com/ips/)
through a **customer-managed prefix list** rather than raw CIDR rules:

```
prefix list   cloudflare-ipv4   pl-0882b726aa0b855e0   IPv4, max entries 20
              all 15 published Cloudflare IPv4 ranges, verified against the live list

sg-09235d5bae7dbf3c2 inbound
  SSH    TCP  22   0.0.0.0/0              <- open to any IP, deliberately
  HTTP   TCP  80   pl-0882b726aa0b855e0
  HTTPS  TCP  443  pl-0882b726aa0b855e0
```

A prefix list rather than 30 individual rules because Cloudflare's list changes
occasionally and one list is one place to edit. Three things learned doing it:

- **AWS refuses to convert an existing CIDR rule to a prefix-list rule** — "You may not
  specify a prefix list for an existing IPv4 CIDR rule." The old rules must be revoked and
  new ones created, which the console's *Preview changes* shows as four atomic actions.
- **A prefix-list rule consumes `max entries` against the rule quota, not current
  entries.** Inbound rules now count **41 permission entries** (20 × 2 ports + 1 SSH)
  against a default limit of 60. So `max entries` cannot grow much — raising it to 25 would
  cost 51. Do not "add headroom" casually.
- There were no IPv6 rules at all, so Cloudflare's 7 IPv6 ranges are moot here.

`cloudflared` remains strictly better in principle — it removes the bypass class rather
than narrowing it — and is deferred, not rejected. Note the coupling either way: now that
the origin only accepts Cloudflare, moving a record to grey-cloud takes the site dark.

Verified three ways rather than assumed: direct requests to the origin IP now **time out**
on both 80 and 443; `https://algogon.xyz/` still returns 200 through Cloudflare;
`/dhan/callback` still reaches the *engine* (it answers 409 or 400 depending on whether a
login is pending, never 404 or 502); and SSH still connects from an arbitrary address.

Still to verify once the console is deployed: from an incognito window,
`console.algogon.xyz` must prompt for Google and admit only the allowed address, and a
second Google account must be refused.

### 4.3 Crawlers — **done 2026-09-18**

Advisory, so hygiene rather than defence — the real protection is §4.1 and §4.2.

- `web/robots.txt` at the apex: ten named AI crawlers plus `User-agent: *` / `Disallow: /`,
  byte-identical to what the engine's `robots_body()` produces. Verified by parsing
  `AI_CRAWLERS` out of `src/server/http.rs` and diffing the reconstruction.
- `X-Robots-Tag: noindex, nofollow, noarchive, nosnippet` moved into the Caddy
  `(hardening)` snippet, so it covers `style.css`, `app.js`, `logo.svg` and proxied
  `/dhan/*` responses — not only the one HTML document a `<meta>` tag reaches.
- Cloudflare **AI bot policies set to Block** for all three categories: Search, Agent and
  Training. Cloudflare's "recommended" defaults allow Search and Agent to keep a site
  discoverable, which is backwards for a contentless clock that should not be indexed.
- The public page carries no link to the console.

**Correction worth keeping.** Cloudflare's **Bot Preference Sync** was on, and it prepends
a generated robots.txt to the origin's. It was serving
`User-agent: * / Content-Signal: search=yes,ai-train=no,use=reference / Allow: /` — which
both contradicted the shipped `Disallow: /` and advertised `Allow: /` on a site meant to be
unindexed. It generates 61 named training-crawler groups, broader than our ten, but its
wildcard group permits general crawling and that is the group that matters. **Turned off**,
so the versioned file is served verbatim. The Block policies are unaffected, because those
are WAF enforcement rather than advisory text.

The list of named agents is deliberately *not* expanded beyond ten. `User-agent: *` /
`Disallow: /` already disallows everything, so a named entry only buys anything for a
crawler that ignores the wildcard and honours its own token — `Google-Extended` and
`Applebot-Extended` are exactly that case. Adding twenty more names is signalling.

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

**Resolved, not blocking — kept because three earlier notes said the opposite.**
`auth.dhan.co/app/generate-consent` was recorded as answering **HTTP 401** with the
credentials in `.env`, blocking every login, automated and manual, and the diagnosis was
stale `app_id` / `app_secret` after a new API key was generated. That was wrong. Consent
minting succeeds — the live container log issues a fresh `consentAppId` on every cycle — and
the full round trip completes when a human opens the consent page. The credentials were
never re-copied and never needed to be. It follows that the WebSocket resets are **not**
explained by a revoked app either, so that theory is withdrawn and the resets remain
unexplained.

- Can Ticker and Full subscriptions coexist on one connection? Request codes 15 and 21 are
  separate messages; whether one socket accepts both is undocumented here. If not, spots
  need their own connection — harmless at 215, and it would raise the option pool's margin
  from 55 to 270.
- Is there a rate limit on subscribe *messages*? 51 arrive back to back at the open.
- Does 5,000 count distinct instruments or subscriptions, and does re-subscribing a
  security in a different mode replace it or duplicate it?
- **Does Dhan's login page tolerate an automated browser?** Phase 3 rests on it and nothing
  has tested it. Driving the console with a CDP-attached Chromium only ever opened the
  consent page; the credential and TOTP fields were never filled, so the five-minute
  timeouts in the log are not evidence either way.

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

**Configured and proven 2026-09-18.** Bot `@BLACKBOX_ALGO_BOT` (id `8843644590`) in
supergroup `AAA_GON`, `TELEGRAM_CHAT_ID=-1004392895692`. One real message delivered, `ok:
true`. Two things worth recording:

- **A `t.me/+hash` invite link is not a chat id** and cannot be converted into one. The
  numeric id only comes from the Bot API — `getUpdates` after the bot has been added to the
  group *and* something it can see has been posted. Privacy mode is on
  (`can_read_all_group_messages=false`), so an @-mention or a `/command` is required; an
  ordinary message is invisible to it.
- Supergroup ids are negative and `-100`-prefixed. A URL in that field is worse than an
  empty one: `Channel::from_env()` only requires both values non-empty, so a token plus a
  URL constructs successfully and then fails on every send with "chat not found".

Built as a thin `notify()` seam with real events wired as they appear. Trades and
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

Current: `t3.micro`, 2 vCPU, 908 MiB usable, 23 GB, `ap-south-1b`, `43.204.232.197`,
instance `i-010fd8ef6af58338b`, security group `sg-09235d5bae7dbf3c2` (`launch-wizard-2`).

**Decision, 2026-09-18: stay on `t3.micro` and measure before provisioning.** Measured on
the live box rather than assumed:

| metric | value | reading |
|---|---|---|
| load average | 0.00 / 0.00 / 0.00 | idle |
| CPU steal | 47,297 of 60,749,378 ticks = **0.078%** | nowhere near burst throttling |
| `bb-engine` resident | **10.76 MiB**, 0.00% CPU | the engine is not the constraint |
| disk | 3.5 G used of 23 G, **19 G free** | storage is not a constraint |
| OOM kills | none in 3.5 days | no memory pressure *yet* |

So there is no CPU case for a larger instance, and the combinatorial fear does not survive
arithmetic: at the decided flat ±5 window a chain has 11 strikes, so `C(11,2) = 55` boxes
per chain and **11,825 across all 215** as an absolute ceiling — 645 at the default ±1
evaluation width. That is under a million operations per 250 ms cycle on a 2.5 GHz core.

**The real constraint is memory, and only because of Chromium.** The login sidecar needs
300–500 MB against 495 MB available, with no swap. Mitigated rather than bought: a **4 GiB
swapfile** at `/swapfile`, mode 600, in `fstab` with a `swapfile.swap` systemd unit and
`vm.swappiness=10` in `/etc/sysctl.d/99-blackbox-swap.conf`. Poor as a steady state, right
as a safety net for a process that lives thirty seconds a day. **If a real login sits in
swap for its whole duration, that is the signal to resize — with a number instead of a
guess.**

Instance options, harvested from the EC2 console for `ap-south-1` rather than recalled
(791 types, On-Demand Linux, monthly = hourly × 730):

| type | vCPU | GiB | arch | USD/hr | ~USD/mo |
|---|---|---|---|---|---|
| `t3a.small` | 2 | 2 | x86_64 | 0.0123 | 8.98 |
| `t3a.medium` | 2 | 4 | x86_64 | 0.0246 | **17.96** |
| `t3.medium` | 2 | 4 | x86_64 | 0.0448 | 32.70 |
| `t3a.large` | 2 | 8 | x86_64 | 0.0493 | **35.99** |
| `c6a.xlarge` | 4 | 8 | x86_64 | 0.0935 | **68.25** |
| `c6i.xlarge` | 4 | 8 | x86_64 | 0.1700 | 124.10 |

Three corrections to what this section previously asserted:

- **No 4 vCPU instance exists with 4 GiB or less, in any architecture.** Checked across
  all 791 types. Four cores means 8 GiB minimum, so "4 cores and 2 GB" is not purchasable.
- **`t3.medium` is poor value.** `t3a.large` gives twice the RAM for $3.29/month more.
  The AMD discount runs throughout: `t3a.medium` is 45% cheaper than `t3.medium` for
  identical specs.
- **`c6i.xlarge` is not the cheapest 4-core.** `c6a.xlarge` is the same 4/8 for roughly
  half the price. If four cores are ever wanted, take that one — and note the `c` family
  is not burstable, so the credit-throttling concern disappears with it.

When a resize does happen:

- **Allocate an Elastic IP first.** Stop/start discards the auto-assigned address, and
  `43.204.232.197` is referenced by two Cloudflare A records, `~/.ssh/config`
  (`HostName 43.204.232.197`) and Dhan's static-IP whitelist for order placement. An EIP
  survives stop/start; the current address cannot be converted into one, so it changes
  exactly once. Dhan allows two whitelisted addresses with a six-day reset — do not burn
  both. Keep the EIP associated: unassociated EIPs are billed, associated ones are not.
- The security group needs no change — prefix-list rules are IP-agnostic.
- Enable **T3 unlimited** if staying on a `t` family, so a spike at the open cannot
  throttle. Free unless it actually bursts.
- **Leave the volume at 23 G.** EBS grows but can never shrink, so enlarging it is a
  one-way door. Revisit when postback journals actually accumulate.
- Avoid Graviton: arm64 images cannot be built on the box, so it would mean cross-building
  under QEMU.

Images are built locally and shipped as tarballs. The VPS never compiles and never holds
source. That is unchanged and non-negotiable at any size.

### 8.1 Host hardening, audited 2026-09-18

Already correct and needing no action: `PasswordAuthentication no` — which is what makes
the deliberately world-open port 22 defensible — `PermitEmptyPasswords no`,
`KbdInteractiveAuthentication no`, secrets at 0600, `docker.sock` `root:docker` with no TCP
socket, `bb-engine` running as uid 10001, AppArmor enforcing 108 profiles,
`unattended-upgrades` enabled with 0 pending security updates, bounded Docker log rotation,
clock synchronised via chrony (**which TOTP depends on**), and 8080/8081 confirmed
loopback-only in the iptables NAT rules rather than merely in compose.

Fixed:

- **nginx was installed and systemd-`enabled`** with `listen 80 default_server`, sitting in
  `failed` state only because it lost the boot race to `docker-proxy`. The planned resize
  requires a stop/start, and if nginx won that race Caddy could not publish 80/443 and the
  edge would come up dark. **Purged**, since Caddy is the edge and nginx had no job.
- SSH drop-in `99-blackbox-hardening.conf`: `PermitRootLogin no`, `X11Forwarding no`,
  `LoginGraceTime 30`, `AllowUsers ubuntu`. Safe because `ssh.socket` is active, so a bad
  config could only affect new connections while the live session survived.
- `no-new-privileges:true` on both containers.

Declined, with reasons, because README rule 3 forbids hardening a threat model that does
not apply: `read_only` and `cap_drop` on Caddy (it needs `NET_BIND_SERVICE` and writes
certificates, so both risk the edge for a small gain), `ufw` (the security group *is* the
firewall; the `DOCKER-USER` chain is empty so ufw would not filter published container
ports anyway, and a second layer means a second place to look during an incident plus a
lockout risk), `fail2ban` (brute force cannot succeed without passwords; it would only
quieten the 172 failed attempts seen in 24 hours), and `MaxAuthTries 3` (near-zero benefit,
and it breaks a client whose agent offers several keys first).

Observed, not a problem: the data volume root is `drwxr-xr-x`, and only `root` and `ubuntu`
exist, both already privileged. Worth remembering when the session file — which holds the
access token — lands there. And `0.0.0.0:443/udp` is published for HTTP/3 but the security
group has no UDP rule, so it is unreachable rather than exposed.

### 8.2 The nginx-versus-Docker pattern, for reference

The sibling host `beonedge` runs nginx as its edge alongside 20+ containers with no
contention, and the pattern is worth recording because it is the correct answer whenever
both are wanted on one box:

1. **Exactly one process owns 80/443.** There, host nginx. Every container publishes
   `127.0.0.1:<high port>` and nothing else, under an allocation scheme — `4741x`
   production, `4742x` dev, `4743x` observability. Purely internal services (redis,
   postgres, workers, exporters) publish nothing at all and talk over the Docker network.
2. **Explicit systemd ordering**, `/etc/systemd/system/nginx.service.d/override.conf` with
   `After=docker.service`, `Wants=docker.service` and `Restart=on-failure`. Required there
   because one vhost binds `172.17.0.1:8080`, the docker0 address, which does not exist
   until Docker starts and cannot be bound early with `ip_nonlocal_bind=0`.
3. **Literal-IP upstreams.** nginx resolves `proxy_pass` names *at startup* and refuses to
   start on `host not found in upstream`, so every target is `127.0.0.1:<port>` or an
   `upstream` block containing one. A container that is down then yields a transient 502
   instead of a dead web server. Pointing `proxy_pass` at a Docker service name is the
   single most common way this pattern breaks.

For `algo_engine` the decision is **Caddy only, no nginx.** Caddy holds the Origin CA
certificate, the apex ACME certificate, the hardening headers, CSP, `X-Robots-Tag`, the
`/dhan/*` routing and the console block, all contract-bound through `paths.json` and
versioned with the release. If nginx is ever wanted there it goes *behind* Caddy on a
loopback port with `default_server` removed, plus that same systemd drop-in — never
competing for 80/443.

---

## 9. Deferred, with reasons

**Rayon over the option chains.** Do not commit, and the measurement now exists to say why.
Box enumeration is combinatorial in strikes, but the flat ±5 window bounds it hard: 11
strikes per chain is `C(11,2) = 55` pairs, so **11,825 across all 215 chains** as an
absolute ceiling and **645 at the default ±1 evaluation width**. At a few dozen operations
per box that is under a million operations per 250 ms cycle on a 2.5 GHz core — microseconds,
not milliseconds. The frightening number, ~28,000 strike pairs for NIFTY alone, belongs to
*complete* chains, and those were designed out in §5.5 because 29,986 contracts exceeds the
25,000 account ceiling.

Confirmed on the live box: load average 0.00, CPU steal 0.078%, engine resident 10.76 MiB.
Rayon would add synchronisation for no gain. The suspicion remains that packet decode and
allocation dominate, not the box maths — and that is throughput, not parallelism. Instrument
the hot path first; §8 records the three numbers that would actually decide a resize.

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
