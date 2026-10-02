# Decisions in force

**The locked record of what the operator has decided, and of the build choices the operator has
let stand.** Read it at the start of every session, after `README.md` and `CLAUDE.md`. Every
build follows it. Rebuilt on 2026-09-29 from the plan's §0a, the handoff's §5–§6ad, the plans in
`next/` and `CLAUDE.md`, all of which it now replaces as the place a decision is looked up.

**How it is kept:**
- **Only the operator makes or changes a decision.** A change is written here the day it is made:
  the new row takes the old row's place, and the old one moves to §21 with the date and the reason.
  Nothing is dropped silently.
- **A choice the build made** is marked "build". It stands until the operator overrules it.
- **Status:**
  - **in force** means built and running, with the commit;
  - **decided, not built** names the plan that carries it, and the build-order step (§20);
  - **open** names the question row in the plan's §0a.
- **The operator's values** (profile settings) are in §19. They live in the profile, and the code
  gives them no default.
- **Where the code and this file disagree,** the code says what runs and this file says what was
  decided. Correct whichever is wrong in the same change, and say so (README rules 4 and 18).

**Where the rest lives:**
- the handoff: what is built, the dated log, what is open (§10), the traps (§11);
- the plan: open questions (§0a), the maths (§7), switch authority (§12a, §12d), the gates (§18);
- `next/`: how each decided-but-unbuilt piece is to be built;
- `docs/completed/history/`: the full record up to 2026-09-29. "History §5d" below means
  §5d of [the archived handoff](../completed/history/handoff-to-2026-09-29.md); "row N" is a row
  of the plan's §0a, open ones in [the plan](depth-aware-watcher-executioner-and-live-console.md)
  and answered ones in [its archive](../completed/history/master-plan-to-2026-09-29.md).

## 1. Safety and authority

| id | decision | since | status |
| --- | --- | --- | --- |
| SAF-1 | **Live trading is the operator's alone.** The Live Trading switch starts off, and only the operator turns it on. | README rule 1 | in force |
| SAF-2 | **No agent deploys.** The operator runs `release_manager/`. The servers stay on `0.1.1-dev.329` until the pre-deploy audit (AUD-1) is done, even while it cannot trade: from 2026-09-30 it builds no universe (FEED-16), and the operator will not hotfix it, because it lacks the margin pacing fixes and its bad requests risk Dhan blocking the account. | README rule 2; operator 2026-09-29 | in force |
| SAF-3 | `.env`, `data/`, `--order-reads`, `--order-stream` and `--depth-probe` are the operator's. An agent never runs a credential-using diagnostic. | README rule 3 | in force |
| SAF-4 | **Never infer flatness** from one response, a missing update, a timeout or a panic. A refused record never mutates. | README rule 4 | in force |
| SAF-5 | **No gross-edge gate** (entry needs the expected net only) and **no age-based rejection** of a book. | README rule 6; history §5 | in force |
| SAF-6 | **No invented defaults.** Tariffs, tick units, the contract multiplier, thresholds and every profile value are the operator's. | README rule 7 | in force |
| SAF-7 | **Roles.** The operator and the planning agent write the context; a build agent builds from it; both review the build before the next step. The planning agent writes no code. | operator 2026-09-29 | in force |

## 2. The trading day and the clock

| id | decision | since | status |
| --- | --- | --- | --- |
| CLK-1 | **Auto start fires on two edges:** 09:15 sets `EngineRun` on, and 15:30 sets it off. The 15:30 edge is unconditional. `EngineRun` is locked outside market hours. | plan §12a; history §5d | in force |
| CLK-2 | Entries stop at the profile's close-by or 15:20, whichever is earlier; open boxes keep being worked. | row 12 | in force |
| CLK-3 | **No new entries after 15:10, and every box closed from 15:20,** before Dhan's 15:25 intraday square-off. A new entry-stop setting, at or before the close-by; saved profiles load it equal to their close-by. It replaced a 15:00 close the same hour. | rows 33, 68 | in force (`b79a892`) |
| CLK-4 | `DHAN_INTRADAY_SQUARE_OFF_MINUTE` moves from 15:18 to 15:25, Dhan's documented time. | row 33 | in force (`b79a892`) |
| CLK-5 | NSE has closed derivatives at 15:40 since 2026-08-03. The engine's own stop stays 15:30; the console's market label shows 09:15–15:40. | row 67 | in force (`b79a892`) |
| CLK-6 | **Nothing enters a same-day expiry:** `selector.min_days_to_expiry`, in trading days, 1 to 30. | `26e590c` | in force |
| CLK-7 | **A box may pass overnight, never past its expiry.** At 15:30 the profile's carry-overnight setting decides; a box expiring that day is always closed. | `d264650` | in force |
| CLK-8 | **A minimum hold** (`exits.minimum_hold_ms`) before a box may close on its merits; a forced exit skips it. | `899c0ea` | in force |
| CLK-9 | **The market calendar is set from the console.** **Special holidays** (a weekday; the holidays file still counts) close the market for the engine. **Special trading days** open a day, a weekend included, from its own open to its own close (09:00 at the earliest, 23:40 at the latest, 15 minutes at least); a day is a holiday or a session, never both. On a special day the day's close moves with the session: entries close, the profile's entry stop and close-by, the expiry guard, the feed window and the reset keep the same distance from that day's close as from 15:30 (the session clock reads that day's minutes shifted to the regular day); the auto start follows the session's open; the login window and the universe build stay in the morning. Saved in `data/market/calendar.json`; a change wakes the schedule at once. | the operator 2026-10-01 | in force (handoff §6ci) |

## 3. Universe and selector

| id | decision | since | status |
| --- | --- | --- | --- |
| UNI-1 | The feed carries each underlying's front series inside ATM ±5 (±4 on a day FEED-17 narrows it), and, from FEED-16, no spots. The selector narrows it to the profile's box around ATM on its own timer (`selector.refresh_ms`, 10 ms to 60 s). A window is used only against the feed generation it was built from. | `e470c36` | in force |
| UNI-2 | **The selector and Margin Sense filter before the watcher prices anything,** widths counted in strike steps. | `b20ede2` | in force |
| UNI-3 | A box still holding exposure keeps its contracts in the day's universe, outside the ladders. | `67420fb` | in force |
| UNI-4 | **The selector's minimum interval** is ⌈boxes a re-centre adds ÷ 16⌉ × 1.1 s, enforced while running and shown in Trade Controls; the 60 s maximum stays. | row 43 | **enforced** (`6632dc1`, `265bee6`, handoff §6bi): the selector waits the full cover, past 60 s if need be (the operator, row 121, 2026-09-30), while the 60 s maximum still bounds the setting; shown under "selector refresh" in Trade Controls (`53c5be5`); [margin plan](../completed/margin/margin-checks-and-selector-interval-plan.md) §6, §7a |

## 4. Market data: the main feed and the 20-level depth feed

