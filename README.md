# blackbox_trage

Box-spread arbitrage engine for Indian index options, using Dhan (DhanHQ v2)
for authentication, the instrument master, and the live market feed. The engine also
serves its own operator console from the same process and port.

Private project. Not a published crate, not a hosted service, no untrusted callers.

## Conventions

These apply to all code in this repository, Rust and TypeScript alike.

### 1. No comments

Do not add comments or doc comments unless explicitly asked for them. Write code that
reads on its own: name things clearly, keep functions short, prefer an obvious
implementation over a clever one that needs explaining.

This includes `//` comments, `///` and `//!` doc comments, and section-divider banners.

Existing comments stay unless removing them is requested.

One deliberate exception: the shell scripts under `release_manager/`. Each safety gate
there encodes a reason that is expensive to rediscover mid-incident, so they carry a
contract block per file and inline notes on the non-obvious refusals. Source code stays
comment-free.

### 2. Tests only where it matters

Do not write a test per function or a test file per source file. Test only highly
sensitive areas, where a silent failure would be expensive or hard to trace:

- authentication and token handling
- money, quantity, and strike arithmetic
- order construction and execution paths
- whether the interface can tell live data from stale data

Everything else goes untested by default. Prefer a few tests that cover real behaviour
over broad coverage of trivial code.

Test code lives in a dedicated test folder, never next to the code it covers: `tests/`
for Rust, mirroring `src/`, and `ui/tests/` for the console, mirroring `ui/src/`.

A fixture you author from the same belief as the code it tests proves nothing. The
multi-margin response parser was written for floats and its fixtures were written as floats;
both were wrong about the vendor, and the suite passed.

### 3. Keep it simple

Plain, direct Rust. No defensive hardening for threat models that do not apply here —
no input sanitising against hostile callers, no URL or size gauntlets, no permission
enforcement beyond what the OS gives by default. Skip abstraction layers and traits
until something concrete needs them.

### 4. Files stay small enough to hold

200–400 lines normally, 800 at the outside. Two modules were allowed past it and had to be
extracted afterwards, which is more work than splitting when the change arrives. Split a file
when your change touches it, not later.

### 5. The commit message is the log

Because the source carries no comments, `git log` is the only place the reasoning lives.
A commit body must be written so that reading the history explains the codebase.

Subject line: `type(scope): imperative summary`, under ~70 characters.

The body carries what a comment would have:

- **why**, not just what — the constraint or bug that forced the change
- **what was verified**, with real numbers and observed output, never "should work"
- **tradeoffs taken**, and what was deliberately *not* done
- **corrections** to earlier assumptions, so a wrong belief does not outlive it

**Aim for 150–200 words. Past ~250 the body has stopped being the log and started being
an essay.** Those four points are what the body must *cover*, not four sections to fill;
most changes answer several of them in one sentence each, and a change with no tradeoff
and no correction should not invent one. Bodies here reached 650 words by treating the
list as a template, and length cost them: the reason a commit exists is easier to find
in six lines than buried in sixty.

Concretely — one or two sentences on the constraint, one line of verification with the
numbers, and a line each for a real tradeoff or correction. Paste output only when the
value *is* the evidence, and trim it to the rows that carry the point. Do not restate the
diff in prose; the diff is already in the commit.

Write it for someone reading `git log` in six months with no memory of the session. If a
change needs an explanation to be safe to touch, that explanation belongs in the commit,
not in a comment and not in a chat log that will be lost.

`git blame` on a line should lead to a commit that answers why the line is that way.

## Running

```sh
cargo run                  # normal startup
cargo run -- --catalog     # build and write the subscription list, no login
cargo run -- --dhan-login  # force a fresh login
cargo run -- --totp        # print the current 2FA code and its remaining validity
cargo run -- --box-math    # print the charge card and the box arithmetic, no login
cargo run -- --box-scan    # benchmark a full band scan over a synthetic universe
cargo run -- --paper-box   # walk one paper box through the execution journal, no login
cargo run -- --order-wire  # print the four POST /orders bodies for one box, no login
cargo run -- --order-reads # read today's order and trade books, needs a cached session
```

