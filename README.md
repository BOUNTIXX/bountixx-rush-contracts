<div align="center">

<img src=".github/assets/logo.png" alt="Bountixx logo" width="145" />

# Bountixx Rush Contracts

The Soroban vault that locks a contest prize, pays the winner once, or gives it back.

[![CI](https://github.com/BOUNTIXX/bountixx-rush-contracts/actions/workflows/ci.yml/badge.svg)](https://github.com/BOUNTIXX/bountixx-rush-contracts/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)
[![Stellar Testnet](https://img.shields.io/badge/Stellar-Testnet_only-7C5CFF.svg)](https://github.com/BOUNTIXX/bountixx-rush-contracts/blob/main/docs/TESTNET_RELEASE_2026-12-31.md)
[![Telegram](https://img.shields.io/badge/Telegram-@cjstixx12-26A5E4.svg)](https://t.me/cjstixx12)

<a href="https://github.com/BOUNTIXX/bountixx-app">App</a> · <b>Contracts</b> · <a href="https://github.com/BOUNTIXX/bountixx-rush-sdk">SDK</a> · <a href="https://github.com/BOUNTIXX/bountixx-rush-verifier">Verifier</a> · <a href="https://github.com/BOUNTIXX/bountixx-app/blob/main/docs/SUMMARY.md">Guide</a>

</div>

The Soroban contract behind Community Rush, where a community sponsors a prize
and Bountixx players compete for it.

`rush_vault` is a small prize box on Stellar. A sponsor locks a prize together
with a fingerprint of the published rules. When the challenge ends, the
authorized verifier releases it to the winner, once. If nobody is paid before the
deadline, the sponsor takes it back.

**Stellar Testnet only.** The contract has not been audited, and there is no
Mainnet deployment.

## What the contract does

| Call | Who signs | What happens |
| --- | --- | --- |
| `__constructor(admin, verifier)` | deployer | Sets both roles in the same transaction that creates the vault |
| `fund(campaign_id, sponsor, token, amount, manifest_hash, deadline_ledger)` | sponsor | Locks the prize against the rules hash |
| `settle(campaign_id, verifier, winner, result_hash)` | the campaign's verifier | Pays the winner, before the deadline only |
| `refund(campaign_id, sponsor)` | the sponsor who funded | Returns the prize, from the deadline on only |
| `set_verifier(verifier)` | admin | Changes the verifier for future campaigns only |
| `get_campaign(campaign_id)`, `get_config()` | nobody | Public reads |

- A prize can be paid or refunded, never both and never twice.
- The settle and refund windows never overlap.
- A funded campaign keeps the verifier it was funded with.
- A deadline can be at most 120 days away, and a campaign's record is kept on-chain
  for 30 days after it.
- Every refusal has a numbered error (`Error` in `src/lib.rs`), so clients can
  explain it.

A campaign has exactly one ending: paid once, or refunded once — never both.

```mermaid
stateDiagram-v2
    [*] --> Funded: sponsor calls fund()
    Funded --> Settled: verifier calls settle() before the deadline
    Funded --> Refunded: sponsor calls refund() from the deadline
    Settled --> [*]
    Refunded --> [*]
```

## What it trusts

The contract does not judge code or answers. The verifier does that off-chain and
is trusted to name the right winner. A dishonest
verifier could therefore pay the wrong person. The contract limits that to one
campaign's own prize, once, before its deadline, and publishes every payout as an
event that anyone can compare with the signed result.

Known limit: a campaign ID belongs to whoever funds it first. Someone could fund
another campaign's ID with a different amount or token. No sponsor loses money, and
the app, SDK and verifier all refuse a vault record that does not match the published
rules, but that campaign would need a new ID.

## Build and test

```bash
rustup target add wasm32v1-none
cargo test --locked
cargo build --release --target wasm32v1-none --locked
```

The [2026-12-31 release note](docs/TESTNET_RELEASE_2026-12-31.md) links a real Testnet
prize being locked, paid and refunded. To run that yourself, or to deploy your own vault, see
[docs/TESTNET.md](docs/TESTNET.md).

The [app README](https://github.com/BOUNTIXX/bountixx-app#how-the-parts-connect) has a picture of how the four
repositories connect.

## The other repositories

| Repository | What it does |
| --- | --- |
| [bountixx-app](https://github.com/BOUNTIXX/bountixx-app) | The website: live Arenas, Community Rush pages, prize funding |
| [bountixx-rush-contracts](https://github.com/BOUNTIXX/bountixx-rush-contracts) | The Soroban vault that holds and pays a prize |
| [bountixx-rush-verifier](https://github.com/BOUNTIXX/bountixx-rush-verifier) | Signs the result and tells the vault to pay |
| [bountixx-rush-sdk](https://github.com/BOUNTIXX/bountixx-rush-sdk) | Shared types, hashing and checks for all three, and for other sites |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first, then pick an open issue. Ask on the issue
before starting if anything is unclear. Everyone follows the
[code of conduct](CODE_OF_CONDUCT.md).

## Maintainer

| Name | GitHub | Contact |
| --- | --- | --- |
| cjay | [@Cjay-Cyber-2](https://github.com/Cjay-Cyber-2) | Telegram [@cjstixx12](https://t.me/cjstixx12) |

[![Contributors](https://contrib.rocks/image?repo=BOUNTIXX/bountixx-rush-contracts)](https://github.com/BOUNTIXX/bountixx-rush-contracts/graphs/contributors)

## Security

Not audited, and Stellar Testnet only. Report a problem privately, as
[SECURITY.md](SECURITY.md) explains.

## Licence

[MIT](LICENSE)
