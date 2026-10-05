# The algorithms

The project is a collection of algorithms on Dhan (ALG-1); each algorithm's documents live in its
own folder here. The Dhan library's are in [docs/dhan/](../dhan/README.md); what is shared by every
algorithm (the living authorities, the manual, the release checks) stays in `docs/plans/`,
`docs/manual/`, `docs/completed/` and `docs/reports/`. The whole design is the
[collection plan](../plans/next/algorithm-collection-plan.md).

| algorithm | status | front page |
| --- | --- | --- |
| box arbitrage | built, trading on `algo_engine_2` | [box_arbitrage/](box_arbitrage/README.md) |
| IV blast | decided 2026-10-05 (ALG-5), nothing built; its rules are the operator's to write (§0a row 114) | [iv_blast/](iv_blast/README.md) |

## How an algorithm's folder is kept

- **`README.md`,** its front page: what it is, its status, what to read for which work.
- **`next/`,** its plans decided or open and not built; **`completed/<topic>/`,** its plans once
  built, moved with `git mv` as `docs/README.md` describes.
- **`reference/`,** facts from outside the engine that only it needs.
- **`reports/<date>/`,** what a server showed about it; never rewritten.
- **Its decisions** are a section of [decisions.md](../plans/decisions.md) with the algorithm's own
  prefix, so every decision stays in one locked place; **its open questions** are rows of the
  plan's §0a; **its build log** is the handoff's §6, like everything else.
- The source mirrors it: `src/<algorithm>/` and `ui/src/<algorithm>/`.
