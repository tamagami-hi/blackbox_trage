# Dhan's Option Chain API

Date: 2026-10-05
Source: DhanHQ v2 documentation, <https://dhanhq.co/docs/v2/option-chain/>, read on the date above.
Nothing here has been called from this engine, so nothing is confirmed against a live response.
Read for IV blast ([docs/algos/iv_blast/](../../algos/iv_blast/README.md)), which needs implied
volatility per strike; box arbitrage does not use it.

## Endpoints

| method | path | asks for |
| --- | --- | --- |
| POST | `/optionchain` | one underlying's chain for one expiry |
| POST | `/optionchain/expirylist` | the expiries an underlying has |

**Request:** `UnderlyingScrip` (int, the underlying's security id), `UnderlyingSeg` (the exchange
and segment), and for the chain `Expiry` (the expiry date).

## Response

`data.last_price` is the underlying's last price; `data.oc` is the chain by strike. Each strike's
call and put carry:

| field | type |
| --- | --- |
| `implied_volatility` | float |
| `greeks.delta`, `greeks.theta`, `greeks.gamma`, `greeks.vega` | float |
| `last_price`, `average_price`, `previous_close_price` | float |
| `oi`, `previous_oi` | int |
| `volume`, `previous_volume` | int |
| `top_bid_price`, `top_bid_quantity`, `top_ask_price`, `top_ask_quantity` | float, int |
| `security_id` | int |

## The limit

> "Rate limit for Option Chain API is set to one unique request every 3 seconds."

One chain every 3 s is a third of a snapshot a second for one underlying and one expiry. The old
project read NSE's chain once a minute ([origin](../../algos/iv_blast/origin-fintech-kalinga-v2.md)
§3), so the call is fast enough for that cadence; more underlyings or expiries share the same 3 s.
Which of the pacer's categories (PACE-1) the call belongs to, and whether "unique" means a repeated
identical request is free, are `-unverified`.

## Compared with the old project's source

The old project downloaded NSE's website CSV and took the spot from Yahoo. That CSV gave, per
strike: OI, change in OI, volume, IV, last price, change, bid quantity, bid, ask and ask quantity.
Dhan's chain carries all of them but the change in OI and the price change, which are derived from
the `previous_*` fields, and adds the greeks, the average price and the underlying's last price in
the same reply.
