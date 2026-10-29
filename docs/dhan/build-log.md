# The Dhan library: build log

What was built in the library, newest last, from 2026-10-08 (ALG-6). Earlier work is in the
engine's [handoff](../plans/phases-5-to-8-handoff.md) and its [archive](../completed/build-log/).

## D1. The kill switch gates every call to Dhan and both logins (PACE-4, AUTH-1), 2026-10-08

**The operator:** "even after the kill switch is engaged i was noticing rest polls and api calls to
the broker, which should't happen. investigate and then fix behaviour if needed", and "both the
logins should be governed by the kill switch."

- **Found:** the main loop halts on Kill and drops the cycle, so the feed, the watcher, the
  selector, Margin Sense, the fund read and the spot calls abort. Three tasks start outside it and
  never read Kill: the helper's login loop, the charge check and the order-update socket. A kill
  over live boxes leaves the whole cycle, Margin Sense and the rest, polling through the drain.
- **Built** (`d5b8913`): the pacer's `Stand` (open, draining, halted) in `dhan/pacing.rs`; a
  follower, `server/engine/stand_down.rs`, sets it from the switch and the live book within a
  second; the helper's loop, both console routes and `login()` refuse while killed; the console's
  login buttons say why they are off. Callers wait instead of failing, so they resume on lift.
- **Verified:** 1,266 Rust tests (15 new), 280 console tests (2 new), e2e 33/33, clippy clean; each
  guard failed with its fix undone (halted serving, a drain serving everything, the scheduler not
  waking on lift, the follower's mapping, the helper's attempt and window, the routes, `login()`,
  the panel).
- **Left alone:** the order-update websocket stays connected under kill: it is no REST poll, and a
  late fill is never inferred away. Say so if it should close once the book is flat.
- **Corrected:** the console and the 409 text said to use the kill switch before a login over a
  live session; it is now Live Trading off.

## D2. The token from the broker login service (AUTH-2), 2026-10-23

**The operator:** the login now runs in a separate service (`env_home`), with a hand-over for how
an engine fetches its token; "here for this repo i am going to be using only one account"; "the
login token fetching should happen everyday after 8:30-45 and then the instrument download and per
algo based instrument universe build is going to take place". The state before is kept on the
branch `algoengine-standalone` at `dbc3fec`. The hand-over itself is private (it names the service's
host) and is excluded from git locally.

- **Built** (`cddf211`): `dhan/dhan_oauth/broker/`: `config.rs` (the mode, the service, the
  account's seed, each validated; a bad seed is reported without any of it), `reply.rs` (every row
  of the hand-over's reply table, pure), `fetch.rs` (the one request), `mod.rs` (the cache and the
  fetch policy, with the stop latch), `engine.rs` (the day's plan and the console's stages).
  `get_credentials` branches to it first; `cached_credentials` reads its cache, so every REST call
  uses the fetched token; the helper reads as unused. `session::load_matching` lets both caches
  share one loader.
- **Verified:** 1,327 Rust tests (22 new, the HTTP ones against a local fake service), console
  291, e2e 36/36, sidecar 6, clippy clean. Eleven guards failed with their fix undone: the latch,
  redirects followed, another client's token, the size cap, a 401 retried, yesterday's token
  reused, no 08:30 wait, any host, kill ignored, a flat patience, the `+05:30` offset dropped.
- **Not run:** a real fetch against the service (the operator's check is in the hand-over's §9),
  and a weekend morning (row 123).
- **Open:** row 124 (a refetch on Dhan's 401).

## D3. The engine's own login and the helper account removed (AUTH-3), 2026-10-24

**The operator:** "123. yes everyday means everyday even on weekends. 124. first of all this is a
concern but i don't think it will happen, and this repo moving forward is not going to have any
login logic or sidecar logic or even the scripts. so remove them." Then "also do the frontend
changes" and "also remove the second helper account code logic as well". Asked, the operator chose
to remove the helper entirely and to remove the sidecar from the release scripts too.

- **`decb3d3`, the helper account:** its login, session, state and view, route and button, its
  flowchart card, its `HELPER_DHAN_*` keys; the pacer's two-account choice (`Choice`, the
  least-recently-used pick) and the helper's two buckets and limits rows. A ticket names one bucket.
  The account-denial classification (401, 403, DH-901 to 903) existed only to withdraw the helper,
  and is folded into a plain refusal. ACC-1 retired.