Configuration lives in `.env`. Paths resolve at runtime against `BLACKBOX_HOME`, which
defaults to the current working directory — so `cargo run` from the repository root finds
`.env`, `data/` and `ui/dist` as expected, and a container sets `BLACKBOX_HOME=/app`. A
missing `.env` is not an error: environment variables injected directly take precedence
anyway, which is how the container is configured.

`--catalog` needs no credentials and no browser. The instrument master is a public
download, so the subscription set can be inspected before anything connects.

`--box-math` needs nothing at all. It prints the versioned charge card head by head, the
entry and exit fixtures with their verdicts, and one depth-walked box priced both long and
short, checking the fast five-level walk against a deliberately slow unit-by-unit oracle
before it prints. The charge rates in it are **not** confirmed against a Dhan contract
note, which is why the card version says so and why nothing may be priced from them yet.

`--paper-box` needs nothing either. It drives one paper box from durable intent through
dispatch, paper fills, establishment, a converged exit and settlement, then a second box
that only half fills, aborts with residual exposure, and is unwound flat at a recorded loss. Every record is fsynced before the
leg it authorises, and the run finishes by replaying the file it just wrote and checking
the reconstruction against the state built as the records landed. It writes to a scratch
file, never to `data/execution/`. The fill model consumes resting depth at arrival with no
latency and no haircut, so it is optimistic and uncalibrated; every record it writes is
stamped `paper` so a simulated fill can never read as broker-confirmed.

`--order-wire` needs nothing either, and it sends nothing. It prints the four
`POST /orders` bodies one box would produce, in dispatch order, with a placeholder client
id; then what the builder refuses before a byte leaves; then how a battery of placement
replies reads. The reply bodies in it are handwritten from the documentation, **not
captured from a live call**, which is the point: run it, place one live one-lot order, and
diff the two. Anything the parser cannot read becomes unknown rather than failed, because
an order wrongly believed dead is a phantom leg and an order wrongly believed alive costs
one reconciliation read.

`--order-reads` needs a session already on disk and places nothing. Static IP whitelisting
covers order placement only — fetching order or trade details needs none — so these reads
work on a live account before any order exists. It prints what `GET /orders`, `GET /trades`
and the per-order lookups actually returned, and measures the one thing that blocks fill
accounting: whether `exchangeTradeId` can deduplicate a fill. The vendor's own sample gives
it the same value as `exchangeOrderId`, so on that evidence it cannot.

## Containers

```sh
docker compose up --build -d
docker compose logs -f
```

The image is a three-stage build: a `node:24` stage builds the console, a
`rust:1.98-slim-bookworm` stage compiles the engine, and the final
`debian:bookworm-slim` layer carries only the binary and `ui/dist`, running as a non-root
user. Both halves are built here and shipped as one image; the VPS never compiles
anything, which matters because it has 1 GB of RAM and cannot link a release build.

`.dockerignore` keeps `.env`, `data/`, `target/`, `ui/node_modules/` and `ui/dist/` out of
the build context, so nothing secret is baked into a layer and no stale console build
shadows the one the image compiles.

The published port comes from `BLACKBOX_HTTP_PORT`, bound to `127.0.0.1` on the host. The
container listens on `0.0.0.0` inside its own network namespace, so the one variable sets
both sides and the port is never reachable from outside the box directly.

State lives in the `engine-data` named volume mounted at `/app/data`, holding the dated
instrument masters and the session file. Use a named volume rather than a bind mount:
the container runs as uid 10001, and a host bind mount would carry the host's ownership
and fail to write.

## Deployment

`release_manager/` holds the deployment pipeline. See `release_manager/README.md`.

