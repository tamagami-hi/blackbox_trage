# The Dhan library: build log

What was built in the library, newest last, from 2026-10-08 (ALG-6). Earlier work is in the
engine's [handoff](../plans/phases-5-to-8-handoff.md) and its [archive](../completed/build-log/).

## D1. The kill switch gates every call to Dhan and both logins (PACE-4, AUTH-1), 2026-10-08

**The operator:** "even after the kill switch is engaged i was noticing rest polls and api calls to
the broker, which should't happen. investigate and then fix behaviour if needed", and "both the
logins should be governed by the kill switch."

- **Found:** the main loop halts on Kill and drops the cycle, so the feed, the watcher, the
  selector, Margin Sense, the fund read and the spot calls abort. Three tasks start outside it and
  never read Kill: the helper's login loop, the charge check and the order-update socket. A kill
  over live boxes leaves the whole cycle, Margin Sense and the rest, polling through the drain.
- **Built** (`d5b8913`): the pacer's `Stand` (open, draining, halted) in `dhan/pacing.rs`; a
  follower, `server/engine/stand_down.rs`, sets it from the switch and the live book within a
  second; the helper's loop, both console routes and `login()` refuse while killed; the console's
  login buttons say why they are off. Callers wait instead of failing, so they resume on lift.
- **Verified:** 1,266 Rust tests (15 new), 280 console tests (2 new), e2e 33/33, clippy clean; each
  guard failed with its fix undone (halted serving, a drain serving everything, the scheduler not
  waking on lift, the follower's mapping, the helper's attempt and window, the routes, `login()`,
  the panel).
- **Left alone:** the order-update websocket stays connected under kill: it is no REST poll, and a
  late fill is never inferred away. Say so if it should close once the book is flat.
- **Corrected:** the console and the 409 text said to use the kill switch before a login over a
  live session; it is now Live Trading off.

## D2. The token from the broker login service (AUTH-2), 2026-10-23

**The operator:** the login now runs in a separate service (`env_home`), with a hand-over for how
an engine fetches its token; "here for this repo i am going to be using only one account"; "the
login token fetching should happen everyday after 8:30-45 and then the instrument download and per
algo based instrument universe build is going to take place". The state before is kept on the
branch `algoengine-standalone` at `dbc3fec`. The hand-over itself is private (it names the service's
host) and is excluded from git locally.

- **Built** (`cddf211`): `dhan/dhan_oauth/broker/`: `config.rs` (the mode, the service, the
  account's seed, each validated; a bad seed is reported without any of it), `reply.rs` (every row
  of the hand-over's reply table, pure), `fetch.rs` (the one request), `mod.rs` (the cache and the
  fetch policy, with the stop latch), `engine.rs` (the day's plan and the console's stages).
  `get_credentials` branches to it first; `cached_credentials` reads its cache, so every REST call
  uses the fetched token; the helper reads as unused. `session::load_matching` lets both caches
  share one loader.
- **Verified:** 1,327 Rust tests (22 new, the HTTP ones against a local fake service), console
  291, e2e 36/36, sidecar 6, clippy clean. Eleven guards failed with their fix undone: the latch,
  redirects followed, another client's token, the size cap, a 401 retried, yesterday's token
  reused, no 08:30 wait, any host, kill ignored, a flat patience, the `+05:30` offset dropped.
- **Not run:** a real fetch against the service (the operator's check is in the hand-over's §9),
  and a weekend morning (row 123).
- **Open:** row 124 (a refetch on Dhan's 401).
