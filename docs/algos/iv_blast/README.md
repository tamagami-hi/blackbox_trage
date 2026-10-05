# IV blast

**Status:** decided by the operator on 2026-10-05 as the collection's next algorithm (ALG-5):
"old project is going to get a major change and will be integrated in the current repo."
**Nothing is built and its rules are not written** (§0a row 114). The operator asked for the
documents now and the work later.

**What it starts from:** the operator's `fintech_kalinga_v2`, a NIFTY weekly-options tool that
sells the ATM straddle while implied volatility is calm and leaves on an ATM shift, an IV jump or a
leg stop, with an offline builder of machine-learning datasets beside it. The full reading is
[origin-fintech-kalinga-v2.md](origin-fintech-kalinga-v2.md). What "IV blast" will trade, on which
underlyings and expiries and at what size, is the operator's to decide.

## What it will need

| from | what |
| --- | --- |
| the Dhan library ([docs/dhan/](../../dhan/README.md)) | the [Option Chain API](../../dhan/reference/option-chain-api.md) (IV, greeks, OI, top of book per strike; one unique request every 3 s) or the feed with IV computed here; the spot; the order desk and the order-update socket |
| the engine ([collection plan](../../plans/next/algorithm-collection-plan.md)) | its switch on the algorithm panel and its two pages (§4); a share of Dhan's limits (§5, row 110); a budget (row 111); a contract no other algorithm holds (row 112); room in the joined subscription (row 113) |
| itself | its subscription list (ALG-3), its evaluation, its execution and journal under `data/iv_blast/`, its profile, its views, its notices; source in `src/iv_blast/` and `ui/src/iv_blast/` |

## What is different from box arbitrage

- **It carries market risk.** A short straddle loses when the market moves and when IV rises; a box
  locks its payoff at entry. Its gates are its own, not box arbitrage's.
- **It sells options with nothing covering them.** Box arbitrage's cover rule (ENT-11) forbids a
  naked short; whether IV blast sells naked or buys wings is row 115, and the cover rule is not
  weakened meanwhile.
- **Its margin is Dhan's figure, read and never assumed** (SAF-6); an uncovered short blocks far more
  than a hedged box, so its budget is its own (row 111).

## Open questions

The plan's §0a: 108 to 113 (the engine, shared with every algorithm), 114 (what it trades), 115
(naked shorts), 116 (machine learning), 117 (the old project's data). Each carries the conservative
behaviour taken meanwhile; nothing of IV blast places an order until they are answered, and it
runs in paper first.

## Documents

| document | what it covers |
| --- | --- |
| [origin-fintech-kalinga-v2.md](origin-fintech-kalinga-v2.md) | The old project as read on 2026-10-05: its two programs, strategy one, the 510-column datasets, the 18,486 snapshots, five defects, and what carries over. |