```sh
./release_manager/provision.sh --engine   # once per host
./release_manager/export.sh    --engine   # build + stage a bundle
./release_manager/deploy.sh    --engine   # upload + deploy
./release_manager/status.sh    --engine   # local vs live
./release_manager/rollback.sh  --engine --list
```

Images are built here and shipped as tarballs; the VPS never compiles anything. Every
remote path comes from `release_manager/stacks/algo_engine/paths.json`, which is the sole
path authority.

`.env` on the server is placed and owned by the operator. No script in the pipeline
reads, writes, chmods or removes it.

## Console and HTTP surface

The engine serves its API and its React console from the same process, on one port, so
the browser talks to a single origin and no CORS or second web server is involved.

| route | meaning |
| --- | --- |
| `/health` | liveness — always 200 while the process serves, and reports `release` or `debug` |
| `/ready` | readiness — 503 with a `reasons` array until the engine has a usable feed |
| `/api/state` | the JSON snapshot every consumer reads |
| `/api/stream` | server-sent events, one frame on connect and then on change |
| `/api/dhan/login` | POST, forces a fresh Dhan login and breaks the retry backoff |
| `/api/dhan/login/automated` | POST, drives the login through the browser sidecar |
| `/api/dhan/login/cached` | POST, reuses a saved session without contacting Dhan |
| `/api/control/{switch}` | POST, sets one persisted switch; the SSE frame carries the result back |
| `/api/profiles` | GET, the saved profile names and their revisions |
| `/api/profiles/{name}` | GET the latest saved revision; POST saves a new one without activating it |
| `/api/profiles/{name}/apply` | POST, activates an exact revision, carrying the revision it expects to replace |
| `/api/activity` | GET, the day's activity journal |
| `/api/execution/{intent}/unwind` | POST, asks the Executioner to offset a box's residual legs; the SSE frame carries the result back |
| `/dhan/callback` | the OAuth callback, at the path taken from `DHAN_REDIRECT_URL` |
| `/dhan/order-updates` | POST, journals Dhan order postbacks verbatim |
| `/robots.txt` | disallows everything, naming the AI crawlers that ignore wildcards |
| anything else | the built console from `ui/dist`, falling back to `index.html` |

The HTTP server starts **before** authentication and never dies with it, so a missing
credential leaves the process up serving its own diagnosis. The deploy gate must use
`/health`, not `/ready`: rolling a release back does not fix a missing credential, so a
configuration fault must not trigger an automatic rollback.

`/health` and `/ready` answer deliberately different questions. Liveness asks whether the
process is responding; readiness asks whether it holds market data worth reading.
`/ready` names each blocker in `reasons`, and the console prints them verbatim rather
than inventing its own diagnosis.

An SSE frame is an envelope, not a bare snapshot:

```json
{ "sequence": 41, "published_at_ms": 1789000000000, "feed_age_ms": 120,
  "feed_silence_limit_ms": 40000, "publish_interval_ms": 250, "state": { } }
```

The client needs all five to judge whether what it shows is still true. `sequence`
advances on every state change, so a skipped frame is visible rather than silent.
`feed_age_ms` is absent until the first frame arrives, which is not the same as a fresh
one. `feed_silence_limit_ms` is 40 s because that is when Dhan closes a silent
connection — the protocol's own definition of a dead feed, not a threshold invented
here — and it travels in the frame so the console holds no copy that can drift.

`BLACKBOX_PUBLISH_INTERVAL_MS` caps how often the stream publishes, defaulting to 250 ms.
The engine still processes every feed frame; only the wire is rate-limited. The default
is chosen for the two-core deployment target rather than for a workstation.

`/api/state` and `/api/stream` have **no authentication in the engine**. Access control
lives at the edge: `console.algogon.xyz` sits behind Cloudflare Access with Google
sign-in and a single-email Allow policy, and the container publishes its port on
`127.0.0.1` only. Every response carries
`X-Robots-Tag: noindex, nofollow, noarchive, nosnippet`, but that is hygiene rather than
protection — a gate has to cover the static assets too, not only `/api`, because a
downloadable bundle leaks the endpoint list even when the data behind it is protected.

