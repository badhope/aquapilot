## What changed

<!-- One paragraph. What behaviour is different after this PR? -->

## Why

<!-- The problem this solves. Link an issue if there is one. -->

## Verification

- [ ] `cd rust-v2 && cargo fmt --all -- --check` is green
- [ ] `cd rust-v2 && cargo clippy --workspace --all-targets -- -D warnings` is green
- [ ] `cd rust-v2 && cargo test --workspace` is green
- [ ] New behaviour has a test that would fail without this change
- [ ] Safety boundaries are intact: LLM never writes targets/limits/controller values; field writes remain guarded and audited
- [ ] If a limitation remains, it is recorded in the V2 release note / standards ledger

## Evidence

<!-- Command output, API response, screenshots, or measured numbers. "Tests pass" alone is not evidence. -->