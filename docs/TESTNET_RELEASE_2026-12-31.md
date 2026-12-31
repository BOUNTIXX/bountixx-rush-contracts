# Testnet release, 2026-12-31

A public run of the current contract and verifier code. It used throwaway accounts and
free test XLM, and none of the keys were kept, so this vault is for looking at only.
Deploy your own with `node scripts/testnet.mjs setup`.

- Vault: [`CDZBJIMQ5SBYTXCP35YLILA2FBZIYKERM7W2TIHJA5YF4J56EJR7YHUX`](https://stellar.expert/explorer/testnet/contract/CDZBJIMQ5SBYTXCP35YLILA2FBZIYKERM7W2TIHJA5YF4J56EJR7YHUX)
- Contract file: 19,509 bytes, SHA-256
  `19109cb1accbccf348b972ec977cec6509bbaf7c42be95c7754aa454dcad1641`
- [Workflow run](https://github.com/BOUNTIXX/bountixx-rush-contracts/actions/runs/52870186877)

| Step | Transaction |
| --- | --- |
| Contract upload | [56286378…](https://stellar.expert/explorer/testnet/tx/56286378cd9b479b3d66d789b77ab3b39695f9322b411908f2faf8a46a9d9816) |
| Vault deployed, with its admin and verifier set | [0fdb0aca…](https://stellar.expert/explorer/testnet/tx/0fdb0acaf69fcc2b00fcd462a73b7627834ba84ba1aa2fd8a1a47fe331e05e8d) |
| A sponsor locks 25 XLM | [1cb28590…](https://stellar.expert/explorer/testnet/tx/1cb28590c9896b0ae55419b151b2111278eea3f48af68410525657e7338a8fe7) |
| The verifier pays the winner 25 XLM | [35a934c7…](https://stellar.expert/explorer/testnet/tx/35a934c7a4bb6dd5b83abbcff92c5262145177dc9c59336335e4dfad31ee7bba) |
| A sponsor locks 10 XLM with a short deadline | [ca982329…](https://stellar.expert/explorer/testnet/tx/ca982329201d4c48e610f939fc400b257604e6ee0015d7b623674cd9af8e0dd5) |
| The sponsor takes the 10 XLM back | [ea2d8520…](https://stellar.expert/explorer/testnet/tx/ea2d8520f1fa3ca6a3ab04bc83878be2c5a66bd31abe3b2109f4c8fa47c9ea68) |

The run also checked that the winner's balance grew by 25 XLM, that asking for the
payout again moved nothing, and that a refund before the deadline was refused.

Testnet is reset from time to time. After a reset these links stop working.
