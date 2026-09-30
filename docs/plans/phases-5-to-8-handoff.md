# Handoff: what is built, what is open, and the traps

**The source of truth for what is built.** Restructured on 2026-09-29: what is **decided** now
lives in [decisions.md](decisions.md), locked; this file keeps the build log from 2026-09-29 on,
what is open (§10), the traps (§11) and how work is reported (§7–§9, §12). Everything before is in
[the archived handoff](../completed/history/handoff-to-2026-09-29.md), word for word, with its
section numbers unchanged.

**Read at the start of every session,** after `README.md`, `CLAUDE.md` and
[decisions.md](decisions.md): the newest §6 sections, §10 and §11.

## Where the old sections went

| looking for | now in |
| --- | --- |
| §0, §0b, §1: the working agreement and what to read | `README.md` governs; the old text is in the archive |
| §2–§4: the starting point, the constraint, the phases | the archive; the gates are the plan's §18 |
| §5: decisions that override the plan text | [decisions.md](decisions.md), with the reasoning in the archive |
| §5a: why a zero-residual paper abort releases margin | the archive, §5a (decision MRG-7) |
| §5d: the run state, drains and the switches | the archive, §5d (decisions RUN-1 to RUN-6); read it before touching run state |
| §5e: what Dhan's own types have cost | the archive, §5e |
| §6: margin, and §6a–§6ad, the dated log to 2026-09-29 | the archive, same numbers |
| closed §10 entries | the archive's §10 |
| any decision in any of them | [decisions.md](decisions.md), with its source |

## 6. The build log

Each change that lands gets a dated section here, newest last (README, "Updating the docs").
§6a–§6ad are in the archive.

## 6ae. The websocket budget, first half, built and reviewed, 2026-09-29

**`c607b36` feat(sockets): count Dhan's five websockets in one place.** Step 1a of the build
order (decisions §20), first half. The build agent stopped at an item boundary and wrote no docs;
the planning agent recorded it here from the agent's report and its own reading of the commit.

**Built:**
- **`src/dhan/sockets.rs` owns the count** of Dhan's five websockets: the main feed, three depth
  sockets and the order-update socket (decision FEED-7).
  - Each is `Open`, `Closed` or `Held { until_ms }`. Held means lost without a clean close, and
    counts for 40 s (`HELD_MILLIS`, evidence `dhan-ping-timeout-40s-documented`).
  - A close frame either way, or Dhan's own disconnect code, frees the slot at once. So a depth
    socket's `Message::Close` became `Ended::Closed` instead of a failure.
  - `admits()` returns `Open`, `Wait { until_ms }` or `CloseDepthFirst { slot }`, and never
    counts a socket's own open slot against itself.
- **All three users report in:** the main feed on connect and when the cycle returns; each depth
  link per slot; the order stream through a new `Standing` callback, since it takes closures
  rather than `EngineState`.
- **A depth socket lost uncleanly waits out its window** before reconnecting
  (`hold_for_the_budget`).
- **`MAX_WATCHED_BOXES` follows the depth sockets in force.** The pool publishes them on a watch
  channel, the evaluator takes `watched_boxes` on `AdmissionState`, and `Watchlist::update` takes
  the cap. An 805 shed now shrinks the watchlist.
- **Master Control** gains a "Dhan's websocket budget" group: the count against five, each
  socket's standing with the seconds a held one has left, and the waits.

**Verified:**
- 1047 Rust tests (from 1035), 242 console (from 241), 6 sidecar; e2e 21 of 21; fmt and clippy
  clean.
- With held sockets not counted (`Held => false`), four budget guards failed. For example,
  `paper_with_the_order_socket_closed…` printed `left: 3, right: 4`, and the never-six guard read
  `Open` where `Wait { until_ms: 1790000040000 }` was due.

**Not built:**
- the second half of 1a: the main feed and the order-update socket closing a depth socket first
  (`CloseDepthFirst`) and waiting for that close. It was held back deliberately until failover
  (1b) exists, because closing a depth socket under open boxes is the case failover covers;
- 1b failover, 1c the depth probe, and all of step 2.

**Found in review** (the operator and the planning agent, 2026-09-29). To fix in the next build,
before the close-first path is built:

