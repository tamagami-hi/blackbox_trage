# Pre-live verification and the live unlock — algo_engine_2, 2026-09-25

**Scope:** what was checked on algo_engine_2 (console.gtsalgoresearch.online) before live
trading was switched on, the operator's rulings, and the unlock itself. Times are IST.

## The paper session that preceded it

| check | measured |
| --- | --- |
| Feed | 4,945 instruments subscribed, about 1,400 updates a second, no book missing |
| Selector | 215 underlyings at ±1; it idled until a profile was applied, and its node blamed "scan windows" (fixed in `50ea8d3`) |
| Margin Sense | thousands of `/margincalculator/multi` calls, none failed |
| Exact margin | all 53 entries priced exact, within −3.91% to +0.42% of the cached figure (median −1.50%) |
| `/fundlimit` | 54 reads, none failed |
| Paper trading | 53, later 107, boxes entered and settled; no abort, failure or unresolved box |
| Budget | base 2,50,000 plus realised profit, as the profile's switches asked |

Paper fills against the book the engine last saw, with no queue and no competitor, so its
profit is not evidence of live profit.

## Rulings the operator made

- No hand-placed one-lot order; `--order-wire` removed (`1108fe0`). The first live session is
  the capture.
- Margin endpoints accepted on the evidence above. Full paper session waived.
- A box whose fills miss the entry gate is missed and unwound at once (`b076d05`).
- Two-second minimum hold before a box may close on merits (`899c0ea`).
- Orders capped at 10 a second, as an unregistered retail algo.
- A ₹1 lakh cash reserve for premium (Dhan showed ₹2,679.78 cash, ₹13.6 lakh collateral).
- The static IP check stays out; `DHAN_STATIC_IP` matches the host's egress.
- Close-by is either/or: close every box, or carry and close only today's expiries. An
  intraday profile cannot carry and must be flat five minutes before 15:18 (`eea598b`).
- Rejections are classified from what Dhan confirms (`745a20a`).
- Live is unlocked and the Live Trading switch alone decides each entry (`745a20a`).

## Postbacks and Cloudflare

Dhan's postbacks could not reach `/dhan/order-updates`:
- **Bot Fight Mode** (Free plan) challenged datacenter clients with `403 cf-mitigated:
  challenge`; it cannot be skipped per path.
- **The `console` Access application** covered the whole host.

The operator turned Bot Fight Mode off and created a Bypass application for
`console.gtsalgoresearch.online/dhan/order-updates`. Afterwards the engine answered `405
allow: POST` from AWS and from the operator's machine; the console and `/api/state` stayed
behind Access. `DHAN_POSTBACK_URL` in `.env` and in the running container matched exactly.
Open: the path is public, so a secret path segment in `.env` and Dhan's portal is advised.

## The order socket probe

`blackbox_trage --order-stream` on algo_engine_2 after the `0.1.1-dev.311` deploy: HTTP 101,
login sent, socket still open 15 seconds later with no message. Dhan did not refuse the
session. The first live box then streamed alerts, in a format the reader could not parse
(see the first live box report).

## The unlock

`live_execution_built` became `true` in `745a20a`. The Dhan venue is always attached; each
entry follows the switch when sent and journals its mode; every later action on a box follows
that box's own mode. Live Trading was switched on by hand at 12:51.
