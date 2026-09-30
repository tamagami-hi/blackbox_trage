# Telegram notices: limits, pacing and the event catalogue

Written 2026-09-24 at the operator's request: "evaluate the events and find out where the
Telegram message should be sent … prepare custom messages, and if sending error messages
then the error context", within the group's twenty-a-minute cap and the per-message
character limit. Code: `src/telegram/`, `src/collector/outbox.rs`.

## 1. The limits, and where they are enforced

| limit | value | source | where |
| --- | --- | --- | --- |
| messages to one group | 20 per minute | Telegram Bot FAQ | `telegram::pacing::MESSAGES_PER_MINUTE` |
| messages to one chat | 1 per second | Telegram Bot FAQ | `telegram::pacing::MESSAGE_GAP` |
| characters per message | **4,094 of visible text** (the operator's figure, 2026-09-30; the Bot API documents 4,096 after entity parsing), counted in UTF-16 units | the operator; Bot API `sendMessage` | `telegram::compose::MAX_MESSAGE_CHARS` |

The operator remembered the character limit as "around 4,050". The Bot API documents
4,096. This container cannot reach `core.telegram.org`, because the egress proxy blocks it,
so both figures are from the published documentation rather than read today. Item 7 of
the reading list in §6d of the handoff names the pages; the live checks in §5 settle them. Length is counted in UTF-16 units, as Telegram counts it, so an
emoji costs two.

**Since 2026-09-30 every message is HTML** (`parse_mode: "HTML"`, §3). The limit is counted on
the **visible** text, markup stripped (`compose::visible`), because Telegram counts after
entity parsing: the bold tags and quotes cost nothing, and a burst fills a message to 4,094
characters of what the operator reads. The Limits panel's "longest message" is the visible
length too.

**The Limits panel shows them.** It sits on Engine Master Control, beside Dhan's caps:

- messages in the trailing minute, against 20;
- the longest message delivered, against 4,096;
- the spacing between messages;
- the last send failure, with Telegram's own `description`.

## 2. How sending works

- **One pacer.** Every attempt passes through `pacing::permit()`, retries included. That
  covers both the notifier and the collector's trade notices, so the two cannot add up past
  the cap.
- **One dispatcher.** `Notice::send()` queues the rendered text, holding at most 256
  messages. The dispatcher waits for a free slot and then merges everything queued into as
  few messages as fit the limit. When idle, each notice goes alone. A burst goes out as
  merged messages, so nothing trips the cap. When the queue is full, the next message says
  how many notices were dropped.
- **Split, never cut.** A text over the limit is split on line breaks into parts marked
  "(1 of 3)", and only on a line break outside every tag, so a quoted error chain moves whole
  to the next part and no part carries broken markup. A single line longer than a message loses
  its markup and is split between characters, its escaped characters intact. The old `clamp`
  truncated, which cut off the end of an error chain.
- **Markup never loses a message.** Every value is escaped (`telegram::html::escape`). If
  Telegram still refuses a part with "can't parse entities", that part is sent again as plain
  text with no `parse_mode`, and the log says so.
- **Trade notices stay at-least-once.** The collector batches consecutive notices up to the
  limit, sends each batch, and only then moves the `notified-<day>` cursor to the batch's
  last record.
- **Errors carry Telegram's own reason**, for example "HTTP 400: Bad Request: chat not
  found". A network failure reports only its kind, because reqwest's error text includes
  the URL, which carries the bot token.
- **The Telegram updates switch stops sending.** The flag defaults off until the settings
  file is read. Turning the switch off also empties the dispatcher's queue.

## 3. Message shape

Rendered as Telegram HTML (`Notice::html`, 2026-09-30):

```
🚨 LOGIN · PROBLEM · 09:02:13 IST          ← bold topic, italic time
The Dhan login failed                      ← bold headline

• Attempts: 3                              ← values bold
• Path: interactive

⚠️ Error
│ HTTP 401 from generateConsent: …          ← an expandable quote: long chains fold

➡️ The engine retries with a growing backoff; …   ← italic
```

- **Top line:** the topic's icon and name, or 🚨 and `PROBLEM` when action may be needed, then
  the IST time. The icons: 🖥 engine, 🎛 control, 🔑 login, 🌐 universe, 📡 feed, ⚙️ execution,
  💹 trade, 🏦 margin, 🗄 collector, 🕒 session.
- **Headline:** one sentence saying what happened, in bold, its first letter raised.
- **Facts:** a bullet per labelled value, the value in bold, so the figures stand out.
- **Error:** the full error chain, formatted with `{:#}`, in an expandable quote.
- **Next:** what the engine does now and what the operator can do.
- **Trade notices** show money as rupees with Indian grouping (`₹12,34,567.89`,
  `common::money::format_inr`), strikes without paise when whole (`24000/24500`), the quantity
  as `× 75`, and the residual per leg as `0 · 75 · 0 · 0`.

`Notice::render` keeps the earlier plain form for the console's activity log, which is not
Telegram:

```
PROBLEM · login · 09:02:13 IST
the Dhan login failed
attempts: 3
error: HTTP 401 from generateConsent: …
next: the engine retries with a growing backoff; nothing is evaluated or traded until …
```

Trade notices carry the time of the journal record, not the time of sending, because the
collector may deliver them late.

## 4. The catalogue

| topic | event | severity | sent when | repeats |
| --- | --- | --- | --- | --- |
| engine | process start: version, switches, active profile | info | `server::run` | once per start |
| control | any switch written, by the console, auto start, the close or the carried-run settle | info; **problem** when the kill switch is engaged | `EngineState::persist` | once per change |
| control | a profile revision applied | info | `profile_apply` | once per apply |
| login | started from the cached session | info | `get_credentials` | once per IST day |
| login | a login completed: path, attempts, token life | info | `login` | per login |
| login | the login window passed with no login | problem | `scheduled_login` | once per day |
| login | the automatic budget is spent: attempts, last error | problem | `scheduled_login` | once per day |
| login | an automated attempt failed: path, attempts, stage and error, earliest next try | problem | `interactive_login` | per failed sidecar attempt |
| login | any other login attempt failed: path, attempts, error | problem | `login` | per failed attempt not already announced |
| login | a cycle's login failed | problem | `engine::cycle` | when the error text changes |
| universe | the instrument master could not be fetched or parsed | problem | `load_universe` | per failed cycle |
| universe | the spot poll failed; the band produced no legs; the universe exceeds one connection | problem | `build_option_universe` | per failed cycle |
| universe | the universe is built: spots, legs, chains, messages | info | `build_option_universe` | per build |
| feed | the feed is live and delivering: generation, first packet | info | `dhan_ws` | per connection |
| feed | five disconnects in market hours: last reason, open boxes | problem | `engine::run` | once, at the fifth |
| trade | a box **opened**: debit, entry charges, gross edge, expected net | info | collector outbox | once per record |
| trade | a box closed: reason, credit, charges, realised net | info | collector outbox | once per record |
| trade | an entry aborted: flat is info, a partial residual is a **problem** | as stated | collector outbox | once per record |
| trade | an unwind went flat: realised net | info | collector outbox | once per record |
| trade | a residual is still held after its **5th unwind attempt**: residual per leg, charges so far; the unwinding continues (EXT-5, `7f996f5`) | problem | collector outbox | once per box, at the 5th attempt |
| trade | a box needs intervention: the detail | problem | collector outbox | once per record |
| execution | the journal will not replay | problem | `execution_unrecoverable` | when the error changes |
| execution | boxes were carried in with exposure | problem | `ensure_execution` | once per day open |
| execution | the executioner could not finish a command | problem | `execution_progress` | per fault |
| execution | an order postback could not be stored | problem | the postback route | per postback |
| margin | profit and loss before today could not be read | problem | `watcher::launch` | per Watcher launch |
| collector | a day could not be projected into PostgreSQL | problem | `collector_ran` | when the error changes |
| session | entries closed at 15:20 with exposure open | info | schedule | once a day, only if exposed |
| session | the 15:30 close: boxes, closes, aborts, unwinds, realised, failures | info | schedule | once a day |
| session | the close came before the book was flat | problem | schedule | once a day |
| session | exposure carried past the feed close | problem | schedule | once a day |
| session | the reset released execution with exposure open | problem | `report_unflat_reset` | once a day |

### Deliberately not sent

- **Two routine morning messages were dropped:** "fetching the instrument master" and
  "the master was fetched". The universe notice follows seconds later.
- **Per-leg fills and dispatches** are never sent. The switch description promises one
  notice per box.
- **Refused commands while stopped or draining** are expected behaviour. They are
  recorded in the activity log.
- **A trade notice held for retry** isn't sent, because a message about Telegram failing
  would travel by Telegram. The Limits panel shows the failure instead.

## 4a. Replies to commands (inbound, 2026-09-26)

Replies go through the same pacer as notices. Unlike notices, they are sent whether or not
`telegram_updates` is on, because they answer the operator. Nothing is ever sent to a stranger:
a message from another chat or another user is only written to the activity journal. The
texts:

- `✅ Done · <switch> is on|off`, `✅ Done · the website is master|spectator`, `✅ Done ·
  <switch> is activated|deactivated`, or `☑️ … was already …` when nothing changed
  (`inbound/answers.rs`, 2026-09-30).
- `⛔ Refused · <reason>`, where the reason is exactly what `switch_set` gives the console; a
  code refusal reads the same way.
- `/help`: 📖 Commands, each usage as code, then the notes in italics.
- The spectator and control-off refusals are the constants in `inbound/gate.rs`. The code
  refusals come from `Refusal::reason` in `inbound/code.rs`.
- `/status`: a notice in the §3 shape (🖥 ENGINE, "Status"): engine run, live trading, kill
  switch, auto start, telegram standing, open boxes live and paper, deactivated switches, run
  state and feed age.
- Problem notices: the code lockout, and another process polling the same bot (409).

## 5. What only a live run can settle

These are for the operator's local agent, with the real bot and group:

1. **The group cap.** Send 25 notices in ten seconds, for example by toggling a switch
   repeatedly. They should arrive as merged messages with no HTTP 429 in the log, and the
   Limits panel should never show more than 20 in the minute.
2. **The character limit.** A message of exactly 4,096 ASCII characters should be accepted,
   and one of 4,097 should arrive in two parts. That settles 4,096 against the operator's
   4,050.
3. **An emoji-heavy text** of 2,048 emoji should be accepted as one message, confirming
   UTF-16 counting.
4. **A bad `TELEGRAM_CHAT_ID`** should put Telegram's own description in the Limits panel.
5. **The HTML shape (2026-09-30).** A problem notice should arrive with its bold headline, its
   bullets and a folded error quote; `/status` and `/help` likewise. A message of 4,094 visible
   characters wrapped in markup should go as one message.
