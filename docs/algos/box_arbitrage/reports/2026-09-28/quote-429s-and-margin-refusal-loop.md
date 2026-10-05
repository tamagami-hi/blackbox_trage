# Dhan's quote answered 429 five times — why, 2026-09-28

**Server:** `algo_engine` (console.algogon.xyz), `0.1.1-dev.329` (`16a9c5a`), paper.
**Source:** `docker logs bb-engine` and the day's journal, `data/execution/execution-2026-09-28.jsonl`,
read-only. Times are IST.

The operator saw this on the console and took it for Margin Sense:

> `… was not sent: Dhan's quote could not be read: Dhan's quote answered HTTP 429 Too Many Requests:
> {"data":{"805":"Too many requests. Further requests may result in the user being blocked."},"status":"failed"}`

It is not Margin Sense. Margin Sense calls only `/margincalculator/multi`, in the Non-trading
category. The 429 came from the pre-trade stage (`src/box_arbitrage/margin/exact.rs`), which quotes
every entry, retry, unwind and exit on `/v2/marketfeed/quote` before the executioner sees it.

## 1. The day in numbers

| | count |
| --- | --- |
| boxes entered (journal `entry_intent`) | 42 |
| boxes exited (`exit_intent`, `settled`) | 42 |
| aborted entries, unwinds | 0, 0 |
| entries refused at Dhan's quote on price | 4 |
| entries refused because the quote answered 429 | **5** |
| entries refused on exact margin after the quote | **11** (NYKAA 4, ZYDUSLIFE 3, ETERNAL 2, PAYTM 2) |
| exits refused at the quote | 1 |
| quote calls, at least | about 105 over the session |

The load was tiny: about 105 quote calls in six hours against a limit of one a second. The 429s
did not come from sustained volume. They came in short runs of quotes spaced exactly one second
apart.

## 2. Each 429 and what preceded it

| time | what came before |
| --- | --- |
| 11:45:31.9 | KOTAKBANK short refused on price at 11:45:30.9; the KOTAKBANK long was quoted about 1 s later |
| 12:09:30.2 | box `-000016`'s exit quoted at about 12:09:29.2 |
| 12:09:34.3 | ZYDUSLIFE 1220/1230 short refused on exact margin at :31.4, :32.4 and :33.4 (₹261,029.70 against ₹216,691.21 headroom) |
| 12:10:15.8 | ETERNAL 325/330 long refused on exact margin at :13.9 and :14.9 (₹315,395.50 against ₹216,691.21) |
| 12:22:04.7 | NYKAA 325/330 short refused on exact margin at :00.7, :01.7, :02.8 and :03.7 (₹250,450.00 against ₹132,900.67) |

The log lines are printed when each call returns. Each 429 line is 0.89 to 0.99 s after the line
before it, although the pacer grants quote calls at least 1.000 s apart. The earlier call
therefore took up to about 110 ms longer to answer than the refused one, and Dhan saw the two
calls closer together than one second.

## 3. Four defects

1. **A box refused on exact margin is not held back.**
   - The executioner counts `MarginRefused` and prints it. Nothing reaches the watcher.
   - The next pass admits the same box on the same Margin Sense estimate, which is quoted again and
     measured again, once a second, until the book moves.
   - Each round spends a quote and a margin call. The pre-trade stage handles one command at a
     time, so exits, unwinds and broker updates queue behind these futile entries.
   - Three of the five 429s ended such a run.
2. **The quote meter has no margin.** `Meter::ready_at` releases the next grant at exactly the
   oldest grant plus one second. Network time and Dhan's own processing move the moment Dhan counts
   each call, so some pairs look closer than a second to Dhan.
3. **Nothing reacts to a 429.**
   - The refused entry is held back only until any of its legs ticks, then it is quoted again.
   - The pacer keeps granting at the same rate, although Dhan's reply warns that more requests may
     get the user blocked.
   - The refusal is counted as a price refusal, so the console cannot tell the two apart.
4. **Low-priority permits ignore the category's total** (`src/dhan/pacing.rs`).
   - A background ticket is checked against its own sub-cap only, never against the per-second
     total that critical tickets have already used.
   - In the Quote category, the universe's spot price poll (background) can land in the same second
     as an order quote.
   - In the Non-trading category, the 8-a-second Margin Sense rotation can sit on top of 20 critical
     calls: 28 in a second against a limit of 20.
   - A background share of zero admits one background call a second, and the spot poll relies on
     that.
   - No test mixes the two priorities.

## 4. What else the logs show

- **The quote did its job.** Four entries were refused on price. The feed showed ₹1,173 to ₹1,273
  net, and Dhan's book showed −₹1,070 to −₹2,583 (KOTAKBANK, SAGILITY, PAYTM twice).
- **Margin Sense's one-lot estimate ran well under the exact figure.** It admitted ZYDUSLIFE,
  ETERNAL and NYKAA, whose exact margins were 20% to 88% above the whole remaining headroom, so the
  estimates were lower still.
  - The chains expire on 2026-09-29, and stock-option margins rise on the day before expiry.
  - The exact figure is measured with positions and orders; the rotation measures one lot alone.
  - The refusals were correct. Why the estimate lags is an open question (plan §0a row 42).
- **Broker updates share the pre-trade stage.** `forward_update` sends each order-stream update
  through the same 32-slot command line, and the stage passes it through in turn. An update waits
  behind any quote ahead of it, and is dropped with "the executioner's queue is full" when the line
  is full. Nothing was dropped today; the fixes must not make it more likely (plan §0a row 44).

## 5. What was done

Nothing was changed on the server. The fixes are specified, in order, in
[implementation-prompt-rest-pacing-and-refusal-fixes.md](../../../../dhan/completed/pacing/implementation-prompt-rest-pacing-and-refusal-fixes.md),
built the same day (handoff §6u; the link was repointed when the brief moved).
