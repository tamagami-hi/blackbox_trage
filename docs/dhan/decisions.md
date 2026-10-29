# The Dhan library: decisions in force

**The library's own decisions: its sockets, its REST pacing, its order wire and its token.** Moved out of [the engine's decisions](../plans/decisions.md) on 2026-10-08
(ALG-2, ALG-6) with every row's id and section number unchanged; that file holds how decisions are
kept (only the operator decides; status; the operator's values), the map of every group's file,
and §20 (the build order), §21 (replaced) and §22 (facts that look wrong). Rows here that ride on
box arbitrage's use of Dhan (the band, the quote's authority; the retired depth feed's rows are in
decisions §21) are in [its file](../algos/box_arbitrage/decisions.md).

## 2. The trading day and the clock

| id | decision | since | status |
| --- | --- | --- | --- |
| CLK-4 | `DHAN_INTRADAY_SQUARE_OFF_MINUTE` moves from 15:18 to 15:25, Dhan's documented time. | row 33 | in force (`b79a892`) |

## 4. Market data: the main feed and its sockets

| id | decision | since | status |
| --- | --- | --- | --- |
| FEED-14 | **The main feed recovers at once.** Today a loss waits 5 s, doubling on each failure to 300 s, and each reconnect also closes the depth sockets. Decided: <br>• **after any loss, the main feed reconnects immediately,** using the free slot, or letting the depth pool give way first (FEED-7). Only an attempt that fails waits: 1 s, then 2 s, then every 5 s while the market is open; today's 5 s to 300 s backoff stays only outside market hours and for login failures; <br>• **what Dhan says decides the path:** an 805 gives up a depth socket (FEED-8) and reconnects at once; 807 or 809 (token expired or invalid) goes through a fresh login rather than repeating the old token; 806, 808 or 810 (data not subscribed, credentials invalid) stops retrying and alerts, since reconnecting cannot fix them and Dhan warns that further requests may block the account; <br>• **the depth pool and the order-update socket outlive the main feed's connection,** so open boxes keep their 20-level books and marks while it recovers; <br>• **every reconnect's recovery time** (loss to first frame) is recorded and shown. | operator 2026-09-29 ("reconnect immediately"); the retry steps and code paths are the build's | in force (`4de65ec`); **amended by FEED-19** (2026-10-01, `4ffb35c`): with no depth socket to give up, an 805 reconnects at once, and only the order-update socket outlives the main feed's connection (UPD-3); **and by AUTH-3** (2026-10-24): a 807 or 809 fetches the token again once, and a second within two minutes stops with an alert (row 124; `server/engine/recovery.rs`) |
| FEED-15 | **The main feed is one websocket, never two.** The universe must fit Dhan's 5,000 instruments per connection. The reservation, as the operator states it: Dhan's five in total; one for the main feed; one for order updates, only while live is on; what is left for the 20-level depth sockets; never a sixth (FEED-7). | operator 2026-09-30 | in force (the budget, `c607b36` onwards; the universe fits one connection by FEED-16 and FEED-17, `01c2883`, `7486f49`); **amended by FEED-19** (2026-10-01, `4ffb35c`): the depth sockets' share went with the depth feed, so the engine opens at most two of Dhan's five, the main feed and, in live, the order-update socket, both counted in `dhan/sockets.rs` |
| ACC-1 | **A helper account shares the market-data and estimate calls; only the trading account trades.** Set by `HELPER_DHAN_CLIENT_ID`, `_API_KEY`, `_API_SECRET`, `_ACCOUNT_ID`, `_TOTP_SECRET` and `_ACCOUNT_PIN`. **Dhan's quote calls** (the pre-trade stage, the open-box poll, the selector's spot call) and **Margin Sense's estimate calls** are offered to both accounts' windows (pacer buckets `quote`/`helper quote`, `non-trading`/`helper non-trading`) and granted from whichever is free, the one used less recently first, so the quote poll runs every 0.6 s, Margin Sense's batch doubles, and a 429 on one account moves the calls to the other instead of holding them. **Only the trading account** places, modifies and closes orders, measures the exact pre-trade margin, reads fund limits, order books and trade history, and holds the main feed and the order-update socket. **Login:** both automatically in the 08:00-08:30 window, the helper after the trading account (it waits for the trading login, at most until ten minutes before the window closes), never at the same time, through the same sidecar, up to five attempts; a console button logs the helper in at any hour. A helper that is missing, logged out or denied by Dhan (HTTP 401 or 403, or DH-901, DH-902 or DH-903) leaves every call on the trading account; any other failed call fails that call only. | the operator 2026-10-01 (answering row 101's second half) | **retired 2026-10-24** (`decb3d3`, AUTH-3): one account; the helper's login, pacer windows, limits rows, panel and route are removed, and every call goes from the trading account |

