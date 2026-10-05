# The plan: open questions, the maths, and switch authority

**Restructured on 2026-09-29.** The master plan of 2026-09-22 designed the engine; most of it is
built, and what was decided along the way is locked in [decisions.md](decisions.md). This living
copy keeps only what still governs:
- **§0a:** the questions still open for the operator, with the conservative behaviour taken
  meanwhile;
- **§7:** the exact mathematical contract;
- **§12a** and **§12d:** switch authority, and the trade controls page as built;
- **§18:** the phase gates, which only the operator closes.

Everything else is in [the archived plan](../completed/history/master-plan-to-2026-09-29.md), word
for word, with its section and row numbers unchanged: the original design (§1–§6, §8–§11,
§13–§20), the switch analysis (§12b, §12c), and every answered §0a row. A reference to "plan §9" or
"row 27" resolves there. Where §7 below cites a section not in this file, it means the archive's.
The handoff wins where the two disagree, and [decisions.md](decisions.md) says what is decided.

## 0a. Open questions

**Questions are collected, not asked.** Work continues past an unknown by taking the conservative
reading, recording it here, and adding a row. Nothing in this list may silently become a default:
an unanswered question either has a safe behaviour that is written down, or it blocks the thing
that depends on it. This does not extend to anything that would place an order or move money.

