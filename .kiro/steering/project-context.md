---
inclusion: always
---

# Project context

Kiro loads this file on every request. It does not copy the project's rules or state; it includes
the two files that hold them, so there is nothing here to drift:

- `README.md`: the rules, how to prepare context, and how the docs are kept after a change lands.
  It governs.
- `CLAUDE.md`: where the project stands, the task map (which documents to load for which work),
  the architecture and the facts that look wrong.

#[[file:README.md]]

#[[file:CLAUDE.md]]

If those includes do not resolve, read both files in full before doing anything else, and in the
meantime hold to these, which fail the work if broken:
- only the operator turns live trading on;
- never deploy;
- commit to `main`;
- never print `.env` values;
- leave the untracked `docs/prompts/` alone;
- update the docs after every change lands.