FEED-5 to FEED-11, the depth sockets (no blue/green sockets, contracts kept on their socket, the
budget of five with its depth pool, the 805 rule, failover, the warm base sockets and
`--depth-probe`), were retired by FEED-19 (box arbitrage's §4, 2026-10-01, `4ffb35c`);
[decisions §21](../plans/decisions.md#21-replaced) keeps them. Rows 57, 58 and 66, which asked
about the depth feed and the probe, went moot with them and left the questions on 2026-10-27.

## 10. Orders

| id | decision | since | status |
| --- | --- | --- | --- |
| ORD-4 | **Orders are capped at 10 a second,** as an unregistered retail algo. | history §6h | in force |
| ORD-5 | **A 429 on an order (`DH-904`) is a retry;** orders are never paused. | row 41 | in force |
| ORD-7 | A MARKET order sends a price of `0.0`. | `2f32733`; row 3 | retired by ORD-1 (`1f17775`): no MARKET order is sent, and the code that priced one is gone |
| ORD-8 | **After Dhan refuses a placement for its rate (`DH-904`), the next placement waits out that second.** The engine's own meters never send more than 10 a second, so a 429 means something else drew on the account's window; an immediate retry would land in the same second and spend the leg's retries for nothing. The retry still happens (ORD-5), a second later; nothing is paused for longer, and cancels and reads are unaffected. | bug hunt 2026-10-02 (the operator: no rate-limit hits on orders) | in force (handoff §6co); amends ORD-5 |

## 11. Broker updates and reconciliation

| id | decision | since | status |
| --- | --- | --- | --- |
| UPD-1 | **A fill is a rise in cumulative filled quantity,** identified as `order_id:cumulative`; its price is derived from the averages. `exchangeTradeId` is not depended on. | `de31879`; history §6g | in force |
| UPD-2 | **The order-update socket and postbacks race;** the first valid newer state wins; REST reads are the fallback. | history §6g | in force; since UPD-6 (`dcaf298`) postbacks no longer race, as they are evidence only |
| UPD-3 | **The order-update socket stays connected the whole time live trading is on,** and does not depend on the main feed or a profile apply. It is an engine-level task on the trading runtime, following the session on a watch channel the cycle publishes, so a new day's token reconnects it and nothing else does. An unconfigured `order_stream_tail_ms` is read as no tail, not no socket. | operator 2026-09-29 | in force (`b5b252a`, `6706870`) |
| UPD-4 | A cancel withdraws the remainder only; filled quantity is reversed separately. | history §6g | in force |
| UPD-6 | **Postbacks are evidence only:** journalled, answered 200 and shown parsed, never applied to the book. Broker updates come from the order-update socket, which authenticates with the token (UPD-3); a postback route anyone can reach must not move a box (audit A1). | planning agent, operator's leave, 2026-09-30 | in force (`dcaf298`) |
| UPD-8 | **The order-update socket stays connected under the kill switch.** "it stays connected under kill, even with no box open. It makes no REST call, and closing it could hide a late fill (rule 4)." Kill does not close it; it keeps following the session and live exposure (UPD-3). | the operator, 2026-10-29 (answering row 128) | **in force** (`d5b8913`): nothing on the socket's path reads the kill switch. `server/engine/stand_down.rs` sets only the pacer's stand (PACE-4), and the socket's task (`server/engine/order_updates.rs`, `dhan/order_stream.rs`) stays as UPD-3 has it: wanted while the executioner's mode is live (Live Trading on and box arbitrage's mode live) or a live box has working legs, closed `execution.order_stream_tail_ms` after neither holds |

## 12. REST pacing

| id | decision | since | status |
| --- | --- | --- | --- |
| PACE-1 | **One pacer for every Dhan REST call,** four categories: Order 10 a second, Data 5, Quote 1 with a 200 ms guard, Non-trading 20. | `6296ce9`, `5432f17` | in force |
| PACE-2 | Background tickets count against their category's total. | `6296ce9` | in force |
| PACE-3 | **A 429 pauses its category for 5 s** (`-unverified`), orders excepted. | `7fc0788` | in force |
| PACE-4 | **The pacer has a stand, set by the kill switch (ALG-8).** *Open:* every call. *Draining* (kill over a live box): only orders and critical quotes, so the exits are priced and sent. *Halted* (kill, nothing live): nothing. Every other call waits instead of failing, so Margin Sense, fund reads and the charge check resume where they stopped when the switch lifts, with no error and no ended task. | the operator, 2026-10-08 | **in force** (`d5b8913`): `Stand` in `dhan/pacing.rs`, followed from the switch and the live book by `server/engine/stand_down.rs` |

## 23. The token

| id | decision | since | status |
| --- | --- | --- | --- |
| AUTH-1 | **No token is fetched while the kill switch is engaged** (ALG-8): the console's token routes refuse with the reason, and the engine's own fetch refuses before sending anything. Turning Live Trading off, not engaging the kill switch, is how a fresh token is allowed over a live session. | the operator, 2026-10-08 | **in force** (`d5b8913` for both accounts' logins; since `31a9afe` for the token fetch, the only path) |
| AUTH-2 | **The token can come from the broker login service instead of the engine's own login.** The operator's service (`env_home`) logs every account in each morning; with `DHAN_AUTH_MODE=broker_login` the engine fetches the trading account's token from it by the operator's hand-over: `POST /api/v1/token` with this engine's Cloudflare Access service token and `{client_id, totp}`, the code from `DHAN_TOKEN_API_SEED`. **One account:** "here for this repo i am going to be using only one account", so the helper is not used in this mode. **Every day from 08:30:** "the login token fetching should happen everyday after 8:30-45 and then the instrument download and per algo based instrument universe build is going to take place." Empty or `oauth` keeps the engine's own login, the rollback, until the operator removes it. | the operator, 2026-10-23 | **in force** (`cddf211`); its `DHAN_AUTH_MODE` switch and the engine's own login were removed by AUTH-3, so the fetch is the only path |
| AUTH-3 | **The engine has no login of its own.** "this repo moving forward is not going to have any login logic or sidecar logic or even the scripts. so remove them", and "remove the second helper account code logic as well". The OAuth consent flow, the TOTP login, the Playwright sidecar and its release, the 08:00–08:30 window, the automated login switch, `--dhan-login` and `--totp`, and the helper account are removed; the token comes only from the broker login service (AUTH-2). **Every day, weekends included** (row 123: "yes everyday means everyday even on weekends"), from 08:30 IST. **A token Dhan refuses** (row 124: "this is a concern but i don't think it will happen"): a refusal on the feed fetches the token again once, a second within two minutes stops. The engine with its own login is the branch `algoengine-standalone` (`dbc3fec`). | the operator, 2026-10-24 | **in force, not deployed** (`decb3d3`, `31a9afe`, `b351bed`): [token.md](token.md) |
