# The Dhan token

How the engine gets the one access token it trades on. **Since 2026-10-24 the engine never logs in
to Dhan** (AUTH-3): it fetches the trading account's token from the operator's broker login
service (`env_home`), which logs every account in each morning. The engine's own login (Dhan's
OAuth consent flow, the TOTP, the Playwright sidecar, the 08:00–08:30 window, the helper account)
is preserved on the branch `algoengine-standalone` at `dbc3fec`, which is never merged,
cherry-picked or copied from (AUTH-3), and this document's previous version, `authentication.md`,
is in git history there.

The code is `src/dhan/token/`: `config.rs` (the service and the account, validated), `fetch.rs`
(the one request), `reply.rs` (every reply, classified), `mod.rs` (the cache, the fetch policy and
its stop), `engine.rs` (the day's plan and the console's stages), `session.rs` (the cache file).

## Configuration

| variable | purpose |
| --- | --- |
| `DHAN_CLIENT_ID` | the trading account's Dhan client ID, alphanumeric |
| `DHAN_TOKEN_API_SEED` | the account's **token API seed** (base32, at least 10 bytes decoded); not the account's Dhan TOTP secret, which never leaves the service |
| `BROKER_LOGIN_URL` | `https://` and a host under `.beonedge.in`, nothing after it; the host is private, so it lives in `.env` only |
| `BROKER_LOGIN_CF_CLIENT_ID`, `BROKER_LOGIN_CF_CLIENT_SECRET` | this engine's Cloudflare Access service token |
| `DHAN_POSTBACK_URL` | where Dhan posts order updates; its path is the postback route (`dhan/postback_route.rs`) |

**Checked at start** (the hand-over's §5): every missing or invalid key above is named at once on
the console's pipeline, in the activity log and in a Telegram problem, before 08:30 comes; no value
is ever shown. The engine still starts, and nothing is fetched until `.env` is fixed and it restarts.

**One account** (the operator, 2026-10-23): every call, quotes and Margin Sense included, goes
from the trading account. The helper account (ACC-1) is retired.

## The request

`POST <BROKER_LOGIN_URL>/api/v1/token` with the two Cloudflare Access headers and the body
`{"client_id": DHAN_CLIENT_ID, "totp": <six digits>}`: the RFC 6238 code (SHA-1, 30 s) from
`DHAN_TOKEN_API_SEED`. No redirect is followed, the timeout is 20 s, the reply is capped at 64 KiB,
and the user-agent is `blackbox-trage/<version>`. The seed, the code and the Cloudflare secret
never appear in a URL, a log or an error.

## When

**Every day, weekends included** (row 123, answered 2026-10-24: "everyday means everyday even on
weekends"), **from 08:30 IST**, when the service's morning logins are done, ahead of the 08:45
instrument download and the universes. A token minted that day is reused all day; one from an
earlier day never is. It is cached, mode 600, in `data/sessions/broker_dhan.json` and fetched
again when under five minutes remain. On a non-trading day the token is the only thing that runs
(CLK-10); the feed window stays shut.

## The replies

| the service answers | the engine |
| --- | --- |
| 200 with a token for this client | caches it and trades on it |
| 409, a code already used | waits for the next 30 s step and sends a new code, three times at most |
| 503, no token yet; 429, locked or rate limited | waits as `Retry-After` says, until 08:45 in the morning or 30 minutes later in the day; then the console and Telegram report no token, and the engine's backoff keeps asking |
| 401; a Cloudflare 403 or redirect; `not_configured`; a malformed request; a token for another client | **stops, and stays stopped**: no request is sent again until **Fetch the token now** on the console. A 401 retried in a loop locks the account out for everyone |
| anything else, or no answer | a passing outage: the engine's backoff asks again |

## A refused token

When Dhan closes the feed because the token is expired or invalid, the engine **fetches the token
again once**, then reconnects (row 124, answered 2026-10-24: the operator does not expect it, and
this covers it). A second refusal within two minutes stops instead of fetching in a loop, and the
console says so. A REST call refused on the token fails that call only; a fetch from the console
replaces the token at once.

## The console

The **Dhan token** panel on Master Control shows the source, the state (idle, waiting for 08:30,
fetching, or stopped until you fetch), attempts, failures and the cached token, with **Fetch the
token now** (`POST /api/dhan/token`, which also clears a stop) and **Start from the cached token**
(`POST /api/dhan/token/cached`). The pipeline starts at **token fetch**, then **token cache**.

## The kill switch governs the token (AUTH-1)

While the kill switch is engaged **no token is fetched**, by any path: both routes answer 409 with
the reason, and the engine's own fetch refuses before sending anything. Every Dhan REST call is
gated by the pacer's stand (PACE-4): with a live box open only orders and critical quotes pass, and
with nothing live nothing does; lifting the switch resumes everything that waited.

## Checking the service by hand

The operator's hand-over (`docs/plans/engine-token-fetch.md`, private and excluded from git) has a
script in its §9 that fetches once from a terminal of your own and prints the status and expiry,
never the token.
