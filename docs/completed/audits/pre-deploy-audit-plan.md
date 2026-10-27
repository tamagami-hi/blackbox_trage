# The pre-deploy audit — plan, 2026-09-29

**Status: the planning agent's audit closed at the step-3 candidate on 2026-09-30** (`130d4fe`,
tagged `candidate-2026-10-01` at `63db3dd`; its findings are the
[pre-deploy audit report](../../reports/2026-09-30/pre-deploy-audit.md), with rustls bumped for
RUSTSEC-2026-0285 in `0a953b5`). **The paper day (D3) and the operator's review are unrecorded and
the operator's;** nothing in this plan is left for an agent to build, and the servers have run
builds past `0.1.1-dev.329` since 2026-10-01 (SAF-2). Moved here from `docs/plans/next/` on
2026-10-27; the rest is as written. It was phase D of the
[roadmap](../../plans/next/audits-and-redesign-roadmap.md), written 2026-09-29; the operator
answered D1–D4 the same day (§8). Decision AUD-1: a detailed, comprehensive audit before anything past `0.1.1-dev.329`
is deployed. The servers stay on `0.1.1-dev.329` until then (SAF-2). §8 lists what the operator
decides.

## 1. What it is, and what it is not

- **It is** a read of the whole engine at one frozen commit, area by area, against what was decided
  ([decisions.md](../../plans/decisions.md)), the maths contract (the plan's §7), the README's rules and the
  handoff's traps (§11). It also runs every check that exists, and runs one paper day on the
  candidate build.
- **It decides nothing.** It reports findings, ranked, each with the evidence. The operator decides
  what is fixed, what is accepted, and whether to deploy. No gate is declared closed by an agent
  (README rule 8).
- **Deploying is not turning live on.** The candidate deploys with Live Trading off (SAF-1). Going
  live is the operator's later decision, on its own evidence (§7).
- **It is not the later audits:** the Rust system-design audit and the full API audit (AUD-2) come
  once the engine settles. §3's area 4 checks only the Dhan calls the deploy depends on.

## 2. How it runs

1. **The freeze.** The operator names the last build step to deploy (question D1). When it lands
   and is reviewed, its commit is the candidate. The audit reads a snapshot of that commit
   (`git archive`), never the working tree, so work in progress cannot leak in.
2. **Read area by area** (§3). The planning agent reads, and may split areas across read-only
   review agents for breadth. Every finding an agent reports is checked by the planning agent
   against the code before it is reported. The operator reviews every report.
3. **Every decision is a checklist item.** Each row of decisions.md marked "in force" at the
   candidate is checked against the code: built as decided, or a finding.
4. **Every finding carries:**
   - an id and a severity (critical, high, medium, low);
   - the file and line;
   - a concrete failure: the inputs or state, and the wrong result;
   - the evidence (the code read, a test, a run);
   - a recommended fix;
   - whether it blocks the deploy.
5. **Fixes go through the build agent** as small handovers, one commit per finding or class, each
   with its guard watched failing. The audit re-checks each fix.
6. **The per-commit reviews already done** (for example §6ae, R1–R6, and U1 on `b5b252a`) count as
   evidence, and are not repeated. The audit reads the whole area, not only the diffs.

## 3. The areas

| # | area | scope | what is checked, beyond each decision in force |
| --- | --- | --- | --- |
| 1 | **Orders and money** | `box_arbitrage/execution/`, `dhan/orders/`, the pre-trade stage (`margin/batch.rs`, `exact.rs`, `confirm.rs`) | **Entries and exits:** all or none; hedge-first and partial exits if built; retries, rewinds and unwinds; a late fill; a fill's identity. **Journal and orders:** never inferring flatness; a refused record never mutating; the journal fsynced before the leg it authorises; a crash between the fsync and the send; placement idempotent through correlation ids. **Live and paper:** a live order only with Live on; paper and live apart; no MARKET order (ORD-1). **Pricing and pacing:** limits from Dhan's quote; exact margin holds; the order pacer at 10 a second. |
| 2 | **The maths** | `box_arbitrage/strategy/`, `watcher/evaluator.rs`, `deep_stage.rs`, `common/` | **Against plan §7:** expected net only; charges from the card; per-unit thresholds; the depth walk and its pad; exact integer money and rounding; stage 2 on 20 levels; the exit rules and their priority; EXT-7's cover. **Evidence:** the golden tests, and `--box-math` reconciled by hand against the card. |
| 3 | **Market data and the hot path** | `dhan/dhan_ws.rs`, `depth_*.rs`, `sockets.rs`, `market_data/`, `watcher/` scheduler, `runtime.rs` | **Decoding:** packet layouts; units (TICK_SIZE in paise); generations; a stale book never live. **Websockets:** the budget, never a sixth; FEED-14's recovery; the depth pool outliving the feed. **Latency:** allocations, locks and formatting on the trading path (CON-8 if built); what runs on which runtime; bounded channels and what they drop (the 32-slot line); `--box-scan` against the 5 ms target. |
| 4 | **Dhan's REST, as the deploy uses it** | `dhan/pacing.rs`, `meters.rs`, `rate_limit.rs`, `quotes.rs`, margin, funds, orders, trades | **Pacing:** each category's pacing; 429 pauses; the quote guard; batch limits (1,000 instruments). **Parsing:** tolerant, numbers or strings; Dhan's error envelope arriving with HTTP 200 (trap, §11); every "-unverified" constant still labelled. |
| 5 | **Run state, the clock and the day** | `control/`, `market/`, `server/engine/`, the scheduler | **Run state:** derived as decided; drains; the entry stop and the close-by (CLK-3); the square-off margin; auto start's edges; the calendar and holidays; IST everywhere. **Across days:** the reset and the carry into the next day; overnight carry and expiry safety; the three drain alerts. **Multi-day uptime:** every long-lived task must survive the day's reset and a feed reconnect (U1 is the class). |
| 6 | **Persistence and recovery** | `storage/`, the journal, `collector/`, `control/revisions` | **Journal:** CRC and torn tail; replay; the carry file. **Collector:** projections idempotent; cursors advancing only on success; a PostgreSQL outage. **Files and limits:** a full disk; settings and profile files written atomically; the activity journal's growth; memory over a day, against the limit actually deployed. |
| 7 | **Server, access and secrets** | `server/http/`, `telegram/`, the sidecar, `release_manager/` | **Routes:** every route and who may call it; spectator's 423; the manual exit's double confirmation; profile input validated. **Telegram:** operator id only; TOTP, replay and lockout. **Secrets:** the access token rides in both feeds' URLs, so no log, event or error may print a URL or a raw body; `.env` never read into a response. **The sidecar and the image:** the login automation's exposure; the image's contents (no `.env` baked in, the user it runs as). **Dependencies:** questions D4. |
| 8 | **The console** | `ui/src/` | **Numbers:** every figure the engine's, none computed; staleness shown. **Access:** spectator locks every control. **The redesign's rules** (if built): 375 px, reduced motion, 8-row tables. **The bundle:** no secret, no dev endpoint. |
| 9 | **Operations** | `compose.yaml`, `Dockerfile`, `release_manager/`, the manual | **Running:** health checks; the restart policy; log rotation; the startup lines (version, runtimes, budget). **Rollback:** a written path back to `0.1.1-dev.329`, tested by export. **The host:** time sync (NTP), since every rule reads the clock; resources. **The deployed compose against the repo's:** the repo's `compose.yaml` sets `mem_limit: 512m`, but `docker stats` on `algo_engine` on 2026-09-29 showed the engine with no limit (126 MiB of 15.56 GiB), so the server runs a compose the repo does not show. |
| 10 | **Docs against code** | `docs/`, `CLAUDE.md`, `README.md` | Each decision's status matches the code; the manual matches routes, variables and commands; §10 and §0a are current. |

**Checked first,** because this session already found their shape:
- tasks that must outlive the day's reset or a feed reconnect (U1);
- the trading path taking the console's lock on every frame (the metrics plan, §1);
- the access token in feed URLs reaching a log;
- the websocket budget's edges (reopen inside a window, concurrent admission, an aborted task);
- index drains still sending MARKET, if ORD-1 is not in the candidate.

## 4. What is run

At the candidate, recorded with real numbers:
- **the sweep:** fmt, the Rust tests, clippy, the sidecar tests, the console's typecheck, tests and
  build, and e2e;
- **the diagnostics:** `--box-math`, `--paper-box`, and `--box-scan` in release mode;
- **the operator's diagnostics,** run by the operator: `--depth-probe` (rows 58, 66), with the engine
  stopped; `--order-reads` if a live account read is wanted;
- **a paper day on the candidate** (question D3). The operator runs it: the full session, 09:14 to
  15:45, in paper, with the console open. It produces a report in `docs/reports/<date>/` covering:
  - feed recoveries and their times;
  - the websocket budget over the day;
  - the depth feed's figures;
  - entries, exits and refusals;
  - latency;
  - the trading path's cost with the console attached (if CON-8 is built);
  - the day's reset and the next morning's start (multi-day uptime).

## 5. What it produces

- **One report per area** in `docs/reports/<date>/pre-deploy-audit/`: findings ranked, each with
  §2.4's fields.
- **A summary:** every finding with its severity and its state (fixed with the commit, accepted by
  the operator, open), the numbers of §4, and the deploy criteria of §6, each met or not.
- **The findings flow into** decisions (anything decided), the plan's §0a (any question) and the
  handoff's §10 (anything left open).

## 6. Deploy criteria (proposed; the operator decides)

1. No open critical finding.
2. Every high finding fixed, or accepted in writing by the operator.
3. The sweep and e2e pass at the candidate.
4. The diagnostics run, with their numbers recorded.
5. The depth probe run by the operator, and rows 58 and 66 answered.
6. A paper day on the candidate, with its report, including the next morning's start.
7. The rollback path to `0.1.1-dev.329` written, and its export tested.
8. decisions.md's statuses match the candidate.

The operator decides the deploy with the summary in hand.

## 7. Going live is separate

Deploying leaves Live Trading off. Before the operator turns it on, the live-readiness evidence is
its own list, not part of this audit:
- the small live test (row 65), which also settles the charge card (rows 1, 69);
- the first live bodies against `--order-reads`, and the error texts (rows 31, 34);
- whether Dhan's data matches the exchange (row 35);
- Telegram control against the real Bot API (handoff §10).

## 8. Answered by the operator, 2026-09-29

- **D1: the candidate is cut after step 3** (the operator, 2026-09-30, replacing "after step 2":
  everything is built, reviewed and merged into `main` before the first paper day, and `export.sh`
  builds from `main` only; `completed/handovers/step-3-handover.md`).
- **D1 as first answered: the candidate is cut after step 2.** Paper and live are one structure: the Live Trading
  switch alone decides whether a new entry's orders are real. So hedge-first (step 3) changes paper
  exactly as it changes live. Step 3 gets its own, smaller audit of what it changes before it is
  deployed.
- **D2: the deploy criteria of §6,** as proposed.
- **D3: the paper day is the candidate's first day on `algo_engine`,** with Live Trading off, so
  every trade is paper, and the rollback to `0.1.1-dev.329` ready. One Dhan account cannot safely
  serve two running engines (they would share its five websockets, and a second login may end the
  first's session), so the candidate replaces `0.1.1-dev.329` rather than running beside it.
- **D4: `cargo audit` and `npm audit`** run at the candidate.
