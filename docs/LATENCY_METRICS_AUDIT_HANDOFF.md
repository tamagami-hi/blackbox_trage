# Latency and freshness metrics: audit and implementation handoff

Date: 2026-09-22  
Audited revision: `6821ab0e0efda0a39409ef6241991ba432e5e009`  
Status: source audit completed; recommendations below are not implemented.

## 1. Task context and user intent

The user requested an audit of the latency metrics: which provide useful information,
which are misleading, and which are dashboard noise. After an initial audit, the user
clarified that the placeholders will be used later and requested a second audit of
newly landed work. The latest change adds universe-wide oldest-update age and a
never-updated count.

The user then requested this comprehensive handoff for another agent. Creating this
document does not mean the implementation, removals, or deployment have been approved
or completed. Use the next task instruction to establish the implementation scope.

**Preserve intentional placeholders.** Do not remove or hide universe scan, order
placement, backend total, or overall total merely because they are not implemented.
Their future measurement boundaries need definition; being unbuilt is not a defect.

Main conclusion: oldest-update age and never-updated counts are valuable additions,
but the current implementation does not provide a continuously current guarantee of
executable book freshness. Correct those semantics before treating the numbers as
trading readiness signals.

## 2. Evidence and limits

- Reviewed source code, recent commits, metric producers, snapshot propagation, SSE,
  frontend rendering, and existing tests. An independent review confirmed the four
  new findings below.
- No live deployment measurements, packet capture, broker latency benchmarks, or
  production verification were performed.
- Existing focused tests passed: 24 Rust market-data tests and 11 feed-panel tests.
- No application source was changed by the audits. This handoff is a documentation
  addition, not an implementation report.
- Recheck HEAD and the working tree before acting. Line numbers in this document
  describe the audited revision; use function names to find moved code.
- Treat implementation as authoritative when older documentation disagrees. For
  example, `ARCHITECTURE_BUILT.md` section 11 still describes an earlier metric set
  and planned sums. It does not accurately describe all current measurements.

## 3. Relevant files and data flow

| File | Role |
| --- | --- |
| `src/dhan_api/dhan_ws.rs` | Reads messages; decodes binary frames; takes monotonic timestamps; applies market updates; records frame gaps and completed sweeps. |
| `src/market_data.rs` | Instrument state, separate quote/depth/supplemental freshness, generations, activity counts, sweep tracking, oldest-update aggregation. |
| `src/metrics/latency.rs` | Two 256-sample rings, nearest-rank percentiles, and three backend placeholders. |
| `src/server/state.rs` | Copies coverage into `MarketDataView`; initializes generations; derives snapshots. |
| `src/server/http.rs` | SSE publication, publication timestamp, heartbeat, feed age, configurable publication interval. |
| `ui/src/stores/engine.ts` | Receives SSE; derives browser delivery estimate using wall clocks and a 128-sample window. |
| `ui/src/panels/LatencyUniverse.tsx` | Renders latency rows and frontend-only overall placeholder. |
| `ui/src/panels/FeedTelemetry.tsx` | Renders feed age, activity, sweep coverage, oldest update, and never-updated suffix. |
| `ui/src/types/api.ts` | Frontend snapshot contract. |
| `tests/market_data/state.rs` | Market state, freshness, generations, sweeps, and oldest-update tests. |
| `tests/metrics/latency.rs` | Ring arithmetic, percentile behavior, placeholder distinction. |
| `ui/tests/panels/FeedTelemetry.test.tsx` | Feed-panel display tests. |
| `ui/tests/support/factories.ts` | Typed snapshot fixtures; update when contracts change. |

Current path:

```text
WebSocket binary message
  -> decode_frame
  -> elapsed_us from connection-local Instant
  -> MarketState::apply_frame
       -> on second rollover: refresh_oldest BEFORE applying packets
       -> apply packets and close completed sweeps
  -> EngineState::feed_frame copies coverage and records intervals
  -> snapshot / SSE publication
  -> browser store
  -> feed and latency panels
```

