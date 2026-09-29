# Twenty-level sockets, two metrics, and trusting the 20-level book — plan, 2026-09-29

**Status: decided by the operator on 2026-09-29; not built.** It follows
[twenty-level-depth-and-core-split-plan.md](twenty-level-depth-and-core-split-plan.md), whose
feed, stage 2 and watchlist are built (`43696c2`, `a9ce7c5`, handoff §6aa). Plan §0a rows 57, 58,
60 and 62–66; handoff §6ab. §1 marks which decisions the operator made and which the build
proposes; §9 lists what is still open.

## 1. Decisions

| # | decision | by |
| --- | --- | --- |
| 1 | **Blue/green depth sockets are dropped** (§2). | operator (row 62) |
| 2 | **Three stages:** every box in the band is evaluated on the 5-level feed; a box near the gate or over it is **on the opportunity list**; a box that clears the gate **enters**. The 20-level subscription starts at the list stage, so a box's deep book is streaming before it can qualify. Built as `near_percent`; its values are the operator's (row 60). | operator |
| 3 | **Warm sockets:** the depth sockets open with the main feed and stay open for the session, even when they carry nothing (§3.1). | build, agreed by the operator |
| 4 | **Sticky contracts:** a contract stays on the socket it was placed on. A change to the list is a subscribe or unsubscribe message on the open socket, and the other contracts on it keep streaming. Built in `plan_slots`. | build (built) |
| 5 | **Failover:** when a socket drops, the open boxes' legs on it move to a surviving socket at once (§3.2). | build, agreed by the operator |
| 6 | **Linger is the guard against flapping;** rank decides who leaves when the sockets are full. Built; the values are the operator's (row 60). | build (built) |
| 7 | **The connection ceiling counts the order-update socket** while it is open, until row 58 is answered: two depth sockets during live trading, three otherwise (§3.3). | build, to confirm (row 63) |
| 8 | **Metric 1: is the 20-level feed real time?** (§4.1) | operator (row 64) |
| 9 | **Metric 2: does the 20-level book agree with Dhan's quote?** (§4.2) | operator (row 64) |
| 10 | **Both metrics appear on Trade Controls,** each beside the setting it informs and in full where its part of the engine is reported (§5). | operator; the placement is the build's |
| 11 | **Trusting the 20-level book comes in three steps** (§6). Steps 1 and 2 are decided. Step 3, skipping Dhan's quote, is the operator's call on the metrics and is not built until the operator asks. | operator (row 65) |
| 12 | **A depth probe,** a diagnostic the operator runs with the engine stopped, answers rows 58 and 66 without putting a trading session's main feed at risk (§7). | build, to confirm (row 66) |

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
- **Decided:** the pool opens its sockets, up to the ceiling (§3.3), when the main feed connects,
  and closes them only when the main feed stops, the ceiling falls, or the engine exits. An empty
  socket stays open and answers Dhan's pings.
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

### 3.3 The ceiling (row 63)

- **Found on 2026-09-29:** the order-update socket (`dhan/order_stream.rs`) is open while live
  trading is on and while a live order is in flight, and for `order_stream_tail_ms` after. During
  live trading the engine holds the main feed, the order-update socket and up to three depth
  sockets. If the order-update socket counts toward Dhan's five (row 58), that is five, with no
  spare.
- **Proposed, to confirm:** until row 58 is answered, the engine counts the order-update socket
  while it is open, and keeps its total at four or fewer, one under Dhan's five:
  - two depth sockets (100 contracts, 25 boxes) while the order-update socket is open;
  - three (150 contracts, 37 boxes) otherwise, as today.
- **When the order-update socket opens,** the pool closes its lowest-ranked socket first. Its open
  boxes' legs move as in §3.2. Five sockets for a moment is within Dhan's limit; only a sixth
  drops the first.
- `MAX_WATCHED_BOXES` follows the ceiling in force, not the constant.
- **The 805 rule stays as the backstop:** any 805 gives up one depth socket for the session.
- If row 58 shows that the order-update socket does not count, the ceiling is three again, and
  the rule is removed with the row cited.

### 3.4 Linger and capacity

- A box leaves the depth feed `near_linger_ms` after it was last on the list. A box that dips
  under the near share for one pass and returns keeps its book instead of waiting for a new first
  book.