| id | decision | since | status |
| --- | --- | --- | --- |
| FEED-1 | **The main feed finds boxes;** Dhan's REST quote prices orders (PRE-1). | `0.1.1-dev.320` | in force |
| FEED-2 | **Dhan's 20-level book is kept apart** from the 5-level book, never merged, so stage 2 is an independent read. | `43696c2` | in force |
| FEED-3 | **Open boxes' legs are always on the depth feed.** A mark and its exit signal use 20 levels when all four legs are live, and say which book they used. | `43696c2` | in force |
| FEED-4 | **Boxes near the gate go on the depth feed before they qualify.** Rank: open, then qualifying, then near by share; a box lingers `near_linger_ms`; capacity follows the depth sockets in force. | `a9ce7c5`, `c607b36` | in force; FEED-7 changes what "in force" means |
| FEED-5 | **No blue/green depth sockets.** A subscription change on an open socket leaves the other contracts streaming. | row 62 | decided (rejected) |
| FEED-6 | **Contracts stay on their socket;** a list change is a subscribe or unsubscribe message on the open socket. | `43696c2` | in force |
| FEED-7 | **The websocket budget is Dhan's five, all counted, and never a sixth.** **Fixed:** the main feed and two base depth sockets; while live is on, also the order-update socket. So live holds four fixed and paper three. **Dynamic:** the depth pool grows into the free slots on demand, up to three depth sockets in live and four in paper. The next depth socket opens when the boxes wanting the depth feed, counted before any cap, come within one box of what the open ones carry: 96 of 100 contracts for the third (the operator's 24 boxes), 146 of 150 for the fourth. A dynamic socket closes once it has emptied. **Giving way:** the main feed and, in live, the order-update socket never give way. When one of them must open or reopen and the five are in use, the depth pool gives up a socket first (dynamic ones before the base two), and its open legs fail over. When live turns on in paper with four depth sockets open, the pool shrinks to three before the order-update socket opens. A socket lost without a clean close counts for 40 s. A depth socket waits that window out; if nothing is left to give way, the main feed waits it out too, 40 s at most (row 70). **The watched-box ceiling follows the mode:** 37 boxes in live (three depth sockets) and 50 in paper (four), while the cap in force follows the sockets open; confirmed 2026-09-29 when the build asked. | rows 63, 70, 71; operator 2026-09-29 | in force (`c607b36`, `ccd91b8`, `46e46da`, `d2f5d6d`) |
| FEED-14 | **The main feed recovers at once.** Today a loss waits 5 s, doubling on each failure to 300 s, and each reconnect also closes the depth sockets. Decided: <br>• **after any loss, the main feed reconnects immediately,** using the free slot, or letting the depth pool give way first (FEED-7). Only an attempt that fails waits: 1 s, then 2 s, then every 5 s while the market is open; today's 5 s to 300 s backoff stays only outside market hours and for login failures; <br>• **what Dhan says decides the path:** an 805 gives up a depth socket (FEED-8) and reconnects at once; 807 or 809 (token expired or invalid) goes through a fresh login rather than repeating the old token; 806, 808 or 810 (data not subscribed, credentials invalid) stops retrying and alerts, since reconnecting cannot fix them and Dhan warns that further requests may block the account; <br>• **the depth pool and the order-update socket outlive the main feed's connection,** so open boxes keep their 20-level books and marks while it recovers; <br>• **every reconnect's recovery time** (loss to first frame) is recorded and shown. | operator 2026-09-29 ("reconnect immediately"); the retry steps and code paths are the build's | in force (`4de65ec`) |
| FEED-15 | **The main feed is one websocket, never two.** The universe must fit Dhan's 5,000 instruments per connection. The reservation, as the operator states it: Dhan's five in total; one for the main feed; one for order updates, only while live is on; what is left for the 20-level depth sockets; never a sixth (FEED-7). | operator 2026-09-30 | in force (the budget, `c607b36` onwards; the universe fits one connection by FEED-16 and FEED-17, `01c2883`, `7486f49`) |
| FEED-16 | **Spots leave the main feed; the selector's spot prices come by REST.** On 2026-09-30, 213 F&O stocks and 5 indices made 5,014 instruments (4,796 legs at ±5, plus 218 spots), 14 over one connection, and `0.1.1-dev.329` built no universe all day. Only the morning band (already a REST last-price call) and the selector's re-centring read spots. <br>• **The spots ride the engine's own quote calls:** the 218 go into a `/marketfeed/quote` request beside the boxes' contracts, within its 1,000, so they cost no extra request. <br>• **At most once per selector interval,** because the quote endpoint returns full depth for each instrument, and 218 more on every call would slow every order confirmation's parse. <br>• When no quote call has gone out within the interval, the selector sends one of its own, one call for all 218, at the Quote pacer's permission. <br>• **The ±5 band stays:** 4,796 legs leave 204 of the 5,000 spare. | operator 2026-09-30 | in force (`01c2883`; the riding stop and the selector's permit, `40cf5e5`; handoff §6ap): the spots ride at most once a selector interval, the selector's own call is `/marketfeed/ltp` at the pacer's lowest priority, and a quote Dhan refuses while they ride stops the riding for the day with one alert; rows 76, 77 |
| FEED-17 | **A capacity guard.** If a day's universe still does not fit one connection at ±5, the engine narrows the band to ±4 for that day and alerts. If ±4 does not fit either, it builds no universe and alerts, as today, for the operator to act. It never loses a day to a small overflow. | operator 2026-09-30 | in force (`7486f49`; handoff §6ap): a narrowed day alerts once and the console shows its band; a failed morning spot poll is retried on the next cycle; over at ±4 stays final for the day |
| FEED-19 | **The 20-level depth feed is retired;** the main 5-level feed stays exactly as it is. Gone: the depth sockets and their pool, stage 2 (confirmation and decides), the promotion quote, the 20-level exit walk, the 20-level metrics (real time, 20-level against the quote), `--depth-probe`, and the `quote_before_orders` switch. **The watcher (stage 1 until now) finds boxes on the 5-level feed; Dhan's quote rechecks every entry's gate and exact margin before any order, and every open box is marked and exited on Dhan's quote poll**, never on the 5-level feed. A manual exit waits for a quote; a drain, the close-by and the expiry guard fall back to the 5-level book when the quote cannot be read. The qualifying table's rule is unchanged. Saved profiles carrying the retired switches still load. Dhan's five are now the main feed and, in live, the order-update socket. | the operator 2026-10-01 ("only the quote is reliable") | in force (handoff §6cg); replaces FEED-2 to FEED-13, FEED-18, EVAL-7's stage 2, EVAL-9, PRE-6's switch, PRE-7, the 20-level arm of PRE-9 and of EXT-7 |
| ACC-1 | **A helper account shares the market-data and estimate calls; only the trading account trades.** Set by `HELPER_DHAN_CLIENT_ID`, `_API_KEY`, `_API_SECRET`, `_ACCOUNT_ID`, `_TOTP_SECRET` and `_ACCOUNT_PIN`. **Dhan's quote calls** (the pre-trade stage, the open-box poll, the selector's spot call) and **Margin Sense's estimate calls** are offered to both accounts' windows (pacer buckets `quote`/`helper quote`, `non-trading`/`helper non-trading`) and granted from whichever is free, the one used less recently first, so the quote poll runs every 0.6 s, Margin Sense's batch doubles, and a 429 on one account moves the calls to the other instead of holding them. **Only the trading account** places, modifies and closes orders, measures the exact pre-trade margin, reads fund limits, order books and trade history, and holds the main feed and the order-update socket. **Login:** both automatically in the 08:00-08:30 window, the helper after the trading account (it waits for the trading login, at most until ten minutes before the window closes), never at the same time, through the same sidecar, up to five attempts; a console button logs the helper in at any hour. A helper that is missing, logged out or denied by Dhan (HTTP 401 or 403, or DH-901, DH-902 or DH-903) leaves every call on the trading account; any other failed call fails that call only. | the operator 2026-10-01 | in force (handoff §6ch, §6cj); the helper needs Dhan's Data API (Rs 499 a month without 25 trades in 30 days) and its own API key registered with the same redirect URL (§0a) |
| FEED-8 | **Any 805 gives up one depth socket for the session,** because Dhan drops the first socket, which is the main feed. | `43696c2` | in force |
| FEED-9 | **Failover:** a dropped depth socket's open-box legs move to a live socket at once. | row 62 | in force (`46e46da`) |
| FEED-10 | **The two base depth sockets are warm:** they open with the main feed and stay open when empty. The dynamic ones open and close on demand (FEED-7). | row 62; operator 2026-09-29 | in force (`46e46da`) |
| FEED-11 | **A `--depth-probe`,** run by the operator with the engine stopped, answers rows 58 and 66. **It stops at the first 805 and opens nothing after it,** because Dhan describes 805 as "Too many requests or connections. Further requests may result in the user being blocked." | row 66; build, 2026-09-29 | in force (`aac0ea7`; P1 to P4 fixed in `0df7a45`, `74541cd`: every socket that can carry the contract carries it through the budget holds, one depth socket is held empty in a stage of its own, and only an 805 or a drop of the first socket is the budget); the operator has not run it yet |
| FEED-12 | **Two metrics on Trade Controls:** is the depth feed real time against the main feed (metric 1); and how far the 20-level book sits from Dhan's quote (metric 2). **Revised 2026-10-01:** the sources are independent and never expected to match, so metric 2's exact-match counts give way to the delta record (PRE-9). | row 64; the operator 2026-10-01 | metric 1 **in force** (`4289141`; handoff §6bj); metric 2 built as exact-match counts (`0d975a2`), measured as gaps since `f35bed2` (PRE-9) |
| FEED-13 | **The depth feed gets latency and health figures like the main feed's:** per socket frame age, connects, losses and recovery time; updates a second; books live of those wanted and the oldest book's age; first-book time after subscribe; connect time; frame gaps; the trading path's decode-and-apply time; decode faults only when not zero; a quiet socket shown, never acted on. | operator 2026-09-29 | in force (`d66b734`; handoff §6bg): written by the depth path into its own atomics and rings, books counted from the latest evaluation snapshot, the first book timed from the contract's own subscribe; stage 2's card shows the first-book time once 4b builds the flow ([plan](next/depth-feed-health-plan.md) §4); F1 answered |

## 5. The watcher and the maths

