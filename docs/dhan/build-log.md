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
