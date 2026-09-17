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

### 3. Keep it simple

Plain, direct Rust. No defensive hardening for threat models that do not apply here —
no input sanitising against hostile callers, no URL or size gauntlets, no permission
enforcement beyond what the OS gives by default. Skip abstraction layers and traits
until something concrete needs them.

### 4. The commit message is the log

Because the source carries no comments, `git log` is the only place the reasoning lives.
A commit body must be written so that reading the history explains the codebase.

Subject line: `type(scope): imperative summary`, under ~70 characters.

The body carries what a comment would have:

- **why**, not just what — the constraint or bug that forced the change
- **what was verified**, with real numbers and observed output, never "should work"
- **tradeoffs taken**, and what was deliberately *not* done
- **corrections** to earlier assumptions, so a wrong belief does not outlive it

Write it for someone reading `git log` in six months with no memory of the session. If a
change needs an explanation to be safe to touch, that explanation belongs in the commit,
not in a comment and not in a chat log that will be lost.

`git blame` on a line should lead to a commit that answers why the line is that way.

## Running

```sh
cargo run                  # normal startup
cargo run -- --catalog     # build and write the subscription list, no login
cargo run -- --dhan-login  # force a fresh browser login
```

Configuration lives in `.env`. Paths resolve at runtime against `BLACKBOX_HOME`, which
defaults to the current working directory — so `cargo run` from the repository root finds
`.env`, `data/` and `ui/dist` as expected, and a container sets `BLACKBOX_HOME=/app`. A
missing `.env` is not an error: environment variables injected directly take precedence
anyway, which is how the container is configured.

`--catalog` needs no credentials and no browser. The instrument master is a public
download, so the subscription set can be inspected before anything connects.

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

`/api/state` and `/api/stream` have **no authentication**. The container publishes its
port on `127.0.0.1` only and access control belongs at the edge, so do not expose these
routes publicly without an authenticating proxy in front of them.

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

### Authentication in a container

`web` mode cannot run headless — it shells out to `xdg-open` and waits on a loopback
callback that nothing can reach. Two workable options:

- `token_url`, the only mode that runs fully unattended.
- Bootstrap once: run `cargo run -- --dhan-login` locally, then copy
  `data/sessions/dhan_oauth.json` into the volume. The container reuses it until it
  expires, which for a Dhan token means within 24 hours.

## Authentication

A Dhan access token is valid for 24 hours and is saved under `data/sessions/`.
Startup reuses a saved token when one is still valid, so neither login route runs.
Only when there is no usable token does it fall back to `DHAN_AUTH_MODE`:

| `DHAN_AUTH_MODE` | Source | Needs |
| --- | --- | --- |
| `web` (or `oauth`) | Dhan browser consent, with a local callback | `DHAN_CLIENT_ID`, `DHAN_API_KEY`, `DHAN_API_SECRET`, `DHAN_REDIRECT_URL` |
| `token_url` | Cal Spread token route, passcode in a header | `DHAN_CLIENT_ID`, `DHAN_API_KEY`, `DHAN_TOKEN_URL`, `TOKEN_PASSCODE` |
| `manual` | A token you paste in yourself | `DHAN_CLIENT_ID`, `DHAN_API_KEY`, `DHAN_ACCESS_TOKEN` |

An explicit mode always wins. With no mode set, a nonempty `DHAN_ACCESS_TOKEN` means
`manual`, otherwise `token_url`.

`manual` is never short-circuited by a saved token: a token you supplied is an
instruction, not a fallback. `--dhan-login` always forces a fresh browser login.

Two session files exist because the two routes save separately — `token_url` writes
`dhan_access_token.json`, `web` writes `dhan_oauth.json`. Both are checked, so switching
modes does not discard a token that is still good. A saved token is only reused when its
recorded client ID and API key match `.env`.

Register this redirect URL with your Dhan app for `web` mode:

```
http://127.0.0.1:8787/dhan/callback
```

## Instrument master

The instrument master is saved per date as `data/instruments/<YYYY-MM-DD>.csv`, using
the IST trading day. If today's file is already there it is reused and no download
happens, so repeated restarts cost nothing. The same date drives the option-chain expiry
filter, so the file and the chains can never disagree about which day it is.

## Layout

```
src/
  access_token/   token route fetch, expiry resolution, on-disk token cache
  config.rs       .env loading and BLACKBOX_HOME path resolution
  dhan_api/
    dhan_auth.rs  mode selection and saved-token reuse
    dhan_oauth/   browser consent flow and its session file
    instruments/  instrument master parsing, spot resolution, subscription pools
    dhan_ws.rs    live feed socket
    instrument_dl.rs  instrument master download
  server/         HTTP, SSE, engine supervision, and the state every consumer reads
data/
  instruments/    instrument master CSV per date (gitignored)
  subscriptions/  the subscription master list per date (gitignored)
  sessions/       saved tokens (gitignored, owner-only)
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
  `#[cfg(test)] #[path = "../../tests/…"] mod tests;` at the foot of the source file. One
  source file may attach several test modules under different names when it carries
  several concerns.
- Console tests are in `ui/tests/`, mirroring `ui/src/`. Vitest is configured to discover
  tests only under `tests/`, so a test file placed beside a component would not run.
- Shared fixtures live in a `support/` directory in each: `tests/support/` for Rust,
  `ui/tests/support/` for the console, which holds the `EventSource` stub and the typed
  payload factories.
