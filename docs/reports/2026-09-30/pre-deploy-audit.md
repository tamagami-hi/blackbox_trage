# Pre-deploy audit (AUD-1) and step-2 reviews — 2026-09-30

**Status: in progress.** Written by the planning agent while step 2 is finished; the candidate is
cut after step 2 (D1), and this report is closed at that commit with a diff re-read of everything
after `e298ca4`. Findings follow `docs/plans/next/pre-deploy-audit-plan.md` §2.4.

## 1. Reviews of the build agent's step-2 commits

| commit | item | verdict | tests re-run |
| --- | --- | --- | --- |
| `0df7a45`, `74541cd` | 0, the probe's fixes (P1–P4, W1, N1) | accepted; a main-feed drop with a Dhan code other than 805 still reads as the budget (read the pasted code) | 1,095 |
| `01c2883` | 0b, FEED-16, spots by REST | accepted with S1, S2 | 1,110 |
| `f1beea6` | the `engine/mod.rs` split | accepted: a pure move, three visibility lines | — |
| `40cf5e5` | S1, S2 | accepted | 1,118 |
| `7486f49` | FEED-17 and the `loaded_for` fix | accepted; R1 found (fixed, `7517a17`) | 1,126 |
| `f0af385` | item 1, PRE-5 | accepted: updates on their own unbounded lane, served after the authority switch and before priced commands | 1,127 |
| `4ba7762` | item 2, ENT-7 | accepted: a fill on an entry leg of a box aborted flat is journalled and makes the box a residual, unwound on the next pass; the dead-unwind count starts at nought. **Not covered:** a late fill on an exit leg (step 5). | 1,135, clippy clean |

The planning agent's own items (3, 4, 5, 8, 9) and fixes are in handoff §6as–§6az; the operator
reviews those.

## 2. Findings

| id | severity | where | failure | state |
| --- | --- | --- | --- | --- |
| A1 | high for live, none for paper | `server/http/execution.rs` | the postback route, public at `algogon.xyz/dhan/*` (not behind Cloudflare Access), forwarded unauthenticated bodies to the executioner; a forged TRADED could journal a fill, a forged REJECTED start a rewind | fixed, `dcaf298` (UPD-6) |
| R1 | low | `server/engine/mod.rs:176` | a cycle that never opened the feed counted as a disconnect; the fifth sent "the market feed keeps disconnecting" | fixed, `7517a17` |
| L1 | low | `dhan/depth_slots.rs` | `plan_slots` quadratic lookup on the trading runtime | fixed, `4cac39d` |

## 3. Areas read so far

**Server, access and secrets (area 7).**
- The access token rides the feed and depth URLs; tokio-tungstenite 0.30's async connect maps a
  failure to `Error::Io` (`connect.rs:91`), so no connect error carries the URL. The sync client's
  `UnableToConnect(uri)` is not used.
- The Telegram bot token rides the Bot API URL; both paths drop reqwest's error text.
- The console is behind Cloudflare Access; the apex's `/dhan/*` (OAuth callback and postbacks) is
  not, by design, since Dhan must reach it.

**Operations (area 9).**
- **The server was resized.** `algo_engine` now has 4 cores, 15 GiB of memory (14 GiB free) and
  61 GiB of disk (52 GiB free). The limits and comments written for the earlier 1 GiB, 2-core,
  20 GiB box no longer bind, and must not be "fixed" as if they did:
  - the login sidecar's `mem_limit: 512m` (`compose.algo_engine.yml`) stays, as a guard against a
    runaway Chromium (measured peak 167 MiB), not for the host's sake; its comment's "908 MiB box"
    is stale;
  - the engine has no memory limit (`docker inspect`: 0), using about 92 MiB; the repo root's
    `compose.yaml` 512m is a local file, not the deployed one, which closes the audit plan's
    "deployed compose against the repo's" item;
  - the two runtimes of two workers (RT-1) were sized for two cores; on four, trading and background
    no longer share cores. More workers change the trading path, so they wait for a measured paper
    day on this host;
  - the 5 ms scan target was set for a two-core host, so it is conservative here.
- Rollback: `rollback.sh --engine --centrum --list`; a failed health gate rolls the image back
  automatically; the data volume is never touched.
- The server's active profile (`box_profile_1`, revision 2) validates under the new build (a
  throwaway test, not committed): margin, close-by 15:00, no entry stop (so entries stop at 15:00),
  limit, IOC, band one, selector every 12 s. The operator sets 15:10 and 15:20 before the session.

**The maths (area 2).** `--box-math`: every walked total agrees with the unit-by-unit oracle; the
exit fixtures give HOLD, PROFIT_CAPTURE and EDGE_CONVERGED as the plan's §7 table. `--paper-box`:
71 records replay to the live book, and a cut tail is reported.

## 4. Still to do before the deploy

- Review items 6 and 7 when they land; re-read everything after `e298ca4` at the candidate.
- Persistence and recovery (area 6) and the remaining areas at the candidate.
- The sweep and `cargo audit` / `npm audit` (D4) at the candidate.
- The operator's depth probe (rows 58, 66), and the paper day on the candidate (D3).