- **`31a9afe`, the login:** the OAuth consent and token exchange, the sidecar driver, the TOTP
  login, the scheduled window and its attempts, the callback route and page, the broker automated
  login switch, the consent counter, `--dhan-login` and `--totp`, `DHAN_AUTH_MODE`, and every OAuth
  and sidecar key. `dhan_oauth` becomes `dhan/token`; the postback route's validation moves to
  `dhan/postback_route.rs`. Names follow: `TokenView`, `TokenRequest`, `Stage::TokenFetch`, the
  token event kind and Telegram topic, `POST /api/dhan/token` and `/api/dhan/token/cached`. A token
  Dhan refuses on the feed is fetched again once (row 124). The console's **Dhan token** panel
  replaces the Login panel, and the flowchart starts at the token fetch.
- **`b351bed`, the sidecar:** `sidecar/` and its test deleted; the deploy compose loses the `login`
  service and its volume; `export.sh`, `deploy.sh` and the VPS-side deploy no longer stage, upload
  or restart it. The deploy's `--remove-orphans` removes `bb-login` on the next deploy; the
  `blackbox_login_modules` volume stays on the VPS for the operator to remove.
- **Verified:** 1,257 Rust tests (from 1,327: the login's, the helper's and the sidecar's tests
  went with them; new ones for the token routes, the 08:30 schedule and the postback route), console
  281, e2e 36/36 with the token panel and the new flowchart screenshotted, clippy clean, the four
  release scripts `bash -n` clean and the compose file `docker compose config` clean. The pacer's
  stand and background guards and the token routes' kill and cached-token guards failed with their
  fix undone.
