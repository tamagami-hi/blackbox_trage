# Telegram control: inbound commands, master and spectator, TOTP-gated commands

Decided by the operator on 2026-09-26 and **built the same day** (see §6k of the handoff). This file is the contract;
where it and the code disagree after the build, fix whichever is wrong and say so in the commit.

## 1. The operator's decisions

| # | Question | Decision |
|---|---|---|
| 1 | What "master / spectator" means (§0a row 8 of the plan had no definition) | **The website's mode.** Master: the console works as it always did. Spectator: the console shows everything and changes nothing, while the engine runs and trades exactly as it would otherwise. *Corrected by the operator on 2026-09-26. The first build read it as Telegram's own standing; that reading is gone.* |
| 2 | Who may command | **Only the operator's own Telegram user id**, in the configured group. A new `.env` key `TELEGRAM_OPERATOR_ID`. Being a member of the group is not enough. |
| 3 | Turning live trading on from Telegram | **A TOTP code from an authenticator app**, carried on the command itself. The same gate covers every high-priority command (§3). |
| 4 | Where the TOTP seed comes from | A **new seed, only for Telegram commands**. `DHAN_TOTP_SECRET` is Dhan's second factor and is never reused: a code that can log in to Dhan must not also be able to arm live trading. The seed is shown to the operator once, as a QR code, to scan into any authenticator app. |
| 5 | Where the website's mode is switched | **Only from Telegram, only by `TELEGRAM_OPERATOR_ID`**, with `/master <code>` and `/spectator`. It has no switch on the console and no HTTP route can set it. It is not a `Switch`. |
| 6 | Activating and deactivating switches | **A Telegram-only layer on top of on/off.** Turning a switch on or off stays where it was: the console and Telegram both do it. `/deactivate <switch>` locks a switch for everyone, console included; only `/activate <switch> <code>` from Telegram releases it. The console shows the lock and has no way to lift it. |
| 7 | Whether anything can switch Telegram off | **No.** Telegram is authoritative every time a command comes from the operator. The console's `telegram_control` switch is **retired**. The authenticator code on every command that adds risk is the protection if the phone is lost. |
| 8 | The website's mode on a first start | **Master**, so nothing locks the operator out before Telegram is set up. `Settings.console_master` defaults to `true`, and a settings file from before it existed reads as master. |

**Assumption, recorded rather than asked.** The operator said the QR may be "displayed / sent
via Telegram only once". The build shows it **on the console**, which already sits behind
Cloudflare Access with Google sign-in, and does not send it to Telegram. A photo sent to a group
stays in the group's history and on Telegram's servers, where deleting it later is not
guaranteed. If the operator wants the Telegram path, add it as a second option. Do not make it
the default.

## 2. Authority

An update from `getUpdates` is acted on only if:

1. `message.chat.id == TELEGRAM_CHAT_ID`;
2. `message.from.id == TELEGRAM_OPERATOR_ID`. Anything else is ignored silently: no reply, so
   the bot does not confirm to a stranger that it listens. It is written to the activity
   journal.
3. the command parses (§3). Anything unknown gets a reply listing the commands.
4. for a high-priority command, the code verifies (§4).

Nothing else gates it: not the website's mode, and no switch. The command then calls
`EngineState::switch_set`, the same function the console's `POST /api/control/{switch}` calls.
Refusals come back with the reason `switch_set` gives, and a deactivation lock binds Telegram
too. There must be no second switch path: §12a of the plan says one value, many views.

**Backlog on start.** On start the poller asks for `offset = -1` and throws away whatever was
queued while the engine was down. A command sent to a stopped engine is not carried out hours
later. This is about the age of commands, not market data, so the no-age-rejection rule does not
apply.

## 2a. The website in spectator (decisions 1, 5 and 8)

- **The server enforces it.** `server/http/spectator.rs` is a route layer over the API router.
  It refuses every `/api/` request that is not `GET`, `HEAD` or `OPTIONS` with `423 Locked`
  while `console_master` is false. That covers switches, profile save and apply, logins,
  unwind and authenticator enrolment.
- **Nothing outside the website is touched.** Dhan's callback (`GET`) and postback, which is
  outside `/api/`, pass. So do the engine's own tasks and the clock's switch edges, and every
  Telegram command.
- **The console mirrors it,** as a banner under the top bar and disabled controls: switches,
  login buttons, unwind, enable edits and the profile fieldset, and enrolment. The disabled
  controls are a courtesy; the server is the guard.

## 3. Commands

| Command | Needs TOTP | Effect |
|---|---|---|
| `/status` | no | engine run, live trading, kill, auto start, the website's mode, open boxes live/paper, deactivated switches, run state, feed age |
| `/master <code>` | **yes** | the website becomes master |
| `/spectator` | no | the website becomes spectator |
| `/live on <code>` | **yes** | `switch_set(LiveTrading, true)` |
| `/live off` | no | `switch_set(LiveTrading, false)` |
| `/engine on <code>` | **yes** | `switch_set(EngineRun, true)` |
| `/engine off` | no | `switch_set(EngineRun, false)`; drains, does not stop dead |
| `/kill` | no | `switch_set(Kill, true)` |
| `/unkill <code>` | **yes** | `switch_set(Kill, false)` |
| `/deactivate <switch>` | no | locks the switch; see §3a |
| `/activate <switch> <code>` | **yes** | releases the lock |

