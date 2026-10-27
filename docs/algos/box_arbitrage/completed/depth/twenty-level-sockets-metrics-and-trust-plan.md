**Status: built, then retired whole with the 20-level depth feed by FEED-19 (2026-10-01,
`4ffb35c`); moved here from `next/` on 2026-10-27 and kept as the record.** §3 and §7 were built
in step 1, 2026-09-29: `c607b36`, `ccd91b8`, `b5b252a`, `6706870`, `4de65ec`, `1d92bc6`,
`b4b7ae8`, `46e46da`, `d2f5d6d`, `aac0ea7` (handoff §6ae and §6ah to §6an), with the probe's fixes
`0df7a45` and `74541cd` (§6ao). §4 and §5, the two metrics and where they show, in step 4:
`4289141` and `0d975a2` (§6bj), the delta record that replaced metric 2's exact matches,
`f35bed2` (§6bq), and the depth feed's health on Master Control, `d66b734` (§6bg). §6, trusting
the 20-level book, in step 7: `387d4b0` (§6bh) and `0c1e0cf` (§6br). What outlived FEED-19 is the
main feed's recovery (FEED-14), the order-update socket above the feed (UPD-3) and the budget of
two sockets (FEED-15). The operator answered the proposals on 2026-09-29: the budget is Dhan's five, never a
sixth; the probe is approved and stops at its first 805; the build order is decisions §20.

## 1. Decisions

| # | decision | by |
| --- | --- | --- |
| 1 | **Blue/green depth sockets are dropped** (§2). | operator (row 62) |
| 2 | **Three stages:** every box in the band is evaluated on the 5-level feed; a box near the gate or over it is **on the opportunity list**; a box that clears the gate **enters**. The 20-level subscription starts at the list stage, so a box's deep book is streaming before it can qualify. Built as `near_percent`; its values are the operator's (row 60). | operator |
| 3 | **Warm sockets:** the depth sockets open with the main feed and stay open for the session, even when they carry nothing (§3.1). | build, agreed by the operator |
| 4 | **Sticky contracts:** a contract stays on the socket it was placed on. A change to the list is a subscribe or unsubscribe message on the open socket, and the other contracts on it keep streaming. Built in `plan_slots`. | build (built) |
| 5 | **Failover:** when a socket drops, the open boxes' legs on it move to a surviving socket at once (§3.2). | build, agreed by the operator |
| 6 | **Linger is the guard against flapping;** rank decides who leaves when the sockets are full. Built; the values are the operator's (row 60). | build (built) |
| 7 | **The socket budget is Dhan's five, all counted:** one main feed, three depth sockets and one order-update socket. The engine never opens a sixth, and a socket lost without a clean close counts for 40 s (§3.3). Three depth sockets are enough, because opportunities are scarce in the ATM ±1 band and the band is not widening to ±2. | operator (row 63); the 40 s rule is the build's |
| 8 | **Metric 1: is the 20-level feed real time?** (§4.1) | operator (row 64) |
| 9 | **Metric 2: does the 20-level book agree with Dhan's quote?** (§4.2) | operator (row 64) |
| 10 | **Both metrics appear on Trade Controls,** each beside the setting it informs and in full where its part of the engine is reported (§5). | operator; the placement is the build's |
| 11 | **Trusting the 20-level book comes in three steps** (§6). Steps 1 and 2 are decided. Step 3, skipping Dhan's quote, is the operator's call on the metrics and is not built until the operator asks. | operator (row 65) |
| 12 | **A depth probe,** a diagnostic the operator runs with the engine stopped, answers rows 58 and 66 without putting a trading session's main feed at risk (§7). | operator (row 66) |
| 13 | **The near values:** `near_percent` 80 and `near_linger_ms` 3,000, set by the operator in the profile. | operator (row 60) |
| 14 | **The build order** of §8, across this plan and the hedge-first plan. | operator |

## 2. Why not blue/green

**The proposal (operator, 2026-09-29):** two "green" depth sockets serve the 20-level data. When
a box leaves the open trades or the opportunity list, the next subscription list is prepared on
two "blue" sockets, which then replace the green ones, so the data has no gap.