Because Access is enforced at Cloudflare's edge rather than on the box, anyone who
learned the origin IP could once bypass it. That is closed: the security group now
admits 80/443 only from Cloudflare's published ranges, via a customer-managed prefix
list. Port 22 stays open to any address deliberately, which is safe because
`PasswordAuthentication` is off and login is key-only.

`/dhan/callback` and `/dhan/order-updates` are the exception: Dhan's servers call them and
cannot authenticate, so they must stay reachable. That is why the console belongs on a
separate hostname rather than behind a path rule on the same one.

The engine also records a bounded ring of discrete events — phase changes, login attempts,
disconnects, postbacks — on the snapshot. Coalescing skips intermediate states rather than
queueing them, which is fine for a number whose latest value is all that matters and wrong
for an event, where the fact that it happened *is* the information. The ring is what lets
the console show what occurred while nobody was watching.

### Building and developing the console

```sh
cd ui
npm ci
npm run build      # writes ui/dist, which the engine then serves
npm test           # vitest
npm run typecheck
npm run dev        # port 5179, proxying /api, /health and /ready to the engine
```

The engine serves `ui/dist` when it exists and says it is serving the API only when it
does not, so the console is optional to the process rather than a startup dependency.

`npm run dev` reads `BLACKBOX_HTTP_ADDR` from the repository `.env`, expanding
`${BLACKBOX_HTTP_PORT}` the way Compose does, so the port comes from the same file as
everything else. A wildcard bind is rewritten to `127.0.0.1` for the proxy target,
because nothing can dial `0.0.0.0`. Without a usable address the dev server still starts
and reports that it is not proxying. Since dev proxies the same relative paths the engine
serves in production, application code never contains an absolute URL.

## Public site

`https://algogon.xyz` is live, served by Caddy as a second service in the deployed
stack with automatic Let's Encrypt TLS. Content lives in `web/` and is versioned with
the release. It is static only — no account, position or strategy data is exposed, and
nothing is proxied to the engine. `web/` is the public page; `ui/` is the operator
console, which is not published there. See `release_manager/README.md`.

Deploy to AWS `ap-south-1` (Mumbai). Dhan's infrastructure is in Mumbai, and a US region
adds roughly 200ms round trip, which is longer than the opportunities this strategy is
looking for.

## Authentication

There is one authentication path: Dhan's OAuth consent flow. The only variable is who
drives the browser — an automation normally, a human as a fallback — which is an actor, not
a mode, so there is nothing to configure.

| variable | purpose |
| --- | --- |
| `DHAN_CLIENT_ID`, `DHAN_API_KEY`, `DHAN_API_SECRET` | the app, from the Dhan dashboard |
| `DHAN_REDIRECT_URL` | must match the Redirect URL registered against that key |
| `DHAN_ACCOUNT_ID`, `DHAN_ACCOUNT_PIN` | filled into Dhan's login form by the automation |
| `DHAN_TOTP_SECRET` | the base32 authenticator seed |

A token lasts 24 hours and is saved under `data/sessions/`. Startup reuses a saved session
when it is still valid, and only reuses it when its recorded client ID and API key match
`.env`, so switching accounts cannot send the previous account's token to the feed.

The callback arrives on **the engine's own listener**, on the path taken from
`DHAN_REDIRECT_URL`. No separate callback port is opened, and the same code serves a public
`https://algogon.xyz/dhan/callback` and a local `http://127.0.0.1:8081/dhan/callback`.
Register the URL with your Dhan app; the engine logs which path it is serving at startup.

Because that route is public, it validates before consuming: a malformed callback is
refused without ending the login, the genuine one is still accepted afterwards, and
attempts are capped so the route cannot be used as an unbounded proxy to `auth.dhan.co`.

