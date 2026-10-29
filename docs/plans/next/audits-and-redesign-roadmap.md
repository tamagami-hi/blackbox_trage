# Audits, metrics and the console redesign — roadmap, 2026-09-29

**Status: proposed by the planning agent on 2026-09-29, for the operator; A to C built, D closed,
E held (2026-10-27).** A, the metrics inventory, was done on 2026-09-29 (CON-6 to CON-8); B, the
telemetry path, was built as step 4a (`e19503f`, handoff §6bf); C, the console redesign, as step 4b
but for step 4c, placed on 2026-10-29 (rows 126 and 127; CON-5 names each commit). D, the
planning agent's audit, closed at the step-3 candidate on 2026-09-30 (`130d4fe`, AUD-1), and the paper day and the operator's review are
the operator's. E is held until the engine settles (AUD-2), so this roadmap stays in `next/`. The
operator asked for
the audits, the metrics review and the console redesign to be planned phase by phase, while the
build agent works through the build order (decisions §20), and for a detailed, comprehensive audit
before anything past `0.1.1-dev.329` is deployed (AUD-1).

## The phases

| phase | what | output | when |
| --- | --- | --- | --- |
| **A. Metrics inventory** (done; CON-6 to CON-8) | every figure the engine publishes: who writes it, on which runtime and how often, who reads it, which decision it informs | [console-metrics-and-telemetry-plan.md](../../algos/box_arbitrage/completed/telemetry/console-metrics-and-telemetry-plan.md) §1–§4 | **started 2026-09-29** |
| **B. The telemetry path** | take the console off the trading path: the hot path writes only cheap counters, and the background runtime builds every view | the same plan, §5; a build step | after the operator decides A's cuts |
| **C. The console redesign** (CON-5; approved, CON-9 to CON-12) | every page restructured by stage and health; Trade Controls categorised; the flowchart redrawn for the two-stage watcher and the websocket budget; tables capped at 8 rows with a scrollbar; postbacks parsed into readable fields | a redesign plan with a page map ([console-redesign-plan.md](../../completed/console/console-redesign-plan.md)), built as step 4b | after A's cuts, so it lays out only what survives |
| **D. The pre-deploy audit** (AUD-1) | the engine read area by area, each against its decisions: the order and money path; the feeds and the hot path's latency; REST pacing; the journal, recovery and the collector; the server, access and secrets; the console | [pre-deploy-audit-plan.md](../../completed/audits/pre-deploy-audit-plan.md): a dated report per area in `docs/reports/`, findings ranked, each fixed or accepted before deploy | at the freeze: after the last build step the operator wants deployed (D1) |
| **E. The later audits** (AUD-2) | the Rust system-design audit (the operator's prompt, `docs/prompts/RUST_AUDIT.md`) and an API audit (every Dhan call against Dhan's documentation) | reports | held until the engine settles |

## How each phase runs

- **The planning agent** writes the context and the plans. It reads code but writes none (SAF-7).
- **The build agent** builds from a handover.
- **The operator and the planning agent** review each build before the next.
- **Findings** land as decisions (decisions.md), open questions (plan §0a) or open items (handoff
  §10), never as silent fixes.

## Order against the build

Phase B changes the same hot path that steps 1 and 3 touch, so it waits until step 1 lands.
Proposed place: before the redesign (4b), because the redesign reads the views that B builds.