Text messages also update feed activity and the frame-interval series, but do not
call `MarketState::apply_frame`. SSE heartbeats derive snapshots without refreshing
the cached oldest-update age in `MarketState`.

## 4. Confirmed findings in the new implementation

### F1 — High: oldest-update age freezes during silence

Location: `MarketState::apply_frame`, approximately lines 652–662; `refresh_oldest`,
approximately lines 690–708.

The aggregate is refreshed only when an incoming binary frame crosses a second
boundary. It is a cached duration, not a timestamp that advances with the clock.
If binary traffic stops, the displayed age remains unchanged even while SSE
heartbeats continue. Text-only traffic does not update this aggregate either.

Example: the panel reports 200 ms. Ten seconds without binary frames later, it can
still report 200 ms. The separately calculated feed age may increase, but that does
not make the oldest-update value correct.

Required behavior:

- A current age must advance during silence, including while the connection remains
  open and only heartbeat publications occur.
- If the value is deliberately a historical sample, expose its measurement time and
  label it as sampled; do not present it as current freshness.
- Disconnection and generation changes must not make old measurements look live.

Implementation options to evaluate, not a prescribed architecture:

1. Refresh on a bounded timer in the owner of market state, independently of packets.
2. Store the sampled age and its monotonic measurement time, then derive elapsed age
   when publishing. This gives the age of the sampled oldest observation, not an
   exact new minimum after subsequent updates; document that limitation or refresh
   the aggregate as necessary.

Do not scan the entire universe per packet. Preserve the intent of bounded telemetry
work. Do not compare connection-local monotonic offsets across generations or with
browser wall-clock timestamps.

### F2 — High for trading interpretation: any update is not book freshness

Location: `refresh_oldest`; `ContractState::updated`; `MarketState::apply`.

The aggregate reads `last_update_at`. Every recognized routed update advances that
field, including OpenInterest and PreviousClose. Those packets correctly leave
`depth_at` unchanged. Consequently, a contract may have recent activity while its
executable bid/ask book remains old or has never arrived.

This is not an error if the metric explicitly means instrument activity. It is an
error to interpret it as the maximum age of all executable books, as the latest
commit narrative suggests.

Recommended distinction:

| Concept | Appropriate source | Meaning |
| --- | --- | --- |
| Instrument activity age | `last_update_at` | Time since any recognized update for the instrument. |
| Spot quote age | `quote_at` | Time since a quote-bearing update in this generation. |
| Option book age | `depth_at` | Time since a depth-bearing update in this generation. |
| Decision input age | Actual quote/depth stamps for the selected legs | Age of the data used by that particular decision. |

Retain activity coverage if useful, but label it accurately. If the intended metric
is usable-data freshness, aggregate spot quotes and option depth with explicit
missing-data counts. A recent timestamp alone does not establish valid prices,
available quantities, or sufficient depth; preserve those separate checks.

A whole-universe maximum is an operational diagnostic. One inactive contract outside
the chosen trade should not automatically disqualify unrelated fresh legs. Future
strategy checks should use the inputs for the actual candidate.

### F3 — Medium: scan occurs before the frame it accompanies is applied

Location: `MarketState::apply_frame`, `refresh_oldest` call before the packet loop.

The scan sees the previous state. Consider a first frame at 1.1 seconds containing
updates for the entire universe: the scan finds everything unheard-from, then the
packet loop populates everything, but the published aggregate remains null with all
instruments counted as never updated until another scan occurs.

On a sparse stream with one complete frame each second, the aggregate can consistently
report the previous frame's age immediately after the current frame refreshed all
instruments.

Required behavior: when a frame triggers the scheduled aggregation, aggregate after
applying its packets. Preserve the existing completed-second accounting for activity
counters; do not move all rollover logic blindly. Moving the scan alone does not fix
F1's silence behavior.

