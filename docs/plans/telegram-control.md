# Telegram control: inbound commands, master and spectator, TOTP-gated commands

Decided by the operator on 2026-09-26 and **built the same day** (see §6k of the handoff). This file is the contract;
where it and the code disagree after the build, fix whichever is wrong and say so in the commit.

## 1. The operator's decisions

| # | Question | Decision |
|---|---|---|
| 1 | What "master / spectator" means (§0a row 8 of the plan had no definition) | **Who holds control from Telegram.** Master: commands from Telegram are obeyed. Spectator: Telegram only reports; every command that changes state is refused with a reply saying so. |
| 2 | Who may command | **Only the operator's own Telegram user id**, in the configured group. A new `.env` key `TELEGRAM_OPERATOR_ID`. Being a member of the group is not enough. |
| 3 | Turning live trading on from Telegram | **A TOTP code from an authenticator app**, carried on the command itself. The same gate covers every high-priority command (§3). |
| 4 | Where the TOTP seed comes from | A **new seed, only for Telegram commands**. `DHAN_TOTP_SECRET` is Dhan's second factor and is never reused: a code that can log in to Dhan must not also be able to arm live trading. The seed is shown to the operator once, as a QR code, to scan into any authenticator app. |
| 6 | Activating and deactivating switches | **A Telegram-only layer on top of on/off.** Turning a switch on or off stays where it was: the console and Telegram both do it. `/deactivate <switch>` locks a switch for everyone, console included; only `/activate <switch> <code>` from Telegram releases it. The console shows the lock and has no way to lift it. |
| 5 | Where master/spectator is switched | **Only from Telegram, only by `TELEGRAM_OPERATOR_ID`.** It has no switch on the console and no HTTP route can set it. It is not a `Switch`, so it never enters `switches::ORDER`, `SwitchList` or `POST /api/control/{switch}`. |

**Assumption, recorded rather than asked.** The operator said the QR may be "displayed / sent
via Telegram only once". The build shows it **on the console**, which already sits behind
Cloudflare Access with Google sign-in, and does not send it to Telegram. A photo sent to a group
stays in the group's history and on Telegram's servers, where deleting it later is not
guaranteed. If the operator wants the Telegram path, add it as a second option. Do not make it
the default.

## 2. Authority: every check in order, the first to fail wins

An update from `getUpdates` is acted on only if all of these hold:

1. `message.chat.id == TELEGRAM_CHAT_ID`.
2. `message.from.id == TELEGRAM_OPERATOR_ID`. Anything else is ignored silently: no reply, so
   the bot does not confirm to a stranger that it listens. It is written to the activity
   journal.
3. The `telegram_control` switch is on. It is the console's outer gate and **only the console
   can turn it on**. Telegram can turn it off (`/control off`), which also drops master.
4. The command parses (§3). Anything unknown gets a reply listing the commands.
5. For a state-changing command, Telegram holds master, except `/master` itself.
6. For a high-priority command, the code verifies (§4).

Then the command calls `EngineState::switch_set`, the same function `POST /api/control/{switch}`
calls. Refusals come back with the reason `switch_set` gives. There must be no second switch
path: §12a of the plan says one value, many views.

**Backlog on start.** On start the poller asks for `offset = -1` and throws away whatever was
queued while the engine was down. A command sent to a stopped engine is not carried out hours
later. This is about the age of commands, not market data, so the no-age-rejection rule does not
apply.

## 3. Commands

| Command | Needs master | Needs TOTP | Effect |
|---|---|---|---|
| `/status` | no | no | engine run, live trading, kill, open boxes live/paper, feed age, who holds master |
| `/master <code>` | no | **yes** | Telegram takes master |
| `/spectator` | no | no | Telegram gives up master (safety direction, so no code) |
| `/live on <code>` | yes | **yes** | `switch_set(LiveTrading, true)` |
| `/live off` | yes | no | `switch_set(LiveTrading, false)`; safety direction |
| `/engine on <code>` | yes | **yes** | `switch_set(EngineRun, true)` |
| `/engine off` | yes | no | `switch_set(EngineRun, false)`; drains, does not stop dead |
| `/kill` | yes | no | `switch_set(Kill, true)` |
| `/unkill <code>` | yes | **yes** | `switch_set(Kill, false)` |
| `/control off` | no | no | turns `telegram_control` off and drops master |
| `/deactivate <switch>` | yes | no | locks the switch; see §3a |
| `/activate <switch> <code>` | yes | **yes** | releases the lock |

