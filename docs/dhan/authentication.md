# Authentication and the login sidecar

Dhan's OAuth consent flow, the unattended login window, sessions, TOTP and the Playwright sidecar. Moved from `README.md` on 2026-09-28.

## Authentication

There is one authentication path: Dhan's OAuth consent flow. The only variable is who
drives the browser — the login sidecar, or a human opening the consent URL the console
publishes. The sidecar drives it only when `DHAN_BROWSER_URL` is set **and** the
`broker_automated_login` switch is on; otherwise the consent URL waits for a person and a
manual login still works.

| variable | purpose |
| --- | --- |
| `DHAN_CLIENT_ID`, `DHAN_API_KEY`, `DHAN_API_SECRET` | the app, from the Dhan dashboard |
| `DHAN_REDIRECT_URL` | must match the Redirect URL registered against that key |
| `DHAN_POSTBACK_URL` | where Dhan sends order updates; its path is the postback route |
| `DHAN_ACCOUNT_ID`, `DHAN_ACCOUNT_PIN` | handed to the sidecar, which fills Dhan's login form |
| `DHAN_TOTP_SECRET` | the base32 authenticator seed |
| `DHAN_BROWSER_URL` | the sidecar's address; empty disables automation |

An unattended login runs only inside the 08:00–08:30 IST window, however long the engine
has been without a token, because a retry loop that ignores the clock would log in against
the broker all day. `POST /api/dhan/login/automated` drives the sidecar at any hour,
outside the window, but the switch must still be on, and it is refused while live
trading is on.

A token lasts 24 hours and is saved under `data/sessions/`. Startup reuses a saved session
when it is still valid, and only reuses it when its recorded client ID and API key match
`.env`, so switching accounts cannot send the previous account's token to the feed.

The callback arrives on **the engine's own listener**, on the path taken from
`DHAN_REDIRECT_URL`. No separate callback port is opened, and the same code serves a public
`https://algogon.xyz/dhan/callback` and a local `http://127.0.0.1:8081/dhan/callback`.
Register the URL with your Dhan app; the engine logs which path it is serving at startup.

Because that route is public, it validates before consuming: a malformed callback is
refused without ending the login, the genuine one is still accepted afterwards, and
attempts are capped so the route cannot be used as an unbounded proxy to `auth.dhan.co`.

`DHAN_TOTP_SECRET` is what removes the human. A TOTP is `HMAC-SHA1(seed, unix_time / 30)`,
so holding the enrolment seed lets the engine derive the six digits itself — no relay, no
second failure domain. Without it only a manual browser login works, and the console reports
`login.totp_configured` as false rather than implying readiness. Use `--totp` to check a
seed once it is set.

`POST /api/dhan/login` forces a fresh login on demand and interrupts the retry backoff.

## The kill switch governs every login (AUTH-1)

While the kill switch is engaged **neither account logs in**, by any path (ALG-8, `d5b8913`): the
console's three login routes and the helper's route answer 409 with the reason, the helper's login
loop waits for the switch to lift and counts nothing against its day's five attempts, and the main
account's `login()` refuses. The console's login buttons are disabled with the same reason. A login
over a live session is allowed by turning **Live Trading off**, not by engaging the kill switch (the
console used to say the reverse). Every Dhan REST call is gated the same way by the pacer's stand
(PACE-4): with a live box open only orders and critical quotes pass, and with nothing live nothing
does; lifting the switch resumes everything that waited.

## The helper account

A second Dhan account, set by the `HELPER_DHAN_*` variables (the same six names with the prefix),
shares Dhan's quote calls and Margin Sense's estimate calls with the trading account: each call is
offered to both, and the pacer grants it from whichever account's window is free, the one used less
recently first, so a 429 on one account moves the calls to the other rather than waiting. It never places, modifies or closes an order; exact margins, fund limits, order
and trade reads and both websockets stay on the trading account. It logs in through the sidecar
right after the trading account inside the 08:00-08:30 window, or from the Login panel at any
hour, and keeps its own session file. It needs its own API key registered with the same redirect
URL, and Dhan's Data API subscription on that account. Missing, logged out or denied (HTTP 401 or
403, or Dhan's DH-901, DH-902 or DH-903), it leaves every call on the trading account until it logs
in again; a 5xx, a timeout or an unreadable reply fails that one call only (decisions ACC-1).

## The login sidecar

The browser step does not run inside the engine image. `sidecar/` is a small Node service
that drives Dhan's consent page with Playwright; the deployed stack runs it as the `login`
service on the pinned `mcr.microsoft.com/playwright` image, with a 512 MB memory limit
against a measured peak of 167 MiB. The engine posts it the consent URL, the redirect URL,
the account id, the PIN and the six TOTP digits it has just derived, so the seed never
leaves the engine. The sidecar publishes no port: its endpoint is unauthenticated and is
reachable only over the compose network. Its scripts are bind-mounted rather than baked
in, so a selector broken by a change to Dhan's page is fixed with a restart, not a
redeploy.

Without the sidecar, bootstrap by running `cargo run -- --dhan-login` where you can reach a
browser and copying `data/sessions/dhan_oauth.json` into the volume. The container reuses
it until it expires, which for a Dhan token means within 24 hours.
