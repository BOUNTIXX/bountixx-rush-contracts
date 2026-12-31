# Security policy

**Status: not audited.** No outside reviewer has checked this code. It runs on Stellar
Testnet only, where the money is free and has no value. Do not use it with real funds.

## Report a problem

Message the maintainer privately on Telegram: [@cjstixx12](https://t.me/cjstixx12). If
this repository's Security tab shows a **Report a vulnerability** button, you can use
that instead. Please do not open a public issue for something that could be used against
people, and never send a real key or password.

Say what you did, what happened, and what you expected. A small test that shows it is the
most useful thing you can add.

## What counts

- paying or refunding a prize twice, early, late or to the wrong account
- calling `settle`, `refund` or `set_verifier` without the right signature
- changing the verifier of a campaign that is already funded
- any way to leave a prize stuck in the vault

## What does not

- Problems that need someone's own unlocked device or wallet
- Stellar Testnet itself being slow, reset or offline
- The verifier naming the wrong winner on purpose. It is a trusted party, and the docs say
  so. Ways for anyone **else** to do that do count.

There is no paid bug bounty. Fixes go to the `main` branch, which is the only supported
version.