### F4 — Medium: never-updated information is lost before first activity

Locations: `MarketState::begin_generation` around line 604;
`EngineState::feed_generation` around lines 828–835;
`FeedTelemetry.tsx` around lines 98–105.

Internal market state correctly initializes `never_updated` to the route count.
However, `feed_generation` exports `MarketDataView::default()`, so the snapshot starts
with zero. `feed_subscribed` publishes the subscription count without copying initial
coverage. Correct coverage normally arrives later through `feed_frame`.

The UI also suppresses the count whenever `oldest_update_age_us` is null, displaying
only a dash. Thus even a correct internal all-missing count is invisible precisely
when no instrument has reported.

Required behavior:

- Publish initialized coverage at the appropriate generation/subscription boundary,
  without waiting for a first market frame.
- Render missing count independently of whether an age exists.
- Distinguish an empty universe, a populated universe awaiting data, partial coverage,
  and full coverage.
- Reconnect must invalidate old-generation coverage immediately.

## 5. Current metrics: retain, clarify, or de-emphasize

These are audit recommendations, not approval to remove features.

| Metric | Recommendation | Interpretation and limitations |
| --- | --- | --- |
| Oldest update and never updated | Keep prominently; fix F1–F4. | Useful activity/freshness diagnostics once the intended data type is explicit. |
| Feed age | Keep. | Age since a received data/text frame; not proof that usable quotes or depth arrived. |
| Instruments updated per second | Keep. | Breadth of activity. Counts all recognized updates, not only fresh executable books. |
| Updates per second | Keep. | Throughput, useful alongside distinct instrument count. |
| Updates in last frame | Secondary diagnostic. | Batch size context; not itself latency. |
| Full-universe sweep duration | Keep as secondary coverage diagnostic. | Time to hear from every route, dominated by the slowest or silent instrument. |
| Sweep progress | Keep in diagnostics. | Explains an incomplete sweep. |
| Sweeps completed | Low-value main-panel metric. | Mainly useful for troubleshooting sweep tracking. |
| Frame arrival interval | Keep as feed cadence diagnostic. | Does not establish transport latency or engine processing speed. |
| Frontend update | Correct definition or measurement. | Currently a cross-clock delivery estimate, not render duration. |
| Universe scan placeholder | Preserve. | Define one scan's work and start/end boundary before instrumentation. |
| Order placement placeholder | Preserve. | Define send-to-acknowledgement separately from fill completion. |
| Backend total placeholder | Preserve; define a directly timed path. | Do not derive by adding unrelated intervals or percentiles. |
| Overall total placeholder | Preserve; explicitly define endpoints. | Trading execution and browser display are different paths. |

### Sweep limitations that remain

- `close_sweep` waits until all routes have been seen. One silent instrument prevents
  the next sample, leaving old last/p50/p99 values on screen.
- Supplemental packets count toward completion; completion does not guarantee all
  depth books refreshed.
- Packets within one frame share one timestamp. A sweep can complete with a zero
  measured interval without implying zero processing cost.
- A completed historical sweep and current worst age answer different questions.
  The new oldest-age metric does not make sweep duration a processing latency.

### Frame interval limitations that remain

In `dhan_ws.rs`, the timestamp is taken after `decode_frame`. Differences therefore
reflect feed activity, batching, scheduling, previous processing, and current decoding.
Text messages enter the same interval series. Reading buffered messages quickly can
produce small gaps even when the buffered data is old.

If the desired meaning is application-observed message arrival, timestamp immediately
after yielding the message and before decoding. That still is not exchange-to-engine
transport latency. Processing duration requires its own start and end timestamps.

### Frontend metric limitations that remain

`ui/src/stores/engine.ts` calculates:

```text
max(Date.now() - frame.published_at_ms, 0)
```