The rule: anything that **adds risk** needs a code, and anything that **removes risk** never
does. A stop must never be slowed by looking for a phone. Handing the website back is treated
as adding risk.

## 3a. Deactivation (decision 6)

- `Settings.deactivated` is a bitmask with one explicit bit per switch, so reordering `ORDER`
  never moves a lock. A file without it reads as nothing deactivated.
- **Assumption, recorded rather than asked:** a deactivated switch still moves in its **safe
  direction**. That is off for every switch except the kill switch, whose safe direction is on.
  So a lock can never stop the operator stopping: deactivated live trading that is on can still
  be turned off, and a deactivated kill switch can still be engaged.
- It is enforced in `switch_set`, the one path for the console and Telegram alike, and in
  `engine_run_set`. So engine auto start's 09:15 edge does not start a deactivated engine; it
  records why in the activity journal instead.
- The switch view carries `deactivated`. The row is disabled when the only move left would add
  risk, and it shows a `deactivated` tag.
- Switch names in commands: the key (`live_trading`) or an alias: `engine`, `autostart`,
  `login`, `updates`, `live`, `kill`.

## 4. TOTP

- **Seed:** 20 random bytes, per RFC 4226's recommendation. Stored at
  `data/secrets/telegram-totp.json` with mode `0600`, written atomically like `settings.json`,
  and never logged, served twice or put in a snapshot.
- **Enrolment, once:**
  - `POST /api/telegram/enrol` makes the seed if none exists and returns the `otpauth://` URI
    exactly once, as an SVG QR plus the base32 key for manual entry.
  - Every later call is refused. `POST /api/telegram/enrol/reset` rotates the seed; the old one
    stops working at once and the new QR shows once.
  - Both routes sit on the console host, which is behind Access.
- **Verification:**
  - SHA1, 6 digits, a 30 s step. This is the default every authenticator app understands.
  - The window is the current step ±1. The pure maths moved from `dhan_api/dhan_oauth/totp.rs`
    to the shared `src/otp.rs` when this was built (`9ccf7ad`), and Telegram reads
    `code_for_step` from it. The engine's own login, which shared it, was removed on 2026-10-24
    (AUTH-3, `31a9afe`); the token fetch's code for the token API seed uses it now
    (`dhan/token/fetch.rs`).
  - **Replay:** remember the last accepted step. A code at or before it is refused, so one code
    arms once.
  - **Throttle:** five failed codes in ten minutes lock the high-priority commands for ten
    minutes, and the lockout is sent to the group. Brute-forcing six digits must not be
    practical.
- **Status.** The snapshot's `telegram` view reports `console_master`, whether
  `TELEGRAM_OPERATOR_ID` is set, and whether a seed is enrolled.

**QR rendering.** There is no QR crate or npm package in the tree today. Add the `qrcode` crate
(pure Rust, `default-features = false`, SVG output) and render on the server. That keeps the
seed off any third-party page and keeps the UI dumb. It needs one online `cargo fetch` before
`cargo test --offline` works again.

## 5. The poller

- A task beside the collector, alive only while the bot token is configured. It long-polls
  `getUpdates` with a 30 s timeout, `allowed_updates=["message"]`, and advances `offset` past
  every update it reads, acted on or not.
- It goes through the Telegram pacer for its replies. `getUpdates` itself is not a sent message
  and does not count toward the 20-a-minute group cap.
- No webhook. A webhook needs a public, unauthenticated path. Polling is outbound only.
- **One bot per engine.** Telegram gives a bot's updates to one poller, and answers a second
  with HTTP 409. The engine reports that once as a problem notice and backs off for 30 s. Two
  engines on one bot would otherwise both obey every command, so `algo_engine_2` needs its own
  `TELEGRAM_BOT_TOKEN`.
- A network error backs off to 5 s and never touches trading.
- The evaluator is untouched: the poller only calls `switch_set`.

## 6. Tests that must exist, each watched failing first

- A command from the right chat but the wrong user changes nothing and sends no reply.
- A command from the right user in the wrong chat changes nothing.
- The operator is obeyed whatever the website's mode.
- `/live on` with no code, a wrong code or an expired code (step −2) is refused.
- A code accepted once is refused the second time: replay.
- The sixth failed code in ten minutes is locked out even when it is right.
- `/live off` and `/kill` work with no code.
- Spectator refuses every change made through `/api/`, and still serves reads, Dhan's callback
  and the postback.
- No HTTP route changes `console_master`. `telegram_control` and `console_master` are not
  switch keys, and the retired switch is gone from the view.
- The website starts as master, and a settings file from before the change reads as master.
- The enrol route returns the URI once and refuses the second call.
- Parsing tolerates `/live@botname on 123456`: Telegram appends the bot name in groups.

## 7. Wiring checklist, from CLAUDE.md

- `.env.example` at the root **and** `release_manager/stacks/algo_engine/.env.example` gain
  `TELEGRAM_OPERATOR_ID`. `export.sh` refuses a bundle when the two differ.
- `console_master` goes through `Settings`, the read-only `telegram` view, `ui/src/types/*.ts`
  and `ui/tests/support/factories.ts`. It does **not** go through the switch view: it is not a
  switch.
- Update the handoff (§6d and §10), row 8 of §0a in the plan, and `telegram-notices.md` for the
  reply texts.
- No `#[allow]`; clippy `-D warnings`; no comments in `src/` or `ui/src/`.
