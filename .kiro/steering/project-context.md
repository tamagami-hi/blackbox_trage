# Project context — read this before touching anything

This file is always in context. It exists because context gets compacted and the
reasoning behind this codebase does not live in the source.

## First priority, every session and after every context compaction

Do these before writing or changing any code. They are not optional and they are not
"only if the task looks related".

1. **Read `README.md`** and follow its conventions strictly. They are hard rules, not
   preferences. See below for the summary, but read the file — the summary is not the
   authority.
2. **Re-read the `docs/` folder**, every file **except `ARBITRAGE_ALGO.md`**:
   - `docs/ARCHITECTURE_BUILT.md` — the machine as it is: every feature that has landed and
     the reasoning that produced it. Read this before changing anything that already works
   - `docs/ARCHITECTURE_PLAN.md` — only what is still to be built, and the decisions behind it
   - `docs/PROGRESS.md` — which phase is done, which is next, and the open questions
   - `docs/SESSION_HANDOFF.md` — environment, deployment, protocol reference, corrections
   - any other file present
3. **Read the unpushed commits.** They are the design log and they are not on the remote:

   ```sh
   git log origin/main..HEAD --stat
   git log origin/main..HEAD          # full bodies, this is where the reasoning is
   ```

   Anything not yet pushed is recent decision-making that will not be in your context
   otherwise. Read the bodies, not just the subjects.

`ARBITRAGE_ALGO.md` is excluded deliberately. Do not read it unless the operator asks.

## Hard rules from README.md

1. **No comments in source.** Not `//`, `///`, `//!`, no banner dividers. Applies to Rust
   **and** TypeScript. The only exception is shell under `release_manager/`, where safety
   gates carry contract blocks.
2. **Tests only where a silent failure is expensive** — authentication and tokens, money,
   quantity and strike arithmetic, order construction and execution paths, and whether the
   interface can tell live data from stale. Not one test per function or per file.
3. **Plain, simple code.** No hardening for threat models that do not apply. No abstraction
   layers or traits until something concrete needs them.
4. **No leftover code.** No `allow(dead_code)` anywhere. Dead code is deleted, not
   permitted. **Zero build warnings and zero clippy warnings is the standing state.**
5. **`.env` is operator-owned.** No script reads its contents, writes it, chmods it or
   deletes it. Editing it directly is allowed only when the operator has said so.
6. **The commit message is the log.** See below.

## Commit discipline

`git log` is the only place reasoning lives, so a terse commit permanently destroys the
why. Commit as each task lands rather than batching unrelated work.

Subject: `type(scope): imperative summary`, under ~70 characters. Types in use: `feat`,
`fix`, `refactor`, `style`, `docs`, `build`, `chore`.

The body must carry:

- **why**, not just what — the constraint, bug or limit that forced the change
- **what was verified**, with real numbers and observed output, never "should work"
- **tradeoffs taken**, and what was deliberately *not* done, so the next reader does not
  assume an oversight
- **corrections** to earlier assumptions, so a disproven belief does not outlive it

**Target 150–200 words; past ~250 it is an essay, not a log.** Those four points are what
the body must cover, not four sections to fill — most changes answer them in a sentence
each, and a change with no tradeoff should not invent one. Bodies here hit 650 words by
treating the list as a template. Do not restate the diff in prose. Paste output only when
the value is the evidence, trimmed to the rows that make the point.

Write it for someone reading `git log` in six months with no memory of the session.
`git blame` on a line should reach a commit that explains why the line is that way.

Split work so each commit compiles and passes on its own. If splitting would leave a
non-compiling step, say so in the body and keep it as one commit.

## Modularisation

Group by concern, one file per concern, shallowest path that still names it.

```
src/
  config.rs          .env loading, BLACKBOX_HOME path resolution
  dhan_api/
    dhan_oauth/      consent flow, callback gate, session file, TOTP
    instruments/     master parsing, spot resolution, subscription universe
    dhan_ws.rs       feed socket
    instrument_dl.rs master download
  execution/         order side: postback journal
  notify/            outbound notification, Telegram
  server/            HTTP, SSE, engine supervision, state
ui/src/              console: api/ components/ pages/ stores/ types/
```

Tests live in a dedicated folder mirroring the source, never beside it: `tests/` for Rust
attached with `#[cfg(test)] #[path = "../../tests/…"] mod tests;`, and `ui/tests/` for the
console. Shared fixtures go in `tests/support/` and `ui/tests/support/`.

## Reserved — do not build

The **WebSocket subscription layer and packet decoding** belong to the operator. A decoder
was written and deleted at their request. `docs/SESSION_HANDOFF.md` §6 holds the verified
protocol reference for when they get to it.

## Deployment

Never deploy. Images are built locally and shipped as tarballs; the VPS never compiles and
never holds source. The operator runs deployment with you, not for you.
