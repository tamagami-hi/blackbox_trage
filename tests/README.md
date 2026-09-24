# Tests

All Rust test implementations live here, mirroring the `src` directory structure.
Run the complete suite with `cargo test --offline`.

Source modules include these files using `#[cfg(test)]` and `#[path]` so tests
retain access to private implementation details without exposing production APIs.
They remain unit-test modules in the binary's test harness. The `../` depth in each
`#[path]` follows the source file's own nesting, so splitting a file into a directory
moves every test path it attaches.

Tests cover the sensitive areas only: authentication and tokens, money, quantity and
strike arithmetic, order construction and execution, and telling live data from stale.

- Authentication: `dhan_api/dhan_oauth/`, one file per concern. The mocked end-to-end
  consent flow is `flow_tests.rs`; the session file, TOTP, the callback gate and the
  server callbacks each have their own.
- Money and box arithmetic: `strategy/`, checked against the slow oracle in
  `src/strategy/oracle.rs`.
- Execution: `execution/`: the journal, the reducer (`book.rs`), day carry, paper fills
  and the Executioner.
- Order wire: `dhan_api/orders/`.

Shared fixtures live in `support/` (box, pacing and profile fixtures),
`execution/support.rs` and `watcher/support.rs`.

Tests use local HTTP mocks and temporary files, never live broker credentials. A few
build `EngineState::new()`, which reads `BLACKBOX_HOME` (the working directory by
default). A test that does must set every value it asserts on rather than trust what
the operator's `data/` holds.