- **Not run:** a real fetch against the service; a deploy (the operator's).
- **Left on disk:** `sidecar/node_modules`, the sidecar's untracked npm install; nothing uses it.

## D4. The token configuration checked at start, 2026-10-24

**The operator** asked for the updated hand-over to be checked against the build; the one gap was its
§5, "validate them at start": the engine checked its configuration only at its first fetch, so a bad
key set before 08:30 said nothing until then. "yes ok", and "keep the decisions that i made intact":
nothing of AUTH-3 changes.

- **Built:** `token::configuration_problems()` reads the five keys through one lookup and names every
  missing or invalid one together (the service's and the account's); the start-up announcement fails
  the pipeline's token fetch stage with them, logs them and sends a Telegram problem. No value is
  shown.
- **Verified:** 1,261 Rust tests (4 new), clippy clean; dropping the account's check, ignoring the
  problems and reporting a complete configuration each failed a test.

## D5. The token view's unread times cut from the stream, 2026-10-27

`dhan/token/engine.rs` no longer builds `cached.expires_at_ms`, and the token view drops
`requested_at_ms` and `completed_at_ms`. None of the three had a reader; of the cache, the token
panel shows `obtained_today` and `valid_for`. Part of the engine's cut of unread fields, handoff
§6dl.

## D6. The order-update socket stays connected under kill (UPD-8, row 128), 2026-10-29

**The operator, answering the "say so" D1 left open:** "it stays connected under kill, even with
no box open. It makes no REST call, and closing it could hide a late fill (rule 4)." That is what
`d5b8913` built, so nothing changes in the code.

- **Checked in the code:** nothing on the socket's path reads the kill switch.
  `server/engine/stand_down.rs` maps the switch and the live book only to the pacer's stand
  (PACE-4), and the websocket takes no pacer permit: its admission (`dhan/socket_admission.rs`)
  reserves a slot in Dhan's five and nothing else. The socket's task
  (`server/engine/order_updates.rs`) follows the session, which is only ever published, never
  withdrawn (`server/engine/cycle.rs`), so a halt under kill leaves it; `wanted` in
  `dhan/order_stream.rs` keeps the socket open while the executioner's mode is live or a live box
  has working legs, and kill moves neither: the mode follows Live Trading and the algorithm's mode
  (`Settings::live_for`), never the kill switch. `stand_down.rs`, `order_updates.rs`,
  `order_stream.rs` and `socket_admission.rs` are unchanged since `d5b8913`.
- **Recorded:** UPD-8, in force since `d5b8913`; row 128 leaves the questions, which now hold
  rows 22, 32 and 34. ALG-8's status and the collection plan's §9 point at it.

## D7. Row 32 answered: the order-update socket's endpoint and login verified (UPD-9), 2026-10-29

**The operator:** "accept. Record the endpoint and its login message as verified by the live
sessions of 2026-09-25 and 2026-10-05, and close the row. Removing the `-unverified` labels is a
separate code commit: make it, with the full sweep."

- **Recorded:** [UPD-9](decisions.md), a new id in §11 after UPD-8's precedent of one per answered
  row, checked unused in the three decisions files: the endpoint `wss://api-order-update.dhan.co`,
  the login `{"LoginReq":{"MsgCode":42,"ClientId","Token"},"UserType":"SELF"}`, and updates as
  `Type: "order_alert"`, with camel-case keys read alongside the documented capitals.
- **The evidence:** the first live box, on 2026-09-25, streamed `order_alert` messages in camel
  case, read since `412a546`; on 2026-10-05 the report on two live entries read that day's
  order-update stream and found the engine's book and Dhan's updates agreeing. The endpoint and
  login have been built since `fadf9fb`.
- **Left for the next commit:** the label, `ORDER_STREAM_URL_UNVERIFIED` and
  `ORDER_STREAM_EVIDENCE` in `dhan/order_stream.rs`.
- **Records:** row 32 leaves the questions, which now hold rows 22 and 34.

## D8. Row 32's `-unverified` label removed from the order-update socket (UPD-9), 2026-10-29

**The operator:** "Removing the `-unverified` labels is a separate code commit: make it, with the
full sweep." UPD-9 (D7) records the endpoint and the login as verified, so the label that said
otherwise goes.

- **Built:** in `dhan/order_stream.rs`, `ORDER_STREAM_URL_UNVERIFIED` becomes `ORDER_STREAM_URL`,
  the same `wss://api-order-update.dhan.co`, and `ORDER_STREAM_EVIDENCE`
  (`order-stream-endpoint-unverified`) is gone. The open-failure report reads "the order update
  stream at <endpoint> could not open: <detail>", and the `--order-stream` probe's first line
  "opening <endpoint>; this places nothing". The login message, the reading of updates, the
  open-failure handling (held, the lifetime dropped, the report, a 2 s wait) and the socket's
  admission are unchanged. The probe was not run: it is the operator's.
- **The test pins the literal endpoint:** `the_dhan_login_names_the_account_and_the_order_update_endpoint`
  compared the URL with the constant, the code's own belief (rule 10), so a wrong constant passed
  it. It now compares with `"wss://api-order-update.dhan.co"`, the endpoint UPD-9 records. With
  `wss://api-order-updates.dhan.co` planted in the constant, it fails (`left:
  "wss://api-order-updates.dhan.co"`, `right: "wss://api-order-update.dhan.co"`), where the old
  comparison passed the same plant; restored, it passes.
- **Left alone:** every other `-unverified` label: `COULD_NOT_FILL_UNVERIFIED` and
  `REFUSED_UNVERIFIED` (row 34), `MARGIN_BUCKET_EVIDENCE` (row 22), `THROTTLE_PAUSE_EVIDENCE`,
  `HELD_EVIDENCE`, `TRADE_HISTORY_UNVERIFIED` and the rate card's "unverified against a Dhan
  contract note". The archive's row 32 stays as written.
- **Verified, the README sweep:** `cargo fmt --check` clean; 1,261 Rust tests passed, 0 failed and
  0 ignored, the renamed test among them; clippy clean; the typecheck clean; 281 console tests in
  38 files; the build, `index-zOP21FTO.css` and `index-DkR5bBh2.js`, unchanged; e2e 36 passed, 0
  failed, leaving no engine and no home behind.
- **Recorded:** UPD-9 is in force, and `live-order-cycle.md` names `ORDER_STREAM_URL`.