This subtracts clocks on different machines. Clock offset can dominate the result,
and negative values are silently converted to zero. The timestamp is taken before
the store update and rendering. It also excludes waiting before SSE publication,
whose configured default interval is 250 ms.

Do not simply substitute `performance.now()` for `Date.now()` in that subtraction:
the browser monotonic clock and server epoch have incompatible origins. For exact
local durations, measure both endpoints in the same monotonic clock domain. For a
browser-to-server diagnostic, a browser-measured request round trip is useful, but
it measures RTT, not one-way SSE latency. A cross-clock estimate needs explicit
clock-offset uncertainty. Rendering duration is a separate measurement.

## 6. Percentiles and measurement lifecycle

Current backend windows hold 256 samples; the frontend window holds 128. The
nearest-rank implementation is tested. At full capacity, backend p99 is the
third-highest sample and frontend p99 the second-highest.

Required clarity:

- Label the column `p99`, not `worst 1%`. It is a percentile boundary, not an average
  of the slowest one percent or the absolute maximum.
- State that these are recent event-count windows, not fixed time windows.
- Expose enough sample-age information to distinguish a current series from one
  that stopped receiving observations.
- Define retention/reset behavior for reconnect, trading-day reset, and universe
  changes. Backend interval rings currently clear on session reset, not merely on
  reconnect; frontend history persists unless explicitly reset.
- Separate old-generation history from current-generation freshness. Retaining
  history can be valid if clearly represented.
- Never add component p99 values to produce total p99. Record end-to-end durations
  for matched events and calculate percentiles over those durations.

Do not introduce a monitoring platform or a new dependency merely to change labels
or fix cached-age behavior. A time-based window or histogram is a later design choice
if the operational need warrants it.

## 7. Definitions for future instrumentation

Preserve the planned rows, but write these boundaries down before implementing them.
These proposals are not claims that the execution system exists today.

| Measurement | Proposed boundary |
| --- | --- |
| Frame processing | Before decoding a received binary message → after applying its market state updates. |
| Strategy evaluation | Start → finish of a defined evaluation unit; distinguish one affected underlying from a full-universe pass. |
| Decision to submit | Decision accepted → actual request dispatch, including internal waits on that path. |
| Submit to acknowledgement | Request dispatch → broker response/acknowledgement; identify the precise acknowledgement source. |
| Multi-leg completion | First actual fill → final required leg fill, with incomplete outcomes represented separately. |
| Backend end-to-end | Receipt of the relevant triggering update → chosen backend endpoint for that same decision. |
| Console delivery/render | Explicitly separate publication-to-receipt estimate, local store processing, and rendering. |

Account for rejected, failed, and timed-out requests separately so a success-only
latency series does not conceal the slowest failures. Define units consistently.
Do not infer exchange delivery delay from an instrument's last-trade timestamp;
that timestamp does not necessarily identify the creation of the received book.

## 8. Suggested implementation sequence

1. Recheck current code and relevant repository instructions. Confirm whether any
   finding has already been fixed. Preserve unrelated work.
2. Settle metric meanings: keep activity age as activity, or explicitly introduce
   quote/depth freshness. Avoid silently changing an API field's meaning.
3. Write focused regression tests for F1–F4 and verify they fail for the intended
   reason against the current implementation.
4. Fix initialization/export and independent missing-count display.
5. Fix aggregation ordering, then clock advancement during silence. Ensure the
   chosen design has bounded cost and correct generation handling.
6. Align labels, API types, fixtures, and tests with the chosen semantics.
7. Correct percentile labeling and expose measurement recency where appropriate.
8. Address frontend timing and frame-interval definitions as separately scoped
   changes; do not misrepresent a label-only change as a measurement fix.
9. Update contradictory metric documentation and run relevant checks/review.

Do not expand this telemetry task into strategy implementation, live order submission,
deployment, or a dashboard redesign. Follow the user's next instruction for scope.

## 9. Regression and acceptance matrix

