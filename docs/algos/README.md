# The algorithms

The project is a collection of algorithms on Dhan (ALG-1); each algorithm's documents live in its
own folder here. The Dhan library's are in [docs/dhan/](../dhan/README.md); what is shared by every
algorithm (the living authorities, the manual, the release checks) stays in `docs/plans/`,
`docs/manual/`, `docs/completed/` and `docs/reports/`. The whole design is the
[collection plan](../plans/next/algorithm-collection-plan.md).

| algorithm | status | front page |
| --- | --- | --- |
| box arbitrage | built; on `algo_engine` as `0.1.1-dev.562` since 2026-10-22 (`5f850ba`'s record); `algo_engine_2` was live on `0.1.1-dev.544` on 2026-10-05, its state since unverified | [box_arbitrage/](box_arbitrage/README.md) |
| IV blast | a plan only (ALG-9): decided 2026-10-05 (ALG-5), nothing built, its rules discussed later; its build steps D and E stay a proposal, blocked by ALG-9 and rows 114, 115 and 117 (ALG-16, 2026-10-29) | [iv_blast/](iv_blast/README.md) |
| an index algorithm | prepared by the operator, who will provide its context and docs later (ALG-12) | no folder until they come; it gets one like the others, and a card on the algorithm panel |

## How an algorithm's folder is kept

- **`README.md`,** its front page: what it is, its status, what to read for which work.
- **`decisions.md`, `questions.md` and `build-log.md`,** its own (ALG-6, 2026-10-08): what is
  decided, what is open and what was built. **Its rules and its risk management are its own
  (ALG-10):** no algorithm's rules govern another's.
- **`next/`,** its plans decided or open and not built; **`completed/<topic>/`,** its plans once
  built, moved with `git mv` as `docs/README.md` describes.
- **`reference/`,** facts from outside the engine that only it needs.
- **`reports/<date>/`,** what a server showed about it; never rewritten.
- **Its decisions** carry the algorithm's own prefix (IVB- for IV blast); the engine's
  [decisions](../plans/decisions.md) hold the map of every group's file. Row numbers of the open
  questions are one sequence across every file.
- The source mirrors it: `src/<algorithm>/` and `ui/src/<algorithm>/`.
