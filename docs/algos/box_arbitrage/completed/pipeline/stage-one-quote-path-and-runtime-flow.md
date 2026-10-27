# Stage 1 quote checks and an honest engine flow — 2026-10-01

**Status: built 2026-10-01 in `4dc5416` (FEED-18, handoff §6ce), then superseded the same day by FEED-19 (`4ffb35c`, §6cg): the 20-level code is retired. Moved here from `next/` on 2026-10-27 and kept as the record.** Requested by the operator after
disabling 20-level confirmation: Stage 2 says waiting, while the diagram routes trades through it.
The operator wants entries and exits to work through Stage 1 and Dhan's quote without depending
on Stage 2, and the qualifying table to retain its current rule.

## Product requirement

- Disabling 20-level confirmation must show the entry route that actually runs: Stage 1,
  pre-trade quote and exact margin, executioner. A disabled Stage 2 is bypassed, not awaiting books.
- Exits, retries and residual recovery must not appear to require entry confirmation at Stage 2.
- Quote promotion and open-box monitoring use the same quote poll; the flow must show those
  responses and subscriptions where they are configured.
- An applied profile governs the diagram; editing an unapplied draft changes no route.
- The qualifying table continues to show the current watcher pass with the existing gate,
  nearness, margin and duplicate rules. No quote-only candidate is added to that table.

## Architecture and findings

`WatcherConfig::from_profile` chooses `StageTwo::Off`, `Confirms` or `Decides`. `Off` returns
the Stage 1 economics without reading 20-level books for entry admission. The pre-trade stage
still checks Dhan's quote and the exact margin. A quote-free entry requires `twenty_level_decides`
and four live books, so it cannot be authorised by the five-level feed alone.

The existing confirmation switch does not close the depth pool. Its two base sockets stay warm,
and `monitor::closing_of` prefers four live 20-level books for an open box even with entry
confirmation off. `exits.prequote_percent`, when set, carries open legs on the quote poll and
decides merit exits on its quote after the hold. Those are separate behaviours.

The runtime view currently emits `StageTwo -> PreTrade` for every entry, exit and unwind in
all profiles. The frontend also lacks a drawing for the published `Executioner -> Depth` edge.
Both need correction. Retained counters represent earlier traffic, not proof that a disabled
route is currently running.

## System design

Build the route from the applied profile on the background view path. Publish a bypassed state
for disabled Stage 2. Select the source of the entry edge from the confirmation setting and
keep the direct Stage 1 exit/recovery edge. Describe quote polling and promotion separately
from entry confirmation. Each published edge has a current enabled flag; its count remains
optional and only carries an existing counter that measures that traffic.

Draw every published route with a line or an orthogonal path. A disabled route cannot pulse;
neither can an untracked route pretend to have measured traffic. A mode or route change must
discard a pulse from the previous path. The fourteen existing nodes, keyboard selection,
responsive scrolling and reduced-motion behaviour remain the basis.

## Technical verification

Write failing guards for confirmation off, on and decides; exit/recovery bypass; applied versus
saved profiles; quote riders; disabled edges and their retained counts; every edge drawn;
and stopped/draining states. Reuse the profile fixtures and watcher's existing depth tests.
Then update the backend view, types, factories and renderer together. Watch the new guards fail
with each fix undone.

Run the README sweep and the credential-free diagnostics in a temporary home. The real engine
E2E must read its published routes and verify them in the browser. SSH to `algo_engine` is
authorised for read-only inspection; on this session both attempts failed locally (system SSH
configuration permissions, then a network sandbox refusing the socket). No host observation
can be claimed from those attempts.

## Task list

1. Trace confirmation, promotion, entry, exit and socket ownership.
2. Add the failing runtime-route and rendering guards.
3. Build the dynamic runtime view and draw every route honestly.
4. Clarify the confirmation toggle's actual effect and preserve the qualifying table rule.
5. Verify, record the investigation and update the living docs in the same change.

## Open scope

The operator has been asked whether to add a separate websocket switch that closes the pool
and selects quote tracking, or retain the existing sockets and fix the confirmation bypass.
The diagram work proceeds independently of that answer. No trading profile or VPS switch is
changed by this task, and no deployment is authorised.
