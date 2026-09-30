# Pre-deploy audit (AUD-1) and the step-2 and step-3 reviews — 2026-09-30

**Status: closed by the planning agent at the candidate,** `main` after step 3 (the operator moved
the cut from step 2 to step 3 on 2026-09-30; AUD-1). What only the operator can do is §4. Findings
follow `docs/plans/next/pre-deploy-audit-plan.md` §2.4.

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
| `4d1461d` | item 6, EVAL-12 | accepted: a strike pair stays out while any exposure or an in-flight entry holds it, in either direction; headroom goes in expected-net order. Off in the operator's profile. | 1,149 |

**Step 3's build agent commits** (review of the code, the tests re-run in isolation, three guards
undone by the reviewer and watched failing):

| commit | item | verdict | tests |
| --- | --- | --- | --- |
| `6d02930` | F1, the loss fail-safe (ENT-6 decisions 2, 3, 5, 6) | accepted: every pass, every unfinished entry, strictly over 1× the expected net, an unknown touch never trips; the loss includes the spread already paid, as decided (row 82, §2) | 1,183 |
| `15254a9` | F2, the qualify floor and the named reasons (decision 1) | accepted: the gate and the retry share on the feed and again at Dhan's quote, the fail-safe re-checked there; every abort names its reason through `abort_entry` | 1,195 |
| `71feb70` | F3, Quote pauses (decision 8) | accepted: a held quote pauses the round, an unread one still rewinds, a drain or the close-by ends the wait | 1,201 |
| `e8c3ebe`, `62e189e` | step 3's last docs | accepted: `e8c3ebe` holds only the plan's move (a chained `git add` failed), `62e189e` the content, and it says so; no link points at the old path | — |

The planning agent's own items (step 2's 3, 4, 5, 7, 8, 9; step 3's core `dcbe600`, P1 `dc45cfb`,
P2 and P3 `db3aaee`, ENT-9 `11b0f8f`; the Telegram notices `c8991da`) and fixes are in handoff
§6as–§6az, §6ba, §6bb and §6be; the operator reviews those.

## 2. Findings

| id | severity | where | failure | state |
| --- | --- | --- | --- | --- |
| A1 | high for live, none for paper | `server/http/execution.rs` | the postback route, public at `algogon.xyz/dhan/*` (not behind Cloudflare Access), forwarded unauthenticated bodies to the executioner; a forged TRADED could journal a fill, a forged REJECTED start a rewind | fixed, `dcaf298` (UPD-6) |
| R1 | low | `server/engine/mod.rs:176` | a cycle that never opened the feed counted as a disconnect; the fifth sent "the market feed keeps disconnecting" | fixed, `7517a17` |
| L1 | low | `dhan/depth_slots.rs` | `plan_slots` quadratic lookup on the trading runtime | fixed, `4cac39d` |
| D4-1 | medium | `Cargo.lock`, rustls 0.23.43 | RUSTSEC-2026-0285: TLS 1.3 handshake messages accepted across encryption levels; the engine is a TLS client to Dhan and Telegram | fixed: rustls 0.23.45, a patch release (`cargo audit` clean but for D4-2) |
| D4-2 | low | `dotenv` 0.15.0 | RUSTSEC-2021-0141, unmaintained, no vulnerability; it reads `.env` once at start | accepted |
| D4-3 | none for the deploy | `ui/` dev tools: vite 7.1.9, vitest 3.2.4, @vitest/coverage-v8 | `npm audit`: 1 moderate, 1 high, 2 critical, all in vite's dev server and vitest's UI server, which run only on the operator's machine; `npm audit --omit=dev` finds 0, and the image carries the built bundle only | open: upgrade in step 8 (the fixes are outside the pinned versions) |
| S1 | decision, not a defect | `execution/share.rs` `rewind_loss` | the fail-safe's loss includes the spread the fills already paid: ₹831.67 of the walkthrough box's ₹1,190.21 before the market moves; a box whose quantity times one tick nears its expected net trips on its first pass and realises more than its expected net even where finishing would pay | the operator's, §0a row 82; paper's "of them, by the loss fail-safe" count on Trade Controls measures it |
| P1 | low | `control/switches.rs`, `control/revisions.rs` | settings and profiles are written to a temp file, fsynced and renamed, but the directory is not fsynced, so a power cut just after a save can keep the old file (never a torn one) | accepted |
| P2 | low | `server/state/execution.rs` | 433 lines after F1 to F3, over the 400 of rule 12 | open: split with step 4a, which rewrites the view path |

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

**Persistence and recovery (area 6).**
- **The journal:** each record is written, flushed and fsynced before the leg it authorises; a
  failed append is truncated back and fsynced, or the journal refuses every later record (poisoned)
  until a restart's replay; a torn tail is cut on open, a corrupt middle refuses to open. Files are
  0600.
- **The carry:** the newest earlier journal (days sorted newest first) is replayed, and every record
  of a box still holding exposure is carried, deduplicated by `(at_ms, event)`. An Establishing box
  carried or left by a restart is now rewound at open (ENT-9).
- **The collector:** projection and Telegram cursors are staged, fsynced and renamed, and move only
  after success; a PostgreSQL outage leaves the day on disk and alerts when the error changes.
- **Files and limits:** settings and profiles are written atomically (P1); the activity journal keeps
  7 days of at most 20,000 records; instruments keep 7 days, subscriptions 14; execution journals
  are never pruned (small; 52 GiB free). Memory over a day waits for the paper day.

**Areas 1, 3, 4, 5, 8 and 10** were covered through the per-commit reviews above and in handoff
§6ae onward (the plan's §2.6), not read again as whole areas tonight.

**At the candidate:** the full sweep (§4 of the verification) passes; `cargo audit` clean but for
D4-2; `npm audit --omit=dev` 0.

**Exports read "dirty".** `export.sh`'s `git_dirty` uses `git status --porcelain`, which counts the
untracked `docs/prompts/`, so every export's version says dirty although `docs/` is excluded from
the image. `docker build` reads the working tree, so an uncommitted source file would be baked in:
export only from a clean `main`.

## 4. What only the operator can do

- Run `--depth-probe` with the engine stopped (rows 58, 66).
- Export from a clean `main` and deploy; the paper day on the candidate is D3, with Live off and the
  rollback ready (`rollback.sh --engine --centrum --list`).
- After the deploy, set the entry stop 15:10 and close-by 15:20 in Trade Controls (the saved profile
  has close-by 15:00 and no entry stop).
- Decide the open §0a rows when convenient; each runs on its conservative reading meanwhile. Row 82
  (the fail-safe's spread) is the one the paper day informs.