| id | decision | since | status |
| --- | --- | --- | --- |
| EVAL-1 | **The maths is plan §7:** expected net only, exact integer money, quantity-aware walks, the exit rules and their priority. | plan §7 | in force |
| EVAL-2 | **Both arms,** touch and depth-aware, are priced every pass and counted; the switch picks which may authorise. | history §5 | in force |
| EVAL-3 | **A threshold is the larger of its flat value and its per-unit rate × lot size × lots.** | `1adc48b` | in force |
| EVAL-4 | Both slippage allowances are kept and deducted separately. | history §5 | in force |
| EVAL-5 | **One lot per box,** as configured; a box is never sized up to the depth. | row 19 | in force |
| EVAL-6 | **The evaluator is pure:** no broker client, no REST, no clock reads inside it. | README rule 5 | in force |
| EVAL-7 | **The watcher has two stages.** **Stage 1** runs every pass on the main feed: every box in the band, both arms, the depth-aware arm walking each leg's 5 levels for the box's whole quantity. **Stage 2** walks a stage-1 pass again on its four 20-level books, for the same quantity, with the same pad, charges and gate, so a quantity five levels cannot hold is priced on twenty. A pass with no live books waits ("awaiting depth"); one short on twenty is held ("short at 20 levels"). Stage 2 runs only while the profile's `twenty_level_confirmation` is on, and saved profiles load with it off. The spec is [completed/depth](../completed/depth/twenty-level-depth-and-core-split-plan.md) §4. | `a9ce7c5`; rows 56, 59 | in force; off until the operator turns it on (EVAL-9 step 1) |
| EVAL-8 | **Nearness** is the expected net on the 5-level depth arm divided by the entry gate. | `a9ce7c5` | in force |
| EVAL-9 | **Trusting the 20-level book, in three steps:** (1) confirmation on, once a live session shows option books; (2) for a listed box with four live 20-level books, the 20-level evaluation alone decides and picks the best box, with quantity and depth awareness, Dhan's quote still gating; (3) such a box goes without Dhan's quote, with limits from the 20-level walk, by the operator's switch (PRE-6) once the deltas (PRE-9) show the 20-level book as good as the quote. | row 65; step 3 the operator 2026-10-01 | step 1 the operator's action; step 2 **built** (`387d4b0`, handoff §6bh: `watcher.twenty_level_decides`, off in saved profiles, valid only with confirmation on; its switch on Trade Controls, `53c5be5`); step 3 **built** as PRE-6's switch, loaded on (`0c1e0cf`, handoff §6br) |
| EVAL-10 | **A box whose fills miss the gate** is missed, and whatever filled is unwound at once. | `b076d05`; row 27 | in force; **amended** by ENT-13: a box completed in a finishing cycle is established below the gate, since finishing was chosen over unwinding |
| EVAL-11 | Arm counts cover only the widths Margin Sense admits; a filtered box is counted by reason. | row 29 | in force |
| EVAL-12 | **Multiple boxes per underlying** (`watcher.duplication: multiple_per_underlying`). With it on: <br>• every box that clears the gate is eligible, and boxes on one underlying no longer compete for the best; <br>• **no two boxes with the same strike pair** (underlying, expiry, lower and upper strike, in either direction) ever reach the executioner, whether in one pass, in flight or open; <br>• **a strike pair that qualifies both long and short** proposes only the direction with the higher expected net; <br>• **boxes that share a strike are independent** (18000/18100 and 18100/18200 may both trade; row 73); <br>• **a proposed pair leaves the watcher's entry evaluation** until the executioner has finished with the box: its orders, partial fills, hold, exit, partial exit and any unwind. Then the executioner hands it back and it is evaluated again. Its exit is still monitored as today. <br>With it off, `highest_expected_net` stays as today: only the best box per underlying qualifies, and none while the underlying holds one. | operator 2026-09-29; row 73 | in force (`4d1461d`; handoff §6av; [plan](../completed/pipeline/multiple-boxes-per-underlying-plan.md)): a pair held open or in flight is skipped before it is priced, proposals take the headroom in expected-net order after the pass, and the executioner also refuses an entry whose pair is live; the operator's profile still carries `highest_expected_net` (§19); row 81; **limited** by EVAL-13 on 2026-10-02: no entry on an underlying while one of its boxes is mid-way |
| EVAL-13 | **The underlying guard:** no entry on an underlying (symbol) while one of its boxes is mid-way: `Establishing`, `Closing`, `Unwinding` or `NeedsIntervention`, or with an entry, exit or unwind pending. An `Open` box does not block. The executioner refuses it, and the watcher skips the underlying so no quote or margin call is spent on it. Entries stay allowed on expiry day. | operator 2026-10-02 (mid-way only, its answer); [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.7 | in force (handoff §6cn) |

## 6. Margin

| id | decision | since | status |
| --- | --- | --- | --- |
| MRG-1 | **Margin blocks admission, never ranks it.** An unmeasured box blocks; no box's margin stands in for another's. Margin is never scaled or interpolated across widths. | `4d9fd17`; 2026-09-25 | in force |
| MRG-2 | **Margin Sense** is a rotating one-lot table per exact box at the touch, padded by `margin.pad_percent`. | `51fd6e3`, `4d9fd17` | in force |
| MRG-3 | **An exact `/margincalculator/multi` check** (`includePosition`, `includeOrder` true) prices every entry in the pre-trade stage, before the executioner. Kept. | `e824ded`; row 47 | in force |
| MRG-4 | **An entry whose exact margin cannot be measured is refused and held,** never sent on the estimate: until the pause ends, or 60 s. | `7886cf8`; row 49 | in force |
| MRG-5 | A box refused on its exact margin is held until the headroom covers it. | `e814cf5` | in force |
| MRG-6 | **Margin truth comes from `/fundlimit`,** read at launch and after every terminal box; the broker wins; nothing is read from order updates. | `28210cd` | in force; **when it is read** is amended by MRG-12 and MRG-13 (2026-10-02) |
| MRG-7 | **Margin releases only on an executioner-confirmed close.** The one explained exception is the paper abort with zero residual (history §5a). | history §5, §5a | in force |
| MRG-8 | **Margin Sense takes 16 of Dhan's 20 Non-trading calls a second** (3 kept for exact margins, fund reads and login, 1 free), in batches of up to 16, at least 1.1 s apart. | row 54 | **in force but reduced** (`6632dc1`, handoff §6bi; reduced in handoff §6bv): built at 16, it drew 21 HTTP 429s from Dhan in the first 15 minutes on `algo_engine` on 2026-10-01, each pausing the Non-trading category, exact margins included, for 5 s. The share is back to 8, the figure that drew none from 2026-09-28 to 09-30, in batches of 8, and the pacer spaces background grants an eighth of a second apart, each call sent as its permit arrives, so Dhan never sees a burst; critical calls are never spaced. Raising it again waits on §0a row 100. The fund read stays at background priority and shares the 8 (row 120) |
| MRG-9 | **Measure the exact margin alongside the quote** (proposal F), and measure again whenever Dhan's quoted buy limits raise the premium above the feed's. | row 48 | **in force** (`5101c03`, handoff §6bs): each entry's exact margin call starts with its batch's quote call at the feed's limits; the figure stands unless a quoted buy limit came back dearer, when it is measured again at the quoted limits; a refused entry's figure is discarded |
| MRG-10 | Record Margin Sense's estimate and its age beside every exact figure, to learn why they differ (they ran 20% to 88% apart on 2026-09-28). | row 42 | **in force** (`5101c03`, handoff §6bs): journalled as `EntryIntent.margin_estimate`, noted with the gap in the activity log, and counted on Trade Controls as a median and 90th percentile |
| MRG-11 | **The budget is a day's budget.** **Entered budget:** realised profit and loss move it (as `increase_with_realised_profit` and `decrease_with_realised_loss` allow) only for the day it was realised, since the entered budget was last changed if that was today; every trading day starts again from the entered figure. **Account margin:** Dhan's `/fundlimit` figure decides with no cap, in paper as well as live; in live it already carries the day's results, in paper the day's paper result is added to it; the two switches do not apply; the next day the broker's figure decides again. In paper the broker's funds never cap an entered budget. | the operator 2026-10-01 | in force (handoff §6cf); replaces counting realised results across days since the budget was last entered; **fixed 2026-10-02** (handoff §6cr): in paper the account margin added only the results since the entered budget's baseline, so editing the entered budget, which it ignores, dropped earlier ones; it adds the whole day's |
| MRG-12 | **A fund read is taken only from a settled book, and a failed one is tried again.** `/fundlimit` is read at launch and after every terminal box once no live box is mid-way (`Establishing`, `Closing`, `Unwinding`, `NeedsIntervention`): such a box counts its whole margin in the book from its first order while Dhan's figure carries only the legs filled so far. A read Dhan answered while the book moved (a box finished, a live box's margin or a broker update changed) is taken again. A failed read is tried again every 5 s, the pacer's pause after a 429, until one lands; until then the account margin admits nothing. A live box stuck mid-way (a dead unwind, EXT-5) holds the figure where it was, and at launch leaves the account margin unknown. | the operator 2026-10-02, after the account margin check | in force (handoff §6cq) |
| MRG-13 | **The fund read is a background check, never a call on the entry path** (row 107). Besides launch and every terminal box, `/fundlimit` is read every minute while the book stands still, so a change from outside the engine (a manual trade, a transfer, charges) reaches the headroom within a minute, and once a live box that opened settles, so Dhan's actual block replaces the exact margin the book reserved for it at once; every read from a settled book, a failed one tried again every 5 s (MRG-12). One Non-trading call a minute plus one a box event, at background priority. | the operator 2026-10-02, answering row 107 ("make the margin check a background task and happen periodically like after every 1 minute, after 1 2 trades"; the cadence left to the build) | in force (handoff §6ct) |