- Unqualified boxes cannot crowd out better ones: the ranking is open boxes, then qualifying,
  then near by share, and the lowest leave first when the sockets are full.
- The operator's recommendation from this discussion is a linger of a few seconds; the value is
  the operator's (row 60).

## 4. The two metrics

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
| **1. Is the 20-level feed real time?** | the entry panel's "20-level depth" group, under the "20-level confirmation" switch, beside today's stage-2 line: updates a second against the main feed, touches missed each way, and the median lead | the right-hand column's **Engine report**, on the **Feed** card, as facts: every figure of §4.1, and the depth sockets open against the ceiling in force (§3.3) |
| **2. Does it agree with Dhan's quote?** | the same group, under the step-2 setting (§6) it justifies: touch agreement as a share of the contracts compared, and "20-level passed, quote refused" | the wide **Live evaluation** panel, as a new group "20-level book at Dhan's quote", beside the counts of boxes Dhan's quote refuted: every figure of §4.2, with the last disagreement |

Rules the page already keeps apply:
- **Every number is the engine's,** read from the snapshot, never computed in the console.
- **Before a figure exists,** the line says why ("no contract on the depth feed yet", "no quote
  call has covered a 20-level book yet") instead of showing zero.
- **Master Control's "20-level depth" panel** keeps the connections' health, and the ceiling in
  force is added there too.

## 6. Trusting the 20-level book

The quote gate was added after 2026-09-25, when the feed showed prices the market no longer had.
If the depth stream is truly tick by tick, a book it streams at decision time is fresher than any
REST snapshot, and the quote adds its 1.2 s spacing, a round trip and the risk of a 429. It has to
be earned by evidence:

1. **Step 1, now:** the operator turns `twenty_level_confirmation` on once one live session shows
   option books arriving (metric 1 has figures for the watched contracts). No build.
2. **Step 2, decided; Dhan's quote still gates every order:**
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

**Proposed, to confirm:** `cargo run -- --depth-probe`, a diagnostic that uses the operator's
session, like `--order-reads`, and is the operator's to run.

- **Run it with the engine stopped.** Its sockets count against the same account, and a sixth
  drops the first, which would be the running engine's main feed.
- **Connection count:**
  - It opens the main feed, then the order-update socket, then depth sockets one at a time, a
    few seconds apart.
  - It reports which socket Dhan drops with 805, and when.
  - An 805 on the fourth depth socket means the order-update socket counts (row 58). Adding a
    fifth depth socket without the order-update socket confirms that depth sockets and the main
    feed share the five.
- **An empty socket:** it holds one depth socket empty for several minutes and reports whether
  Dhan closes it (row 66).
- **The first book:** it subscribes one contract and reports whether a book arrives without a
  change in the market, and how fast. Run outside market hours, a book can only come from a
  snapshot sent on subscribe.
- **Connect time** for each socket.
- **Printed only:** it changes nothing and writes nothing.

## 8. Build order and tests

**Order.** This plan's steps are independent of the hedge-first plan's §9; which goes first is the
operator's call.
1. The ceiling that counts the order-update socket, warm sockets, and failover, in
   `dhan/depth_slots.rs` and `dhan/depth_ws.rs`.
2. The depth probe.
3. Metric 1: counters beside the books in `market_data/`, the Feed card, and the summary line.
4. Metric 2: the pre-trade stage, the Live evaluation group, and the summary line.
5. Step 2's setting and the evaluator change.

Step 3 is not built.

**Guards,** each watched failing with its fix undone:
- a socket that empties stays open;
- a dropped socket's open-box legs are placed on a live socket in the same plan;
- the ceiling is two while the order-update socket is open;
- a touch one feed skipped is counted missed;
- a lead is measured with its sign;
- the four verdict counts;
- each summary line in its group;
- a line that says why before any figure exists.

## 9. Open

- **Row 57:** is the 20-level feed truly tick by tick? Metric 1 answers it.
- **Row 58:** does the order-update socket count toward the five? The probe answers it.
- **Row 60:** `near_percent` and `near_linger_ms`.
- **Row 63:** confirm the ceiling of §3.3.
- **Row 65:** step 3.
- **Row 66:** does Dhan close an empty depth socket, and does it send a book on subscribe? Also
  confirm the probe.
