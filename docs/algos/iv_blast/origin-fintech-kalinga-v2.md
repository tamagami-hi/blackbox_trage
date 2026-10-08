# Where IV blast comes from: `fintech_kalinga_v2`

**Read on 2026-10-05**, at the old project's last commit `4567baa5` (v3.1.0, 2026-02-03), on the
operator's machine at `~/Learning/1. RUST/fintech_kalinga_v2` (GitHub
`tamagami-hi/fintech_kalinga_v2`). It was not built or run for this survey. The operator's plan for
it: "old project is going to get a major change and will be integrated in the current repo"
(ALG-5). This document records what it is, so that change starts from facts; it decides nothing
about what IV blast will trade (row 114, deferred: ALG-9).

## 1. What it is

A NIFTY weekly-options research tool in Rust 2024, written on Windows from 2025-11-15 to
2026-02-03: about 5,000 lines in one library and two programs.

| program | file | what it does |
| --- | --- | --- |
| `shaktiman` | `src/bin/main.rs`, with `src/lib.rs`, `src/utils.rs`, `src/modules/` | a live or replayed scanner with a ratatui dashboard, and a paper short straddle |
| `kalinga` | `src/hyper_neat/hyper_neat.rs` (835 lines) | an offline builder of labelled datasets for machine learning |

**The name `hyper_neat` is the only HyperNEAT in it.** Its first commit (`6c7db7c1`, 2025-11-25)
was an empty `fn main`; nothing in the repository trains or runs a network. Training was meant to
happen on the datasets it exports. **That machine-learning side is a separate topic (ALG-11),
discussed later; §3 describes it only so that this reading of the old project is complete, and it is
not part of IV blast.**

## 2. `shaktiman`: the scanner and "strategy one"

- **Data, every 60 s in market hours:** a headless Firefox (the `playwright` crate) opens
  nseindia.com's option chain and clicks its CSV download (`#downloadOCTable`); the spot comes
  from Yahoo's `^NSEI` chart API. The file is saved as
  `option_chain_table/<date>/HHMMSS-<spot>-option-chain-ED-NIFTY-<DD-Mon-YYYY>.csv`.