| # | finding | severity |
| --- | --- | --- |
| R1 | **A slot reopened inside its own held window forgets the stale connection.** `opened()` overwrites `Held`, so the budget counts one while Dhan may still count the old connection and the new one. For example, in paper a depth socket is lost uncleanly; two seconds later four are counted, its own held slot included, so it is admitted and reopens. The budget now counts four and Dhan five. Live then turns on and the order-update socket opens: Dhan sees six and drops the main feed. The main feed reconnecting after `socket_held` has the same shape. **Fix:** keep a slot's stale window apart from its open state, and count both until the window ends. | high |
| R2 | **Admission is check-then-connect.** `socket_admits` reads the count and the connect happens later with nothing reserved, so two sockets admitted in the same moment can both open and make six. **Fix:** admission reserves the slot (a connecting standing that counts) until it opens or fails. | medium |
| R3 | **A task torn down by abort reports nothing.** When the main feed's connection ends, the depth pool (the `Aborting` guard in `dhan_ws.rs`) and the order stream (`Running` dropped) are aborted, and their slots stay `Open` in the budget. Master Control shows phantom sockets, and admission counts them. **Fix:** a guard that reports each socket closed on drop. UPD-3 moves the order stream out of the watcher anyway. | medium |
| R4 | **The main feed's own disconnect is recorded as held.** On Dhan's disconnect packet, 805 or any other code, `ws_dhan_connection` bails with an error, and `cycle` records `socket_held` for 40 s. By FEED-7, Dhan's own disconnect frees the slot at once. The main feed's own held slot also counts against its reconnect, so once it consults the budget it would close a depth socket for nothing. **Fix:** tell a disconnect code apart from a loss. | medium |
| R5 | **A connect that never opened is recorded as held.** The main feed's early errors and the order stream's open error both set 40 s windows for sockets that never existed. The count is too high, which is safe but makes depth sockets wait. **Fix:** only an opened socket can be held. | low |
| R6 | `HELD_EVIDENCE` lacks the `-unverified` suffix that the commit body describes and the other unverified constants carry. | low |
| T1 | **Untested:** the close-frame-to-clean mapping in `depth_ws.rs`. Reverting it failed no test (the agent's own finding); 1c's mock server is where it gets a guard. | test gap |

**For the operator (row 70):** `CLOSE_WAIT_MILLIS` is 2 s. If the depth socket the main feed asked
to close has not confirmed within that time, the agent proposes reconnecting the main feed anyway,
and recording that it did. A feed that never returns stops the engine, while a sixth socket costs
one depth socket through the 805 rule. Dhan drops the **oldest** socket still open: after the main
feed's loss that is usually a depth socket, but it could be the order-update socket if that opened
first.

## 6af. The docs restructured, and the decisions locked, 2026-09-29

On the operator's instruction, before any more building:
- **[decisions.md](decisions.md) is new:** every decision in force, by area, each with its source
  and whether it is built, the operator's values, the build order, and the decisions replaced.
  It now comes first among the engine's authorities (README).
- **This file and the plan were archived word for word** in `docs/completed/history/`, section
  and row numbers unchanged. Both living copies were cut down to what is current.
  - Here: this log from §6ae, §7–§12, with stale lines corrected and closed §10 entries removed.
  - The plan: §0a's open rows, the maths (§7), switch authority (§12a, §12d), the gates (§18).
- **Corrected while doing it:**
  - §9 still said nothing before Phase 9 may place a live order; live execution was unlocked on
    2026-09-25 (decision SAF-1 governs);
  - §7's file sizes were quoted as of `a33808d`;
  - §8 still named `--order-wire`, removed on 2026-09-25;
  - the archive's §5d still said the trade control page carries no switches; it has since
    2026-09-24.

## 6ag. Dynamic depth sockets, the placements of row 71, and multiple boxes per underlying, decided, 2026-09-29

Decisions only; recorded in [decisions.md](decisions.md), where each row now reads as below.
- **FEED-7, revised:**
  - the main feed and, while live is on, the order-update socket stay connected;
  - **two depth sockets are the base and warm; a third opens when the demand reaches 96
    contracts (24 boxes), counted before the watchlist's cap, and closes once it has emptied;**
  - four sockets is the usual count, five the most;
  - warm sockets (FEED-10) moved from step 4 to step 1 with it.
- **Row 71 answered, as recommended:**
  - the order-update socket always on while live (UPD-3) in step 1;
  - the depth feed's health figures (FEED-13) in step 4;
  - the console redesign (CON-5) as step 4b.
- **EVAL-12, multiple boxes per underlying:**
  - every box clearing the gate is eligible;
  - no strike pair is ever sent twice, in either direction;
  - a pair qualifying long and short proposes the better one.

  Plan: [multiple-boxes-per-underlying-plan.md](../completed/pipeline/multiple-boxes-per-underlying-plan.md);
  step 2. **Row 73 is new:** two boxes sharing a leg double-count its book.
- **Row 70, answered later the same day:** never a sixth. The operator settled the budget: fixed
  are the main feed and two base depth sockets, plus the order-update socket while live; the depth
  pool grows into the free slots (at most three depth sockets live, four in paper). The dynamic
  sockets give way before anything fixed; if nothing can give way, the main feed waits out the 40 s
  window. Dhan describes 805 as "Too many requests or connections. Further requests may result in
  the user being blocked", so the depth probe stops at its first 805.
- **FEED-14, the main feed recovers at once** (operator, the same evening).
  - It reconnects immediately after any loss. A failed attempt retries at 1 s, 2 s, then every
    5 s in market hours.
  - 805 sheds a depth socket; 807 and 809 log in afresh; 806, 808 and 810 stop and alert.
  - The depth pool and the order-update socket outlive the main feed's connection, so open boxes
    keep their 20-level books during a recovery.
  - Today it waits 5 s, doubling to 300 s, and each reconnect closes the depth sockets.
  - Added to step 1 (sockets plan §3.5).
- **Later the same day:**
  - Row 73 was answered: boxes sharing a strike are independent, and both may trade.
  - EVAL-12 gained a rule: a proposed pair leaves the watcher's entry evaluation until the
    executioner hands it back, having finished the box.
  - Today's partial exit is now written down as EXT-0: `NeedsIntervention`, then an all-or-none
    unwind in no set order, each leg walked on Dhan's five levels for its remaining quantity.
  - EXT-6 states that the decided completion is quantity-aware.
  - **Row 74 is new:** may an exit's walk continue on the 20-level book past Dhan's five levels?
    **Answered as recommended:** yes, while the 20-level book's first five levels agree with
    Dhan's quote at the touch; otherwise the walk stays within the five (EXT-7).
- **Corrected:** README said an answered row moves into the archive, which is never rewritten.
  An answered row now leaves §0a, and its decision cites its number.

## 6ah. The websocket budget's review fixes, R1–R6, built, 2026-09-29

**Step 1, commit 1.** The source landed inside `ccd91b8`, which is labelled
`docs(decisions): the main feed recovers at once`: the planning agent ran `git add <docs> && git
commit` while this work was staged in the shared tree, and swept in all 12 files. History was not
rewritten (§11 carries the trap and the fix: `git commit -- <paths>`). This section is that
commit's log.

**Built.** A slot in `dhan/sockets.rs` is now a **standing** (`Closed`, `Connecting`, `Open`) and a
**stale window** side by side, and `counts_at` adds both:

| # | finding | fix |
| --- | --- | --- |
| R1 | a slot reopened inside its window forgot the stale connection | `opened()` sets only the standing, so a reopened slot costs **two** until the window ends |
| R2 | admission was check-then-connect | `Budget::reserve` grants and takes the slot in one step, `Connecting` counts, and every depth connect goes through `hold_for_the_budget`, not only a retry |
| R3 | a task torn down by abort reported nothing | `EngineState::socket_closes_on_drop` and a local guard in `order_stream::run` report closed when the future is dropped |
| R4 | Dhan's own disconnect of the main feed was recorded as held | `socket_disconnected_by_dhan` frees the slot at once; the loss `cycle` records after it opens no window |
| R5 | a connect that never opened was recorded as held | `held()` opens a window only from `Open`, and returns whether it did, so the event text is honest |
| R6 | `HELD_EVIDENCE` lacked the suffix | `dhan-ping-timeout-40s-documented-unverified` |

`EngineState::update` now returns what its closure decides, so admission reserves inside the same
`send_modify` that publishes the count. Every socket row carries `counts` (0, 1 or 2) beside its
standing and the window's remainder, and Master Control's budget group shows all three.

**Verified.** 1,056 Rust tests from 1,047, 242 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. `ccd91b8` itself was only `cargo check`ed; the sweep was run on `40f283a`, which is the same
source. Each fix was watched failing with it undone: `opened()` clearing the window read `left: 4,
right: 5`; without the reservation the row read `left: "closed", right: "connecting"`; the drop
guard emptied read `left: 3, right: 2`; windowing every held slot read
`left: Some(1790000040000), right: None`.

**Not built here:** T1, the close-frame-to-clean mapping in `depth_ws.rs`, which gets its guard
from the probe's mock server (step 1, commit 6).

**Departure.** R3 reports an aborted socket **closed**, not held. Dropping the stream closes the
TCP connection, so Dhan sees EOF; that is not the network drop the 40 s window exists for.

## 6ai. The order-update socket, always on while live, built and reviewed, 2026-09-29

**Step 1, commit 2 (`b5b252a`), and the review's fix (`6706870`).** UPD-3. The order stream ran
inside `watcher::launch`, so a main-feed reconnect or a profile apply aborted and reopened it —
exactly while live legs are in flight.

**Built.** `server/engine/order_updates.rs` is an engine-level task on the trading runtime, started
once by `engine::run`. It follows a **session** on a watch channel `EngineState` owns, which the
cycle publishes after every login: Dhan's endpoint from the current client id and token, the
profile's `order_stream_tail_ms`, and the day's exposure receiver.
- Publishing an equal session is a no-op (`Session::serves_the_same` compares the endpoint, the
  tail and the exposure channel by `same_channel`), so a feed reconnect and a profile apply both
  leave the socket alone.
- A new token replaces the value; the serving future is dropped, its guard reports the slot closed
  (R3), and the socket reopens on the new credentials.
- The want rule is unchanged: connected while the mode is `Live` or a live order is in flight, then
  the tail.

**Found in review** (the operator and the planning agent, 2026-09-29), and fixed in `6706870`:

| # | finding | severity | fix |
| --- | --- | --- | --- |
| U1 | **the task returned for good when its serving future ended.** `order_stream::run` ends when its exposure channel closes, which `ensure_execution` does each morning when it replaces the day's executioner — before the cycle publishes the new session. From the second trading day the socket would never open again | high | it waits for `sessions.changed()` instead of returning, and returns only when the sessions channel itself closes. It must not loop straight back: the stale exposure channel is closed, so `serve()` would connect and drop in a tight spin |
| U2 | a changed tail waited for the next cycle | low | a profile apply refreshes the published session's tail |
| U3 | an unconfigured tail closed the socket at once | low | **the reading taken:** no tail, not no socket. It opens while live or a live order is in flight and closes the moment neither holds |

**Verified.** 1,060 Rust tests from 1,056, 242 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Guards watched failing: replacing the session unconditionally closed the socket on a
republish; dropping the session watch never reconnected on the new token ("a new session
reconnects: Elapsed"); with the tail's close removed the socket stayed up after live went off; U1
both ways — returning read "tomorrow's session reconnects the socket: Elapsed", and looping
straight back reconnected inside 600 ms against a closed channel.

**Departure.** A profile apply that changes the tail does reconnect the socket, since the tail is
part of the session's identity. An apply that leaves it alone does not.

## 6aj. The main feed recovers at once, and the depth pool outlives it, 2026-09-29

**Step 1, commit 3 (`4de65ec`).** FEED-14, sockets plan §3.5.

**Built.**
- **`server/engine/recovery.rs` decides what follows an ending.** `ws_dhan_connection` returns an
  `Ended` (`WindowClosed`, `Closed`, `Lost`, `Disconnected { code }`, `NeverOpened`) instead of
  `Result<()>`, so the cycle frees or holds the main feed's slot from what actually happened rather
  than from an error string.

  | ending | recovery |
  | --- | --- |
  | a loss, close frame or not | **at once**, no wait |
  | an attempt that never opened | 1 s, then 2 s, then every 5 s while the market is open (`RETRY_STEPS_EVIDENCE`, the build's steps) |
  | 805 | the depth shed (FEED-8), then at once |
  | 807, 809 | a forced login, then at once |
  | 806, 808, 810 | **stop and alert;** the loop waits for a login, a switch change or the day's reset |
  | 800 or any other code | at once |
  | a login or universe failure, the feed window ending, parked | the old `RETRY_MIN`–`RETRY_MAX` backoff |
- **The depth pool is an engine-level task** (`server/engine/depth_feed.rs`) on the same session
  watch as the order stream, so a main-feed reconnect leaves the 20-level sockets streaming and
  only a new token reopens them. A changed order stream tail is not its business
  (`opens_the_same_sockets` ignores it).
  - The per-slot live subscription lists travel on a **watch** channel the links feed through the
    pool's report channel, so a list is never lost to a full queue; the connection reads it on
    change and at startup and calls `market.watch_deep`.
  - Frames travel on an mpsc the connection drains. The link uses `try_send` and counts a drop
    (`depth.frames_dropped`, on Master Control) rather than blocking a socket that must answer
    Dhan's pings while nothing is draining.
- **Recovery is measured:** `feed_disconnected` stamps the loss, and the first frame on the new
  connection records `last_recovery_ms`, `slowest_recovery_ms` and `recoveries`, with an event.
  `retrying` says the engine is coming back rather than showing a stale figure, and `feed_stopped`
  clears it when a code cannot be retried. Feed telemetry has the line.

**Verified.** 1,069 Rust tests from 1,060, 248 console from 242, 6 sidecar; e2e 21 of 21; fmt and
clippy clean. Guards watched failing: a loss read `Backoff` for `AtOnce`; flat steps read
`After(5s)` for `After(1s)`; 807 read `AtOnce` for `FreshLogin`; 806 read `AtOnce` where it must
stop; with any session change restarting the pool the depth socket closed on a republish; with the
loss stamp never cleared, recoveries read `left: 0, right: 1`.

**Departures and what is not exercised.**
- The pool restarts on a new token because the token is in the depth URL. A daily login therefore
  reopens the depth sockets once, by design.
- Frames are dropped, not queued, while nothing drains them. The window is `cycle`'s own work
  before the frame loop starts — a login, the universe on a new day, and about 2.5 s of
  resubscription. Nothing has measured how many that is on a real session.
- The retry steps (1 s, 2 s, 5 s) are the build's, not the operator's, and are labelled
  `-unverified` in name only: they are a choice, not a measurement.
- No code path here has met a real disconnect packet. Every routing rule is written from Dhan's
  annexure as quoted in the plan.

## 6ak. The review fixes V1, V2, V3 and U4, built, 2026-09-29

**Step 1, commit A, in two commits:** `1d92bc6` (V1) and `b4b7ae8` (V2, V3, U4). Found reviewing
`4de65ec` and `6706870`; the §10 entries are now here.

### V1, medium: stale 20-level books counted as live after a main-feed outage (`1d92bc6`)

Depth frames queued in a 256-slot channel while the frame loop was away. Once it filled the *newer*
frames were dropped, so the books applied on reconnect were the **oldest of the gap**, stamped with
the new generation and the apply time — and read live. Dhan's quote still gated every order (PRE-1),
but marks, exit signals and stage 2 read them, and EVAL-9's step 3 would have made it high.

- **`dhan/depth_waiting.rs` replaces the channel.** Each packet is a whole side of a book, so the
  store keeps only the newest per contract and side with the instant it arrived. It is bounded by
  the watched contracts × 2, never blocks a socket that must answer Dhan's pings, and counts what it
  superseded (`market_data.deep_superseded`, on Master Control). The frame loop takes the lot when
  it resumes.
- **A 20-level book carries the arrival `Instant`,** not the main feed's `Stamp`, and its age is
  measured at capture, so it keeps its own clock across a reconnect.
- **Liveness follows its own depth socket:** both sides received, with the per-slot live lists
  dropping a socket's books when it reconnects. A main-feed recovery leaves live books live, which
  is what FEED-14 is for.
- **A test asserted the rule this reverses** — "a main feed reconnect starts a new generation, so an
  older 20-level book is not live". The operator changed that rule in review; the test now asserts
  the new one, and decisions §22's settled fact is corrected with it.

### V2, medium: no flap guard on "reconnect at once" (`b4b7ae8`)

Every `Lost` and `Closed` reconnected at once, so a socket Dhan accepts and drops immediately was
reopened and fully resubscribed again and again. A connection now reports whether it **settled**:
it delivered a frame, or lived `SETTLED_MILLIS` = 5 s (`feed-settled-after-5s-build-choice-feed-14`).
Five seconds is past the ~2.5 s a 4,945-instrument resubscription takes, so a settled connection has
finished its subscribe and is working. Only a settled loss reconnects at once; a flap joins the
failed-attempt steps, and those steps now reset on a **settled** connection rather than on any open
one, so they climb.

### V3, medium: a token refusal could loop the login (`b4b7ae8`)

807 and 809 forced a fresh login with no guard, and repeated TOTP logins have locked this account out
before (§11's Azure entry). A second refusal within `LOGIN_LOOP_MILLIS` = 2 minutes
(`one-relogin-per-2min-build-choice-totp-lockout`) of a forced login now stops and alerts. Two
minutes covers one OAuth and TOTP round trip with room to spare, so a refusal inside it is not about
the token.

### U4, low: a tail change made a deaf window (`b4b7ae8`)

`order_stream_tail_ms` was part of the session's identity, so an apply that changed it dropped and
reopened the socket, possibly while a live order was filling. The tail now travels on its own watch
that `Lifetime` reads at each `want()`, and the session carries only what opens sockets.

**Verified.** 1,077 Rust tests from 1,069, 248 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Guards watched failing: keeping the first packet read quantity 100 for 300; clearing the books
on `begin_generation` left "index out of bounds: the len is 0"; stamping at apply time read `Some(0)`
for `Some(3000000)`; ignoring `settled` read `AtOnce` for `After(1s)`; always logging in again read
"code 807 must not log in again in a loop: FreshLogin"; republishing the session on a tail change
closed the socket.

**Departures.** `SETTLED_MILLIS` and `LOGIN_LOOP_MILLIS` are the build's choices, named and cited,
not measurements. The depth packets' arrival clock is `Instant`, so a book's age is honest across a
reconnect, but nothing has measured how long a real gap is or how many sides it supersedes.

## 6al. Dynamic depth sockets, the warm base and failover, built, 2026-09-29

**Step 1, commit B (`46e46da`).** FEED-7, FEED-9, FEED-10.

**Built.**
- **Two base sockets are fixed and warm.** They open with the feed and stay open carrying nothing;
  `Ended::Emptied` became `Ended::Released`, which only the pool asks for. If Dhan closes an empty
  one (row 66) it is a clean close and the link reopens it.
- **The pool grows into Dhan's free slots.** `MAX_DEPTH_CONNECTIONS` is **4**, and the ceiling
  follows the mode: `DEPTH_SOCKETS_WITH_LIVE` = 3 in live, where the order-update socket takes the
  fifth, and 4 in paper. Each 805 lowers it for the session (FEED-8).
- **The next socket opens one box short of what the open ones carry:**
  `THIRD_SOCKET_CONTRACTS` = 96 of 100 (the operator's 24 boxes) and `FOURTH_SOCKET_CONTRACTS` = 146
  of 150, both defined as `one_box_short_of(open)` and pinned to 96 and 146 by a test.
- **The demand is counted before any cap.** `Watchlist::update` returns `Watched { ranked,
  beyond_the_cap }`, so the contracts its cap hid still count toward the trigger.
- **A dynamic socket closes once it has emptied,** never on the demand alone: `sockets_wanted` keeps
  a slot while it carries anything. The base two never close by choice.
- **`plan_slots` takes each slot's availability and each contract's tier.** A socket down or held is
  unavailable, so its open legs move to a live socket **in the same plan**, displacing the
  lowest-ranked near boxes, which wait. Rank order is open legs, then qualifying, then near.
- **The watched-box ceiling follows the mode** (37 boxes live, 50 in paper) while the cap in force
  follows the sockets open — the operator's answer of 2026-09-29.
- Master Control gains the mode's ceiling, the sockets planned and what demand opens the next one.

**Verified.** 1,085 Rust tests from 1,077, 250 console from 248, 6 sidecar; e2e 21 of 21; fmt and
clippy clean. Guards watched failing: a full-socket trigger read `left: 100, right: 96`; a
mode-blind ceiling read `left: 4, right: 3`; closing on the demand alone read `left: 2, right: 3`; a
down socket keeping its contracts stranded them; placing in reverse rank left an open box's legs out
in favour of near ones.

**Departures and what is not exercised.**
- **The demand may be counted high by an overlap.** It is the distinct open legs and capped
  watchlist contracts plus `beyond_the_cap`. A box both open and beyond the cap would count twice,
  which needs 25 or more watched boxes and errs toward opening a socket early.
- **"Live turning on with four open shrinks to three before the order socket opens" is guarded at
  the plan level only.** The pool plans three and closes the fourth; the interlock that makes the
  order-update socket *wait* for that close is the give-way path, step 1 commit C.
- A slot the pool has just decided to open is not available for placement until its link reports
  open, so its contracts land one plan pass later. Nothing waits on Dhan for that pass.
- No socket in this commit has met a real Dhan depth feed.

## 6am. The give-way reconnect, built, 2026-09-29

**Step 1, commit C (`d2f5d6d`).** FEED-7's last rule; row 70 answered.

**Built.** The budget could already answer `CloseDepthFirst`, but nothing acted on it: the main feed
and the order-update socket connected without asking. `dhan/socket_admission.rs` now walks the
answer for both, before `connect_async`:

| answer | what happens |
| --- | --- |
| `Open` | the slot is reserved (R2) and the connect proceeds |
| `CloseDepthFirst { slot }` | the slot joins a **giving-way set** the pool watches; the pool marks it unavailable, so it closes cleanly and its open legs fail over (FEED-9) |
| a close unconfirmed within `CLOSE_WAIT_MILLIS` (2 s) | the slot **counts as held** for the 40 s window, and the next depth socket gives way |
| `Wait { until_ms }` | only when nothing is left to give way: the wait is recorded and the window is slept out |

- **Dynamic sockets give way before the base two,** because the budget names the lowest-ranked open
  depth slot and the pool fills the lowest slots first.
- **A `GivingWay` guard withdraws the request** when the reconnect is done or its task is dropped,
  so the pool may reopen the slot once the budget admits it.
- **Reconnecting anyway after 2 s was rejected.** Dhan's annexure says of 805: "Too many requests or
  connections. Further requests may result in the user being blocked."
- The order-update socket asks through the same path, so turning live on in paper with four depth
  sockets open cannot make a sixth: the pool shrinks to three (commit B) and the order socket waits
  for the slot rather than racing it.
- Master Control gains the depth sockets asked to close, which are giving way now, and the closes
  that did not confirm.

**Verified.** 1,089 Rust tests from 1,085, 252 console from 250, 6 sidecar; e2e 21 of 21; fmt and
clippy clean. Guards watched failing: without the held mark, the unconfirmed close read `left: 0,
right: 1`; with the pool ignoring the set, "the socket asked to give way closes: Elapsed".

**Departures and what is not exercised.**
- The close is confirmed by polling the budget every 50 ms, not by a reply from the link. The link
  reports `socket_closed_cleanly` when its session ends, which is the same fact one hop later.
- `CLOSE_WAIT_MILLIS` is measured on tokio's clock, so a paused test can exercise it; the wall clock
  is used only for the 40 s windows.
- **Nothing here has met Dhan.** Whether a socket the engine closes frees Dhan's count at once, and
  whether the order-update socket counts at all (row 58), are what the depth probe answers.

## 6an. The depth probe, built, 2026-09-29

**Step 1, commit D (`aac0ea7`).** FEED-11, sockets plan §7. **The operator runs it; no agent does.**

`cargo run -- --depth-probe <security_id>` uses the session already on disk, like `--order-reads`,
prints only and writes nothing.

| step | what it answers |
| --- | --- |
| the main feed, the order-update socket and two depth sockets, held a minute | the usual four hold with no 805 |
| a third depth socket, held again | five hold: the most the engine ever opens |
| one more depth socket | **row 58:** an 805 means Dhan counts the order-update socket. It reports which socket Dhan dropped and after how long |
| **it stops at that 805** | Dhan's annexure: "Further requests may result in the user being blocked", so the probe causes at most one |
| a depth socket held empty for five minutes | **row 66:** does Dhan close a socket carrying nothing |
| a subscribe of the security id given | the time to its first bid and its first ask |
| every socket | its connect time |

A refusal *before* the budget is reached stops the probe with the reason, rather than asking again.

**The mock server,** `tests/support/dhan_socket_mock.rs`, counts connections and sends Dhan's 805
packet to the **first** connection when a sixth opens, which is what Dhan does. It asserts the probe
opens nothing after that 805. It also closes **T1**, the test gap open since `c607b36`: a close frame
on a depth socket frees its slot at once instead of holding it for 40 s.

**Verified.** 1,093 Rust tests from 1,089, 252 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Guard watched failing: with `Message::Close` mapped back to a failure the slot read
`left: Some(40000), right: None`.

**Departures and what is not exercised.**
- The probe was **never run against Dhan** (SAF-3). Every step is exercised against the mock only.
- The holds are a minute and five minutes as constants (`HOLD`, `EMPTY_HOLD`); the tests drive them
  at 120 ms.
- It decodes a disconnect by trying the depth header first and the main feed's packet second, so one
  helper covers both socket kinds.
- Rows 58 and 66 stay open in the plan's §0a until the operator runs it.

## 6ao. The probe's fixes and monotonic windows, built, 2026-09-30

**Step 2, item 0 (`0df7a45`, `74541cd`).** P1 to P4, W1 and N1, found reviewing step 1's close; the
§10 entries are now here. The probe is ready for the operator once reviewed (sockets plan §7.1).

- **P1, medium: an empty-socket close could be read as the budget.** Every socket that can carry
  something now does, through the three budget holds: each depth socket subscribes the contract
  given on the command line as it opens, and so does the main feed (Full mode, as the engine
  subscribes options). That second half, `74541cd`, is a sweep of the same shape: the main feed was
  also held empty, and a drop of the first socket is always read as the budget. The order-update
  socket has nothing to subscribe.
  - **Holding one empty is a stage of its own:** once six have held, the last depth socket
    unsubscribes and is held for five minutes. A close of that socket answers row 66.
  - **Every drop is classified by what ended it** (`dhan/depth_findings.rs`): `Disconnect` (Dhan's
    code), `CloseFrame` (the frame's code), or `StreamEnded`. **Only an 805, or a drop of the first
    socket, is the budget.** Any other drop during a budget hold stops the probe and says it was not
    the budget, because every later stage assumes its sockets are still open.
  - First books are timed per depth socket from its own subscribe, during the holds, so the old
    final subscribe stage is gone and the run takes about eight minutes.
- **P2, medium:** six held prints both readings (Dhan does not count the order-update socket, or
  its depth sockets do not share the main feed's five) and that the budget of five is safe either
  way; relaxing it is the operator's. The same class in the other outcome: an 805 at six that did
  not drop the first socket is printed as possibly a limit on depth sockets alone, not as the
  order-update socket counting.
- **P3, low:** a close frame's code reads "close frame code 1000, not one of Dhan's".
- **P4, low:** `--depth-probe` prints `STOP_THE_ENGINE_FIRST` before anything else, before the
  engine state is even built.
- **The answers are returned as well as printed:** `run` returns `Findings` (rows 58 and 66, each
  depth socket's first bid and ask), and the probe ends with the lines to paste to the planning
  agent.
- **W1, low:** held windows ran on `now_millis`, the wall clock. `EngineState` now carries
  `socket_clock`, a `tokio::time::Instant` taken when it is built, and every budget call, the
  admission loop's sleep and the depth pool's hold measure on it, so a step of the system clock
  cannot end a window early. The budget's own copy on the wire (`feed.sockets.budget`), which no
  reader used and which would now carry monotonic milliseconds, is no longer published; `rows` still
  carry `held_ms_left`.
- **N1, low:** `EngineState::socket_admits` is `reserve_socket_slot`.
- **The mock** serves each connection on its own task, tells a depth socket and the main feed by
  their paths, reads Dhan's subscribe and unsubscribe codes, and can close a socket that has carried
  nothing for a set time (`Behaviour::closes_a_socket_carrying_nothing_after`).

**Verified.** 1,095 Rust tests from 1,093, 252 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Guards watched failing:
- depth sockets left empty: "Err(the 20-level depth 0 socket ended after 41ms by a websocket close
  frame (close frame code 1000, not one of Dhan's) while the probe held the operator's usual four
  sockets. That is not the budget ...)";
- every drop read as the budget: the emptied socket's close ended the probe with "... which is fewer
  sockets than the engine's budget expects";
- the main feed left empty: "Err(the main feed socket ended after 39ms by a websocket close frame
  ...)", read as the budget, because it is the first socket;
- windows on the wall clock: `left: Wait { until_ms: 1790745840802 }, right: Open`.

**Departures and what is not exercised.**
- **An 805 at six still stops the probe before row 66** (FEED-11), so on that outcome row 66 is left
  for another way.
- The W1 guard cannot step the system clock inside a test. It shows a window ends after exactly 40 s
  of tokio's paused clock while the wall clock barely moved, which a wall-clock window fails.
- `feed.sockets.budget` leaves the wire; nothing read it.
- The probe has still never met Dhan (SAF-3).

## 6ap. Spots by REST, the capacity guard and the day's universe, built, 2026-09-30

**Step 2, item 0b (`01c2883`, `f1beea6`, `40cf5e5`, `7486f49`).** FEED-16 and FEED-17. On
2026-09-30, 218 chains at ±5 with their spots came to 5,014 instruments, 14 over one connection, and
`0.1.1-dev.329` built no universe all day (§10).

**FEED-16, spots by REST (`01c2883`).**
- The main feed subscribes legs and retained contracts only: 4,796 at ±5 for 218 chains, 204
  spare. No spot route is left, so a spot packet is unrouted and sweeps complete over legs.
- `market_data/spots.rs`, the spot desk, keeps each spot's latest REST price and its arrival. The
  morning poll fills it; the selector centres and re-centres on it.
- **Riding:** once `selector.refresh_ms` has passed since the spots last arrived, they ride the
  pre-trade stage's next quote call as their own segments. The batch keeps room for them: 195 boxes
  (780 contracts) and 218 spots make 998 of Dhan's 1,000.
- **The selector's own call:** with no carry in an interval, `dhan/spot_calls.rs` sends one
  `/marketfeed/ltp` call for all the spots at a new `Priority::Spare`, which the pacer serves after
  any waiting order confirmation.
- Two latency rings, `quote_call` and `quote_call_with_spots`, time Dhan's quote round trip without
  and with the spots.

**`f1beea6`,** a pure move: `server/engine/execution.rs` out of `engine/mod.rs`, differing from the
moved block in three `pub(super)` lines, so the `loaded_for` fix's review is not buried in it.

**S1 and S2 (`40cf5e5`),** found reviewing `01c2883`:
- **S1, high:** a riding call that failed only released its claim, so if Dhan refused the
  multi-segment body or a spot id, every confirmation carrying the spots would fail and hold its
  entry, with nothing alerting. `quotes::Unread` now tells `Throttled` (a 429), `NoAnswer` (a
  timeout, a connection error, a body cut off, a call never sent) and `Refused` (any other non-2xx,
  5xx included, a status other than success, a body that does not decode or is over the limit)
  apart. **A refused answer to a riding call stops the riding for the day,** once, with an event and
  a Telegram notice; the selector's own call carries the spots meanwhile, and the day's reset
  restores riding. The line is whether Dhan's answer arrived: timeouts, connection errors and
  cut-off reads do not stop it.
- **S2, medium:** the selector's call claimed the spots before its Spare permit, so while it waited
  they could neither ride the confirmations ahead of it nor be fetched. It now waits for the permit,
  then claims, and sends nothing if a quote carried them meanwhile.

**FEED-17 and the `loaded_for` fix (`7486f49`).**
- **`universe/fit.rs` plans the band purely:** it builds at ±5; if the market's contracts, legs and
  retained, pass one connection's 5,000, it builds at ±4 (`FALLBACK_STRIKES_PER_SIDE`, with
  `FALLBACK_EVIDENCE` citing FEED-17); if ±4 passes too, nothing.
- **A narrowed day builds,** with a Problem event and one problem notice, which takes the place of
  the morning's "the trading universe is built" (that notice now goes only once the fit is decided).
  **Over at ±4 builds nothing** and alerts once.
- **The fault:** `cycle.rs` set `loaded_for` even when the band failed, so one failed morning spot
  poll lost the day. `DayUniverse` (`server/engine/universe.rs`) replaces the three variables that
  `engine/mod.rs` reset in three places. A failed poll re-runs the poll and the band on the next
  cycle, never the download; no legs, or over at ±4, stays final for the day, with no alert every
  cycle, until the day's reset, the kill switch or a login from the console.
- **The day's band is shown:** the console's `catalog.strikes_per_side` (5 at load, the day's value
  once the band is built) labels "ATM ±4 band", and a narrowed day rewrites the master list at ±4.

**Verified.** 1,126 Rust tests at `7486f49` (1,110 at `01c2883`, 1,118 at `40cf5e5`, 1,120 after
the planning agent's `7f996f5`), 253 console, 6 sidecar; e2e 21 of 21; fmt and clippy clean.
Guards watched failing:
- FEED-16: without the batch's reserve, `left: (1000, 218) right: (780, 218)`; riding when not due,
  `left: [218, 218] right: [218, 0]`, and the desk's `left: 218 right: 0`; the selector's own call
  when a quote had carried the spots panicked at `spots.rs:82`; spots put back in the subscription,
  `left: 46 right: 44`; drift ignored, the re-centre test panicked at `selector.rs:242`; Spare
  served first, the pacer test panicked at `pacing.rs:367`.
- S1: no stop, `left: [218, 218] right: [218, 0]`; a timeout read as a refusal,
  `left: Refused("timed out") right: Unquoted("timed out")`. S2: claiming before the permit
  panicked at `spot_calls.rs:49` ("while the selector's call waits for its permit, a quote may still
  carry them").
- FEED-17: the spots counted as if on the feed, 218 chains narrowed ("218 chains of 22 legs are
  4,796 instruments, inside the 5,000 of one connection"); ±4 built as ±5, 228 chains read Over; ±4
  left unchecked, 278 chains read Narrowed; the narrowed notice rendered as the plain info notice; no
  event ("a narrowed day is a problem the operator is told about, not a quiet change"); the console's
  band unset, `left: (5, 4104) right: (4, 4104)`; a failed poll read as final ("one failed morning
  poll must leave the band to the next cycle, not spend the day"); the label hard-coded, "Unable to
  find an element with the text: ATM ±4 band".

**Measured** on the workstation (release without LTO, 400 samples, not committed): parsing a
780-contract quote, p50 1.96 ms, p99 2.66 ms (627 KB); with the 218 spots riding, p50 3.72 ms, p99
5.00 ms (806 KB). Riding nearly doubles that call's parse, which is why the spots ride at most once
an interval. The network round trip is not measured; the two rings fill on the first live session.

**Departures and what is not exercised.**
- The selector's own call uses `/marketfeed/ltp`, the morning poll's endpoint in the Quote bucket,
  not `/marketfeed/quote`.
- Order rows stay typed and the other segments parse as `serde_json::Value` through
  `#[serde(flatten)]`, so a call without spots buffers nothing.
- Riding also restarts after a process restart, since the desk is in memory.
- The first refused riding call of a day still holds its batch's entries, as any unquoted batch is
  held: until a disputed leg's book moves, not for 60 s. At most once a day.
- The planner sits in `universe/fit.rs` rather than `load.rs`, which would have passed 400 lines;
  the poll itself is `cycle.rs`'s `poll_spots`.
- A failed spot poll alerts on each failed attempt, as a failed download already does; the cycle's
  backoff (5 s doubling to 300 s) bounds it.
- Over at ±4 still publishes the ±4 figures, so the console's over-capacity line shows 5,004 against
  5,000; the panel's empty state reads "ATM band".
- Removed as dead: `SpotState`, `PriceSource`, `Location::Spot`, `spot_subscriptions`, the
  coverage's `spots_live` and its feed-side `spot_quotes` (the view's `spot_quotes` now reads the
  REST store), `UnderlyingQuote.spot_units`, `spot_live` and `subscribed_atm_units`, `Pool`'s
  websocket helpers, `REQUEST_TICKER`, `catalog.spot_messages`, and the console's stale
  `EXPECTED_SPOT = 215`; the master list's `pools` became `rest_spots`.
- **Only a live session can confirm** that Dhan accepts the spots as extra segments in a quote
  request and what shape their rows come back in, and the real round trip with and without them.
  Plan §0a gains rows 76 and 77.

## 6aq. Broker updates bypass the pre-trade stage, built, 2026-09-30

**Step 2, item 1 (`f0af385`), PRE-5 (row 44).**
- **Before:** order-stream updates and postbacks were `Command::BrokerUpdate`s on the watcher's
  32-slot command line, so they passed through the pre-trade stage. One batched with an entry waited
  for that batch's permits and calls, up to 9 s (quote permit 2, quote 2, margin permit 2, margin
  call 3), and a full line refused it: `EngineState::forward_update` answered "the executioner's
  queue is full" and its callers only logged it, so the executioner never saw that update (the
  postback itself stayed journalled, and REST reads remained the fallback).
- **Now:** `line::UpdateLine`, an unbounded channel, carries every update from
  `EngineState::forward_update` (the order-update socket and the postback route) straight into the
  executioner's loop. The loop is biased: the authority switch first, then any waiting update, then
  the next priced command. An update never waits on a permit or behind a batch, and cannot be
  refused for room; it fails only once the executioner has stopped, and a new day's executioner
  brings a new lane.
- **Unchanged:** `accept_update` is the same code, so the fill rule (UPD-1), the race between the
  socket and postbacks (UPD-2), and the poll and rewind shares for a leg with no update (ENT-4,
  history §5d) all hold. The command line's in-flight ledger never tracked updates, and no longer
  gives them tickets either.
- **The stage's batch tests** used a broker update as their command that needs no quote. None
  travels that path now, so they use a status read, and the margin-pause test is renamed; every
  assertion stands.

**Verified.** 1,127 Rust tests (1,126 before it), 253 console, 6 sidecar; e2e 21 of 21; fmt and
clippy clean. The guard, `an_update_reaches_the_executioner_while_the_command_line_is_full`, fills
the 32 slots with nothing draining them, runs the executioner's loop, and forwards an update
through `EngineState::forward_update`. Watched failing both ways: sent through the command line,
"the executioner's queue is full; ask again in a moment"; with the loop not reading the lane,
`left: Err(Elapsed(())) right: Ok(true)` after 5 s.

**Departures and what is not exercised.**
- **The lane is unbounded, deliberately:** an update is small, a burst is bounded by the orders in
  flight, and the only alternative to a queue that grows is one that drops, which PRE-5 rules out.
- An update that arrives before any executioner is attached, in the first moments of a start, is
  still logged and not delivered, as before; its postback is journalled and REST reads cover it.
- **The class, swept:** `Verify` (the poll share's status read), `Rewind`, and the operator's exit
  and unwind requests need no quote themselves, yet still queue behind a batch, up to the same 9 s,
  and a full line refuses them. PRE-5 decided broker updates only, so they are left as they are and
  plan §0a row 78 asks.
- No live session has run since; the lane has met only the test.

## 6ar. A late fill after a flat abort is unwound at once, built, 2026-09-30

**Step 2, item 2 (`4ba7762`), ENT-7 (row 15).**
- **Before:** a box aborted with zero residual holds no exposure (`BoxState::Aborted`), so
  `apply_update` read a fill on one of its legs as a conflict: "the box is resolved, yet … moved the
  leg; the book is left for the operator". Nothing was journalled, the book kept the box flat while
  Dhan held the fill, and only a fault line on the console said so. The reducer itself would have
  taken such a fill on the entry leg without changing the box, which is what row 15 found.
- **Now:** the executioner journals the fill (with the acknowledgement, if the leg had none) and
  queues a read-back when the update carries no price, as for any exposed leg. **The reducer's fill
  arm turns a box aborted flat that takes a fill into a residual:** the state every residual is
  unwound from (`awaits_unwind`, still named `NeedsIntervention`), with the entry's margin reserved
  again and the detail "a leg filled after the entry was aborted flat, so that fill is unwound at
  once (ENT-7)". A fill id already seen changes nothing.
- **Unwound at once, all or none:** the box is published in `Exposure.residual`, and the watcher
  unwinds every published residual on its next pass, priced as unwinds are (Dhan's quote walked for
  the quantity, the deepest of five levels when five cannot hold it, one tick deeper per attempt),
  until it is flat.
- **No flag:** no `Intervention` record and no notice. The operator hears of it from the unwind
  ("unwound flat", or the dead-unwind alert at a fifth failed attempt). A box aborted flat never
  unwound, so that count starts at nought, which settles §6at's question for this case.
- **From the order-update socket or a REST read only,** since UPD-6 (`dcaf298`): the path runs for
  whatever `apply_update` receives, and postbacks no longer reach it.
- **Replay reproduces it:** the transition lives in the reducer, so the journalled fill rebuilds the
  residual on recovery.

**Verified.** 1,135 Rust tests (1,134 before it), 257 console, 6 sidecar; e2e 23 of 23; fmt and
clippy clean. The guard, `a_fill_after_a_flat_abort_is_unwound_at_once_and_a_replay_reproduces_the_book`,
aborts a box flat, sends a TRADED stream update for leg 2, checks the residual `[0, 0, 100, 0]`, the
margin and the published residual, unwinds it at the bid to `Unwound` with the margin released, and
replays the journal file into a book that `matches` the live one. Watched failing three ways: with
the executioner's branch off, and with the reducer's transition off, "the late fill is a residual
that holds exposure, never a box marked flat: Aborted"; with the margin left out,
`left: Money(0) right: Money(4500000000)`.

**Departures and what is not exercised.**
- **The state is `NeedsIntervention`,** because it is the one every residual is unwound from; "no
  flag" is kept by writing no `Intervention` record and sending no notice, not by a new state. Row 79
  asks whether to rename it, since its label reads on the console as a call for the operator.
- **The entry's margin is a proxy,** the one an abort with a residual keeps: a lone leg can need more
  than the hedged box did.
- **The class, swept:** the same race, a fill reported after the book has ended the order, has two
  more shapes the book cannot see, left as they are (row 80). A fill on an **unwind attempt already
  closed**: `finish_unwind` drops the attempt's legs, so the update matches nothing. A fill on an
  **entry order a retry replaced**: `LegRecord::dispatch` gives the leg the new order's correlation
  and clears its broker reference, so the old order's update matches nothing either. Both only count
  as unmatched updates.
- Not exercised against Dhan: whether Dhan ever reports a fill after the cancel that ended an order
  is what no live capture has shown yet.

## 6as. Drains at limits, never MARKET, built, 2026-09-30

**Step 2, item 3 (`1f17775`), ORD-1 (row 24), built by the planning agent** at the operator's
request (step-2-resume.md §9). Every order the engine sends is now a limit.

- **`plan::exit_order_type` takes only the configured type:** a drain, index or stock, goes at
  the configured limit (plain or aggressive) like any exit. An index drain used to go as MARKET.
- **The price is Dhan's quote.** When the quote can close the box, `confirm_exit`'s repricing
  already walks it for the quantity. When it cannot and the exit is forced (the book too thin
  within five levels), the order used to pass through at the feed's prices; now
  `confirm::forced_at_quote` walks each leg on Dhan's quote for the quantity, or takes the deepest
  of its five levels, as `unwind_leg_at` does, keeping the feed's limit only for a leg whose side
  Dhan shows nothing on.
- **One tick deeper per drain attempt:** `plan::exit_intent` escalates a drain's limits by
  `attempt − 1` ticks (`plan::escalated`, the unwind rule). Exits on their merits keep their limit
  on every attempt.
- **Removed as dead:** the MARKET price and wire name in `dhan/orders/request.rs` (a MARKET order
  is now refused for every kind, a drain included), `Kind::takes_a_market_order`, paper's market
  fills and `Liquidity::take`'s order-type argument, and `stock_option` on `ExitSignal`,
  `MonitoredBox` and `HeldPosition`. `OrderType::Market` stays, so validation can still refuse it
  and a MARKET drain journalled before this still decodes (tested).
- **Wording:** notices that said boxes close "at market" (the kill switch, the 15:30 stop, a missed
  entry) now say "at limits on Dhan's quote".
- **Tests changed because the decision changed** (ORD-1 replaced "an index drain goes to market"):
  the MARKET-drain tests in `plan.rs`, `request.rs`, `dispatch.rs` and `records.rs` now assert a
  limit; the two paper tests of MARKET fills are gone with the path they tested.

**Verified.** 1,126 Rust tests at `1f17775` (1,120 before the rebase onto FEED-17), 253 console,
6 sidecar; e2e 21 of 21; fmt and clippy clean. Guards watched failing: the thin drain kept the
feed's quotes (`left` the feed's books, `right` Dhan's); attempt 2 of a drain, `left: 35000000
right: 34995000`; MARKET passed through, `left: Market right: Limit`.

**Not exercised live:** no drain has met a real book; a limit drain on a book thinner than five
levels can rest unfilled, and each further attempt goes one tick deeper. Paper fills now always
respect the limit.

## 6at. The dead-unwind alert, built, 2026-09-30

**Step 2, item 4 (`7f996f5`), EXT-5 (row 21), built by the planning agent** at the operator's
request (step-2-resume.md §9).

- **Unwinding was already never-ending:** nothing caps the attempts, and the watcher dispatches
  another unwind, one tick deeper (`plan::escalated`), while a box awaits one. What was missing was
  telling the operator that an unwind is not landing.
- **The alert rides the existing notice path:** `collector/outbox.rs` renders a journalled outcome
  once the `notified-<day>` cursor passes it, so it is delivered at least once and survives a
  restart. An `Unwound` record whose attempt is `DEAD_UNWIND_ATTEMPT` (5) and whose residual is not
  flat renders a problem notice: the box, the residual per leg, the charges so far, and that the
  unwinding continues. Every other failed attempt stays silent, as before; a flat unwind is still
  news, "unwound flat".
- **Repeats are undecided,** so none is built: plan §0a row 75.
- **The count is the box's own** (`unwind_attempts`), not the residual's. A later residual on the
  same box, from item 2's late fill, continues it: if that box already passed 5, its new residual
  never alerts. Item 2 should decide whether a new residual restarts the count.

**Verified.** 1,120 Rust tests from 1,118, 252 console, 6 sidecar; e2e 21 of 21; fmt and clippy
clean. Guards watched failing: with no alert, `left: 0 right: 1` ("one alert, none at the 4th or
the 6th"); alerting at every attempt from the 5th, `left: 3 right: 1`. A flat unwind on its 5th
attempt is announced as "unwound flat", not as the alert.

## 6au. The day's close: the entry stop and 15:25, built, 2026-09-30

**Step 2, item 5 (`b79a892`), CLK-3 to CLK-5 (rows 33, 67, 68), built by the planning agent** at
the operator's request (step-2-resume.md §9). Session-close plan §2.

- **CLK-3, the entry stop:** `execution.entries_stop_ist_minute` (`Option<i64>`). From that minute
  the watcher proposes no new box (`past_entries_stop` in the scheduler's gate); an open box keeps
  its retries, rewinds, unwinds and exits on their merits until the close-by, which still starts
  the drain (`past_close_by`, unchanged). Validation: inside the session
  (`EntriesStopOutsideSession`) and at or before the close-by (`EntriesStopAfterCloseBy`).
- **A profile saved without it** reads `None`, and `ExecutionSettings::entries_stop_minute()` gives
  the profile's own close-by, today's behaviour; no minute is invented, and the starter leaves it
  unset. The operator's 15:10 and 15:20 are set in Trade Controls.
- **The watcher's stats:** `past_entries_stop` is new; `entries_after_close_by` became
  `entries_after_entry_stop`, since the gate now trips at the entry stop and the old counter could
  no longer move. The console says "entries closed" at the entry stop and "boxes closing" at the
  close-by; the empty-opportunities reason names the entry stop.
- **CLK-4:** `DHAN_INTRADAY_SQUARE_OFF_MINUTE` is 15:25 (was 15:18). With the 5-minute lead an
  intraday close-by of 15:20 passes and 15:21 is refused; the refusal names the minute from the
  constant.
- **CLK-5:** `session::MARKET_LABEL` reads NSE's 09:15-15:40; the market view gains
  `engine_stops_at` (the engine's 15:30, unchanged), shown as "engine stops at" beside "NSE
  derivatives session" on the Engine page.
- **Trade Controls:** "entries stop" sits beside "close by", showing the close-by when unset and an
  error when after it; the close-by's hint says 15:25 and "at limits on Dhan's quote".

**Verified.** 1,130 Rust tests at `b79a892`, 255 console, 6 sidecar; e2e 21 of 21; fmt, clippy
and typecheck clean. Guards watched failing: the gate on the close-by, a proposal came at the entry
stop; the legacy load at the session open, `left: 555 right: 915`; at 15:18, a 15:20 close-by was
refused, `left: Err(IntradayCloseByTooLate) right: Ok(())`; an entry stop after the close-by passed,
`left: Ok(()) right: Err(EntriesStopAfterCloseBy)`. Console: the control shows 15:20 for an unset
entry stop and warns on 15:25.

**Not changed:** auto start's own 15:20 entry stop and the engine's 15:30 stop (CLK-3 keeps both);
the market state machine still reads 15:30 as the close for the engine's phases.

## 6av. Multiple boxes per underlying, built, 2026-09-30

**Step 2, item 6 (`4d1461d`), EVAL-12 (row 73).** Plan:
[multiple-boxes-per-underlying-plan.md](../completed/pipeline/multiple-boxes-per-underlying-plan.md).
- **Validation accepts `multiple_per_underlying`,** and Trade Controls' entry panel enables it; the
  refusal it replaces (`DuplicationNotBuilt`) is gone.
- **`watcher/duplication.rs` holds both policies.** `Picks` keeps either the one best box of the
  window (`highest_expected_net`, as before) or every qualifying pair, each collapsed to its better
  direction, ties following `better()`. A pair has no direction: underlying, expiry, lower and upper
  strike (`line::pair_of` reads it from a box key).
- **A taken pair is skipped before it is priced:** `Taken`, built once a pass from the live keys
  (every box holding exposure) and the in-flight entries, holds each pair open or in flight in either
  direction, so the pair costs the pass nothing until the executioner has finished with the box and
  it leaves both. `watcher.duplicate_pair_taken` counts what it held back.
- **Headroom goes in expected-net order:** in this mode the proposals of every window settle after
  the pass, highest net first, each against the headroom left, so a shortfall drops the smallest.
  The window's row takes Proposed, or Short of headroom when none of its boxes fitted.
- **The executioner refuses an entry whose pair is live either way,** beside the exact-key refusal
  it had; with `highest_expected_net` the held-underlying rule makes that unreachable.
- **`highest_expected_net` is unchanged:** its settlement moved to `settle_best` as it was, which
  keeps `evaluator.rs` at 389 lines.
- **Swept on the way:** the market-order refusal still offered a drain at market, stale since
  `1f17775` (ORD-1); it now says drains go at limits too.

**Verified.** 1,148 Rust tests (1,142 after `3ab1d1d`), 258 console, 6 sidecar; e2e 23 of 23; fmt
and clippy clean. **A defect the guards caught before the commit:** the first draft admitted all 21
pairs at 60,000 on a 100,000 budget, because `reserve_for_proposal` never refuses (the window's gate
checks the headroom, and a settlement after the pass bypasses the gate); the settlement now checks
the headroom itself. Guards watched failing:
- one best only: "several boxes on one underlying are proposed, not only the best:
  [(20000000, 30000000)]";
- no collapse: every one of the 21 pairs proposed twice, "no pair is proposed twice in one pass";
- the worse direction kept: `left: -108113000 right: -108111000`;
- a taken pair ignored: "a pair open the other way is never proposed again: (20000000, 30000000)";
- the settlement unsorted: `left: Money(-108213000) right: Money(-108111000)`; the headroom
  unchecked: `left: 21 right: 1`;
- the held underlying ignored in `highest_expected_net`: "a box open on the underlying holds back
  every other, as today";
- the executioner's pair check off: `left: 2 right: 1` refusals for accepts;
- validation refusing the setting: `left: Err(MarketEntryRefused) right: Ok(())` (the refusal
  restored under another name, since its own was removed);
- the console option disabled: "Received element is not enabled".

**Departures and what is not exercised.**
- **One row per underlying** stays in the opportunity table (its best qualifying box, with the status
  of its proposals); the plan allowed several. Row 81 asks.
- Two boxes sharing a strike are each walked on the whole book, so one pass can count the same
  resting quantity twice (plan §4, accepted); Dhan's quote and the fills decide.
- The mode has met only fixtures; the operator's profile still carries `highest_expected_net` until
  the operator changes it (decisions §19).

## 6aw. The charge check against Dhan's Trade History, built, 2026-09-30

**Step 2, item 7 (`3ab1d1d`), CHG-4 (row 69, session-close plan §3), built by the planning agent**
at the operator's request, in parallel with item 6 (step-2-resume.md §9).

- **`dhan/trades.rs`:** `GET /trades/{day}/{day}/{page}` (`TRADE_HISTORY_UNVERIFIED`), a Non-trading
  call at background priority, page by page until an empty page (`MAX_PAGES` 50). Each trade's
  `orderId` and six heads (`brokerageCharges`, `stt`, `exchangeTransactionCharges`, `sebiTax`,
  `stampDuty`, `serviceTax`) are read as text from a number or a string; a missing head is nought; a
  row with no order is skipped; a refusal or unreadable reply is an error, never an empty day.
- **`collector/charges.rs`:** the day's live orders come from the journal, not the book, because the
  book keeps only each leg's latest order: a live fill's id is `{order_id}:{filled}` (UPD-1), so
  fills are summed per order with the leg's side, including orders a retry replaced. Each order is
  priced on the active card (`LegCharges::of`) and compared with the sum of its trades. A head
  matches within rounding, STT to the rupee (`STT_TOLERANCE`) and the rest to the paise
  (`HEAD_TOLERANCE`); beyond it the view carries the rate Dhan implies (STT on sales, exchange with
  IPFT and SEBI on turnover, stamp duty on purchases, GST on brokerage + exchange + SEBI, brokerage
  per order). An order with no trade yet waits and is read again next time.
- **`server/engine/charges.rs`:** an engine-level task on the background runtime, above the feed.
  It looks once a minute and checks when the session's `resolved` count moves (a box resolved) and
  once after 15:31 IST. A day with no live order publishes that and calls nothing, so paper never
  reaches Dhan. The card is never rewritten.
- **The console:** `snapshot.charges` (day, checked at, live orders, compared, waiting, heads,
  failure); the Statutory charges panel says what was compared and lists each head (engine, Dhan,
  difference, "matches" or the implied rate). The unread `contract_note_verified` flag is gone.

**Verified.** 1,142 Rust tests, 258 console, 6 sidecar; e2e 23 of 23; fmt, clippy and typecheck
clean. Guards watched failing: only the last trade of an order counted, the split order no longer
matched; STT held to the paise, fifty paise failed; an unreported order read as nought, `left: 2
right: 1` compared; a check at every look after 15:30.

**Only a live session can confirm** the path, the field names, and when Dhan lists a day's trades.

## 6ax. One table, eight rows then a scroll, built, 2026-09-30

**Step 2, item 8 (`87ac8f6`), CON-11 (redesign plan §1 rule 4, §8 commit 1), built by the planning
agent** at the operator's request (step-2-resume.md §9).

- **`ui/src/components/ScrollTable.tsx`** draws every table: eight rows visible, then a scroll
  (`styles/scrolltable.css`, nine rows of 2.25rem with the header), the header sticky, and a count
  under it, "12 rows, newest first". `framed` keeps Trade Telemetry's boxed look.
- **All eighteen tables moved:** the activity log (two), latency, limits, the day's summary (three),
  cycles, a cycle's legs and timeline, opportunities, postbacks, the execution book (two), tariffs,
  live evaluation (three). Contents and order are unchanged; tables sorted newest first say so, and
  live evaluation's proposals and exits say "largest ... first".
- **The height is CSS, not a row count:** a table whose rows wrap to two lines shows fewer than
  eight before it scrolls.
- **Guards:** a console test lists any source drawing `<table` outside the component; the e2e
  check measures every table at 375 px on Trade Controls and the master page.

**Verified.** 257 console tests, e2e 23 of 23 (two new checks); Rust untouched (1,132 at
`5bef85e`). Guards watched failing: a table put back as plain `<table>` was listed by the test; the
count without its order was not found; tables forced to 600 px failed both e2e checks ("1 of 1
outside", "3 of 3 outside").

## 6ay. Postbacks parsed, built, 2026-09-30

**Step 2, item 9 (`5bef85e`), CON-12 (redesign plan §5, §8 commit 2), built by the planning
agent** at the operator's request (step-2-resume.md §9).

- **`collector/postbacks.rs` reads each body into Dhan's documented fields,** every one optional
  and read as text whether Dhan sends a string or a number: the contract from `tradingSymbol`,
  `drvStrikePrice`, `drvOptionType` and `drvExpiryDate`; `transactionType`; `orderStatus` (as
  before); `filled_qty` of `quantity`; `price`, and `averageTradedPrice` when present (a name taken
  from Dhan's order book, **unverified** for postbacks); `omsErrorDescription` when not empty.
- **The box and the leg come from the journal:** `collector/day.rs` maps every `Dispatched`
  record's correlation id to its intent and "phase role" (for example "entry K2 CE"), and a
  postback takes the entry its correlation id names. An id the journal never dispatched is not
  parsed from its text; the table shows the raw correlation instead.
- **Trade Telemetry's table:** received, box and leg, contract, side, status, filled of total,
  price (the average when present), error; an unreadable body reads "unreadable, N bytes"; the raw
  body, now headed by the order id, stays behind its disclosure (C4).
- **Not built:** the 8-row cap on this table is item 8's (CON-11), which moves every table at once.

**Verified.** 1,132 Rust tests, 255 console, 6 sidecar; e2e 21 of 21; fmt, clippy and typecheck
clean. Guards watched failing: with no journal match, `left: None right:
Some("2026-09-23-000001")`; with the contract unread, `left: None right: Some("NIFTY 25100 CALL
2026-10-06")`.

**Only a live session can confirm** the body's field names and shapes; no live postback has been
captured (§10).

## 6az. Audit fixes: postbacks as evidence, no false disconnects, the slot lookup, 2026-09-30

**Built by the planning agent** from its review of `7486f49` and the first area of the pre-deploy
audit (server, access and secrets), with the operator's leave to choose ("proceed as you like").

- **A1, high for live (`dcaf298`): postbacks are evidence only (UPD-6).** The postback route takes
  an unauthenticated POST, and every readable body used to reach the executioner. `route_of`
  matches a leg by correlation id, whose shape is guessable, or by Dhan's order id, so a forged
  TRADED could journal a fill that never happened and a forged REJECTED could start a rewind, real
  orders when live. `algo_engine` serves the default path. Now a postback is journalled, answered
  200 and shown parsed on Trade Telemetry, and nothing reaches the executioner from it; broker
  updates come only from the order-update socket, which logs in with the token and is connected
  whenever live is on (UPD-3). The route stores through an injected function
  (`http/execution.rs` `receive`), so its test proves the update lane stays empty without writing to
  `data/`. Paper was never exposed.
- **R1, low (`7517a17`): a cycle that never opened the feed is not a disconnect.** A failed login or
  an unbuilt universe called `feed_disconnected`, so on a day like 2026-09-30 the count rose every 5
  minutes and the fifth sent "the market feed keeps disconnecting". Now `feed_not_started` sets the
  same phase and detail and an event, with no disconnect counted and no loss time. A socket that
  failed to open still counts, as FEED-14 decided.
- **The `plan_slots` lookup (`4cac39d`), §10's latency note:** the kept contracts are also held in a
  `BTreeSet` for membership, while the vector keeps the placement order. Same results (its 14 tests);
  not measured, as the watchlist path has no latency ring yet (FEED-13).

**Also cleared in the audit's first area:** the access token in the feed and depth URLs cannot reach
a log through a connect error (tokio-tungstenite 0.30 maps connect failures to `Error::Io`; the sync
client's `UnableToConnect(uri)` is not used); the Telegram bot token in the Bot API URL is dropped
with reqwest's error text on both paths.

**Verified.** 1,134 Rust tests, 257 console, 6 sidecar; e2e 23 of 23; fmt and clippy clean. Guards
watched failing: with forwarding restored, the update lane received the forged TRADED; with the
count restored, one failed cycle read `left: 1 right: 0` disconnects.

## 6ba. Hedge-first entries, built, 2026-09-30

**Built by the planning agent,** step 3's core (ENT-2, now in force), split with the build agent in
`docs/plans/next/step-3-handover.md`.

- **`dcbe600`: no sell before both buys fill.** `driver/hedge.rs` holds an entry's sell legs back
  while either buy is unfilled (`held_back`, checked in `driver/dispatch.rs` and `driver/live.rs`).
  `stage_two` sends them once both buys are confirmed filled, at the limits the entry's Dhan quote
  set: in `enter()` for paper, and in `executioner/pending.rs` `settle()` for live, before the entry
  can be read as finished. A rewind never sends them. A retry of a missing buy keeps them back
  (`retry_due` already counted a never-sent leg as retryable), and they go in the round in which it
  fills. A partial entry can now hold only long options, or a vertical spread and a long option; the
  synthetic future of 2026-09-25 cannot form.
- **`dc45cfb`, P1: buy-first and the gap govern exits and unwinds only.** Trade Controls labels
  them so, and the stale hint that index drains send MARKET is gone (ORD-1).
- **Tests.** The tests that assumed four legs placed at once now assert the two stages (the
  rejection, rewind and status-read tests in `executioner/live.rs`, and `orders.rs`, `retrying.rs`);
  `both_buys_go_out_before_any_reply_and_no_sell_goes_until_they_fill` and the paper journal-order
  test in `executioner/hedge.rs`, which bit only once `buy_first_dispatch` was off. 1,149 Rust
  tests, 258 console, 6 sidecar, e2e 23 of 23 at `dc45cfb`.

## 6bb. A drain or the close-by rewinds; a restart rewinds, built, 2026-09-30

**Built by the planning agent** (`db3aaee`), P2 and P3 of the step-3 split; ENT-6 decision 7.

- **P2: a drain or the close-by rewinds a partial entry.** Once the run state stops admitting
  entries (entries closed, halting or killed) or the IST minute reaches the entry's
  `close_by_ist_minute`, three places in `executioner/retry.rs` rewind instead of retrying:
  - `retry_due` no longer parks the box awaiting a retry;
  - a Retry already on its way rewinds, counted in `retries_wound_down` (Trade Controls, "retries
    rewound by a drain or the close-by");
  - `rewind_due` treats any ended unfilled leg as a refusal, so a live entry's other working legs
    are cancelled at once rather than left to fill.
  The close-by is read from the entry order's own settings, so an entry made before the operator
  changes it keeps the old minute; entries last seconds.
- **The clock seam.** The executioner reads the time through `now_seconds` (`clock::now_seconds` in
  production); the tests set 10:00 IST on the fixture day, so they no longer depend on the hour
  they run (the synthetic close-by is 15:15).
- **P3: a restart mid-retry.** The plan (§7) feared the in-memory round count could overrun
  `retry_attempts` after a restart. It cannot: the entry order that allows a retry is in memory too,
  so after a restart no retry is due, a Retry reads as stale, nothing is placed, and the box is
  reported unresolved for the operator, as `reconcile` already did for a live one. No count is
  rebuilt, since nothing reads it.
- **Row 90, answered by the operator the same day: a restart rewinds it (ENT-9, `11b0f8f`).**
  `reconcile` now takes every Establishing box, paper as well as live. A live one's working legs are
  read back, then cancelled and read again (`withdraw`, as a rewind cancels). Once nothing works,
  `abort_entry` (drawn out of `finish_entry`, the same record) journals it Aborted with its fills as
  residual and `REWOUND_AFTER_RESTART` as the detail, counted as a rewind and an abort, and the
  watcher unwinds the residual without asking. Still the operator's: a leg Dhan reads as working
  after the cancel; an entry every leg of which filled (establishing it needs the lost order's gate
  and budgets); and any box when no profile is applied to price the charges.
- **Verified.** Six guards in `executioner/winding.rs`, each watched failing with its piece undone:
  `retry_due` without the check, `left: 0 right: 1` aborted; `retry_legs` without it, `left: 1
  right: 0` retries, for the drain and for the close-by; `rewind_due` without it, `left: 0 right: 1`
  cancels; the stale check removed, `left: 0 right: 1` stale. 1,155 Rust tests at `db3aaee`.
  ENT-9's three guards in `executioner/restarted.rs` (P3's test moved there): paper boxes left out,
  `left: Establishing right: NeedsIntervention`; no cancel, `left: 0 right: 1`; entries left to the
  operator, two tests failing. 1,157 Rust tests, 258 console, 6 sidecar, e2e 23 of 23 at `11b0f8f`;
  fmt and clippy clean.

## 6bc. The partial-entry loss fail-safe, built, 2026-09-30

**Built by the build agent,** F1 of the step-3 split; ENT-6 decisions 2, 3, 5 and 6.

- **The measure** (`execution/share.rs` `rewind_loss`): what rewinding now would lose on what has
  filled. Each filled leg's filled units are reversed at the feed's touch (a filled buy sold at the
  bid, a filled sell bought back at the ask), less what they cost, plus the entry charges they paid
  and the reversing orders' charges, both priced on the entry's own rate card, which
  `UnconfirmedBox` now carries. A partly filled leg counts only its filled units.
- **The trip** (`watcher/pending.rs` `assess`): the first check on every watcher pass for every
  unfinished entry, whether its legs are working (live, DAY or IOC), it awaits a retry, or its retry
  is on its way; paper and live alike. A loss **more than** 1× the box's expected net at the signal
  sends one `Settling::Rewind` with `RewindReason::FailSafe { loss, expected_net }`; a loss equal to
  it does not. The 1× is the operator's (decision 3), so there is no profile setting. A filled leg
  whose book is not live, or has no touch on its exit side, leaves the loss unknown, and nothing
  trips on it.
- **The reason's path:** `Command::Rewind` carries a `RewindReason` (`execution/rewind.rs`)
  through the pre-trade stage, which passes rewinds straight on. The executioner's `rewinding` set
  is now a map from the box to its reason, and when the rewound entry ends short, `settle` journals
  the reason's detail through `abort_entry`: "fail-safe: unwinding the filled legs at the feed's
  touch would lose …, more than its expected net of …". It reaches the box's detail on Trade
  Telemetry, the history and the Telegram notice. A rewound entry every leg of which filled is
  still established or missed as before. Every other rewind carries `Unfilled`, journalled with the
  old text, until F2 names them.
- **The counter:** `rewinds_fail_safe`, on Trade Controls' broker-updates panel as "of them, by the
  loss fail-safe". That panel's "rewinds at the rewind share" was wrong: `rewinds` counts every
  rewind the watcher, the pre-trade stage or, since ENT-9, a restart orders; it now says so.
- **Verified.** 1,183 Rust tests (1,170 at `a37bf61`), 258 console, 6 sidecar, e2e 23 of 23; fmt
  and clippy clean. On the walkthrough box (expected net ₹1,190.21), the paper partial of
  `thin_order` (100, 30, 100 and 100 filled) would lose ₹831.67 at the entry book, so it retries;
  with the lower call's bid at 330 it would lose ₹2,728.87, and it is rewound at once, journalled
  with both figures, the missing leg never placed again. Live, with the lower call bought and the
  other buy working on DAY validity, a bid of 300 (₹5,220.62) rewinds it and cancels the open buy.
  Guards watched failing: the unwind charged on the leg's own side, `left: Some(Money(20000000))
  right: Some(Money(25200000))`; the entry charges left out, five tests (`left: …14000000 right:
  …16000000`); the move's sign reversed, five tests; tripping at the limit itself, the "not more"
  case; the check skipped while a retry is asked for, `left: [] right: [Rewind(…, FailSafe { loss:
  Money(110000000), expected_net: Money(100000000) })]`; the trip removed, four tests; the reason
  not journalled, "the book could not fill every leg at its limit"; the counter left out, `left: 0
  right: 1`.

**What it does not do, and what only a live session shows.**
- **The spread is inside the limit.** The loss at the touch includes the spread the fills just paid
  and the charges both ways: ₹831.67 of the ₹1,190.21 before any move, on the walkthrough box. A
  box whose quantity times one tick nears its expected net trips on its first pass (plan §9.2's
  YESBANK 22/23: one ₹0.05 tick on 31,100 units is ₹1,555 against ₹1,139.53). Built as decided;
  plan §0a row 82 asks.
- **The touch, not the depth.** The loss prices the filled units at the touch; the unwind that
  follows walks Dhan's quote for the whole quantity, so it can cost more than the loss said.
- **Its Rewind waits in the command line** behind a batch's quote and margin calls, as every rewind
  does (row 78).
- Whether it trips on real partial fills, and how often, only a paper and then a live session can
  show.

## 6bd. The retry floor, named rewinds, and waiting out a Quote pause, built, 2026-09-30

**Built by the build agent,** F2 and F3 of the step-3 split; ENT-6 decisions 1 (row 53) and 8.

- **The floor** (`execution/share.rs` `clears_retry_floor`): a retry needs the completion net to
  clear both the entry gate and `retry_percent` of the expected net, on the feed's walk in
  `watcher/pending.rs` `retry_or_rewind` and again at Dhan's quote in `confirm_retry`, now
  `margin/retry.rs` (moved out of `margin/confirm.rs`, which it would have taken past 400 lines).
  The gate is the entry's own, `EntryOrder.budgets.entry_gate` (the larger of the flat gate and
  the per-unit rate at its quantity), published on `UnconfirmedBox`. A retry at the gate itself
  goes; one unit under it rewinds.
- **The fail-safe at Dhan's quote** (build, plan §7): `confirm_retry` measures the loss on Dhan's
  touch before anything else, so the plan's order, the fail-safe before the floor, holds at the
  quote too, and a filled leg whose feed book was stale is priced on Dhan whenever a retry is
  confirmed. Journalled "at Dhan's quote".
- **Every aborted entry names its reason** (`execution/rewind.rs`). A rewind someone orders carries
  it: the fail-safe (on the feed or at the quote, with the loss); "box disappeared", the floor
  missed (with the net) or a leg it still needs unpriceable, on the feed or at the quote; the
  rewind share (with the net); an unreadable quote; and, from `retry_legs`, a drain or the
  close-by, the day's order budget, or a retry that could not be priced into orders. An abort
  nobody ordered is named when it finishes (`why_short` in `executioner/retry.rs`): draining or
  past the close-by first, since P2's `rewind_due` reads such a leg as a refusal; then "refused";
  then "retries spent", with the count allowed; otherwise the old text. The first reason recorded
  wins. ENT-9's restart keeps its own `REWOUND_AFTER_RESTART`.
- **Verified.** 1,195 Rust tests (1,183 at F1), 258 console, 6 sidecar, e2e 23 of 23; fmt and
  clippy clean. At Dhan's quote the walkthrough box's upper call ₹1 lower on 100 units nets
  ₹1,090.21: over half its ₹1,190.21, under a gate of all of it, so it is rewound as disappeared.
  On the feed, 70 units sold ₹1 lower leave ₹930: over the 90% share, under a ₹950 gate, rewound;
  at a ₹930 gate, retried. Guards watched failing: the floor without the gate, three tests
  (`left: Some(true) right: Some(false)`; `left: None right: Some(Disappeared { net:
  Money(109021000), on: Quote })`; a Retry for `Rewind(…, Disappeared { net: Money(93000000),
  on: Feed })`); the quote's fail-safe off, a Retry where a ₹30 fall on the bought call should
  rewind; the drain check off at the finish, `left: "refused: …" right: "the engine is draining
  …"`; the refusal check off, the old text for "refused: …"; the retries check off, two tests;
  `retry_legs`' drain as the old text; the rewind share's reason as `Unfilled`.

**Not changed by F2:** a remaining leg with no live feed book still rewinds at the watcher, now
named.

**F3, a retry waits out a Quote pause (decision 8).** A retry whose Dhan quote is held by a pause
(a 429, or no Quote permit within 2 s, as `7fc0788` defined it) no longer rewinds:
- **the pre-trade stage** (`margin/batch.rs`) forwards `Command::RetryPaused` with the round and
  the pause's end instead of a rewind; a quote that got no answer or was refused still rewinds,
  named "Dhan's quote could not be read";
- **the executioner** (`executioner/retry.rs` `pause_retry`) keeps the box awaiting that round,
  records when the pause ends, publishes it as `UnconfirmedBox.retry_paused_until_ms`, and counts
  `retries_paused` (Trade Controls, "retries waiting out a quote pause"). A pause for a round no
  longer awaited counts as stale. A pause that meets a drain or a passed close-by rewinds at once,
  as `retry_legs` does, so the wait never outlives the day;
- **the watcher** (`watcher/pending.rs` `assess`) asks for nothing while the pause runs, then asks
  for the same round once more when it ends, on the pass clock's one-second grain. The fail-safe
  is checked before that on every pass, so it keeps watching the fills throughout.
- **Tests changed because the decision changed:** the batch test in which a pause sent the retry
  down the rewind path now expects the paused retry (`a_whole_call_held_by_a_pause_refuses_the_entry_and_pauses_the_retry`);
  an unanswered quote's rewind has a test of its own.
- **Verified.** 1,201 Rust tests (1,195 at F2), 258 console, 6 sidecar, e2e 23 of 23; fmt and clippy
  clean. Guards watched failing: the stage rewinding as before, the paused retry expected and a
  rewind found; the pause not counted, `left: 0 right: 1`; the drain check off, `left: 1 right:
  0`; the round check off, `left: 0 right: 1` stale; the pause left unpublished, `left: None
  right: Some(1790000005000)`; the watcher ignoring the pause, a retry asked for inside it; the
  watcher keying the round without the pause, the second ask never made.
- **Open:** nothing bounds how many pauses in a row a retry waits through, apart from the fail-safe,
  a drain and the close-by (plan §0a row 83). Whether real 429s on the Quote category ever come in
  runs is what a live session shows.

## 6be. Telegram messages redecorated, built, 2026-09-30

**Built by the planning agent at the operator's request** ("they deliver proper intent and info but
lack representation and clarity"), while the build agent works on F1 to F3. REC-7.

- **HTML, one shape for every notice** (`telegram/message.rs` `html`): the topic's icon and name,
  or 🚨 and PROBLEM, with the IST time; a bold headline; a bullet per fact with its value in bold;
  the error chain in an expandable quote; the next step in italics. `Notice::render` keeps the old
  plain text for the console's activity log (`margin/batch.rs`, left untouched while the build
  agent holds it). Every value is escaped (`telegram/html.rs`).
- **4,094 characters of visible text** (the operator's figure): `compose::visible` measures the text
  with its markup stripped, as Telegram counts after entity parsing, so merging, splitting and the
  Limits panel all count what the operator reads. A split falls only on a line break outside every
  tag; a line longer than a message loses its markup and is cut between characters.
- **A markup refusal never loses a message:** a part Telegram answers with "can't parse entities" is
  sent again as plain text (`channel.rs`). `link_preview_options` replaces the deprecated
  `disable_web_page_preview`.
- **Replies** (`inbound/answers.rs`): ✅ Done, ☑️ already, ⛔ Refused; `/help` lists each command as
  code; `/status` is a notice in the same shape.
- **Trade notices** (`collector/outbox.rs`): rupees as `₹12,34,567.89` (`common::money::format_inr`,
  Indian grouping), strikes without paise when whole, `× 75`, and the residual per leg as
  `0 · 75 · 0 · 0`.
- **Tests.** The tests that pinned the old text now pin the new one (`telegram/message.rs`,
  `collector/outbox.rs`, the Limits cap). New guards, each watched failing: an unescaped value, the markup counted against the
  limit (two tests), a split inside a tag. The plain fallback's trigger is tested; the resend itself
  needs Telegram, and Telegram notices §5 item 5 lists the live check. 1,170 Rust tests, 258
  console, 6 sidecar, e2e 23 of 23; fmt and clippy clean.

## 7. Conventions

`README.md`'s rules govern (no comments in source, one commit per task with a 150–200-word body,
files of 200–400 lines and 800 at most, never deploy). What it does not say:

1. **Rust tests in `tests/` mirror `src/`**, attached with
   `#[cfg(test)] #[path = "…/tests/…"] mod tests;` at the foot of the source file, the `../`
   depth relative to that file's own nesting. Console tests are in `ui/tests/`. Shared fixtures
   are in `tests/support/` and `ui/tests/support/`; reuse them.
2. **Check that a new guard bites:** reinstate the bug it is meant to catch and watch it fail. A
   guard that compares too little passes vacuously; `Book::matches` did exactly that until it was
   made to compare the unwind attempt and the offsets.
3. **Split a file when your change touches it,** not later. Re-count sizes rather than quoting
   them. `ui/src/styles/console.css` is past 800; new rules go in their own file under `styles/`.
   Test files have been allowed past 800 by precedent; do not add to that. The extractions to copy:
   `3900182`, `207272e`, `e049301`, `c1a376f`.

## 8. Verification

The sweep in `README.md` governs. Also, because they exercise paths no test reaches in the same
order, run the three credential-free diagnostics: `cargo run -- --box-math`,
`cargo run -- --paper-box`, `cargo run --release -- --box-scan`. `--order-reads`,
`--order-stream` and `--depth-probe` need the operator's session; they are the operator's to run.

The end-to-end check boots its own engine in a temporary directory on a random port. Pass a
directory as its argument to keep full-page screenshots of each step.

There is **no coverage tooling configured.** Report test counts, not a percentage. **Check your
own numbers before quoting them:** sizes and counts are checkable, and quoting them from memory
has been wrong here before.

## 9. Prohibitions

Breaking any of these fails the work, whatever the tests say. `README.md` and
[decisions.md](decisions.md) §1 hold the rest.

- **No gross-edge gate.** An entry is authorised only by `N_detected >= EntryGate`.
- **No age-based rejection.** Staleness and cross-leg dispersion are recorded diagnostics;
  generation liveness and data presence are not age rejections and are allowed.
- **No HTTP, broker, database, filesystem, Telegram or synchronous logging in the evaluator,**
  and no `await` in it. A test enforces this; keep it passing honestly rather than by renaming.
- **Never infer flatness** from one HTTP response, a missing postback, a timeout or a task panic.
  Unknown is unknown. History §5a explains the one narrow exception, and why it is not one.
- **A refused record must not mutate.** Every reducer arm validates fully before it writes.
- **Do not weaken a failing test to make it pass.** Decide which is wrong and say so in the
  commit. This has caught real regressions, including a corrupt depth level reading as 4.29
  billion units.
- **Do not invent defaults.** Show unconfigured status instead. When a number must exist for the
  code to run at all, label it `-unverified` and print it.
- **Only the operator turns live trading on** (SAF-1). No build, test or script may place a live
  order.

## 10. Open, and honestly unresolved

Engineering unknowns and risks. Questions for the operator are the plan's §0a; decisions are
[decisions.md](decisions.md). Closed entries were moved to the archive's §10 on 2026-09-29.

**Risks until a decided fix is built:**
- **`algo_engine` has had no feed since the morning of 2026-09-30.** NSE's F&O list grew to 213
  stocks and 5 indices, 218 chains. At ±5 with spots that is 5,014 instruments, 14 over one
  connection, so `0.1.1-dev.329` builds no universe, and every cycle fails with "no subscribable
  universe was built". Its only exclusion list is compiled in (`EXCLUDED_UNDERLYINGS`), so nothing
  can be changed at runtime.
  - The operator leaves it so, rather than hotfix a version without the margin pacing fixes (SAF-2).
  - **`main` is fixed (§6ap):** spots come by REST (FEED-16), so 218 chains are 4,796 instruments
    with 204 spare; a day that still overflows at ±5 runs at ±4 with an alert, and only one over at
    ±4 builds nothing (FEED-17). A failed morning spot poll is retried on the next cycle instead of
    losing the day. The server keeps the outage until the candidate is deployed (AUD-1).
- **The websocket budget is built** (FEED-7, §6ae to §6am): no reconnect the budget grants can make
  a sixth, the depth pool gives way for the main feed and the order-update socket, and the 805 rule
  (FEED-8) is the backstop. Whether the order-update socket counts at all is row 58, and whether
  Dhan closes an empty depth socket is row 66; the depth probe answers both (§6an, §6ao). Corrected
  2026-09-30: this entry still said the give-way path was unbuilt.
- **Commands that need no quote still queue behind the pre-trade stage:** `Verify`, `Rewind` and
  the operator's exit and unwind requests wait behind a batch's quote and margin calls, at most
  9 s, and a full line drops them (the watcher logs "the executioner queue is full"; the console
  says to ask again). Broker updates no longer do (§6aq). Whether these should bypass too is plan
  §0a row 78. Since step 3 the loss fail-safe's rewind is one of them (§6bc).
- **A fill reported after the book ended its order is lost in two shapes:** on an unwind attempt
  already closed, and on an entry order a retry replaced. Each matches no leg, so it only counts as
  an unmatched update, and the book reads less than Dhan holds. A fill after a flat abort, the third
  shape, is unwound since `4ba7762` (§6ar). Plan §0a row 80.

**Found reviewing step 1's close (`1d92bc6` to `aac0ea7`), 2026-09-30.** Step 1 is accepted:
1,093 Rust tests pass at `fb0fb7d`, re-run by the planning agent. P1 to P4, W1 and N1 are fixed
(§6ao). The one note left, `plan_slots`'s quadratic lookup, is fixed in `4cac39d` (§6az).

**Never exercised live:**
- **No broker round trip has been timed.** The numbers on the wire today are the engine's own
  fsync overhead, not Dhan's latency.
- **No live response body has been captured.** Every parsing rule in `src/dhan/orders/` is
  written from the documentation. `--order-reads` exists to diff against a real account;
  history §5e is why two of the open questions block money rather than plumbing.
- **A drain has never run with a box open in a real session.** The 15:20 edge, the three alerts
  and the kill drain have only met fixtures.
- **No partial entry has met step 3** (§6ba to §6bd): hedge-first, the fail-safe, the retry floor
  and the wait through a Quote pause have met only fixtures. Unknown until a paper and then a live
  session: how often real partial fills trip the fail-safe on the spread alone (row 82), whether
  Quote 429s come in runs a retry would wait through (row 83), and what the unwind that follows a
  trip costs against the loss measured at the touch.
- **The 20-level depth feed has never met a real socket:** whether it carries options, how often
  it updates (row 57), and whether Dhan closes an empty socket (row 66).
- **The charge card has never met a live trade** (rows 1, 69). The check is built (CHG-4,
  `3ab1d1d`, §6aw): the first live trades are compared with Dhan's Trade History within a minute of
  their box resolving. Unknown until then: whether Trade History lists today's trades before the day
  ends (an unreported order waits), whether brokerage is booked on one trade or spread across an
  order's fills (compared per order, so either reads alike), and the endpoint's exact path
  (`TRADE_HISTORY_UNVERIFIED`).
- **No order has met a 429 yet.** `DH-904` stays a retry (ORD-5).
- **Telegram control has not met the real Bot API.** The first live check: `/status` from the
  operator; a message from another group member, which must be ignored and journalled; `/master`
  with a code, then `/live on` with a code in paper hours, then `/live off`.
- **A fresh box, a new IP or a new device may make Dhan ask for an SMS OTP.** The sidecar stops
  at stage `otp` and says so if it does.
- **The console:** a populated live evaluation, and a feed reconnect under a loaded page, have
  never been watched in a browser.

**Unknowns that need a live call** (plan §0a): the margin calculator's bucket (row 22), whether
`total_margin` includes premium (row 4), why Margin Sense's estimate ran 20% to 88% under the
exact figure (row 42, MRG-10 records it), and whether Dhan's data matches the exchange in the
second a box is detected (row 35).

**Accepted, and recorded so nobody "fixes" them unasked:**
- **Per-underlying evaluation reuse is not built,** deliberately. A full ±3 scan is p50 1,155 µs,
  p99 2,017 µs on a workstation against a 5 ms target on a two-core host; the operator asked
  that it not be retrofitted without a measurement that demands it.
- **Position resolution scans the contract vector once per pass** when any box is held; skipped
  when nothing is held. Not measured under load.
- **The capture floor is the plan's proposed 2 ms, not measured.** `frame_interval_p50_us` is on
  the wire so it can be set from evidence.
- **The 55-slot subscription ceiling** binds once roughly 13 concurrent boxes hold legs outside a
  re-centred band.
- **The journal is version 1** and refuses a newer file, not an older one. A binary downgrade
  mid-day would read a new record as malformed; not a supported scenario.
- **`UnpricedCharges` is unreachable with the shipped card;** its tests reach it through a
  pathological card, and the variant stays because §7.2 anticipates it.

## 11. Traps that cost me time

- **Serde's internally tagged enums cannot carry `i128`.** `#[serde(tag = "kind")]` buffers
  through a private `Content` type that has no i128 arm, so it fails at runtime, not at
  compile time. `Event` is externally tagged for exactly this reason. The same applies to
  `#[serde(flatten)]`.
- **`Instant::duration_since` saturates to zero for an earlier instant.** A window helper
  that filters on `at.duration_since(from) < span` therefore counts everything *before*
  `from` as well. This made a correct pacer look broken.
- **`tokio::test(start_paused = true)` needs the `test-util` feature**, which `features =
  ["full"]` does not include. It is a dev-dependency only, so the shipped binary is
  unaffected.
- **`git checkout <path>` cannot restore an untracked file.** If you break a new file
  deliberately to check a test bites, keep a copy; `git checkout` will silently do nothing and
  a weak grep can look like it worked. It will also throw away in-progress edits to a *tracked*
  file without asking, which is how one part's work was lost and redone.
- **A multi-line search-and-replace stops matching after `cargo fmt`.** fmt rewraps arguments
  and chains, so text copied from before the format run no longer exists verbatim and a script
  that replaces on failure-is-silent semantics does nothing. Assert the replacement happened —
  count occurrences before and after — rather than trusting an exit code.
- **`git add src/foo` does not stage the deletion of `src/foo.rs`.** Check
  `git ls-tree HEAD` after a file becomes a directory. This bites on every extraction.
- Tests attach with `#[path]` whose depth is relative to the source file's nesting:
  `../tests/…` from `src/x.rs`, `../../tests/…` from `src/a/b.rs`, `../../../` from
  `src/a/b/c.rs`. All three appear in the repo and all are correct. Splitting a file into a
  directory changes the depth of every attached test path in it.
- Test modules use `use super::*`, so they see the parent's private imports. Removing an
  import from a source file, or splitting the file, can break its test module and the error
  appears in the test file. `tests/server/http.rs` had to start naming `now_millis`,
  `Duration` and `FEED_SILENCE_LIMIT_MS` itself after the split.
- `cargo build` does not compile `#[cfg(test)]`, so a missing test file only fails under
  `cargo test` or `cargo clippy --all-targets`. Run clippy with `--all-targets`.
- clippy's `inconsistent_digit_grouping` rejects `100_000_00`; write paise as
  `10_000_000`. It caps functions at seven arguments, which is why admission state is
  bundled into `AdmissionState` and dispatch state into `Working`. It also rejects
  `drop(x)` where `x: Copy`, and a `for` loop that maintains its own counter.
- A `watch` receiver's borrow guard must be dropped before evaluation. Clone the `Arc` out in
  one statement; `latest()` in the scheduler exists for exactly that.
- **A pacer ticket whose caller timed out used to spend a token.** The grant is now recorded
  only when the permit is delivered. Any queue that hands out capacity has this shape.
- **An enum variant is exempt from the dead-code lint if serde can construct it.** `Mode::Live`
  is never constructed in `src/`, and clippy is silent only because `Deserialize` is derived.
  Do not read a quiet build as proof that a variant is reachable.
- **Clippy's seven-argument cap decides where state lives, and sometimes for the better.**
  `watcher::scheduler::run` hit eight when the authority was passed in beside everything else;
  moving it onto `Watcher` was both the fix and the right home, and it made the gate testable
  because `Watcher` is what tests construct. The alternative — bundling two unrelated
  parameters into a struct — would have left the gate reachable only through `run`, which no
  test drives.
- **A controlled React input bound to a parsed value cannot be typed into.** If the field
  rejects unparseable text, clearing it re-renders the old value and the next keystroke lands
  inside it. This is not a test artefact; it is what an operator would hit. `TypedInput` in
  `ui/src/components/Field.tsx` is the fix and its effect must not gain a `text` dependency.
- **A zustand selector that builds a value renders forever.** `(s) => s.x?.y ?? []` allocates
  a fresh array per call; the default reference comparison reads every render as a change.
  Select the field and default outside the selector. The symptom is React's "Maximum update
  depth exceeded", which points at the store rather than at the selector.
- **`git rm` is not implied by deleting a file in a script.** Retiring
  `ui/src/panels/Tariffs.tsx` needed `git add -A` to stage the deletion; a plain `git add` of
  the new path leaves the old file tracked.
- **A browser ignores an `@import` that follows any rule.** `styles.css` carried the
  link-status rules above its imports, so an appended `@import "./styles/trade.css"` depended
  on the bundler forgiving it. `styles.css` is imports only; put rules in a file under
  `styles/`.
- **A view field with no reader can be wrong for months.** `ExecutionView.open` was filled at
  recovery and never again, and nothing noticed until a panel read it. When you add the first
  reader of a published field, check who writes it after boot, not only at boot.
- **Re-projecting only today loses an outage.** The first Collector projected today on every
  run and the previous day once at boot; a boot-time outage meant that day never reached the
  database. Any projection that runs on a schedule needs a durable record of how far each unit
  of work got, not an assumption that only the newest unit can be behind.
- **A day-keyed file is not a day-keyed history.** Journals are per day and recovery replayed
  one file, so the reset silently ended every open box's life. If you add another per-day store,
  ask what happens to the rows still in flight at midnight.
- **Playwright is not a declared dependency.** `ui/scripts/shot.mjs` and `e2e.mjs` import a
  local install that `npm ls` reports as extraneous; `npm ci` would remove it. That was chosen
  over a lockfile change for scripts the operator runs by hand — reinstall it if it vanishes.
- **Raw control characters inside a JSON string are not valid JSON.** A fixture built with
  `format!` and a literal `\n` inside quotes tests the not-JSON branch, not the branch you
  meant. Build such bodies with `serde_json::json!` so they are escaped.

- **Two agents share one working tree, so commit by path.** On 2026-09-29 the planning agent ran
  `git add <docs> && git commit` while the build agent had its own work staged. The commit
  (`ccd91b8`, labelled docs) swept in 12 of the build agent's source, test and console files and
  was pushed. Commit with `git commit -- <paths>`, which records only those paths, and read
  `git diff --cached --name-only` before any commit.

Carried on 2026-09-24 from the retired `ARCHITECTURE_BUILT.md` §3.7 and §15 and
`SESSION_HANDOFF.md` §9, because nothing in the code or the tests holds them:

- **Dhan returns errors with HTTP 200.** `{"errorCode":"CONSENT_LIMIT_EXCEED",…}` arrives as a
  success status, so a decoder must look for the `{errorType, errorCode, errorMessage}`
  envelope before trusting the status, and must never interpolate the raw body, which can
  carry a token.
- **A Rust file at the top level of `tests/` is its own integration-test crate.** Cargo
  discovers `tests/*.rs`, so a file meant to be `#[path]`-included from `src/` fails to
  compile there. It must sit one directory deeper.
- **`pkill -f` kills your own shell** when the pattern also appears in its command line. Use
  `[p]attern`, and measure a process by the pid from `$!`, not by a pattern.
- **`env -u DHAN_API_KEY` does not unset the variable for the engine.** It clears it from the
  inherited environment, which is exactly what lets dotenv fill it from `.env`.
- **Cloudflare Access's Same Site setting must be Lax, never Strict.** Strict locked the
  operator out: the return hop from the team domain is cross-site, so the browser withholds
  `CF_Authorization`. After any cookie change, clear cookies for the console domain and the
  team domain before retesting.
- **Cloudflare's Browser Cache TTL overrides the origin's `Cache-Control`.** At four hours a
  stale `style.css` looked exactly like a broken build. It must stay on Respect Existing
  Headers.
- **The Cloudflare dashboard makes programmatic clicks silent no-ops.** Use the API; where a
  click is unavoidable, dispatch `.click()` in page context.

## 12. Reporting

At each phase boundary report the gate criteria assessed honestly, actual measured test
counts, what you assumed, and anything in the plan or in these documents you found wrong. The
plan has been corrected several times from implementation findings and that is the expected
direction of travel. State what you verified and what you could not. **Do not declare a gate
closed — the operator does that.**

Two habits the operator has asked for by name: when you fix a bug, ask whether it is an
instance or a class and sweep for the shape; and when you add a guard, reinstate the bug to
prove it bites before reporting it as covered.
