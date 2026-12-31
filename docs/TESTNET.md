# Rush Vault on Stellar Testnet

Everything here uses free test money. Nothing in this repository can target
Mainnet.

## Get the pieces side by side

```bash
git clone https://github.com/BOUNTIXX/bountixx-rush-contracts.git
git clone https://github.com/BOUNTIXX/bountixx-rush-sdk.git
git clone https://github.com/BOUNTIXX/bountixx-rush-verifier.git
(cd bountixx-rush-sdk && npm ci && npm run build)
(cd bountixx-rush-verifier && npm ci && npm run build)
cd bountixx-rush-contracts
cargo build --release --target wasm32v1-none --locked
```

## See the whole flow once

```bash
node scripts/testnet.mjs demo
```

This makes four throwaway accounts, deploys a vault, locks a 25 XLM prize, pays the
winner through the verifier's own settlement code, checks that a second payout does
nothing, checks that an early refund is refused, and refunds a 10 XLM prize after its
deadline. It prints a public link for every transaction. The same run is available as
the **Testnet run** workflow on the Actions tab, started by hand.

## Set up a vault you keep

```bash
node scripts/testnet.mjs setup
```

This deploys a vault, makes the verifier's keys and every shared secret, and writes
them to `.env.testnet-setup`, sorted by where each one goes. The file is private and
ignored by Git. It refuses to overwrite an earlier one. Only the vault address, public
addresses and transaction links are printed.

On Windows with the Stellar CLI and its secure key store, `scripts/deploy-testnet.ps1`
deploys the same contract without writing any key to a file. It stops after a dry run
unless you add `-Execute -Confirmation DEPLOY_TESTNET`.

## Releases

- [2026-12-31](TESTNET_RELEASE_2026-12-31.md): the current contract, with a full run of
  a paid prize and a refunded one.
- [2026-11-08](TESTNET_RELEASE_2026-11-08.md): the first vault. It used an earlier
  version of the contract with a separate `initialize` call.

## Before Mainnet

Mainnet needs an independent review of the contract, the attestation flow, the
refund path and how the verifier's keys are kept. None of that has happened yet.
