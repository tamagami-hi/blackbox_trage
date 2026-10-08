# IV blast

**Status:** a plan only (ALG-9, the operator, 2026-10-08): "IV-Blast currently keep it as plan
only we will discuss the specifics later." It was decided on 2026-10-05 as the collection's next
algorithm (ALG-5): "old project is going to get a major change and will be integrated in the
current repo." **Nothing is built, and its rules, its size, its underlyings and its risk are not
written.**

**What it starts from:** the operator's `fintech_kalinga_v2`, a NIFTY weekly-options tool built
around implied volatility: it sells the ATM straddle while IV is calm and leaves on an ATM shift, an
IV jump or a leg stop. The full reading is [origin-fintech-kalinga-v2.md](origin-fintech-kalinga-v2.md).
What "IV blast" will trade is the operator's to decide when the discussion comes.

**It is its own algorithm (ALG-10).** It will bring its own rules and its own risk management, and
none of box arbitrage's rules, the cover rule, the entry gate, the trade proof, its budget, its
stock-option limits, govern it or its making. What it shares is the engine and the Dhan library:
the kill switch above everything (ALG-8), the clock, the run state, the console's shell, Telegram,
storage, login and the pacer.

## What it will need

| from | what |
| --- | --- |
| the Dhan library ([docs/dhan/](../../dhan/README.md)) | the [Option Chain API](../../dhan/reference/option-chain-api.md) (IV, greeks, OI, top of book per strike; one unique request every 3 s) or the feed with IV computed here; the spot; the order desk and the order-update socket |
| the engine ([collection plan](../../plans/next/algorithm-collection-plan.md)) | its switch on the algorithm panel, locked during the trading day (ALG-7), and its two pages; a share of Dhan's limits and a budget of its own (rows 110, 111); a contract no other algorithm holds (row 112); room in the joined subscription (row 113) |
| itself | its subscription list (ALG-3), its evaluation, its execution and journal under `data/iv_blast/`, its profile, its views, its notices; source in `src/iv_blast/` and `ui/src/iv_blast/` |

Machine learning is a separate topic (ALG-11), to be discussed and brought in later; it is not part
of this algorithm's documents.

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | IV blast's decisions: none yet; the engine's ALG rows that concern it are named there. |
| [questions.md](questions.md) | Its open questions, all deferred (rows 114, 115, 117). |
| [build-log.md](build-log.md) | Nothing built yet; the first entry comes with the first commit. |
| [origin-fintech-kalinga-v2.md](origin-fintech-kalinga-v2.md) | The old project as read on 2026-10-05: its two programs, strategy one, the 18,486 snapshots, five defects, and what carries over. |