Use controlled clocks and small deterministic universes. Avoid tests requiring a
real feed, credentials, market hours, or long sleeps.

| Case | Expected evidence |
| --- | --- |
| Nonempty universe, no messages | Snapshot exports the correct missing count; UI displays it even with null age. |
| Empty universe | Clearly distinct from nonempty/all-missing; no misleading fresh-zero claim. |
| First full-universe frame crosses a second boundary | Aggregate reflects the frame just applied when scheduled refresh executes. |
| First frame within the initial second | Behavior is explicitly bounded and documented; no accidental indefinite waiting. |
| One full-universe frame each second | Published scheduled aggregate is not consistently one frame behind. |
| Binary feed becomes silent | Age increases across heartbeat publications or is explicitly marked as a historical sample. |
| Only text/control traffic arrives | Book freshness does not reset; stale data remains distinguishable from a live connection. |
| One instrument never reports | Missing count remains nonzero; maximum over observed instruments does not conceal it. |
| Only supplemental packets arrive | Activity may advance; quote/depth freshness remains unchanged or missing. |
| One book goes quiet, others update | Worst book age advances; identify the metric as whole-universe diagnostic. |
| Reconnect | Internal state, exported snapshot, and UI invalidate prior-generation freshness before first new packet. |
| Session reset | Metric values, missing counts, and retained history follow the documented lifecycle. |
| Partial/malformed/unrouted input | Only valid relevant updates affect freshness; receiving bytes alone is insufficient. |
| SSE and snapshot API | Same underlying freshness semantics; neither silently returns a frozen current-age value. |
| Percentile presentation | `p99` label and sample-window/recency semantics match actual calculations. |

The existing reconnect test only checks `MarketState`; add coverage through exported
snapshot and UI. Existing oldest-update tests provoke another frame to trigger the
scan, so they do not establish correct behavior during actual silence. The current
UI test explicitly expects a dash when everything is missing; revise that expectation
if implementing the independently visible missing count.

## 10. Verification commands and previous results

Executed during the second audit, against the audited revision:

```sh
cargo test market_data::tests -- --nocapture
```

Result: 24 passed, 0 failed.

From `ui/`:

```sh
npm test -- --run tests/panels/FeedTelemetry.test.tsx
```

Result: 11 passed, 0 failed.

These results verify existing tests only. They do not prove the findings fixed or
establish coverage percentage. The commit message reports broader checks, but those
were not rerun as part of this audit.

After implementation, run checks appropriate to changed code, including the new
regressions and relevant repository-required checks. Available commands include:

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

From `ui/`:

```sh
npm test
npm run typecheck
npm run build
```

Review the final diff for unrelated changes, measurement boundaries, reset behavior,
clock-domain mistakes, and telemetry work added to the per-packet path. Report actual
results and limitations rather than repeating this audit's historical test counts.

## 11. Completion criteria for an implementation task

- Current-age displays cannot silently freeze during missing traffic.
- Instrument activity and executable-book freshness are not conflated.
- Missing inputs remain visible before first data and immediately after reconnect.
- A scheduled aggregate reflects the current frame after that frame is applied.
- Intentional future placeholders remain intact and visibly unbuilt.
- Feed cadence, processing duration, browser delivery, and execution timing have
  distinct definitions; totals are not sums of unrelated quantities.
- Targeted regression tests demonstrate the corrected behavior across state,
  snapshot/SSE, and UI boundaries.
- Documentation states what each measurement proves and what it does not.

## 12. Reference material used in the audit

- [MDN: Performance.now](https://developer.mozilla.org/en-US/docs/Web/API/Performance/now)
  explains monotonic local timing versus adjustable wall clocks.
- [Prometheus: Histograms and summaries](https://prometheus.io/docs/practices/histograms/)
  explains quantiles, window semantics, and aggregation limitations. This is background
  for metric interpretation, not a recommendation to add Prometheus to this project.