**Why it was dropped:**
- **Contracts that stay have no gap to remove.** Dhan takes subscribe (23) and unsubscribe (24)
  messages on an open depth socket, and the other contracts on it keep streaming. The engine
  already sends only the difference and never moves a contract between sockets (decision 4). A
  box that stays on the list never loses its feed when another joins or leaves.
- **It cannot make a new contract faster.** A new contract's first book arrives when Dhan answers
  its subscribe, on whichever socket it is. A blue socket is slower: it adds a new connection
  (TLS and websocket handshakes) before the subscribe. Every swap also moves every contract, so
  the whole set is at risk instead of one box.
- **It spends the main feed's margin.** Dhan allows five websockets. A sixth makes Dhan drop the
  **first**, which is the main feed. The main feed and four depth sockets make five, with no room
  for a reconnect that overlaps a closing socket, or for the order-update socket if it counts
  (row 58).
- **It halves capacity.** Two live sockets carry 100 contracts (25 boxes); three carry 150
  (37 boxes).
- **It churns.** The list can change on any pass, so blue and green would swap constantly, each
  swap a new connection.

The only real gaps are a new connection's handshake, the wait for a new contract's first book, and
a dropped socket's reconnect. Decisions 2, 3 and 5 address those.

## 3. The sockets

### 3.1 Warm

- **Today** a depth socket closes when its list empties (`Ended::Emptied` in `dhan/depth_ws.rs`),
  and the next box pays a new connection.
- **Decided:** the pool opens its **two base sockets** (§3.3) when the main feed connects, and
  closes them only when the main feed stops, the budget needs one (§3.3), an 805 gives one up, or
  the engine exits. An empty base socket stays open and answers Dhan's pings. The third socket is
  not warm: it opens and closes on demand (§3.3).
- **Unknown:** whether Dhan closes a depth socket that carries nothing (row 66). If it does, the
  socket keeps one contract subscribed; which one is decided once the probe (§7) or the first
  session shows the behaviour.

### 3.2 Failover

- **Today** a dropped socket's contracts, open boxes' legs included, have no 20-level book until
  it reconnects, 2 to 30 s later. Marks fall back to the 5-level feed meanwhile.
- **Decided:** while a socket is down, the plan treats it as unavailable.
  - The open boxes' legs it carried move at once to a live socket with room. If none has room,
    they displace the lowest-ranked near boxes.
  - Qualifying boxes follow if room is left; near boxes wait.
  - The socket reconnects in the background as today. When it is back, it takes new contracts;
    the moved ones stay where they are (decision 4).
- A moved contract still waits for its first book on the new socket, one round trip instead of a
  reconnect.

### 3.3 The socket budget (row 63)

- **Found on 2026-09-29:** the order-update socket (`dhan/order_stream.rs`) is open while live
  trading is on and while a live order is in flight, and for `order_stream_tail_ms` after.
- **The operator's budget (2026-09-29, settled the same day):** Dhan's five websockets, all
  counted whether or not Dhan counts the order-update socket (row 58).

  | socket | kind | live | paper |
  | --- | --- | --- | --- |
  | main feed | fixed; never gives way | 1 | 1 |
  | order update | fixed while live is on (UPD-3); never gives way | 1 | 0 |
  | 20-level depth, base | fixed, warm (§3.1) | 2 | 2 |
  | 20-level depth, dynamic | on demand, into the free slots | 0 or 1 | 0 to 2 |
  | **most in use** | | **5** | **5** |
  | **usual** | | **4, one spare** | **3, two spare** |