**How rows are kept:** a new question takes the next number (the last used is 118, 2026-10-05;
rows 96 to 106 sat under §12a's table by mistake until that day; the build agent's
rows are 78 to 89 and the planning agent's start at 90, 2026-09-30; row 90 was answered the same
day as ENT-9; for steps 4a to 7 the build agent's rows are 91 to 119 and the planning agent's
start at 120). When the operator
answers, the decision goes into [decisions.md](decisions.md), citing the row's number, and the row
leaves this list. Rows answered before 2026-09-29 are in the archive; later ones live on in their
decision and in `git log`. Rows 70 (the main feed's reconnect), 71 (where UPD-3, FEED-13 and CON-5 go), 73 (boxes sharing a
strike) and 74 (exit walks past five levels) were answered on 2026-09-29; row 72 was not used.
Rows 93 (buy-first and the leg gap go in step 8, ENT-10), 94 (the cover's walk past five levels,
EXT-7) and 95 (no console ceiling on the cover, EXT-7) were answered on 2026-09-30.
Row 65's step 3 was answered on 2026-10-01: a switch, loaded on (PRE-6), with the quote at
promotion (PRE-7), one shared poll (PRE-8) and the delta record (PRE-9); the 20-level exit walk
became a switch loaded off with no match check (EXT-7, replacing row 74's answer).

| # | question | conservative behaviour meanwhile |
| --- | --- | --- |
| 1 | Is the rate card correct against a real contract note? **Partly checked against Dhan on 2026-09-29.** Dhan's pricing page confirms ₹20 per executed F&O order (charged too on options that expire, are exercised or are assigned), SEBI's 0.0001%, and GST at 18% on brokerage, transaction charges, SEBI's fee and IPFT, as the card has them. Its option-specific rows load behind a tab that is not in the page's source, so they could not be read. | Published rates are used and the console labels them unreconciled: 0.15% STT on sales, 0.03503% NSE transaction charge, 0.003% stamp duty on buys, 0.0005% IPFT. **Still open, with a way to close it:** Dhan's API has no rate table, but its Trade History returns what Dhan charged on each trade, head by head; the engine reconciles the card against it (row 69, docs/algos/box_arbitrage/completed/execution/session-close-and-charges-reconciliation-plan.md §3), so the first live trades close this row. |
| 4 | The four margin questions in §9 of the margin document. **Partly answered 2026-09-25:** the request keys are settled; the bucket stays an inferred Non-Trading; premium in `totalMargin` and linearity in width need live calls. | The rotating table runs on the answered keys, labelled unverified. |
| 5 | The §3 assumption table rows still marked Proposed. | Each stays a visible profile choice, never a hidden default. |
| 20 | "One box over the margin excludes its whole underlying": may it be the width form instead — the first width that does not fit excludes itself and every wider width of that underlying and direction, narrower ones stay? It needs margin to rise with width, which the margin document's linearity measurement settles. [Stage flow §3.2](../algos/box_arbitrage/completed/pipeline/stage-flow-pools-and-latency-universe.md) | Until the rotating table and that measurement exist, a box that does not fit skips only itself. |
| 22 | Is the margin calculator really a Non-Trading API (20 a second, no daily cap)? Dhan's support summary says so; the page was unreachable from the build container. | Paced as Non-Trading at background priority (8 a second), labelled `-unverified` at startup. |
| 23 | Are Telegram's limits 4,096 characters a message and 20 messages a minute to a group? The operator remembered "around 4,050". **Characters answered 2026-09-30:** 4,094 of visible text (REC-7). | 20 a minute, one a second; a burst is merged, long text split. [Telegram notices §5](../completed/telegram/telegram-notices.md) lists the live checks. |
| 31 | Retrying a leg that could not fill during an entry (operator, 2026-09-25; live-order-cycle §3a). How many attempts per leg, and which `omsErrorCode` / `ReasonDescription` values count as "could not fill"? Dhan does not document them. | Built as G4.6 in `f4feaff`: retry only while the recomputed net holds `execution.retry_percent` (90 in the operator's example) of the expected net, capped by `execution.retry_attempts`, with no default for either; only `EXPIRED`, unrequested `CANCELLED` and `DH-904` are retryable until a live capture lists the rejection codes; a network error or timeout is read over REST, never retried blind. |
| 32 | The Live Order Update socket's endpoint and login message. Nothing in the repository records them. | Built against `wss://api-order-update.dhan.co` with `{"LoginReq":{"MsgCode":42,"ClientId","Token"},"UserType":"SELF"}` and `Type: "order_alert"` messages, as Dhan's Python client uses them. The constant is `ORDER_STREAM_URL_UNVERIFIED`, and an open failure names it. Paper never opens the socket; postbacks and REST reads cover it until one live session confirms it. **Probed 2026-09-25 on algo_engine_2** with `--order-stream`: HTTP 101, the login sent, and the socket still open 15 s later with no message. The endpoint exists and did not refuse the session; the first live order's update is the proof. **Settled live 2026-09-25:** the first live box streamed `{"Data":{…},"Type":"order_alert"}` with camel-case keys (`orderNo`, `txnType`, `status`, …), not the documented capitals; the reader takes both. |
| 34 | Which `omsErrorDescription` / `ReasonDescription` texts mean "could not fill" and which mean a refusal? Dhan lists none. | Built from common exchange and RMS wording as `COULD_NOT_FILL_UNVERIFIED` and `REFUSED_UNVERIFIED`; a refusal outranks a fill phrase, and an unrecognised reason is read back, then rewinds. Adjust from the first live rejections. |
| 35 | Does the engine's book, or Dhan's data itself, differ from the exchange at the moment a box is detected? Probes on 2026-09-25 found Dhan's socket matching its REST quote at 4,730 contracts, and the engine's path reads correctly, yet live IOC orders did not fill at prices both showed. | Built on the conservative reading: every order is confirmed on Dhan's quote, an aborted entry refutes its unfilled legs, and unwinds escalate a tick per attempt. Settle it with a same-second comparison of a freshly detected box while entries are allowed. |
| 46 | `quotes::parse` now returns the books it could read, absent the ones Dhan left out or that are unusable, so a bad id refuses only the commands needing it (row 40, part E). Is refusing per command the right contract everywhere, or should some caller still fail whole? | Open, and untested elsewhere because the pre-trade stage is the only caller of `quotes::depths` today. A second consumer — an order-read path, or a monitor marking on Dhan rather than the feed — has to decide whether an absent book is a refusal or an error. **Narrowed 2026-09-28** in `97d0d42`: `parse` now keeps **why** each contract was unusable, and `Quotes::why_not` tells a crossed or unusable book ("Dhan's book for 96649 is out of price order") from one Dhan left out, so whoever answers this has the cause to decide on rather than a single silent absence. |
| 57 | Is the 20-level feed truly tick by tick? Dhan says "streamed real-time" and "sent … in real-time as the market moves", but not "tick-by-tick" as it does for the main feed. | Open. **Metric 1** answers it (decided 2026-09-29, row 64; docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §4.1): updates a second, touch changes, touches missed each way, and the depth feed's lead, per contract on both feeds. Dhan labels the depth header's sequence "to be ignored", so it cannot count gaps. |
| 58 | Does the order-update socket count toward Dhan's five websockets, alongside the main feed and the depth connections? | Open. The engine caps depth connections at 3 and sheds one on any 805 (docs/algos/box_arbitrage/completed/depth/twenty-level-depth-and-core-split-plan.md §3). **Found 2026-09-29:** the order-update socket is open during live trading, so if it counts, live trading holds five sockets with no spare. Row 63 counts it (answered). The depth probe, approved on 2026-09-29 (row 66, docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §7), answers this with the engine stopped. |
| 66 | Does Dhan close a depth socket that carries nothing, and does it send a contract's book at once on subscribe? ~~And should a credential-using `--depth-probe`, run by the operator with the engine stopped, answer these and row 58?~~ **The probe was approved on 2026-09-29.** | Open until the probe runs (docs/algos/box_arbitrage/next/twenty-level-sockets-metrics-and-trust-plan.md §7). It also checks that row 63's budget holds for a minute with no 805. Warm sockets keep one contract subscribed only if Dhan closes an empty socket. |
| 75 | After the dead-unwind alert (EXT-5), should it repeat while the residual is still held, for example every further 5 attempts or every few minutes? | Open. **Conservative meanwhile (`7f996f5`):** one alert at the 5th failed attempt and none after; the unwinding never stops, and the box stays on Trade Telemetry. The count is the box's own, so a later residual on the same box (ENT-7's late fill) continues it rather than starting again. |
| 76 | The spots are due once `selector.refresh_ms` has passed since they last **arrived**, and the selector checks on the same interval, so when only the selector's own call carries them it fetches every second tick and the REST store's age runs up to two intervals. Should "due" count from the tick instead, or the store's age be bounded to one interval? (FEED-16, `01c2883`) | As built: due from the last arrival. Any riding quote call refreshes the spots sooner, and the console shows the store's age ("oldest spot" on the selector node, `feed.market_data.spot_quotes`). |
| 77 | With `selector.refresh_ms` under Dhan's 1.2 s quote window, the selector's own spot call is due at every free window, so an order confirmation that arrives just after one waits up to 1.2 s for the Quote bucket. Should the spot call yield further, or wait for the selector's minimum (UNI-4)? (FEED-16, `01c2883`) | The spot call runs at `Priority::Spare`, always served after any confirmation already waiting; the selector's minimum interval (UNI-4, step 6) will bound how often it is due. |
| 78 | PRE-5 took broker updates off the pre-trade stage (`f0af385`). `Verify` (the poll share's status read), `Rewind`, and the operator's exit and unwind requests need no quote either, yet still wait behind a batch's quote and margin calls, up to 9 s, and a full 32-slot line drops them. Should they bypass the stage too? | As built: they keep the command line and its ticket order, so the watcher's in-flight ledger stays exact; only broker updates bypass. |
| 79 | `BoxState::NeedsIntervention` is the state every residual is unwound from, and the engine unwinds such boxes itself (ENT-3, EVAL-10, and since `4ba7762` ENT-7's late fill), yet its label, "needs_intervention", reads on the console as a call for the operator. Rename it, for example to "awaiting unwind"? | As built: the name stays; a late fill writes no `Intervention` record and sends no notice, so ENT-7's "no flag" holds. |
| 80 | A fill Dhan reports after the book has ended the order has two shapes the book cannot see: on an unwind attempt already closed (`finish_unwind` drops its legs), and on an entry order a retry replaced (the leg takes the new order's identity). Both match no leg. Should they be treated as ENT-7 treats a fill after a flat abort, a residual unwound at once? (`4ba7762`) | As built: they count as unmatched updates (`broker_updates_unmatched`) and change nothing. |
| 81 | With `multiple_per_underlying` on, the opportunity table still shows one row per underlying, its best qualifying box, with the status of that underlying's proposals, though several may be proposed. Should it show a row per proposed box? (EVAL-12, `4d1461d`; the plan let the build choose) | As built: one row per underlying; every proposal still reaches the pre-trade stage, and `watcher.duplicate_pair_taken` counts the pairs held back. |
| 82 | The loss fail-safe (ENT-6 decisions 2 and 3) measures the cost of unwinding the filled legs at the feed's touch, so the spread the fills just paid and the charges both ways count toward the 1× limit before the market moves at all: ₹831.67 of the walkthrough box's ₹1,190.21 expected net. A box whose quantity times one tick nears its expected net trips on its first pass; plan §9.2's YESBANK 22/23, 31,100 units, loses ₹1,555 to one ₹0.05 tick against a ₹1,139.53 expected net. Should the limit leave out the spread already paid, measuring the adverse move since the fill (plan §9.2, item 2)? (handoff §6bc) | As decided: the cost of unwinding now, more than 1× the expected net, rewinds at once. Such a box rewinds rather than retries, which realises the spread and the charges rather than holding a partial box. |
| 83 | A retry now waits out a Quote pause (ENT-6 decision 8), and nothing bounds how many pauses in a row it waits through: each one is waited out and the same round asked for again, while the partial box is held. Should a retry rewind after some number of pauses, or some time held? (handoff §6bd) | As built: it waits through every pause; the fail-safe watches the fills on every pass, and a drain or the entry's close-by rewinds it, so it never outlives the day. |
| 91 | `evaluation.sequence`, the number of the last snapshot captured, is published and read by nobody, and CON-7's 24 cuts did not name it: the plan's inventory counted eleven capture statistics and left it out. The watcher's `last_sequence`, which the engine report shows, says the same thing a pass later. Drop it with the other capture statistics? (step 4a) | As decided: only the 24 named fields go. It stays, written once a capture, and after CON-8 as one relaxed store on the telemetry path rather than through the console's lock. |
| 92 | FEED-12's metric 2 walks an entry the touch arm authorised with no pad, since such an order carries `Pricing::Touch` and no pad of its own, while the watcher's depth arm pads by `depth_pad_percent`. Should the verdict use the profile's pad for every entry instead? (`0d975a2`) | As built: the order's own pricing; the operator's profile authorises on the depth arm, so its entries are walked with their pad. |
| 96 | An idle poll call (PRE-8) takes the quote window like any call, so a command that arrives just after one waits up to one window (1.2 s) it would not have waited before. Should an idle call yield, for example by skipping a window after a command or running at a lower pacer priority? (`13c830c`) | As built: an idle call is made only while legs are carried (the pre-quote set, or promotions once PRE-7 is built), at the same priority as a command; with neither, nothing changes from before. |
| 97 | REC-8 counts the engine's own stdout and stderr lines as logs for PostgreSQL. Capturing them needs the process's output redirected through a pipe the engine reads; Docker's json-file log keeps them meanwhile. Build it, and how? (REC-8, handoff §6bu) | Not built: the tables, writers and prune came first, as the handover allowed. Docker's log (5 files of 10 MB) stays the only copy. |
| 98 | REC-8's per-box figures include "its marks while open". Marks are computed each pass and never journalled, so the collector cannot project them. Journal a mark per box at some interval, or keep the figures to what the journal holds? (handoff §6bu) | As built: `box_figures` holds the stage times, entry slippage, sources and margin estimate, all from the journal; no marks. |
| 99 | The charge check is stored one row per day with its heads (as JSON), not per order: the check compares heads over the day's orders, not order by order. Is per day enough? (handoff §6bu) | As built: one row per day, upserted when a later check of the same day differs. |
| 100 | MRG-8's 16 of 20 Non-trading calls drew 21 HTTP 429s in 15 minutes on 2026-10-01: Dhan refuses 16 margin calculator calls sent together even though no second held more than 20. Margin Sense is back to 8 a second, spaced evenly. Raise it again, and how far, once a session shows how many a second Dhan takes when they are spread? (handoff §6bv) | As built: 8, spaced 125 ms apart, the figure that drew no 429 from 2026-09-28 to 09-30. A full sweep of 1,294 boxes takes about 3 minutes. |
| 101 | The operator is weighing retiring the 20-level depth code (sockets, stage 2, promotion, the 20-level exit walk and their metrics) because only Dhan's quote has proved reliable, and running a second Dhan account for the quote, Margin Sense and selector calls so the two share the REST limits, with one account trading. Retire it, and build the second account? (FEED-18, handoff §6ce) | As built: the 20-level code stays behind `watcher.twenty_level_feed`, off by the operator's switch; one account. |
| 102 | The helper account needs its own Dhan API key and secret (`HELPER_DHAN_API_KEY`, `HELPER_DHAN_API_SECRET`) beside the three login values, because Dhan's consent flow runs per API key, and that key must register the same redirect URL. It also needs Dhan's Data API subscription, or its quotes are refused. Confirm the helper's Margin Sense estimates match the trading account's for the same box (the estimate asks for the box alone, so they should). (ACC-1, handoff §6ch) | As built: six helper variables; a helper Dhan denies (401, 403, DH-901 to DH-903) on a quote, a spot call or an estimate is withdrawn until it logs in again, and every call returns to the trading account; any other failure fails that call only (handoff §6cj). |
| 103 | A cover now waits for its long to fill in full (ENT-11): hedging each partial fill at once, and shrinking a box to what filled, both need each dispatch to journal its own quantity, which changes replay, recovery and the collector. Build it? (cover-led plan §6, handoff §6ck) | As built: a sell goes for its whole remaining quantity once its long has filled in full; a partial fill's remainder is retried, re-quoted, then finished or unwound. |
| 104 | ENT-15 keeps two legs of one strike from being in flight together, as the operator asked. The cover rule alone already forbids every naked short and synthetic future, so the strike rule only adds a round trip in some partial entries and unwinds (an unwind of three legs takes three rounds instead of two). Keep it? (handoff §6ck) | As built: kept. |
| 105 | ~~`execution.requote_attempts` is new and unset in the saved profile, which means no re-quote.~~ **Answered by the operator, 2026-10-02:** re-quote after every cycle of retries, the price fixed within a cycle, with no count; the field is removed (ENT-13), and the order windows bound the loop (ORD-9). | As built: re-quotes repeat while the gate holds. |
| 106 | A failing unwind is sent again as soon as its previous attempt ends, paced only by the quote calls (0.6 to 1.2 s), each attempt one tick deeper (EXT-4, EXT-5). A box whose IOC unwinds kept missing for minutes could fill Dhan's minute (250) and hour (1,000) order windows, and the engine's meter would then make every other box's orders wait. Unlikely (a leg with no bid cannot be priced, so nothing is sent; each attempt walks deeper), but it would starve exits. Space a box's attempts after the fifth failure, when EXT-5 alerts? (bug hunt 2026-10-02, handoff §6co) | As built: no spacing. |
| 108 | **What an algorithm's switch does when turned off** (ALG-4): only hide its two pages, or also stop it? And may it be turned off while it holds positions? | Off stops the algorithm's new entries and keeps closing what it holds, as `engine run` off does (RUN-2); its pages stay until it is flat and only then leave the navigation; it never abandons a position. Box arbitrage starts on, every new algorithm off. Collection plan §4. |
| 109 | **Live trading and the kill switch:** one for the engine, as now, or one per algorithm? The same for engine run, auto start and the day's close. | One of each for the engine, as today (SAF-1, RUN-6): Live Trading applies to every algorithm switched on, an algorithm whose live path is not built refuses live and stays paper with its state saying so, and kill halts every algorithm. |
| 110 | **How Dhan's limits are split between algorithms:** each REST category (Order 10/s, Data 5/s, Quote 1/s, Non-trading 20/s, PACE-1, with the helper account for quote and Non-trading, ACC-1), the Option Chain API's one unique request every 3 s, and the five websockets. | Box arbitrage keeps every share it has; another algorithm runs on what is left and is refused rather than take from it; nothing raises a limit; one main feed and one order-update socket serve every algorithm. Collection plan §5. |
| 111 | **Money on one account:** how the margin is divided between algorithms, and whether each keeps its own budget or the account margin (MRG-11, MRG-13) is shared. | Each algorithm has its own budget in its profile with no default (SAF-6) and admits nothing without one; **at most one algorithm trades live at a time** until this and row 110 are answered. |
| 112 | **May two algorithms hold the same contract?** Dhan nets positions per contract and product, so the broker's position no longer says whose it is. | No: an entry on a contract another algorithm holds or has in flight is refused, and says why. Every order's `correlationId` starts with its algorithm's tag, so order updates reach their owner. |
| 113 | **The joined subscription:** when every switched-on algorithm's list (ALG-3) does not fit the one main feed (5,000 instruments, FEED-15, FEED-17), which list gives way? | Box arbitrage's list goes first, as today; the next algorithm subscribes only into the room left and reports what it left out. |
| 114 | **What IV blast trades** (ALG-5): strategy one of the old project (sell the ATM straddle after 09:16, each leg out at 1.25× or 0.25× its sale price, or at 15:00), the dataset builder's simulation (entry 09:30 to 14:00 while IV is calm, 16 exit rules), or something new; on which underlyings and expiries, at what size, with which entry stop and close-by. | Nothing of IV blast is built past the engine's pieces until the operator writes its rules; when built it runs in paper first. [Origin](../algos/iv_blast/origin-fintech-kalinga-v2.md) §2, §3. |
| 115 | **Naked shorts:** a short straddle sells two options with nothing covering them, which box arbitrage's cover rule (ENT-11) forbids. Does IV blast sell naked, or buy wings (an iron butterfly)? | The cover rule stays box arbitrage's and is not weakened; IV blast places no uncovered short until the operator decides. |
| 116 | **Machine learning:** does IV blast use a model (the old project's labelled datasets, the HyperNEAT its builder was named for), where is it trained, and how does the engine run it? | Out of scope until decided: the rules come first. The old datasets stay in the old repository's history (`303bec8a`), not copied. |
| 117 | **The old project's data:** 18,486 NSE snapshots (258 MB) and 153 MB of Parquet exports. Brought into this repository, kept on the hosts under `data/`, or left where they are? | Left where they are and read by path when a backtest needs them; never committed here. |
| 118 | **Split the living authorities per algorithm?** decisions.md, the handoff and the plan hold the engine's, the Dhan library's and box arbitrage's together. | They stay project-wide in `docs/plans/` (ALG-6 grouped everything else): their paths are cited by `CLAUDE.md`, the Kiro steering, commit bodies and the archived history, and decisions stay in one locked place with a prefix per algorithm. |

## 7. Exact mathematical contract

This section is the implementation authority for the new engine's arithmetic.
It follows the reference entry/exit logic while generalizing touch pricing to depth
and obeying the user's expected-net-only entry instruction.

### 7.1 Roles, quantity, depth totals

Let K1 < K2, W = K2 − K1, direction d = +1 long or −1 short. All four contracts must
share underlying, expiry, and compatible lot/multiplier/settlement metadata.
Q = checked(lot multiplier × contract lot size) units for each leg.

| Role | Long entry | Short entry |
| --- | --- | --- |
| K1 call | Buy asks | Sell bids |
| K2 call | Sell bids | Buy asks |
| K2 put | Buy asks | Sell bids |
| K1 put | Sell bids | Buy asks |

Do not label roles permanently ITM/OTM; spot may move relative to either strike.
For a side with ordered prices p[l] and available quantities q[l], consume
`a[l] = min(q[l], Q − sum(previous a))` for l=1..5. Total T = sum(a[l] × p[l]).
Success requires sum(a)=Q; no extrapolation beyond L5. Skip explicitly unavailable
levels; malformed ordering/invalid prices must be handled explicitly, not trusted.
Buys use ascending asks, sells descending bids. Order count is not quantity.

**LANDED (`5f1b416`), at the decoder rather than here.** A Full packet whose present bids
stop descending or present asks stop ascending is refused before it reaches retained state
and counted as `depth_unordered`; absent levels carry the previous present price forward and
never read as a violation. The walk may therefore assume ordering, and a contract with a
corrupt book keeps its prior one and ages out of liveness rather than being priced wrongly.
Invalid prices were already `None` rather than a sentinel zero.

Compute and cache for each contract/Q: buy total, sell total, sufficiency, level
allocations, last consumed price, and quantity headroom inside proposed limits.
Calculate each side once per snapshot or keyed book-revision/Q combination.

Each leg may use a different number of levels. Limit price is not VWAP: buy maximum
and sell minimum are derived from the worst permitted consumed price, with valid
tick rounding. A policy may authorize extra chase ticks, but no hidden allowance.

### 7.2 Entry gate — expected net only

All monetary symbols below are total box amounts, not per-unit values:

```text
D = sum(entry BUY depth totals) − sum(entry SELL depth totals)
G = d × W × Q − D

N_detected = G − F_entry_est − F_exit_est
               − S_entry_extra − S_exit_extra − B

profitability_pass = N_detected >= EntryGate
```

G is gross edge; N_detected is expected net edge. **A large G never authorizes an
entry when N_detected is below EntryGate. Equality at the expected-net gate passes.**
Missing fees or incomplete prices produce unavailable economics, not zero costs.
Validity, margin, permissions, and duplicate controls are additional requirements.
Do not port the old independent ₹1,200 gross prefilter or legacy second net threshold.

That prohibition is not because the prefilter is sloppy. The reference defends it as a
safe lower bound, and its own comment is convincing: the real gate needs
`requiredNetProfit + charges + executionCost + buffer` of gross, which is strictly more
than the prefilter, so the prefilter cannot discard a box that would have qualified. The
argument holds only while `minGrossEdge <= requiredNetProfit`, and nothing enforces that.
Both default to ₹1,200, so it sits exactly on the boundary. Raise the prefilter above the
net gate and it begins discarding boxes that would have passed, leaving
`reject: "below_gross_prefilter"` as the only trace. A derived bound is safe; a configured
constant that happens to sit below the gate is safe only by convention, and conventions
are not checked at three in the afternoon. That is the distinction §8 draws between a
proven optimistic bound and an arbitrary threshold, and it is why this gate is dropped
rather than tuned.

F_entry_est prices proposed entry orders locally. For reference-compatible initial
F_exit_est, reverse transaction sides at the same proposed entry prices/quantities;
this is an estimate, not a claim about future exit prices. Retain its model/version.
Walking depth is already in D. S_entry_extra/S_exit_extra budget deterioration beyond
the priced observation. Never charge depth impact again as the same slippage.

Reference arithmetic fixture (not recommended settings): G=₹2,362.50, entry fees=₹176,
exit estimate=₹248, entry allowance=₹250, exit allowance=₹250, buffer=₹150:
N_detected=₹1,288.50; gate ₹1,200 passes. Change fees/budgets so net falls below
₹1,200 and it must fail despite unchanged positive gross edge.

After confirmed full entry:

```text
D_filled = sum(actual BUY entry totals) − sum(actual SELL entry totals)
G_entry = d × W × Q − D_filled
N_entry = G_entry − F_entry_incurred − F_exit_est_after_fill − S_exit_extra − B
```

Remove S_entry_extra because actual entry deterioration is already in D_filled.
Keep N_detected and N_entry separately; store G_entry separately as well. Executioner
performs the same net test during admission/repricing and calculates post-fill net.
If fills invalidate the policy, retain the actual exposure and enter explicit
recovery/unwind; never retroactively claim an executed order did not happen.

### 7.3 Exit logic — preserve exact reference conditions and priority

For a fully established equal-Q box, walk opposite sides at current depth:

```text
X = sum(closing SELL totals) − sum(closing BUY totals)
P_gross = X − D_filled
P_net = P_gross − F_entry_incurred − F_exit_current_est
P_realisable = P_net − S_exit_extra

R = d × W × Q − X                         (remaining gross edge)
C = G_entry − R = P_gross                 (captured gross edge)
capture_ratio = C / abs(G_entry)          (undefined if G_entry = 0)
T = max(convergence_floor, convergence_fraction × N_entry)
P_target = profit_capture_fraction × N_entry
floorNet = P_realisable by default; P_net only if explicit policy selects it
```

Use the stored fill-based N_entry for T and P_target; never substitute G_entry or
the latest changing hypothetical entry result. Snapshot the applicable current exit
policy revision for each evaluation. Entry economics remain immutable.

| Priority | Reason | Conditions |
| --- | --- | --- |
| 1 | EDGE_CONVERGED | P_net > 0 AND floorNet >= minimum_exit_net AND R <= T. |
| 2 | PROFIT_CAPTURE | P_net > 0 AND floorNet >= minimum_exit_net AND (floorNet >= P_target OR capture_ratio >= minimum_capture_fraction). |
| 3 | EXPIRY_SAFETY | No normal rule fires and configured expiry safety window is active. Profit may be negative. |
| Explicit command | MANUAL / KILL / scheduled mandatory close | Bypass normal profit rules; preserve quantity, identity, and executable-price/recovery checks. |

The capture alternatives are **OR**, not AND. A passing profit floor alone is not
an exit. Convergence alone with negative net is not a stop-loss rule. Do not clamp
capture ratio to [0,1]. Compare rational ratios via checked cross multiplication
without display rounding; this intentionally avoids the historical rounded-ratio
decision boundary and must have boundary tests.

Regression examples from the reference: G_entry=₹2,000, N_entry=₹1,200,
round-trip estimated charges=₹300, exit allowance=₹250, T=₹240, P_target=₹900,
minimum_exit_net=₹600, minimum_capture=75%.
R=₹800 => C=₹1,200, P_net=₹900, P_realisable=₹650: HOLD.
R=₹500 => C=₹1,500, P_net=₹1,200, P_realisable=₹950: PROFIT_CAPTURE.
R=₹200 => C=₹1,800, P_net=₹1,500, P_realisable=₹1,250: EDGE_CONVERGED.
Expiry fallback can act when the normal floor fails; an existing normal reason
retains priority. Manual/risk exit is not blocked merely for expected loss.

Actual completed exit P&L is actual closing cashflow − actual entry cashflow − all
incurred entry/exit fees. Do not deduct safety buffer or hypothetical slippage again.
Each partial exit tracks its exact remaining quantities and prior realised cashflow.
Closed legs contribute no future mark/fee estimate. Unequal residuals use a residual
position calculation and recovery policy, not the complete-box convergence formulas.
Unknown marks remain unknown, not zero P&L. Aggregate day results include aborts and
all unwind attempts; do not reproduce the historical omission from headline P&L.

W is the expiry payoff reference for compatible contracts, not guaranteed immediate
profit. The normal monitor closes against actual reverse-side depth. Financing,
holding period, settlement/exercise costs, and product constraints require explicit
policy if holding beyond the intraday window. Do not silently discount W or substitute
a different valuation model into the user's entry formula; model changes need approval.

### 7.4 Local charges

Implement a synchronous, versioned Dhan rate card using rational integer rates and
explicit rounding. Fee heads: brokerage, sell-side STT, exchange/IPFT, SEBI, buy-side
stamp duty, GST on the appropriate charge base. Pin the charge version on each decision.
Verify current rates and rounding with Dhan/NSE evidence before live enablement;
historical Dhan 0.1% versus Zerodha 0.15% STT defaults are not current tariff authority.

**Rates are operator-editable and live in the profile. Built 2026-09-23.**

The note above about "Dhan 0.1% versus Zerodha 0.15%" read as a dispute between two
brokers and was in fact a dispute between two dates. STT on an option sale was 0.0625%
to 2024-09-30, 0.10% to 2026-03-31, and **0.15% from 2026-04-01** under the Finance Act
2026, charged on premium turnover and payable by the seller. The card carried 0.10% while
its own version string read `2026-04-01` — correctly labelled, wrongly valued, which is
the hardest kind of error to see. The corrected rate moves the walkthrough's realised
result from ₹1,723.01 to ₹1,676.01 on identical fills: forty-seven rupees that were never
ours, on one box.

That is why these rates no longer live in the binary. They move by government circular,
not by anything this engine does, so they sit in the profile as `Tariffs` and change by
edit and Apply rather than by deploy. They are stored as **micro-percent** — percent x
1,000,000 — because every source prints a percentage and an operator transcribing a
circular should type what the page says.

**The version is now derived, not written.** A hand-written label was honest while the
rates were a constant and became a lie the moment they could be edited: it would have gone
on every trade regardless of what was charged. `RateCardVersion` is a fingerprint of the
values, so changing any rate changes the version, and no journal record can claim a card
it was not priced with. `RateCard::of` is the only constructor, so the two cannot drift.

**Phase 0's tariff row is not closed.** These are the *published* rates, which is a
stronger source than the guesses they replace and still not a priced fill. A contract note
is the only thing that catches a head nobody modelled, and the console says which of the
two it is holding rather than letting the reader assume.

Charge per actual order boundary. Multiple fills of one order do not each incur a
new flat brokerage; additional replacement/unwind orders may. Slicing changes order
count and fees: never price a sliced order as one order without a documented rule.
Cache entry and reverse-side estimated exit fees for each leg plan where valid;
reversed-side exit estimate is not automatically equal to entry fees.

Live fee reconciliation belongs outside Watcher. Preserve the original estimate and
append actual/reconciled values without rewriting the decision evidence.

## 12. Switches

### 12a. Switch authority — the resolution order and who may override whom

Added 2026-09-23. This supersedes any earlier text that implies a switch is advisory, and
it is the specification for two new controls as well as a correction to three existing ones.

**The order. First match wins, evaluated top down.**

| | condition | result |
| --- | --- | --- |
| 1 | `Kill` engaged | halted. Nothing cycles, nothing dispatches, every switch below is irrelevant |
| 2 | outside `09:15–15:30` on a trading day | idle. The engine does not run and `EngineRun` cannot be set |
| 3 | `EngineRun` on | the engine runs |
| 4 | `EngineRun` off | idle |

`LiveTrading` appears nowhere in that table on purpose. It never decides whether the engine
runs, only whether the orders it places are real. It is subordinate to all four rows.

**`EngineRun` is the engine's run-state, not an override above it.**

This is the part most likely to be built wrong. `EngineRun` is not a manual flag consulted
alongside some separate notion of whether the engine is running — it *is* that notion. The
console reads engine state by reading this switch, and setting it is how the engine is
started or stopped. There is exactly one value.

**`EngineAutoStart` is edge-triggered, and it writes `EngineRun`.**

It fires twice a trading day and does nothing in between:

- at `MARKET_OPENS_AT` (09:15) on a trading day, it sets `EngineRun` on
- at `MARKET_CLOSES_AT` (15:30), it sets `EngineRun` off

That is the whole of its behaviour. It does not hold `EngineRun` at a value, does not
re-assert it, and does not watch it. The consequences are all intended:

- An operator who turns `EngineRun` off at 11:00 stays off for the rest of the day. Auto
  start already fired at 09:15 and will not fire again until tomorrow.
- An operator who turns `EngineRun` on at 11:00 with auto start off runs until 15:30.
- 15:30 turns `EngineRun` off whoever set it, so a manual start is a today-only decision
  and cannot latch into tomorrow. There is no expiry rule to write because the close does
  the work.

**`EngineRun` is locked outside market hours**, through the existing `locked()` and
`availability()` machinery, with a reason naming the session window. A switch that can be
set to a state it cannot act on is a switch that lies; refusing is better than accepting
and ignoring. Non-trading days lock it for the whole day.

**One value, two views.** `EngineRun` and `LiveTrading` both appear on the master control
page and on the trade control page. They are the same `Settings` field rendered twice,
posting to the same `/api/control/{switch}`, re-rendering from the same SSE state — not a
second boolean that means the same thing. Two booleans will disagree, and on the day they
do, neither page tells the truth.

§12b (the switches' audit of 2026-09-23) and §12c (the questions it raised, all answered) are in
the archive; the run state they settled is decided in [decisions.md](decisions.md) §14.

### 12d. The trade controls page, as built

`ui/src/pages/TradeControls.tsx`, with the controls in `panels/controls/` and one
draft in `stores/profile.ts`. The §12 table above is the contract; what follows is what
building it settled.

**The three states are held apart in the store, not in each panel.** A profile is a
*draft* on screen, a *saved* immutable revision, and an *active* revision the engine is
evaluating — routinely all different. Two rules fall out and are enforced in the store
rather than by convention: a dirty draft cannot be applied, because Apply names an exact
saved revision and would otherwise activate something the operator is not looking at; and
switching profiles is blocked while edits are unsaved rather than discarding them.

**Nothing subscribing to the stream may write the draft.** The snapshot arrives several
times a second. The profile is read once, when the active name first becomes known, and
never re-read. There is a test that pushes a fresh snapshot mid-edit and asserts the draft
survives it.

**A control that is not built says so instead of disappearing.** `multiple_per_underlying`,
`account_margin` and a `MARKET` entry are all rendered, disabled, carrying the reason.
Hiding them would make the console disagree with the profile schema, which still has to
refuse them.

**Two defects the tests found, both worth recording because neither is obvious:**

- *A controlled input bound to a parsed value cannot be typed into.* Every numeric field
  rejects what it cannot parse, so an empty box re-renders as the old number and the next
  keystroke lands inside it: clearing `0.15` and typing `0.2` yields `0.152`. Half the
  intermediate states of a decimal — `0.`, `0.0`, empty — are unparseable and all are on
  the way somewhere legitimate. `TypedInput` holds the typed text and commits the parsed
  value as it parses, resyncing only when the value changes from outside.
- *A zustand selector ending in `?? []` renders forever.* The fallback allocates a new
  array per call, reference equality reads it as a change, and the component re-renders
  without end. Select the field and default outside the selector.

**The right-hand column is live evaluation, not the pipeline flowchart.** §13 asks for
the engine flow beside the controls. The flowchart on the master page is a 1880-wide SVG
of the boot sequence, and squeezing it into half a column would say nothing about what a
setting does. What belongs beside a control is the admission it governs: both arms'
counts with the authorising one marked, the budget and what is committed against it, and
the proposals and exit signals of the last pass with the rate card each was priced
against. Change the entry gate, watch what qualifies.

Every number in that panel is the engine's, read from the snapshot, never computed from
the draft. The draft is what *would* apply; those are the admissions the *active*
revision is making. An operator comparing the two is the reason the page has both.

**Built 2026-09-24: the run switches, the execution book, and the E2E.** The page is now
two explicit columns — the Run switches and every profile group on the left, live evaluation
and the execution book on the right — and stacks at 900px with the controls first.
`EngineRun`, `EngineAutoStart` and `LiveTrading` render through the same `SwitchList` as the
master page, which is the §12a rule made structural rather than conventional.

`npm run e2e` boots the real binary in a temp home with no credentials and drives Save to
Apply in a browser, then kills and restarts the engine and requires the console to follow the
new stream without a reload while a typed draft survives. It also measures both viewports and
reduced motion, and that the engine flow draws its nine nodes. It found four defects no unit test could: execution lists frozen at recovery,
a top bar wider than a phone, an `@import` a browser would ignore, and live evaluation denying
an active revision because the Watcher had never reported. The handoff's §6a lists what the
run does not cover — chiefly a feed reconnect, which needs credentials.

## 18. Implementation phases and acceptance gates

| Phase | Deliverables | Acceptance before proceeding |
| --- | --- | --- |
| 0. Rebaseline/contracts — **PARTIAL (`5f1b416`)** | Read current code/docs, resolve assumption table, record API/tariff metadata evidence. Done: instrument metadata evidence recorded and the data-integrity faults found by the audit closed. Outstanding: the §3 assumption table is unresolved, tariff rates are unverified, and no broker round trip has been timed. | No hidden gross gate; units, exits, controls and lifecycle contract agreed; unchanged existing tests pass. |
| 1. Money/depth/math | Typed fixed-point helpers, depth side summaries, slow box oracle, net-only entry and exact exit predicates, versioned fees. | Golden/property tests pass; no API capability in evaluator dependencies. |
| 2. Snapshot/Selector | Coherent compact snapshots, dynamic windows/pair indices, generations, open-position subscription retention. | Concurrent feed update cannot change active snapshot; bounded memory; no age-only rejection. |
| 3. Watcher | 50 ms latest-snapshot evaluation, shared side costs, fixed lots, position monitoring, diagnostics. | Optimized output equals oracle; overrun skips backlog; release benchmark recorded. |
| 4. Profiles/Margin | Save/Reset/Apply revision semantics, local budget, asynchronous margin cache and eligibility. | No REST in Watcher; unknown margin blocks new admission; concurrent reservations consistent. |
| 5. Durable paper execution | Intent journal/replay, reducer, duplicate/quantity ownership, realistic paper fills, all outcome accounting. | Crash and partial-fill scenarios replay; paper cannot call live placement. |
| 6. Dhan adapter/recovery | Typed requests, rate scheduler, validated updates, unknown-order reconciliation, buy-first/validity policies, delta analysis. | Mocked full lifecycle including races passes; static-IP/product/tariff/API prerequisites verified. |
| 7. Runtime console — **handoff items built (2026-09-24); gate is the operator's** | Two-column controls + graph, all dependencies, honest readiness, exact economics labels, detail panels. Done: the trade controls page, every profile group editable, draft/saved/active held apart, Save/Reset/Apply, statutory charges, live evaluation, the run switches on both pages, the execution book with unwind, and `npm run e2e` (17 checks). Added on the operator's instruction: the live runtime flowchart with per-node detail (`fd72213`) and a Trade Telemetry page (`53ffed6`). | Save→Apply and reconnect E2E; no fabricated live values; reduced-motion/responsive checks. |
| 8. Collector/session integration — **built 2026-09-24; gate is the operator's** | PostgreSQL projections, Telegram outbox, kill/drain/session/reset ownership, recovery at boot. Done: `0002_execution` and an idempotent projection swept per day, a durable-cursor Telegram outbox, boxes carried across the reset instead of dropped (`782a43b`), and recovery plus a Collector sweep at boot. Verified against a real PostgreSQL through an outage. | Outages don't lose outcomes; no unfinished state deleted at feed close/reset. |
| 9. End-to-end qualification | Load/replay on deployment-class CPU, final maths review, failure matrix and docs. | All acceptance checks pass; performance evidence attached; live enablement remains a separate explicit action. |

Frontend shells can proceed alongside pure maths once contracts stabilize; live controls
remain unavailable until backend capability exists. Recovery and durable paper work
must precede any live execution. No implementation step authorizes an actual trade or
deployment merely because its code compiles.
