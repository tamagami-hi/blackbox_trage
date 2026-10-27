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
