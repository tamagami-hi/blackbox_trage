# Pre-open verification of `main`, 2026-10-01

**Written by the planning agent at 08:00 IST** for the operator, who exports and deploys. Live
Trading stays off; only the operator turns it on.

## 1. What `main` carries

`main` is 47 commits past `candidate-2026-10-01` (`63db3dd`): steps 4a, 4, 5, 6 and 7 built, and of
step 8 everything but REC-8 (handoff §6bf to §6bt). Not built: **REC-8** (retention in PostgreSQL)
and **step 4b** (the console redesign, with PRE-9's per-box fill deltas and FEED-13's first-book
time on stage 2's card). Neither is needed to trade. The planning agent's review and audit of steps
4 to 8 has not been done beyond this sweep; deploying `main` rather than the tag is the operator's
call.

## 2. The sweep (README), all green

| check | result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo test --offline` | 1,292 passed, 0 failed |
| `cargo clippy --all-targets --offline -- -D warnings` | clean |
| `node --test tests/sidecar/*.test.mjs` | 6 passed |
| `npm run typecheck`, `npm test`, `npm run build` | clean; 307 tests in 38 files; bundle 335.66 kB (102.33 kB gzip) |
| `cargo build && npm run e2e` | 23 passed of 23 |

## 3. Audits

- **`cargo audit`:** 262 crates, no vulnerability. `rustls` is 0.23.45 (`0a953b5`, RUSTSEC-2026-0285
  fixed). `dotenv` 0.15.0, unmaintained (RUSTSEC-2021-0141), stays accepted.
- **`npm audit --omit=dev`:** 0 vulnerabilities in what ships.
- **`npm audit`, development only:** `vitest` (critical, fix 3.2.7, a major), `@vitest/coverage-v8`
  (critical, fix 3.2.7), `@vitest/mocker` (moderate), `vite` (high, 7.0.0 to 7.3.3, fix 7.3.6 within
  the major). None reaches the served console, which is the built bundle. Not upgraded before the
  open; `vite` 7.3.6 can follow after the session.

## 4. Diagnostics, credential-free

- `--box-math`: the charge card, the entry and exit fixtures and one walked box; the unit-by-unit
  oracle agrees on every total.
- `--paper-box`: 71 records replayed from 16,750 bytes, the replayed book matching the live one;
  a cut of 12 bytes is reported as a torn final record. New entries journal `buy_first: true` and
  `leg_gap_ms: 0` (ENT-10).
- `--box-scan` (release, this machine): 215 underlyings, 4,730 contracts, 9,030 evaluations a pass;
  p50 2,281 µs, p95 2,476 µs, p99 2,562 µs, max 2,582 µs against the 5 ms target. The VPS figure is
  the one that matters.

## 5. Guards watched failing this morning

- CON-4, the frame: with `ready` forced true, `left: (true, [])`, `right: (false, ["no instrument
  universe is loaded"])`.
- CON-4, the console: with the frame-driven link undone, 6 console tests failed.
- The exit archive: with the archive moved before the state check, a refused second exit attempt
  left `exit` at `None` instead of `Some(1)`.

## 6. Deploying (the operator's)

```sh
./release_manager/export.sh --engine --centrum
./release_manager/deploy.sh --engine --centrum
```

`deploy.sh --engine --centrum --ship-only` stages the bundle without deploying. Then check:
- `docker ps` and `engine-version.json` show the new version, built from the `main` commit that
  carries this report;
- `/health` answers and `/ready` names its reasons until the session, the universe and the feed are
  up;
- the saved profile loads with the new switches at their loaded values: quote before 20-level
  **on**, quote before orders **on**, 20-level exit walk **off**, pre-quote share **unset** (off;
  the operator's 70 is set on Trade Controls), and no buy-first or leg-gap fields;
- Live Trading **off**.

**Migration `0003_attempts` runs on the first start.** It drops the four empty tables and changes
`execution_order`'s key to `(intent, phase, attempt, leg)`. An image rolled back to any earlier
version would fail its order-row upserts (`ON CONFLICT (intent, phase, leg)` no longer matches a
key), so its collector would stop advancing until rolled forward. Trading does not depend on the
collector; the journal stays the record.

## 7. What only a live session can confirm

- How far each source sits from Dhan's fills (PRE-9), and so which is authoritative.
- How long the promotion quote delays a box's first 20-level book (PRE-7).
- How often Dhan's buy limits come back dearer than the feed's (MRG-9), and how far Margin Sense's
  estimate sits from the exact margin (MRG-10).
- The VPS's scan times, and the pre-quote's effect on exits once the operator sets 70 (EXT-6).
