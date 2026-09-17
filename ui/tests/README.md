# Console tests

All console test implementations live here, mirroring the `ui/src` directory structure.
Run them with `npm test`, or `npm run coverage` for a summary.

Vitest is configured to discover tests only under this directory, so a test file placed
beside a component would silently never run.

`support/setup.ts` is loaded before every file. It replaces `EventSource` with a stub the
tests drive by hand, so stream behaviour — first frame, sequence gaps, an unreadable
payload, reconnection — is exercised without a server. `support/factories.ts` builds every
API payload with `Partial` overrides, so a change to the Rust response shape breaks the
factory rather than one assertion in one test.

React state updates that arrive from the stream must be wrapped in `act()`, otherwise the
component has not re-rendered when the assertion runs.