- **Per snapshot:** the ATM (the spot rounded to 50, then the strike with the cheapest straddle
  within ±5 strikes), a synthetic future (ATM + call − put), PCR by OI and by volume over the whole
  chain, the put/call skew (the mean put IV of the five strikes below less the mean call IV of the
  five above, over the ATM's mean IV, in percent), max pain within ±10 strikes, straddle prices
  within ±20, z-scores of IV and OI over the last half hour, a one-dimensional Kalman filter, and a
  "buildup / unwind" strength (0.6 × IV change + 0.4 × OI change, in bands).
- **Strategy one:** after 09:16 it sells the ATM call and put; each leg is bought back when it
  trades above 1.25 times (stop) or below 0.25 times (target) the price it was sold at, or after
  15:00. **Paper only:** `sell_call`, `sell_put`, `buy_call` and `buy_put` are empty functions
  returning `Ok`.
- `--view-logs` is parsed but `main` ignores it. A `LogTerminal` backend writes the dashboard's
  frames to `Terminal_Snapshot/`.

## 3. `kalinga`: the dataset builder (the machine-learning side, ALG-11)

1. **Replays** 47 hand-listed days (2025-11-03 to 2026-01-12), each day's snapshots in time order.
2. **Simulates a short straddle under 16 exit rules in parallel** (rayon). Entry between 09:30 and
   14:00 when the mean IV moved less than 2.5% over the last five snapshots; P&L in index points is
   the entry straddle less the straddle now, at the entry strike; exit when the rule fires or after
   15:00; then it may enter again. The rules combine: the ATM moved up or down from the entry
   strike, IV moved more than 4%, IV stayed under 2%, profit above 2 points.
3. **Writes a 510-column row per snapshot in a trade:**

   | columns | what |
   | --- | --- |
   | 19 | market state: the spot's move since 09:30 over the expected range, the date (for a split by time), IV change over 5, 10, 15 snapshots and the day, the spot's and IV's slopes (least squares and Theil–Sen), a gamma urgency term `ln(1 / (DTE + 0.5))`, the week's and the day's cycle as sine and cosine |
   | 11 | each strike's offset from ATM, ATM −5 to +5 |
   | 7 | the regime: ATM against spot, spot against ATM, max pain, the synthetic future against spot, PCR by OI and by volume, the skew |
   | 231 | **an 11-strike by 21-feature grid around ATM:** for puts and for calls OI, volume, change in OI, IV, last price, change, bid, ask and book imbalance, then per-strike PCR by OI and by volume and mean IV; each as a signed log relative to the ATM's value |
   | 238 | the 7 and the 231 again, as the change since the entry snapshot |
   | 4 | time in the trade, P&L, the ATM's shift, the label |

   **The grid is the image-like part:** strike offset is a spatial axis and the 21 features are its
   channels, the input a convolutional network, or a HyperNEAT substrate laid out by strike, would
   read.
4. **Labels in hindsight:** 1 at each trade's best exit, and at every snapshot within 80% of a peak
   above 2 points; 0 elsewhere.
5. **Selects per day:** the profit after costs is `points × 75 − ₹150` a trade. Within each regime
   ("ATM UP" rules and "ATM DOWN" rules) it keeps the rules whose result is within 11% of the best,
   then keeps both regimes if their bests are within 11% of each other, else the better one.
6. **Exports** `atm-up-multiexit-dataset.csv` and `atm-down-multiexit-dataset.csv`. Earlier
   versions wrote Parquet with polars; the four regime files (153 MB) are in its git history at
   `303bec8a`, and `git restore --source=303bec8a -- Training_Data/Parquet` brings them back. Their
   columns may differ from the CSVs'.

## 4. The data

`option_chain_table/`: **18,486 NSE snapshots over 52 trading days**, 2025-11-03 to 2026-01-21,
about one a minute from 09:15 to 15:30, roughly 85 strikes each with OI, volume, IV, last price,
bid, ask and their quantities for calls and puts; 258 MB, committed to that repository. Weekly
expiries (Tuesdays); on an expiry day the files are that day's expiry.

## 5. Defects found in the reading

None of these was run to confirm; each is read from the source.

1. **Windows-only paths.** `"{}\\{}"` and `Training_Data\\CSV\\…` build paths with backslashes, so
   on Linux `kalinga` and the offline replay find no files and the export lands in a file whose name
   contains backslashes.
2. **Two exit rules sit in the wrong regime.** `condition_seven_g` is named "ATM UP && IV Stable &&
   Profit > 2.0" but tests `curr < owned` (the ATM moved down); `condition_eight_h` is the reverse.
   The regimes are split by name, so those two rules' rows land in the wrong dataset.
3. **The expiry day counts as 7 days to expiry.** `expiry_days` turns a difference of 0 into 7. On
   the day gamma is highest the urgency term is at its lowest and the expected range uses
   √(7/365); and since the week's cycle has a period of 6 (`(7 − DTE) / 6`), the expiry day and the
   day before it share the same sine and cosine.
4. **The datasets overstate what a model would learn.** The 16 rules replay the same snapshots, so
   rows repeat across rules, some with different labels; which rules' rows are kept is chosen from
   the whole day's outcome. Only a split by date gives an honest test score.
5. **Fixed offsets.** `idx − 5`, `− 10` and `− 20` underflow and panic when the ATM sits within 20
   strikes of the chain's edge: never on NIFTY's 85 strikes, but on a shorter chain.

## 6. What carries into this repository, and what does not

| carries over | stays behind |
| --- | --- |
| the strategy ideas: the short straddle, its leg stops, the IV-calm entry, the 16 exit rules, as the operator chooses when the discussion comes (row 114) | NSE scraping and Yahoo: Dhan's [option chain](../../dhan/reference/option-chain-api.md) and the feed replace both |
| the per-snapshot metrics (§2), as specifications to rebuild against this repository's types | `f64` money: this repository counts money in integer units (`common/money.rs`) |
| the 18,486 snapshots, for backtests (row 117) | the terminal dashboard: the console's pages replace it |
| | the stub orders: orders go through the Dhan library's desk, under IV blast's own rules (ALG-10) |
| (the dataset builder, §3, belongs to the separate machine-learning topic: ALG-11) | |