- **The depth pool grows into the free slots** (the operator's rule):
  - **The next depth socket opens** when the boxes wanting the depth feed come within one box of
    what the open depth sockets carry: at 96 of 100 contracts for the third (the operator's
    "24 boxes"), and at 146 of 150 for the fourth, in paper only. The demand is counted before any
    cap: the watchlist's full ranked list plus the open boxes' legs, not the list already cut to
    the sockets in force. Otherwise the cap would hide the demand that should open a socket.
  - **A dynamic socket closes once it has emptied.** Contracts stay on their socket (FEED-6), and
    a new contract fills the lowest socket with room, so the dynamic sockets hold the overflow. As
    their boxes close, or fall off the list after `near_linger_ms`, they empty, and then close.
    No second threshold is needed, and no box moves because the socket count changed.
  - Most of the time the two base sockets are enough: opportunities are scarce in the ATM ±1 band,
    and boxes that trade or fall off the list free their places.
- **Giving way.** The main feed and, in live, the order-update socket never give way. When one of
  them must open or reopen and the five are in use, the depth pool gives up a socket first,
  dynamic ones before the base two, and that socket's open legs fail over (§3.2). The case that
  happens: live turns on in paper with four depth sockets open, so the pool shrinks to three
  before the order-update socket opens.
- **The engine never opens a sixth.** Dhan drops the **first** socket on a sixth, and the first
  is the main feed.
- **If the order-update socket counts, there is no spare,** so a reconnect is the one way to reach
  six:
  - **The danger:** a socket lost without a clean close (a network drop, no close frame, no 805)
    may still be held open on Dhan's side. Dhan pings every 10 s and drops a client after 40 s
    without a pong. Reconnecting inside that window can make six.
  - **The rule:** such a socket counts as held for 40 s after it was lost.
    - A depth socket waits out the window before it reconnects. Its open boxes' legs move to the
      other depth sockets meanwhile (§3.2).
    - The main feed and the order-update socket do not wait while a depth socket can give way.
      The pool closes one (dynamic first), and the reconnect waits for that close, up to 2 s.
    - **Never a sixth (row 70, answered 2026-09-29).** A close that does not confirm within 2 s
      counts as held, and the next depth socket gives way. Only if nothing is left to give way
      does the main feed wait for the soonest window to end: 40 s at most, and by then the network
      itself is most likely down. Reconnecting anyway was rejected: Dhan describes 805 as "Too
      many requests or connections. Further requests may result in the user being blocked."
  - A socket closed cleanly (a close frame either way, or an 805) counts as gone at once.
- **With only the fixed sockets open, a slot is spare** (one in live, two in paper), so a reconnect
  need not wait. The 40 s rule bites only while the dynamic sockets fill the five, or if the probe
  shows that Dhan counts something the engine does not.
- **The 805 rule stays as the backstop:** any 805 gives up one depth socket for the session.
- `MAX_WATCHED_BOXES` follows the depth sockets in force, not the constant, and the demand that
  opens the third socket is counted before that cap.

### 3.5 The main feed recovers at once (FEED-14)

**Today** (`server/engine/mod.rs`):
- After any loss the engine waits `RETRY_MIN` (5 s), doubling each time the cycle fails, up to
  `RETRY_MAX` (300 s), before the next cycle. The wait resets only after a clean close or a login.
- The depth pool runs inside `ws_dhan_connection`, behind an `Aborting` guard, so every main-feed
  loss also closes the depth sockets. Open boxes lose their 20-level books exactly when the main
  feed is gone too.
- On Dhan's disconnect packet the feed bails with the code. The next cycle reuses the cached
  session, so a 807 (token expired) is retried with the same token.

**Decided (operator, 2026-09-29: "if anything happens to the main ws it should have recovery
feature to reconnect, immediately"):**
1. **Reconnect at once** after any loss. It uses the free slot (one in live, two in paper), or
   the depth pool gives way first when the five are in use (§3.3). Never a sixth.
2. **Only a failed attempt waits:** 1 s, then 2 s, then every 5 s while the market is open. A
   connection that failed to open is not a loss, so it holds no 40 s window (R5). Today's 5 s to
   300 s backoff stays for login failures and outside market hours. *(The steps are the build's;
   the operator may overrule them.)*
3. **Dhan's code decides the path:**

   | code | meaning (Dhan's annexure) | recovery |
   | --- | --- | --- |
   | 805 | too many requests or connections | give up a depth socket (FEED-8), reconnect at once |
   | 807, 809 | access token expired, or invalid | a fresh login, then reconnect |
   | 806, 808, 810 | data APIs not subscribed; authentication failed; client id invalid | stop retrying and alert: reconnecting cannot fix them, and Dhan warns further requests may block the account |
   | 800, any other | internal server error | reconnect at once, then the failed-attempt steps |

4. **The depth pool and the order-update socket outlive the main feed's connection.** They run at
   the engine's level, with the watchlist channel they read, so open boxes keep their 20-level
   books, marks and exit signals while the main feed recovers.
5. **The market state stays;** books are live again only on new frames in the new generation, as
   today. The watcher's launch is relaunched with the connection, as today.
6. **Recovery time is measured:** from the loss to the first frame on the new connection, per
   reconnect. It is shown with the feed's figures, and the existing alert after 5 disconnects
   stays.

A resubscription of today's ~4,945 instruments takes about 51 messages 50 ms apart, about 2.5 s.
So a recovery is roughly a handshake plus 2.5 s, rather than 5 s to 300 s plus a full relaunch.

### 3.4 Linger and capacity

- A box leaves the depth feed `near_linger_ms` after it was last on the list. A box that dips
  under the near share for one pass and returns keeps its book instead of waiting for a new first
  book.
- Unqualified boxes cannot crowd out better ones: the ranking is open boxes, then qualifying,
  then near by share, and the lowest leave first when the sockets are full.
- The operator's recommendation from this discussion is a linger of a few seconds; the value is
  the operator's (row 60).

## 4. The two metrics

**Built 2026-09-30:** metric 1 `4289141`, metric 2 `0d975a2`, placed as §5 says (handoff §6bj).

Both are counted per session, since the engine started, and reset on a restart. They measure
data, not trades, so paper and live are counted together.

### 4.1 Metric 1: is the 20-level feed real time? (row 57)

For each contract on the depth feed, while both its 20-level book and its main-feed book are live:
- **Updates a second** on each feed. The depth feed counts a bid or an ask packet as one update;
  the main feed counts a packet carrying the contract's book.
- **Touch changes** on each feed: how often the best bid or best ask price changed. Prices only;
  quantities change more often and would swamp the count.
- **First to show:** for each touch that both feeds showed, which showed it first and by how many
  milliseconds. Reported as the median and the 90th percentile of the depth feed's lead (negative
  when it is behind).
- **Missed:** touches one feed showed that the other never did, so it went straight past them.
  Each feed keeps its last 16 touches per contract; a touch that leaves that window unmatched is
  counted as missed by the other feed.
- **First book:** the time from a subscribe to the contract's first bid and ask packets (median,
  worst).
- **Connect:** the time to open a depth socket (median, worst), and the reconnects.

**What it shows:** if the depth feed shows at least as many touch changes as the main feed,
misses almost none, and is not behind, it is at least as live as the tick-by-tick main feed.
Where the thresholds lie is the operator's judgement; the console shows the numbers, not a
verdict.

**Dhan's sequence field does not help.** The depth header carries a sequence number, but Dhan's
documentation labels it "Message Sequence (to be ignored)". The decoder does not keep it, and
nothing may rely on it.

### 4.2 Metric 2: does the 20-level book agree with Dhan's quote?

At every Dhan quote call (entries, retries, unwinds and exits), for each contract in it with a
live 20-level book:
- **Touch:** it agrees if the quote's best bid and ask prices equal the 20-level book's, as held
  when the request was sent **or** when the answer arrived. Moves during the round trip are not
  counted as disagreement.
- **Five levels:** the stricter test, prices and quantities of the quote's five levels against
  the 20-level book's first five, at either moment.
- **Verdicts, for entries only:** would the box have cleared the gate on its four 20-level books
  when the quote was sent, and did it clear at the quote? Four counts:
  - both passed;
  - both refused;
  - 20-level passed, quote refused;
  - 20-level refused, quote passed.

  An entry without a live 20-level book on all four legs is counted as "not comparable".
- **The last disagreement:** the contract, both touches, and when.

**The count that matters for step 3** is "20-level passed, quote refused". Those are the entries
that skipping the quote would have sent on a book the quote said was gone. Which of the two was
right is settled only by fills, so the operator reads this count with metric 1 before step 3.

**Where it is measured:** in the pre-trade stage (`box_arbitrage/margin/batch.rs`, `confirm.rs`),
which reads the latest snapshot's 20-level books when it sends a quote and when the answer arrives.
The evaluator stays pure; the verdict uses the same stage-2 check (`watcher/deep_stage.rs`).

## 5. Where they appear on Trade Controls

The operator asked for both on the Trade Controls page, "in appropriate places". Each goes beside
the setting it informs, and in full where its part of the engine is reported:

| metric | summary line | full figures |
| --- | --- | --- |
| **1. Is the 20-level feed real time?** | the entry panel's "20-level depth" group, under the "20-level confirmation" switch, beside today's stage-2 line: updates a second against the main feed, touches missed each way, and the median lead | the right-hand column's **Engine report**, on the **Feed** card, as facts: every figure of §4.1, and the depth sockets open, held for the 40 s window, or given up (§3.3) |
| **2. Does it agree with Dhan's quote?** | the same group, under the step-2 setting (§6) it justifies: touch agreement as a share of the contracts compared, and "20-level passed, quote refused" | the wide **Live evaluation** panel, as a new group "20-level book at Dhan's quote", beside the counts of boxes Dhan's quote refuted: every figure of §4.2, with the last disagreement |

Rules the page already keeps apply:
- **Every number is the engine's,** read from the snapshot, never computed in the console.
- **Before a figure exists,** the line says why ("no contract on the depth feed yet", "no quote
  call has covered a 20-level book yet") instead of showing zero.
- **Master Control's "20-level depth" panel** keeps the connections' health, and gains the
  socket budget: each of the five, open, closed, or held for the 40 s window.

## 6. Trusting the 20-level book

The quote gate was added after 2026-09-25, when the feed showed prices the market no longer had.
If the depth stream is truly tick by tick, a book it streams at decision time is fresher than any
REST snapshot, and the quote adds its 1.2 s spacing, a round trip and the risk of a 429. It has to
be earned by evidence. **Agreed on 2026-09-29 (L1):** the evidence comes from a small live test.
The operator runs it, turns live trading on for it, and chooses when.

1. **Step 1, now:** the operator turns `twenty_level_confirmation` on once one live session shows
   option books arriving (metric 1 has figures for the watched contracts). No build.
2. **Step 2, built 2026-09-30 (`387d4b0`, handoff §6bh); Dhan's quote still gates every order:**
   - For a box on the list with a live 20-level book on all four legs, the 20-level evaluation
     alone decides whether it is proposed. Today the 5-level evaluation must pass too.
   - A box without four live books is decided on the 5-level feed and waits for depth, as today.
   - The proposal carries the 20-level walk.
   - A new profile setting, valid only with `twenty_level_confirmation` on; saved profiles load
     with it off.
3. **Step 3, the operator's call on the metrics; not built until the operator asks:**
   - Such a box goes to the executioner without Dhan's quote, with its limits from the 20-level
     walk.
   - It reverses two settled rules: "Dhan's REST quote prices every order" and "order limits come
     from Dhan's REST quote". Both are recorded as reversed in the handoff when it is built.
   - Exits and unwinds keep their quote, as decided in the hedge-first plan, unless the operator
     says otherwise.

**Rule 6 is why metric 1 matters.** The engine never rejects a book for its age, so a quiet book
on a live stream is trusted as unchanged. That is only safe if the stream sends every change.

## 7. The depth probe (row 66)

**Approved by the operator on 2026-09-29:** `cargo run -- --depth-probe`, a diagnostic that uses
the operator's session, like `--order-reads`, and is the operator's to run.

- **Run it with the engine stopped.** Its sockets count against the same account, and a sixth
  drops the first, which would be the running engine's main feed.
- **Connection count:**
  - It opens the main feed, then the order-update socket, then depth sockets one at a time, a
    few seconds apart.
  - The operator's usual count, the main feed, the order-update socket and two depth sockets,
    must hold for a minute with no 805; then with the third depth socket, the most (five).
  - It reports which socket Dhan drops with 805, and when.
  - It then opens one more depth socket. An 805 means the order-update socket counts (row 58),
    and the probe reports which socket Dhan dropped.
  - **It stops at the first 805 and opens nothing after it.** Dhan describes 805 as "Too many
    requests or connections. Further requests may result in the user being blocked", so the probe
    causes at most one. No 805 means the order-update socket does not count.
- **An empty socket:** it holds one depth socket empty for several minutes and reports whether
  Dhan closes it (row 66). **Built in `0df7a45` and `74541cd` as a stage of its own:** the main
  feed and every depth socket carry the probe's contract through the budget holds, and the last
  depth socket unsubscribes once six have held, so an empty-socket close can never be read as the
  budget. Every drop is classified by what ended it (Dhan's disconnect code, a close frame, or the
  stream ending); only an 805, or a drop of the first socket, is the budget. Six held prints both of
  its readings (P2).
- **The first book:** it subscribes one contract and reports whether a book arrives without a
  change in the market, and how fast. Run outside market hours, a book can only come from a
  snapshot sent on subscribe. **As built,** each depth socket's first bid and first ask are timed
  from its own subscribe, during the holds.
- **Connect time** for each socket.
- **Printed only:** it changes nothing and writes nothing.

### 7.1 How the operator runs it (recommended 2026-09-30)

- **After the probe's fixes land** (step 2, item 0: P1 to P4, built in `0df7a45` and `74541cd`),
  and are reviewed.
- **On the workstation,** with the new build: `cargo run --release -- --depth-probe <security_id>`.
  The server runs `0.1.1-dev.329`, which has no probe.
- **In the evening, after the 15:45 reset and before the next morning's login.** Then the server's
  engine holds no Dhan websocket: its feed closed at 15:43, and with Live off it holds no
  order-update socket. So the probe has the account's five to itself, and nothing the server runs is
  dropped.
- **The session:** the probe uses the workstation's Dhan session. If it has to log in, that login
  may retire the server's token. In the evening that costs nothing, because the server logs in again
  before the next session.
- **The contract:** any NSE F&O option id from Dhan's instrument list, for example the front-expiry
  NIFTY at-the-money call.
- **It takes about eight minutes:** three 60 s holds and the 300 s empty hold. The first books are
  timed during the holds, from each depth socket's own subscribe (as built in `0df7a45`).
- **Out of market hours,** a first book can only come from a snapshot sent on subscribe, which is
  itself an answer. Market-hours first-book times come from the engine once it runs (FEED-13), so the
  probe never needs to run beside a trading engine.
- **The output is pasted to the planning agent,** which records rows 58 and 66: the probe ends by
  printing the answers in a few lines for exactly that. The budget stays at five either way (P2).

## 8. Build order and tests

**Order:** the operator's combined build order, across this plan and the hedge-first plan, is
[decisions.md](../../../../plans/decisions.md) §20, the one place it is kept. This plan's parts sit in steps 1 (§3.2, §3.3, §7), 4 (§3.1, §4,
§5) and 7 (§6 step 2). Step 1a's first half is built in `c607b36`; its review findings are handoff
§6ae. Step 3 of §6 is not built.

**Guards,** each watched failing with its fix undone:
- the engine never plans a sixth socket;
- a depth socket lost without a clean close waits 40 s, and its open legs move meanwhile;
- the main feed reconnecting inside the window closes a depth socket first;
- a socket that empties stays open;
- a dropped socket's open-box legs are placed on a live socket in the same plan;
- a touch one feed skipped is counted missed;
- a lead is measured with its sign;
- the four verdict counts;
- each summary line in its group;
- a line that says why before any figure exists.

## 9. Open

- **Row 57:** is the 20-level feed truly tick by tick? Metric 1 answers it.
- **Row 58:** does the order-update socket count toward the five? The probe answers it.
- **Row 65:** step 3, decided on the metrics after a small live test (agreed, L1). When that test
  runs is the operator's call.
- **Row 66:** does Dhan close an empty depth socket, and does it send a book on subscribe? The
  probe answers it.