## 7. The pre-trade stage and Dhan's quote

| id | decision | since | status |
| --- | --- | --- | --- |
| PRE-1 | **Dhan's REST quote re-prices every entry, retry, unwind and exit,** in paper and live alike; order limits come from it. | `0.1.1-dev.320`; history §6j | in force |
| PRE-2 | **One quote call covers every waiting command** (at most 1,000 contracts, 250 boxes); a command that does not fit is carried into the next. | `95bb4b9` | in force |
| PRE-3 | **A box the quote refuted waits until a disputed leg's book moves;** one refused by a 429 waits out the pause. | history §6j, §6u | in force |
| PRE-4 | The stage waits at most 2 s for a quote permit and 2 s for a margin permit. | `7fc0788`, `d1aec1b` | in force |
| PRE-5 | **Broker updates bypass the pre-trade stage,** and are never dropped. | row 44 | in force (`f0af385`; handoff §6aq): an unbounded lane of their own into the executioner, served before the next priced command; row 78 asks about the other commands that need no quote |
| PRE-6 | **Dhan's quote is the authority before every order,** paid for with one REST call a window, because it is the broker's own figure. It leaves the order path only by the operator's switch `execution.quote_before_orders`, loaded on: off, an entry the 20-level book decided (EVAL-9 step 2) goes without a quote, its limits from the 20-level walk, and every other order is still quoted; off requires `twenty_level_decides` on. Exits, retries and unwinds keep their quote. | row 65; the operator 2026-10-01 | **in force** (`0c1e0cf`, handoff §6br): `execution.quote_before_orders` loads on; off, an entry marked `twenty_decided` is priced, limited and gated on the 20-level books at send (`margin/twenty.rs`) and still takes the exact margin check, in batches of its own so ticket order holds; [quote plan](next/quote-authority-promotion-and-deltas-plan.md) §5 |
| PRE-7 | **The quote at promotion:** a box the 5-level feed qualifies or finds near is priced at Dhan's quote before its legs go on the 20-level socket, and promoted only if it still reaches its near share of the gate there (the gate with near off); a refused box is refuted as PRE-3 holds one, so neither its promotion nor its entry is asked again on the same stale book. The switch `watcher.quote_before_depth` loads on, and goes off only once the watcher can filter bad boxes on the 20-level data. | the operator 2026-10-01 | **in force** (`0005f90`, handoff §6bp): priced exactly as the pre-trade stage prices an entry; promoted while it stays listed; a refusal refuted in the watcher and, as a promotion refusal, in the executioner; its switch and a waiting, promoted and refused line on Trade Controls; [quote plan](next/quote-authority-promotion-and-deltas-plan.md) §3 |
| PRE-8 | **One quote poll carries every quote:** one call a 1.2 s window, within 1,000 instruments and 250 boxes, the spots taking their room first when due (218 spots leave 782 contracts, 195 boxes). Riders in order: the waiting commands, the open boxes' legs (marks, the exit pre-quote, the exit after the hold), the boxes awaiting promotion. What does not fit waits for the next call; with no command waiting the poll still calls for the open boxes and promotions. | the operator 2026-10-01; hedge-first plan §5 | **in force** (`13c830c`, handoff §6bo; the promotions ride since `0005f90`): the poll, its room and order, the idle call only when legs are carried, the freshest quote per carried leg published; [quote plan](next/quote-authority-promotion-and-deltas-plan.md) §4 |
| PRE-9 | **The sources are never matched, only measured.** The 5-level feed, the 20-level socket and Dhan's quote are independent streams in a moving market. Each entry records, per leg, each source's walked price for its quantity, its age and its verdict, and in live Dhan's fill; the deltas are quote vs 20-level now, and quote vs fill and 20-level vs fill in live. The source with the smaller delta to the fills and the more profitable trades among its yeses wins. Boxes only the 20-level book passed are followed on the quote for a few seconds, and the bias is shown. | the operator 2026-10-01 | **partly built** (`f35bed2`, handoff §6bq): each quoted entry journals every source's net, verdict and per-leg turnover with the 20-level book's age (`EntryIntent.sources`); the touch gaps, the 20-level book's age and the net gaps replace metric 2's exact matches on Trade Controls. **Not built:** the fill deltas per box (Trade Telemetry, step 4b), following the boxes only the 20-level book passed on the quote (the bias), and the PostgreSQL columns (step 8, REC-8); [quote plan](next/quote-authority-promotion-and-deltas-plan.md) §6 |

## 8. Entries