The rule: anything that **adds risk** needs a code, and anything that **removes risk** never
does. A stop must never be slowed by looking for a phone.

Master is persisted as a new `Settings` field, `telegram_master: bool`, which defaults to
`false`. So the engine always starts in spectator unless it was left in master. Master drops to
spectator whenever `telegram_control` goes off.

**The console has no control for it (decision 5).** Only `/master <code>` and `/spectator` from
`TELEGRAM_OPERATOR_ID` write it. It is not added to the `Switch` enum. No HTTP route, profile or
reset path writes it. The only other writer is the drop to spectator when the console turns
`telegram_control` off. The console may show it **read-only**, as one label (`telegram: master`
or `telegram: spectator`) beside the `telegram_control` switch, so the operator can see who
holds control. It is a label, never an input. A test asserts that no route can change it.

## 3a. Deactivation (decision 6)

- `Settings.deactivated` is a bitmask with one explicit bit per switch, so reordering `ORDER`
  never moves a lock. A file without it reads as nothing deactivated.
- **Assumption, recorded rather than asked:** a deactivated switch still moves in its **safe
  direction**. That is off for every switch except the kill switch, whose safe direction is on.
  So a lock can never stop the operator stopping: deactivated live trading that is on can still
  be turned off, and a deactivated kill switch can still be engaged.
- `telegram_control` can never be deactivated. Locking it off would leave Telegram unable to
  send `/activate`, and the console unable to turn it on: a lock with no key.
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
  - The window is the current step ±1. Reuse `code_at` from `dhan_api/dhan_oauth/totp.rs`: move
    the pure maths to a shared module rather than calling across `dhan_api`.
  - **Replay:** remember the last accepted step. A code at or before it is refused, so one code
    arms once.
  - **Throttle:** five failed codes in ten minutes lock the high-priority commands for ten
    minutes, and the lockout is sent to the group. Brute-forcing six digits must not be
    practical.
- **Availability.** `telegram_control` becomes available only when the bot token, chat id and
  `TELEGRAM_OPERATOR_ID` are set **and** a seed is enrolled. Each missing piece is its own
  reason string. Today's permanent "inbound Telegram is not built" reason is removed.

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
- Spectator refuses `/live on <valid code>` and changes nothing.
- `/live on` with no code, a wrong code or an expired code (step −2) is refused.
- A code accepted once is refused the second time: replay.
- The sixth failed code in ten minutes is locked out even when it is right.
- `/live off` and `/kill` work in master with no code.
- `telegram_control` off refuses everything except `/status`, and `/master` cannot bypass it.
- No HTTP route changes `telegram_master`, and `Switch::from_key("telegram_master")` is `None`.
- The enrol route returns the URI once and refuses the second call.
- Parsing tolerates `/live@botname on 123456`: Telegram appends the bot name in groups.

## 7. Wiring checklist, from CLAUDE.md

- `.env.example` at the root **and** `release_manager/stacks/algo_engine/.env.example` gain
  `TELEGRAM_OPERATOR_ID`. `export.sh` refuses a bundle when the two differ.
- `telegram_master` goes through `Settings`, the read-only state view, `ui/src/types/*.ts` and
  `ui/tests/support/factories.ts`. It does **not** go through the switch view: it is not a switch.
- Update the handoff (§6d and §10), row 8 of §0a in the plan, and `telegram-notices.md` for the
  reply texts.
- No `#[allow]`; clippy `-D warnings`; no comments in `src/` or `ui/src/`.
