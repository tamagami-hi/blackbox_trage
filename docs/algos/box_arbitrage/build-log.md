# Box arbitrage: build log

What was built in box arbitrage, newest last, from 2026-10-08 (ALG-6). Everything before is in the
engine's [handoff](../../plans/phases-5-to-8-handoff.md) (§6ce to §6cz there, §6bf to §6cd in `docs/completed/build-log/`, and the archive); its §6
table maps every closed step.

## B1. The console's starter profile proposes the decided close-by, entry stop and pad, 2026-10-27

**Found in the 2026-10-27 audit.** The draft Trade Controls offers for a new profile
(`ui/src/box_arbitrage/stores/starter.ts`) still proposed a 15:00 close-by, no entry stop and a
120% margin pad, all replaced on 2026-09-29 (the engine's decisions §21).

- **Built:** the starter proposes `close_by_ist_minute` 920 (15:20), `entries_stop_ist_minute` 910
  (15:10) and `pad_percent` 100, the values of [CLK-3](decisions.md) and the operator's values in
  §19 ("entry stop, close-by: 15:10, 15:20"; "margin pad: 100 (none)", row 42). Nothing else in the
  starter changed; it is still a draft the operator reads and edits before saving.
- **Checked against the server's validation** (`control/validation.rs`): the close-by is inside the
  session and 10 minutes before the 15:30 close (at least 5 needed); the entry stop is inside the
  session and before the close-by; the pad is within 100 to 500. The intraday checks do not apply
  to the starter's `margin` product.
- **Left alone:** the test fixtures that carry other values on purpose (`ui/scripts/e2e.mjs`,
  `TradeControls.test.tsx`, the `--paper-box` fixture, the bench profile); none claims to be the
  decided profile.
- **Verified:** 1,261 Rust tests, 281 console tests in 38 files, e2e 36/36, all unchanged; no test
  pinned the old values. No new test: the starter is outside rule 10's areas.
- **Corrected:** `completed/execution/live-order-cycle.md` §5 said a new profile starts at a 120%
  pad; it now notes the replacement.

## B2. PRE-9's remainder and UPD-7 placed together as step 4c (rows 126, 127), 2026-10-29

**The operator's answers; nothing is built.**

- **Row 126, what is left of PRE-9:** per box, live only, on Trade Telemetry: each leg's price on
  Dhan's quote and on the 5-level feed; Dhan's fill; the deltas quote−fill and 5-level−fill;
  realised net against each source's predicted net. "The 20-level source, the 'winner' and the bias
  follow-up are dropped." [PRE-9](decisions.md) is restated. The winner, with a pointer to the
  2026-10-01 text, is in the engine's decisions §21, beside the 20-level arm FEED-19 retired then.
- **Row 127, where UPD-7 goes:** "UPD-7 and the PRE-9 remainder are built together as one step,
  '4c, telemetry deltas', after B. Add it to §20." Step 4c is in decisions §20, below B and C,
  in a table of its own: the operator did not say whether it comes before or after C, so that
  order is theirs to set.
- **Built already, unchanged:** each quoted entry journals the 5-level feed's and the quote's net
  and per-leg turnover (`EntryIntent.sources`, `f35bed2`), with PRE-11's quoted book; the collector
  projects them into `box_figures` (`497704d`). The console shows no per-box delta.
- **Records:** rows 126 and 127 leave the questions, which now hold 22 rows. CON-5, §20's step 4b
  and the status lines that cited the two rows name step 4c.

## B3. Step 4c placed between B and C (ALG-16), 2026-10-29

**The operator's answer of that afternoon; nothing is built.** "The order is: deploy the token
fetch, then a paper day, then B, then 4c, then C." "C is only needed before a second algorithm
trades. 4c gives live evidence (quote against fill) that box arbitrage needs now."

- **Recorded:** the engine's decisions §20 lists 4c between B and C in its main table, and ALG-16
  carries the full order. [UPD-7 and PRE-9](decisions.md) say after B and before C. B2's open
  point, 4c's order against C, is answered here; B2 stays as the morning's record.
- **Unchanged:** what 4c holds (rows 126, 127): PRE-9's per-box, live-only deltas on Trade
  Telemetry and UPD-7's box-versus-broker delta. None of it is started: B comes first, and B waits
  for the token fetch's deploy and a paper day, which only the operator says have happened.

## B4. Rows 5, 96, 100 and 129 answered: reset to saved, the idle poll, Margin Sense's 8 and UNI-4's divisor, 2026-10-29

**The operator's answers of that afternoon; nothing is built, since the code already does each.**

- **Row 5:** "accept your proposal. Reset is decided as built; close the row."
  [CON-13](decisions.md), new in §17: reset to saved restores the selected profile's last saved
  revision into the draft, never factory defaults or a live-state rollback (`reset()` in
  `ui/src/box_arbitrage/stores/profile.ts`, since `25b2726`).
- **Row 96:** "accept. The idle quote poll stays; close the row." Recorded on
  [PRE-8](decisions.md): since FEED-19 the idle call is the only quote that marks open boxes and
  decides their exits, and it feeds ENT-14's in-flight checks, when no command is waiting; a
  command that meets it waits at most one 1.2 s window (`forward` in `margin/poll.rs`).
- **Rows 100 and 129, together:** "Margin Sense stays at 8 calls a second. It rises only after a
  measured session, by a figure I set." "UNI-4 is amended: the divisor is Margin Sense's batch,
  whatever it is, not a fixed 16." [MRG-8 and UNI-4](decisions.md) say so; the 16 of 20 decided on
  2026-09-29 and the fixed ÷16 are in the engine's decisions §21. In the code, `BATCH` and
  `NON_TRADING_BACKGROUND_PER_SECOND` are 8 since `286abc6`, and `cover_time` divides by `BATCH`.
- **Row 77 stays open** until after the token deploy and a paper day; its meanwhile says what the
  code does.
- **Records:** the questions hold 18 rows. The margin plan's and the hedge-first plan's status
  lines point at the amended decisions, and the margin plan's "not built" is corrected.