| id | decision | since | status |
| --- | --- | --- | --- |
| ENT-1 | **Buy-first dispatch:** both buys are sent before either sell, with an operator-set gap of 0 to 20 ms, and no leg waits for a reply. | history §5 | **replaced** by hedge-first in every phase: entries (ENT-2, `dcbe600`), exits and unwinds (EXT-6, `bd59e18`); the two settings now only order legs sent together and are removed in step 8 (ENT-10) |
| ENT-2 | **Hedge-first entries:** both buys confirmed filled before either sell. No separate timer; the sells go at once at the entry quote's limits. A legged box can then never hold a synthetic future. | rows 26, 36, 50, 51 | **in force**, built `dcbe600` (handoff §6ba); [hedge-first plan](../completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md) §2; **amended** by ENT-11 on 2026-10-02: the cover is per option type, not every buy of the box |
| ENT-3 | **All or none:** a stranded residual is unwound without asking. | `49850f2` | in force |
| ENT-4 | **An unconfirmed leg is governed by two shares of the expected net,** never a timer: poll, then rewind. `retry_percent` > `confirmation_poll_percent` > `rewind_percent`. | `b9e1d98`; row 30 | in force |
| ENT-5 | A leg that could not fill is placed again while `retry_percent` holds, up to `retry_attempts`. | `f4feaff` | in force; since step 3's F2 the floor is ENT-6's, the entry gate as well as `retry_percent` (handoff §6bd); **amended** by ENT-12: retries go at the cycle's quote prices, by the executioner itself, never priced on the feed |
| ENT-6 | **Partial entry:** retry only the unfilled legs while the box clears the entry gate and the retry share at Dhan's quote; rewind once it does not. A fail-safe rewinds once unwinding the filled legs would cost more than 1× the expected net. `retry_attempts` at most 10. A drain rewinds; a Quote pause waits. Paper and DAY legs. | rows 37, 53 | **in force**, step 3 ([partial-entry plan](../completed/execution/partial-entry-retry-and-loss-failsafe-plan.md) §6a): decision 7, a drain or the close-by rewinds, `db3aaee` (handoff §6bb); decisions 2, 3, 5 and 6, the fail-safe, `6d02930` (§6bc): the loss of unwinding the filled legs at the feed's touch, charges both ways, more than 1× the expected net rewinds at once, every pass, paper and live, working or awaiting a retry, and at Dhan's quote first whenever a retry is confirmed (build, plan §7); decision 1, the floor, `15254a9` (§6bd): the completion net must clear the entry's gate and `retry_percent` of its expected net, on the feed and at Dhan's quote, and every aborted entry names its reason; decision 8, a Quote pause is waited out, `71feb70` (§6bd): the retry keeps its round, the watcher asks again when the pause ends, and a drain or the close-by still rewinds it; decision 4 was built already; rows 82, 83; **amended** by ENT-12 to ENT-14 on 2026-10-02: the feed no longer prices a retry or decides a rewind; the retry share is checked at each re-quote, and the fail-safe runs on Dhan's quote and yields to a box that can still be finished above the gate |
| ENT-7 | **A late fill after a zero-residual abort is unwound at once,** with no flag. | row 15 | in force (`4ba7762`; handoff §6ar): journalled, the box becomes a residual in the state every residual is unwound from, with the entry's margin reserved again, and the watcher unwinds it on its next pass; no `Intervention` record or notice; rows 79, 80 |
| ENT-8 | Paper fills stop sharing resting units across boxes. | row 14 | **in force** (`19b5511`, handoff §6bt) |
| ENT-10 | **Remove `execution.buy_first_dispatch` and `execution.leg_gap_ms`,** which since hedge-first in every phase shape no live order. Saved profiles and journalled entries still carry them, so reading them stays tolerant: a profile that names them loads, and the journal replays every entry that recorded them. | row 93 (2026-09-30) | **in force** (`f6a05e9`, handoff §6bt) |
| ENT-9 | **A restart rewinds an entry it cannot finish,** paper and live, as ENT-3 unwinds every residual: working legs are cancelled, the box is journalled Aborted with its fills as residual, and the watcher unwinds them. A leg Dhan still reads working, an entry with every leg filled, and a day with no profile to price the charges stay the operator's. | row 90 (2026-09-30) | in force (`11b0f8f`; handoff §6bb) |
| ENT-11 | **The cover rule** (the operator's playbook, 2026-10-02): a buy may always go; a sell goes only if, once it fills in full, the long of its option type is still at least the short of that type, counting the other leg's filled units only. At entry a short sells once its long has filled for the whole box; on an exit or unwind a long sells once what stays held covers the short still held, so an unwind's excess long sells at once. It replaces "every buy of the attempt before any sell" in every phase. | operator 2026-10-02; [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.1 | in force (handoff §6ck) |
| ENT-12 | **Retries at the cycle's quote prices:** the pre-trade quote's limits and depths are kept until the box completes or a re-quote replaces them. A leg that could not fill for a reason a retry can mend is placed again up to `retry_attempts` times in the cycle, by the executioner at once, at the cycle's limit. The feed never prices a retry. | operator 2026-10-02; [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.3 | in force (handoff §6cl) |
| ENT-13 | **The re-quote:** once a leg still needed has spent its retries and nothing else may go, the watcher asks for a fresh Dhan quote of the box. With the fills so far: the finishing net clears the entry gate and `retry_percent` of the expected net → a new cycle at the quote's prices; the gate has gone but the finishing net is at least `rewind_percent` of the expected net and at least what unwinding the fills at the quote would leave → a **finishing** cycle, whose box is established on completion below the gate; otherwise rewind. **This repeats after every cycle** (the operator, 2026-10-02: "after every 2 retries the next should use a price polled from quote and then try again such that the price remains fixed"): there is no count, and `execution.requote_attempts` is gone; the loop ends when the box completes, the gate and the finishing floor both fail at a fresh quote, the fail-safe trips, the engine drains or passes the close-by, or a new cycle would not fit the order windows (ORD-9). With `retry_attempts` 0 every failed attempt takes a fresh quote. A Quote pause is waited out. | operator 2026-10-02 (the gate, the cap); the playbook's stuck-state rule (finishing); [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.4 | in force (handoff §6cl) |
| ENT-14 | **The in-flight checks read Dhan's quote:** an entering box's legs ride the quote poll, and the fail-safe and the poll and rewind shares use the quote's touch, taken after the entry began; with none, nothing is decided. The fail-safe does not rewind a box whose finishing net at the quote still clears the gate and `retry_percent`. | operator 2026-10-02; [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.5 | in force (handoff §6cm) |
| ENT-15 | **Rounds** (the operator, 2026-10-02): **never two legs of one strike in flight** (working or sent together), so a round places at most two legs. A strike takes a leg that has not just failed before one that has, a sell before a buy, and the harder leg (fewest units within its limit for the units it needs) first; inside a round the harder leg goes first. Paper loops rounds; live places the next round when the last working order of one ends. | operator 2026-10-02; [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.2 | in force (handoff §6ck) |

## 9. Exits and unwinds

| id | decision | since | status |
| --- | --- | --- | --- |
| EXT-1 | **Exit rules and priority are plan §7.3.** A merit reason outranks a forced one in the journal. | plan §7.3 | in force |
| EXT-2 | **A forced exit** (drain, kill, expiry safety, manual) always goes; a merit exit refused at Dhan's quote is held. | history §6j | in force |
| EXT-3 | **A manual exit per open box:** a forced `MANUAL` exit that skips the minimum hold, uses the profile's order type, and is confirmed twice; no "exit all". | `aea73ef`; row 39 | in force |
| EXT-4 | **An unwind walks Dhan's book one tick deeper per attempt,** re-priced on the quote each time. | history §6j | in force |
| EXT-5 | **Never stop unwinding;** one Telegram alert after 5 failed attempts. | row 21 | in force (`7f996f5`): one alert when a residual is still held after its 5th attempt, through the collector's outbox; repeats are row 75 |
| EXT-6 | **Exits to the entry's standard:** a Dhan pre-quote at `exits.prequote_percent` of the minimum hold; buy-backs confirmed before the sells. **A partial exit is completed, never reversed:** only the missing legs are retried, buy-backs before sells, each walked on Dhan's quote for its remaining quantity, one tick deeper per attempt, with no merit floor once the exit has begun. The mirror of a partial entry, except that an entry may rewind and an exit may not. | hedge-first plan §1, §3, §4.2 | **in force** (`bd59e18`, handoff §6bk): hedge-first exits and unwinds, which with the existing unwind of a residual complete a partial exit in order; the pre-quote **built** (`13c830c`, handoff §6bo): `exits.prequote_percent`, unset in saved profiles so off; past the hold a merit exit is decided on the first quote taken after that share of it; **amended** by EXT-8 on 2026-10-02: buy-backs before sells per option type |
| EXT-0 | **A partial exit today:** `finish_exit` settles a box only when every closing leg filled in full. Otherwise the box moves to `NeedsIntervention`, and the watcher unwinds what is left, all or none, in no set order. Each unwind leg is walked on Dhan's quote for its remaining quantity (5 levels, the deepest level when five cannot hold it), one tick deeper per attempt. | history §6j; hedge-first plan §4.1 | in force until EXT-6 is built |
| EXT-7 | **The exit's own depth rule:** decided on Dhan's unpadded walk at the held quantity. A merit exit waits until every closing leg's book holds `exit_depth_cover` × the quantity within the levels walked. Limits sit at the level that cover reaches, with the floor checked again there. Forced exits never wait. **Past Dhan's five levels:** with the 20-level exit walk on (`watcher.twenty_level_exits`, a switch saved profiles load off), the cover and the limits walk each leg's own live 20-level book, never matched against the quote, while Dhan's quote still decides the exit at the held quantity; off, every walk stays within the five, a forced exit at the deepest of them. Unwinds stay within the five. | rows 52, 74, 94, 95; the operator 2026-10-01 | **in force** (`de3e3e0`, handoff §6bl; `1bb5875`, §6bm; `e303056`, §6bn): the cover, its limits and the floor re-check, forced exits exempt; `exits.exit_depth_cover` unset in saved profiles, so off until the operator sets 2, with no console ceiling (row 95) |
| EXT-8 | **Exits and unwinds by the cover rule** (ENT-11, ENT-15): both buy-backs together, then each long once its own type's short is bought back, so a failed buy-back no longer holds the other type's long; an unwind sells an excess long first. A partial exit still finishes through the unwind (EXT-0, EXT-4). | operator 2026-10-02; [cover-led plan](next/cover-led-legging-and-requote-plan.md) §3.6 | in force (handoff §6ck) |

## 10. Orders

| id | decision | since | status |
| --- | --- | --- | --- |
| ORD-1 | **Every order is a limit order.** Index drains, which sent MARKET, are limits priced like unwinds: Dhan's quote walked for the quantity, the deepest of five levels when five cannot hold it, one tick deeper per attempt. A MARKET order is refused for every kind. | row 24 | in force (`1f17775`) |
| ORD-2 | **LIMIT is the padded walk's deepest level; AVERAGE is the fill.** | settled | in force |
| ORD-3 | Plain LIMIT, with no aggressive ticks. | row 25 | in force |
| ORD-4 | **Orders are capped at 10 a second,** as an unregistered retail algo. | history §6h | in force |
| ORD-5 | **A 429 on an order (`DH-904`) is a retry;** orders are never paused. | row 41 | in force |
| ORD-6 | **Paper and live are one structure; the Live Trading switch alone decides whether a new entry's orders are real.** Everything else (the quote gate, the holds, hedge-first once built, exits, unwinds) runs the same in both. The switch never refuses a close, and every box stays on the venue it opened on. | 2026-09-25; operator 2026-09-29 | in force |
| ORD-7 | A MARKET order sends a price of `0.0`. | `2f32733`; row 3 | retired by ORD-1 (`1f17775`): no MARKET order is sent, and the code that priced one is gone |
| ORD-8 | **After Dhan refuses a placement for its rate (`DH-904`), the next placement waits out that second.** The engine's own meters never send more than 10 a second, so a 429 means something else drew on the account's window; an immediate retry would land in the same second and spend the leg's retries for nothing. The retry still happens (ORD-5), a second later; nothing is paused for longer, and cancels and reads are unaffected. | bug hunt 2026-10-02 (the operator: no rate-limit hits on orders) | in force (handoff §6co); amends ORD-5 |
| ORD-9 | **Entries never spend the orders the open boxes need to close.** A live entry, a retry round and a new re-quote cycle go only while Dhan's minute (250) and hour (1,000) order windows, and the day's 7,000, still hold their own orders plus four for every live box holding exposure; otherwise the entry is refused (`entries_refused_order_window`) or the box is rewound (`OrderWindow`). Exits and unwinds are never held by it. Paper is not metered. | the operator 2026-10-02 (re-quote after every cycle, no rate-limit hits) | in force (handoff §6cp) |

## 11. Broker updates and reconciliation

| id | decision | since | status |
| --- | --- | --- | --- |
| UPD-1 | **A fill is a rise in cumulative filled quantity,** identified as `order_id:cumulative`; its price is derived from the averages. `exchangeTradeId` is not depended on. | `de31879`; history §6g | in force |
| UPD-2 | **The order-update socket and postbacks race;** the first valid newer state wins; REST reads are the fallback. | history §6g | in force; since UPD-6 (`dcaf298`) postbacks no longer race, as they are evidence only |
| UPD-3 | **The order-update socket stays connected the whole time live trading is on,** and does not depend on the main feed or a profile apply. It is an engine-level task on the trading runtime, following the session on a watch channel the cycle publishes, so a new day's token reconnects it and nothing else does. An unconfigured `order_stream_tail_ms` is read as no tail, not no socket. | operator 2026-09-29 | in force (`b5b252a`, `6706870`) |
| UPD-4 | A cancel withdraws the remainder only; filled quantity is reversed separately. | history §6g | in force |
| UPD-6 | **Postbacks are evidence only:** journalled, answered 200 and shown parsed, never applied to the book. Broker updates come from the order-update socket, which authenticates with the token (UPD-3); a postback route anyone can reach must not move a box (audit A1). | planning agent, operator's leave, 2026-09-30 | in force (`dcaf298`) |
| UPD-5 | A leg the broker settled at expiry is told apart from one the master lost; neither marks a box flat. | `9a9fff2` | in force |
| UPD-7 | **The box-versus-broker delta is live only.** It compares the balance Dhan reports across a box, which carries the box's result as soon as its trade is over, with the result the engine computed for it: the actual delta is in the broker's balance, not in the box. Paper has no broker, so no delta. The switch that stood for it, which the engine never read, and the console's "not built" lines are removed. | the operator 2026-10-02 | decided, not built; the switch removed (handoff §6cs) |

## 12. REST pacing

| id | decision | since | status |
| --- | --- | --- | --- |
| PACE-1 | **One pacer for every Dhan REST call,** four categories: Order 10 a second, Data 5, Quote 1 with a 200 ms guard, Non-trading 20. | `6296ce9`, `5432f17` | in force |
| PACE-2 | Background tickets count against their category's total. | `6296ce9` | in force |
| PACE-3 | **A 429 pauses its category for 5 s** (`-unverified`), orders excepted. | `7fc0788` | in force |

## 13. Charges

| id | decision | since | status |
| --- | --- | --- | --- |
| CHG-1 | **Charges are local, synchronous and versioned,** inside the watcher's net gate; the card's version is derived from its values. | history §5 | in force |
| CHG-2 | **The rates are the operator's,** in the profile, in micro-percent: ₹20 an order, STT 0.15% on sales, NSE 0.03503%, IPFT 0.0005%, SEBI 0.0001%, stamp 0.003% on buys, GST 18% on brokerage, exchange and SEBI. | history §5; 2026-09-23 | in force |
| CHG-3 | Exercise STT is not priced: expiry safety closes a box before settlement. | history §6f | in force |
| CHG-4 | **Dhan's API has no rate table.** The card is reconciled against the charges Trade History reports on each live trade, after each live box and after 15:30. The engine never rewrites the card. | row 69 | in force (`3ab1d1d`): after each box resolves and once after 15:30; the Statutory charges panel shows each head |

## 14. Run state, switches and drains

| id | decision | since | status |
| --- | --- | --- | --- |
| RUN-1 | **The run state is derived, never stored:** `Running`, `Draining(Killed \| EntriesClosed \| Halting)` or `Stopped`, from the switches, the clock and what is open. The table is history §5d. | `9643925` onwards | in force |
| RUN-2 | `EngineRun` off stops evaluation, not the feed; `Kill` releases the feed. | history §5d | in force |
| RUN-3 | A kill over paper exposure only halts at once. | history §5d | in force |
| RUN-4 | **A drain exits every box;** overnight carry drains only the boxes expiring today. | `d264650` | in force |
| RUN-5 | Three alerts escalate if a drain has not finished: 15:30, 15:43 and 15:45. | history §5d | in force |
| RUN-6 | **One switch value, shown on both pages** (`EngineRun`, `EngineAutoStart`, `LiveTrading`). | plan §12a, §12d | in force |
| RUN-7 | **Master and spectator are the website's mode.** Spectator refuses every `/api/` change with 423; Telegram obeys the operator's id alone. | history §6k-bis | in force |

## 15. Runtime

| id | decision | since | status |
| --- | --- | --- | --- |
| RT-1 | **Two tokio runtimes of two workers, trading and background,** unpinned. Background threads run 10 nicer than the process started; no `SYS_NICE`, no real-time scheduling. | `9d2b206`; row 61 | in force |
| RT-2 | Container CPU weights (`cpu_shares`) are the operator's deploy setting. | row 61 | in force |

## 16. Journal, collector and notices

| id | decision | since | status |
| --- | --- | --- | --- |
| REC-1 | **The execution journal is the source:** `<crc32> <json>` lines, fsynced before the leg they authorise. The book is its validated reducer; recovery replays it before authentication; a box still open is carried into the next day's journal. | `782a43b` and earlier | in force |
| REC-2 | The collector projects whole days idempotently into PostgreSQL; Telegram notices go at least once, through an outbox. | row 11 | in force |
| REC-3 | Paper and live outcomes are both announced, each prefixed with its mode. | row 9 | in force |
| REC-7 | **Telegram messages are HTML,** with icons, bold headlines and figures, and folded error chains; **a message holds 4,094 characters of visible text,** the markup not counted. | row 23 in part (the operator, 2026-09-30) | in force: [Telegram notices](../completed/telegram/telegram-notices.md) §1–§3 |
| REC-8 | **Retention:** every log and audit-level record goes to PostgreSQL. Kept forever: the trade history, per-box figures (stage latencies, slippage, marks) and the charge check's results, paper and live, and every raw broker message (order-update socket and postback) during live. Everything else is kept 7 days. "Every log" includes the engine's own stdout and stderr lines. PostgreSQL is the backup; the files on disk stay as they are and are kept 7 days. | the operator, 2026-09-30 | **partly built** (handoff §6bu): migration `0004_records` (`box_figures`, `broker_message`, `charge_check`, `activity_record`); the collector copies postbacks, raw order-update messages, the activity log and the charge check into PostgreSQL; one after-hours sweep (from 15:45 IST, never in market hours, the operator 2026-10-01) prunes the 7-day tables and files; subscriptions 7 days. **Not built:** the stdout/stderr capture (§0a row 97) and marks per box (row 98); [retention plan](next/retention-and-postgres-records-plan.md) |
| REC-4 | **Paper and live are tallied apart everywhere,** never added. | history §6j | in force |
| REC-5 | Keep finished attempts' order rows, with the attempt in the key. | row 17 | **in force** (`1d90d6d`, migration `0003_attempts`, handoff §6bt) |
| REC-6 | Drop `0001_init`'s four empty tables. | row 10 | **in force** (`1d90d6d`, migration `0003_attempts`, handoff §6bt) |

## 17. The console

| id | decision | since | status |
| --- | --- | --- | --- |
| CON-1 | Three pages: Engine Master Control, Trade Controls, Trade Telemetry. | — | in force |
| CON-2 | The first profile is posted through the API; there is no About page. | rows 7, 8 | in force |
| CON-3 | The opportunity table is the current pass only; every open box is marked each pass; P&L is shown per mode. | row 38 | in force |
| CON-4 | Readiness and its reasons travel in the stream frame. | row 18 | **in force** (`6c552c9`, handoff §6bt) |
| CON-5 | **The redesign** (operator, 2026-09-29; step 4b, row 71), for an engine moving to sub-millisecond work: <br>• every page restructured into categorised views of each stage and its health; <br>• every figure that informs no decision removed, with no resources spent on it; <br>• Trade Controls' settings categorised; <br>• the flowchart shows the two-stage watcher and the 20-level sockets; <br>• every Trade Telemetry table shows 8 rows, then scrolls; <br>• the postback table shows parsed, readable fields instead of raw JSON. | operator 2026-09-29 | decided, plan to be written |
| CON-6 | **What stays on the console** (M1): a figure stays only if it informs a decision or a health check the operator acts on, and otherwise goes from the engine, not only from the page; a diagnostic stays only as a near-free counter, shown only when it is not zero; no percentile or formatted string is computed on the trading path. | operator 2026-09-29 | applied by step 4a (`934ae78`, `e19503f`; handoff §6bf): the 24 cuts left the engine, the three diagnostics show only when not zero, and every percentile and string is computed where the view is built; the redesign (4b) applies it to the pages |
| CON-7 | **The cuts** (M2): drop 24 published fields no one reads (the 11 capture statistics and the p50 sort behind them, `unpriced_underlyings`, `excluded_strikes`, the watcher's `coalesced`, `heartbeats`, `newest_update_age_us`, `exit_signals`, `skipped_stopped`, `entries_drained`, `committed_reservations`, the collector's `projections`, `projected_at_ms`, both `exit_charge_estimate`s); `StalenessView.oldest_at_ms` stays, because it is never published (`skip_serializing`) and is the basis of the age the console shows (corrected 2026-09-29); surface 12 (`held_overnight`, `expiring_open`, `entries_after_close_by`, `margin_unmeasured`, `margin_oldest_ms`, the mark's `profit_target`, `convergence_threshold`, `minimum_exit_net`, `closing_credit`, and `depth_unordered`, `negative_quantity`, `deep_packets` as diagnostics). | operator 2026-09-29 | in force (`934ae78`; handoff §6bf; [metrics plan](../completed/telemetry/console-metrics-and-telemetry-plan.md) §4): `entries_after_close_by` is `entries_after_entry_stop` since CLK-3; `evaluation.sequence`, which the list did not name, stays (row 91) |
| CON-8 | **The telemetry path** (M3, phase B): the trading path never takes the console's lock. It writes atomic counters and swaps `Arc`s of raw outcomes; the background runtime builds every view once per interval; the stream serialises once for every tab; measured before and after. | operator 2026-09-29 | in force (`e19503f`; handoff §6bf): relaxed atomics and writer-owned rings in one `Wire`, the watcher's pass and the executioner's report as `Arc`s on their own `watch` slots, events queued, one publisher serialising once for every tab; measured with `--telemetry-bench` before and after (`68ac8ff`, `32abcad`); rare transitions still update through the lock |
| CON-9 | **One engine flow** (C1), in three lanes with 14 nodes, on both the Engine page and Trade Controls; the 1,880-px boot-sequence SVG becomes a start-of-day stepper. | operator 2026-09-29 | **in force** (handoff §6bw, §6bx): the 14 nodes and three lanes, **on Trade Controls only** (the operator, 2026-10-01: it is specific to trading, so it left the Engine page, with its engine report). **The boot SVG stays** (the operator, 2026-10-01, "informative"): the Live pipeline is back on the Engine page, full width, and the start-of-day stepper that replaced it is gone (handoff §6bz); [redesign plan](next/console-redesign-plan.md) §6 |
| CON-10 | **Master Control's "Arbitrage engine" panel is removed** (C2); P&L now and headroom move to the status strip. | operator 2026-09-29 | **in force** (handoff §6bx): the panel is gone; the strip shows P&L now per mode and the engine's budget and committed margin side by side, since the console computes no figure |
| CON-11 | **Every table in the console shows 8 rows, then scrolls** (C3), with a fixed header, newest first and its row count. | operator 2026-09-29 | in force (`87ac8f6`): `components/ScrollTable`, the only way a table is drawn |
| CON-12 | **Postbacks are parsed into readable columns,** with the raw body one click away (C4) as the only evidence of what Dhan sent. | operator 2026-09-29 | in force (`5bef85e`): box and leg matched through the journal's dispatched legs; every field optional |

## 18. Audits

| id | decision | since | status |
| --- | --- | --- | --- |
| AUD-1 | **A detailed, comprehensive audit before any deploy past `0.1.1-dev.329`.** The candidate is cut after step 3 (the operator, 2026-09-30, replacing "after step 2"), and the audit reads `main` at step 3's final commit; the deploy criteria are the plan's §6; the paper day is the candidate's first day on `algo_engine` with Live off and the rollback ready; `cargo audit` and `npm audit` run. | operator 2026-09-29 (D1–D4); D1 again 2026-09-30 | **the planning agent's audit closed at the candidate, 2026-09-30** ([report](../reports/2026-09-30/pre-deploy-audit.md)): rustls bumped for RUSTSEC-2026-0285, the rest accepted or open there; the paper day (D3) and the operator's review remain; [plan](next/pre-deploy-audit-plan.md) |
| AUD-2 | A Rust system-design audit (the operator's prompt, `docs/prompts/RUST_AUDIT.md`) and an API audit, held until the engine settles. | operator 2026-09-29 | held |

## 19. The operator's values

Stated by the operator. They live in the profile, with no code default; an agent never sets them.

| setting | value | note |
| --- | --- | --- |
| lots per box | 1 | EVAL-5 |
| box around ATM | ±1 | not moving to ±2 yet (2026-09-29) |
| minimum hold | 2,000 ms | CLK-8 |
| pre-quote share of the hold | 70% | EXT-6, built (`13c830c`); the saved profile leaves it unset until the operator sets it |
| quote at promotion, quote before orders | both on | PRE-7 (`0005f90`) and PRE-6 (`0c1e0cf`), both loaded on by saved profiles; each goes off only on the evidence of PRE-9 |
| 20-level exit walk | off | EXT-7; on only once a live session shows which book the fills agree with |
| near share, near linger | 80%, 3,000 ms | once a build carrying them is deployed |
| exit depth cover | 2 | when EXT-7 is built |
| entry stop, close-by | 15:10, 15:20 | `execution.entries_stop_ist_minute` and `close_by_ist_minute`, set by the operator in Trade Controls (CLK-3, `b79a892`); unset, the entry stop is the close-by |
| margin pad | 100 (none) | row 42 |
| depth sockets | two fixed; the pool grows into the free slots, the third at 24 boxes; at most three in live, four in paper | FEED-7 |
| duplication | multiple per underlying | EVAL-12 is built (`4d1461d`); the saved profile still carries `highest_expected_net` until the operator changes it |
| aggressive ticks | 0 | ORD-3 |
| retry attempts | at most 10 | ENT-6 |

## 20. Build order

**Approved by the operator on 2026-09-29.** A step's detail is in its plan; the handover for the
next step is written after the operator and the planning agent have reviewed the last one.

| step | what | plan | state |
| --- | --- | --- | --- |
| 0 | the core split, priority not pinning (RT-1) | [completed/depth](../completed/depth/twenty-level-depth-and-core-split-plan.md) §6 | built, `9d2b206` |
| 1 | the websocket budget with its review fixes and dynamic depth sockets (FEED-7, FEED-10), the order-update socket always on while live (UPD-3), the main feed's immediate recovery (FEED-14), failover (FEED-9), the depth probe (FEED-11) | sockets plan §3; §7 | **built** (`c607b36`, `ccd91b8`, `b5b252a`, `6706870`, `4de65ec`, `1d92bc6`, `b4b7ae8`, `46e46da`, `d2f5d6d`, `aac0ea7`); handoff §6ah to §6an |
| 2 | **spots by REST and the capacity guard (FEED-16, FEED-17), first, since no real session can start without them**; broker-update bypass (PRE-5), late fill (ENT-7), limit drains (ORD-1), unwind alert (EXT-5), the day's close (CLK-3 to CLK-5), the charge check (CHG-4), multiple boxes per underlying (EVAL-12), the 8-row tables (CON-11) and parsed postbacks (CON-12) | hedge-first plan §9 step 1; [session-close plan](../completed/execution/session-close-and-charges-reconciliation-plan.md); [multiple-boxes plan](../completed/pipeline/multiple-boxes-per-underlying-plan.md) | **built, 2026-09-30; review pending** (the operator and the planning agent), split with the planning agent (`completed/handovers/step-2-resume.md` §9): item 0, the probe's fixes and monotonic windows (`0df7a45`, `74541cd`; handoff §6ao); item 0b, FEED-16 and FEED-17 (`01c2883`, `f1beea6`, `40cf5e5`, `7486f49`; §6ap); item 1, PRE-5 (`f0af385`; §6aq); item 2, ENT-7 (`4ba7762`; §6ar); item 6, EVAL-12 (`4d1461d`; §6av); by the planning agent, item 3, ORD-1 (`1f17775`; §6as), item 4, EXT-5 (`7f996f5`; §6at), item 5, CLK-3 to CLK-5 (`b79a892`; §6au), item 7, CHG-4 (`3ab1d1d`; §6aw), item 8, CON-11 (`87ac8f6`; §6ax), item 9, CON-12 (`5bef85e`; §6ay), and its audit fixes (§6az); the pre-deploy audit so far is `docs/reports/2026-09-30/pre-deploy-audit.md` |
| 3 | hedge-first entries (ENT-2) with the partial-entry fail-safe (ENT-6) | hedge-first plan §2; [partial-entry plan](../completed/execution/partial-entry-retry-and-loss-failsafe-plan.md) | **built, 2026-09-30; review pending** (the operator and the planning agent), split in `completed/handovers/step-3-handover.md`: by the planning agent, the core `dcbe600` and P1 `dc45cfb` (handoff §6ba), P2 and P3 `db3aaee` and ENT-9 `11b0f8f` (§6bb); by the build agent, F1 the fail-safe `6d02930` (§6bc), F2 the retry floor and named rewinds `15254a9`, F3 the wait through a Quote pause `71feb70` (§6bd). **The candidate is cut after step 3** (AUD-1) |
| 4a | the telemetry path and the cuts (CON-8, CON-7) | [metrics plan](../completed/telemetry/console-metrics-and-telemetry-plan.md) §4, §5 | **built, 2026-09-30; review pending** (the planning agent): the benchmark `68ac8ff`, `32abcad`; the cuts `934ae78`; the telemetry path `e19503f`; handoff §6bf |
| 4 | the two depth metrics (FEED-12), the depth feed's health figures (FEED-13), and the delta record (PRE-9) | sockets plan §4, §5; FEED-13's plan | **built, 2026-09-30:** FEED-13 `d66b734` (§6bg); FEED-12 metric 1 `4289141` and metric 2 `0d975a2` (§6bj), metric 2 finished by the planning agent after the build agent's credits ran out; review pending; the first-book time on stage 2's card waits for step 4b; **PRE-9 partly built** (`f35bed2`, §6bq: the journalled sources and the gaps; the fill deltas wait for 4b's tables) |
| 4b | the console redesign (CON-5, CON-6, CON-9, CON-10) | [redesign plan](next/console-redesign-plan.md) | not started |
| 5 | exits to the entry's standard (EXT-6, EXT-7), partial exits, the shared quote poll (PRE-8) with the promotion quote (PRE-7) | [hedge-first plan](../completed/execution/hedge-first-entries-exits-and-open-box-tracking-plan.md) §3–§5; the quote plan §3, §4 | **built, 2026-09-30 and 2026-10-01, by the planning agent:** hedge-first exits and unwinds (`bd59e18`, §6bk), EXT-7 (`de3e3e0`, `1bb5875`, `e303056`; §6bl to §6bn), the pre-quote and PRE-8's poll (`13c830c`, §6bo), PRE-7 (`0005f90`, §6bp); review pending |
| 6 | Margin Sense's share and batches, the selector's minimum, F, the gap record (MRG-8 to MRG-10, UNI-4) | margin plan | MRG-8 and UNI-4 **built by the planning agent** (`6632dc1`, handoff §6bi), review pending; UNI-4's figure shown (`53c5be5`); MRG-9 and MRG-10 **built by the planning agent** (`5101c03`, handoff §6bs); **step 6 built**, review pending |
| 7 | the 20-level evaluation decides (EVAL-9 step 2), and the quote-before-orders switch (PRE-6, EVAL-9 step 3) | sockets plan §6; the quote plan §5 | step 2 **built, 2026-09-30, by the planning agent** (`387d4b0`, handoff §6bh; its Trade Controls switch `53c5be5`); PRE-6's switch **built** (`0c1e0cf`, §6br); review pending |
| 8 | housekeeping (ENT-8, ENT-10, REC-5, REC-6, CON-4), and retention with PostgreSQL records (REC-8, placed here by the operator 2026-09-30) | hedge-first plan §9 step 5; [retention plan](next/retention-and-postgres-records-plan.md) | **built** but REC-8's stdout capture and marks (§0a rows 97, 98): ENT-8, ENT-10, REC-5, REC-6, CON-4 (handoff §6bt), REC-8 (§6bu) |

Placed on 2026-09-29 (row 71): UPD-3 in step 1, FEED-13 in step 4, CON-5 as step 4b; EVAL-12 in
step 2. **Step 4a is built before step 4** (F1, operator 2026-09-30), so the depth metrics and
health figures are born on the telemetry path rather than moved onto it later. AUD-1 follows the last step the operator wants deployed.

## 21. Replaced

Decisions that no longer stand, with what replaced them. Kept so a stale reading can be recognised.

| was | replaced by | when |
| --- | --- | --- |
| §12b's "refuse every `Command`" when stopping | a drain (RUN-1) | 2026-09-23, `9643925` |
| the static IP assertion | removed; do not reinstate unasked | 2026-09-23, `93504e7` |
| margin keyed by prices, then by width class | exact box at the touch (MRG-2) | 2026-09-24 to 25, `51fd6e3`, `4d9fd17` |
| a box missing from the margin table passes the filter | an unmeasured box blocks (MRG-1) | 2026-09-25 |
| `immediate_partial_unwind` and time-gated settings | the poll and rewind shares (ENT-4) | 2026-09-25, `49850f2` |
| `--order-wire` and a hand-placed order | removed; the first live session is the capture | 2026-09-25, `1108fe0` |
| a margin pad starting at 120% | the pad at 100, the option kept | 2026-09-29 |
| an entry sent on Margin Sense's estimate when the exact margin fails | refused and held (MRG-4) | 2026-09-28, `7886cf8` |
| the `telegram_control` switch, master and spectator as Telegram modes | the website's mode (RUN-7) | 2026-09-26 |
| Margin Sense taking 18 of 20 calls | 16 of 20 (MRG-8) | 2026-09-29 |
| buy-first dispatch as the entry order | hedge-first (ENT-2), `dcbe600` | 2026-09-29, built 2026-09-30 |
| buy-first dispatch for exits and unwinds | hedge-first in every phase (EXT-6), `bd59e18` | 2026-09-30 |
| a MARKET drain for index options | a limit (ORD-1), `1f17775` | 2026-09-29, built 2026-09-30 |
| the order-update socket's lifetime tied to the watcher | always connected while live (UPD-3), once built | 2026-09-29 |
| the 20-level depth feed, stage 2, the promotion quote, the 20-level exit walk and the websocket switch (FEED-2 to FEED-13, FEED-18, EVAL-9, PRE-7) | the 5-level feed finds boxes and Dhan's quote decides every entry and exit (FEED-19) | 2026-10-01 |
| exits marked on the 5-level feed or the 20-level book | every mark and merit or manual exit on Dhan's quote poll (FEED-19) | 2026-10-01 |
| pinning runtimes to cores | priority (RT-1) | 2026-09-29, `9d2b206` |
| blue/green depth sockets | warm, sticky sockets with failover (FEED-5, FEED-9, FEED-10) | 2026-09-29 |
| two depth sockets during live trading | the budget of five (FEED-7) | 2026-09-29 |
| three depth sockets, always | two fixed, the rest dynamic within the free slots (FEED-7) | 2026-09-29 |
| spots on the main feed | spots by REST, riding the quote calls (FEED-16) | 2026-09-30 |
| a main-feed reconnect after 5 s, doubling to 300 s | immediate, with 1, 2, then 5 s only after a failed attempt, in market hours (FEED-14) | 2026-09-29 |
| reconnect the main feed anyway after 2 s if a depth socket will not confirm its close | never a sixth; the depth pool gives way, else the feed waits the window (row 70) | 2026-09-29 |
| warm sockets in step 4 | the base two warm, in step 1 (FEED-10) | 2026-09-29 |
| a 15:00 close | 15:10 entry stop, 15:20 close (CLK-3) | 2026-09-29 |
| the candidate cut after step 2, step 3 audited on its own before it deploys | the candidate includes step 3, audited with it at its final commit (AUD-1) | 2026-09-30 |
| an exit walk past five levels only while the 20-level book's first five levels agree with Dhan's quote (row 74) | the 20-level exit walk, a switch loaded off, on the 20-level book alone (EXT-7), `e303056` | 2026-10-01 |
| "if the 20-level book proves reliable, the quote gate and the quote polling of open boxes can go" (PRE-6, open) | the quote at promotion stays (PRE-7), the quote before orders goes only by a switch (PRE-6), on the evidence of the deltas (PRE-9) | 2026-10-01 |
| metric 2 as exact-match counts between the 20-level book and the quote | the delta record (PRE-9) | 2026-10-01 |

## 22. Facts that look wrong, and are not

Do not "fix" these.

- `TICK_SIZE` in Dhan's detailed master is in **paise**, while `STRIKE_PRICE` is in rupees.
  Converting the tick to rupees would silently round every limit to five rupees.
- STT on an option sale is 0.15% from 2026-04-01 (Finance Act 2026).
- `Event` is externally tagged, because serde's internally tagged enums and `flatten` cannot
  carry `i128`.
- Every entry, exit and unwind is hedge-first (ENT-2 `dcbe600`, EXT-6 `bd59e18`): its sells wait
  for every buy of the same attempt to fill. Buy-first now only orders legs sent together.
- `retry_percent` > `confirmation_poll_percent` > `rewind_percent` is required by validation.
- `averageTradedPrice` is a decimal, whatever Dhan's table says; `availabelBalance` is Dhan's own
  spelling.
- Dhan's depth packet header carries a sequence number Dhan labels "to be ignored".
- The 20-level book is live when both its sides have arrived on its **own depth socket's** connection, not in the main feed's generation (FEED-14, `4de65ec`, V1). A main-feed recovery leaves it live; its own socket's reconnect drops it until both sides arrive again.