`DHAN_TOTP_SECRET` is what removes the human. A TOTP is `HMAC-SHA1(seed, unix_time / 30)`,
so holding the enrolment seed lets the engine derive the six digits itself — no relay, no
second failure domain. Without it only a manual browser login works, and the console reports
`login.totp_configured` as false rather than implying readiness. Use `--totp` to check a
seed once it is set.

`POST /api/dhan/login` forces a fresh login on demand and interrupts the retry backoff.

### Running the login in a container

The browser step cannot run inside the engine image: Chromium is 300–500 MB resident and
the deployment target has 1 GB. It belongs in a separate container that lives for the
length of one login and then exits, and the engine passes it the six TOTP digits so the
seed never leaves the engine. That automation is not built yet.

Until it is, bootstrap by running `cargo run -- --dhan-login` where you can reach a browser
and copying `data/sessions/dhan_oauth.json` into the volume. The container reuses it until
it expires, which for a Dhan token means within 24 hours.

## Instrument master

The instrument master is saved per date as `data/instruments/<YYYY-MM-DD>.csv`, using
the IST trading day. If today's file is already there it is reused and no download
happens, so repeated restarts cost nothing. The same date drives the option-chain expiry
filter, so the file and the chains can never disagree about which day it is.

## Layout

```
src/
  config.rs       .env loading and BLACKBOX_HOME path resolution
  control/        persisted switches, the profile schema, immutable revisions
  dhan_api/
    dhan_oauth/   consent flow, the callback gate, the session file, TOTP
    instruments/  instrument master parsing, spot resolution, subscription pools
    dhan_ws.rs    live feed socket, snapshot capture, watcher supervision
    instrument_dl.rs  instrument master download
  execution/      the order side: the durable journal, its reducer, paper fills, the Executioner
  margin/         budget, estimate cache, admission, the Dhan provider, Margin Sense
  market/         clock, trading calendar, session windows
  market_data/    retained option state, routing, coverage, the published snapshot
  metrics/        latency rings and rate-limit consumption
  pipeline.rs     the ten startup stages and their statuses
  server/         HTTP, SSE, engine supervision, and the state every consumer reads
  storage/        activity journal, end-of-day drain, PostgreSQL
  strategy/       money, depth cost, charges, box entry and exit arithmetic, selector
  telegram/       outbound notification
  watcher/        snapshot evaluation, both measurement arms, scheduling, exit monitoring
data/
  instruments/    instrument master CSV per date (gitignored)
  subscriptions/  the subscription master list per date (gitignored)
  sessions/       saved tokens (gitignored, owner-only)
  execution/      order postbacks and the execution journal, per day (gitignored)
  settings.json   the five persisted control switches
  profiles.json   saved profile revisions and which one is active
tests/            mirrors src, for the sensitive areas only
ui/src/           the operator console, served by the engine at its own origin
ui/tests/         console tests mirroring ui/src
web/              the public static page served by Caddy at algogon.xyz
Dockerfile        console build, Rust release build, then a bare runtime layer
compose.yaml      engine service, its data volume, and a loopback-only port
```

### Where tests live

Every test in this repository lives in a dedicated test folder, never beside the code it
covers.

- Rust tests are in `tests/`, mirroring `src/`, attached with
  `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file. The `../`
  depth is relative to that file's own nesting — `../tests/` from `src/x.rs`,
  `../../tests/` from `src/a/b.rs`. One source file may attach several test modules under
  different names when it carries several concerns.
- Console tests are in `ui/tests/`, mirroring `ui/src/`. Vitest is configured to discover
  tests only under `tests/`, so a test file placed beside a component would not run.
- Shared fixtures live in a `support/` directory in each: `tests/support/` for Rust,
  `ui/tests/support/` for the console, which holds the `EventSource` stub and the typed
  payload factories.
