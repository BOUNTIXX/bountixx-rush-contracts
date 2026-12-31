# Contributing to bountixx-rush-contracts

Soroban contracts for Community Rush.

## Setup and checks

You need stable Rust with the `wasm32v1-none` target.

```bash
rustup target add wasm32v1-none
cargo test --locked
```

Before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --target wasm32v1-none --locked
```

Every state change needs tests for authorization, expiry, refund and a second
settlement. Tests write snapshots to `contracts/rush-vault/test_snapshots`;
commit the ones your change updates.

## Ground rules

- Read `PROJECT_CONTEXT.md` before changing behaviour.
- Never commit secrets: no Stellar secret keys, PEM private keys, Bearer
  secrets, or database URLs. Use `.env.example` for variable names only.
- Stellar **Testnet only**. Do not add Mainnet configuration.
- Keep the trust model honest. The verifier is the authorised attester; do not
  describe results as trustless or fully on-chain.
- One focused change per pull request, with tests for new behaviour.

## Drips Wave contributors

Issues labelled for a Drips Wave program are scoped so they can be completed
within one Wave. Please:

- Apply through the Drips Wave app and wait to be assigned before starting.
- Ask questions on the issue if the scope is unclear, rather than guessing.
- Submit work you understand and have tested yourself. Untested or
  copy-pasted generated code, and trivial PRs made to farm points, will be
  closed.
