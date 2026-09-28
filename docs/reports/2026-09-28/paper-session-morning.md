# The morning paper session on algo_engine — 2026-09-28, 09:15 to 09:37

Read-only reads of console.algogon.xyz's engine (`0.1.1-dev.329`), live trading off.

**Applied profile** `box_profile_1` r1: band ±1, selector refresh 12,000 ms, min days to expiry 1,
margin pad 100%, gate ₹700, safety ₹200, slippage ₹100 each way, depth pad 10%, LIMIT IOC, poll
80, rewind 50, retry share 85, retry attempts 2, close every box at 15:00; exits: convergence ₹50
or 10%, capture 70%, minimum capture 80%, minimum exit net ₹200, minimum hold 2 s, expiry
safety 30 min.

| box | margin (Dhan, exact) | expected net | realised | held |
| --- | --- | --- | --- | --- |
| MIDCPNIFTY 13925/13950 short | ₹85,912 | ₹769 | +₹718.80 | 12 s |
| BAJFINANCE 970/980 short | ₹1,78,446 | ₹736 | +₹728.59 | 57 s |
| ANGELONE 285/290 long | ₹1,82,758 | ₹1,043 | +₹1,974.89 | 72 s |
| HINDALCO 940/960 long | ₹1,66,530 | ₹733 | +₹700.39 | 40 s |
| GAIL 172.5/175 short | ₹55,447 | ₹743 | +₹974.95 | 44 s |
| YESBANK 22/23 short | ₹1,87,999 | ₹1,140 | open from 09:20 | — |

Paper net +₹5,097.62. Dhan's quote confirmed all 6 entries and all 5 exits: 0 refused. Each box
spent 8 orders, with charges counted.

**Findings**
- Every box was on the 29 Sep expiry, the next day: min days to expiry 1 admits it. Stock options
  the day before physical settlement carry margins of ₹1.7 to ₹1.9 lakh a box, so only one box
  fits the ₹2 lakh budget at a time.
- **Margin Sense "blocked" is correct.** The open YESBANK box held ₹1,87,999.50 of ₹2,05,097.62,
  leaving no headroom, so nothing reached the watcher, and the opportunity table froze (see the
  telemetry plan).
- **Valid by the engine's rules, not proof of live fills.** Every price was Dhan's; fills walked
  Dhan's book with the 10% pad; exits followed the profile after the 2 s hold. But paper fills the
  whole size at once, and boxes converging in 12 to 72 seconds were short-lived prices that live
  orders would compete for. Whether Dhan's data matches the exchange is still unproven.
- With 0 refusals, the engine's book agreed with Dhan's for all six boxes: the stale-book
  suspicion of 2026-09-25 is not supported this morning, from six samples.
