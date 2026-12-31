/**
 * Rush Vault on Stellar Testnet, with free test money only.
 *
 *   node scripts/testnet.mjs demo
 *     Runs the whole story once with throwaway accounts: deploy a vault, lock two
 *     prizes, pay a winner through the real verifier code, refund the other
 *     prize after its deadline, and print a public link for every transaction.
 *
 *   node scripts/testnet.mjs setup [output-file]
 *     Deploys a vault that you keep, and writes every Community Rush setting for
 *     the app and the verifier to a private file (default: .env.testnet-setup,
 *     ignored by Git). Nothing secret is printed.
 *
 * It needs the built contract, and bountixx-rush-sdk and bountixx-rush-verifier
 * built next to this repository. See docs/TESTNET.md.
 */
import { createHash, generateKeyPairSync, randomBytes } from "node:crypto";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const verifierDir = resolve(here, "../../bountixx-rush-verifier");
const fromVerifier = createRequire(resolve(verifierDir, "package.json"));
const load = (path) => import(pathToFileURL(resolve(verifierDir, "dist", path)).href);
const {
  Address, Asset, BASE_FEE, Contract, hash, Keypair, nativeToScVal, Networks, Operation, rpc, scValToNative, TransactionBuilder, xdr,
} = fromVerifier("@stellar/stellar-sdk");

const RPC_URL = process.env.RUSH_STELLAR_RPC_URL || "https://soroban-testnet.stellar.org";
const FRIENDBOT_URL = "https://friendbot.stellar.org";
const WASM_PATH = resolve(here, "../target/wasm32v1-none/release/rush_vault.wasm");
const server = new rpc.Server(RPC_URL);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const link = (transactionHash) => `https://stellar.expert/explorer/testnet/tx/${transactionHash}`;
const bytes = (hex) => xdr.ScVal.scvBytes(Buffer.from(hex, "hex"));
const address = (value) => Address.fromString(value).toScVal();

const report = [];
function say(line) {
  console.log(line);
  report.push(line);
}

async function newFundedAccount(name) {
  const keypair = Keypair.random();
  for (let attempt = 1; ; attempt += 1) {
    const response = await fetch(`${FRIENDBOT_URL}/?addr=${keypair.publicKey()}`).catch(() => undefined);
    if (response?.ok) break;
    if (attempt === 5) throw new Error(`Friendbot did not fund the ${name} account.`);
    await sleep(3000 * attempt);
  }
  // RPC can trail Friendbot by a ledger or two.
  for (let attempt = 1; ; attempt += 1) {
    try { await server.getAccount(keypair.publicKey()); break; } catch (error) {
      if (attempt === 15) throw error;
      await sleep(2000);
    }
  }
  console.log(`${name} account ready: ${keypair.publicKey()}`);
  return keypair;
}

/** Prepares, signs and sends one operation, and returns its hash and return value. */
async function send(signer, operation) {
  const account = await server.getAccount(signer.publicKey());
  const draft = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
    .addOperation(operation).setTimeout(120).build();
  const transaction = await server.prepareTransaction(draft);
  transaction.sign(signer);
  const sent = await server.sendTransaction(transaction);
  if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") throw new Error(`Stellar refused the transaction: ${sent.status}.`);
  const final = await server.pollTransaction(sent.hash, { attempts: 60 });
  if (final.status !== rpc.Api.GetTransactionStatus.SUCCESS) throw new Error(`Transaction ${sent.hash} ended as ${final.status}.`);
  return { hash: sent.hash, value: final.returnValue ? scValToNative(final.returnValue) : undefined };
}

async function deployVault(admin, verifierAddress) {
  const wasm = readFileSync(WASM_PATH);
  const upload = await send(admin, Operation.uploadContractWasm({ wasm }));
  const deployed = await send(admin, Operation.createCustomContract({
    address: Address.fromString(admin.publicKey()),
    wasmHash: hash(wasm),
    salt: randomBytes(32),
    constructorArgs: [address(admin.publicKey()), address(verifierAddress)],
  }));
  return {
    vaultId: String(deployed.value),
    wasmSha256: createHash("sha256").update(wasm).digest("hex"),
    wasmBytes: wasm.length,
    uploadTx: upload.hash,
    deployTx: deployed.hash,
  };
}

function reportVault(vault, admin, verifierAddress) {
  say(`- Vault: [\`${vault.vaultId}\`](https://stellar.expert/explorer/testnet/contract/${vault.vaultId})`);
  say(`- Contract file: ${vault.wasmBytes} bytes, SHA-256 \`${vault.wasmSha256}\``);
  say(`- Admin: \`${admin}\``);
  say(`- Verifier: \`${verifierAddress}\``);
  say(`- [Contract upload](${link(vault.uploadTx)})`);
  say(`- [Vault deployment, with its admin and verifier set in the same transaction](${link(vault.deployTx)})`);
}

async function balance(account) {
  const native = new Contract(Asset.native().contractId(Networks.TESTNET));
  const source = await server.getAccount(account);
  const simulation = await server.simulateTransaction(new TransactionBuilder(source, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
    .addOperation(native.call("balance", address(account))).setTimeout(30).build());
  if (!simulation.result) throw new Error("A balance could not be read.");
  return BigInt(scValToNative(simulation.result.retval));
}

async function demo() {
  const sdk = await import(pathToFileURL(fromVerifier.resolve("@bountixx/rush-sdk")).href);
  const { attestResult } = await load("attestation.js");
  const { createSettlementService } = await load("settlement.js");
  const { createStellarVaultGateway } = await load("stellar.js");

  const admin = await newFundedAccount("Admin");
  const verifier = await newFundedAccount("Verifier");
  const sponsor = await newFundedAccount("Sponsor");
  const winner = await newFundedAccount("Winner");
  const nativeToken = Asset.native().contractId(Networks.TESTNET);

  say("# Rush Vault Testnet run");
  say("");
  say(`Run at ${new Date().toISOString()} with throwaway accounts and free test XLM. Their keys were never stored.`);
  say("");
  say("## The vault");
  say("");
  const vault = await deployVault(admin, verifier.publicKey());
  reportVault(vault, admin.publicKey(), verifier.publicKey());

  const run = randomBytes(6).toString("hex");
  const manifestFor = (name, amount) => ({
    version: 1,
    campaignId: `testnet-${name}-${run}`,
    arenaId: `testnet-arena-${name}-${run}`,
    title: `Testnet ${name} check`,
    challengeType: "coding",
    rulesVersion: 1,
    scoringMethod: "Every published test case passes; the first complete submission wins.",
    startsAt: new Date(Date.now() - 3_600_000).toISOString(),
    endsAt: new Date(Date.now() + 3_600_000).toISOString(),
    prize: { asset: "XLM", amount, network: "TESTNET" },
    payout: "winner-takes-all",
    resultPolicy: "deterministic",
  });
  const lockPrize = async (manifest, ledgers) => {
    sdk.validateRushManifest(manifest);
    const manifestHash = await sdk.hashManifest(manifest);
    const key = await sdk.vaultCampaignId(manifest.campaignId);
    const deadline = (await server.getLatestLedger()).sequence + ledgers;
    const sent = await send(sponsor, new Contract(vault.vaultId).call(
      "fund", bytes(key), address(sponsor.publicKey()), address(nativeToken),
      nativeToScVal(sdk.xlmToStroops(manifest.prize.amount), { type: "i128" }), bytes(manifestHash), xdr.ScVal.scvU32(deadline),
    ));
    return { key, deadline, hash: sent.hash };
  };

  say("");
  say("## A sponsor locks 25 XLM and the winner is paid");
  say("");
  const prize = manifestFor("payout", "25");
  const locked = await lockPrize(prize, 2000);
  say(`- [Sponsor locks 25 XLM](${link(locked.hash)})`);

  const signing = generateKeyPairSync("ed25519");
  const gateway = createStellarVaultGateway({ rpcUrl: RPC_URL, vaultId: vault.vaultId, signerSecret: verifier.secret() });
  const settlement = createSettlementService({
    gateway,
    manifestReader: { find: async (campaignId) => campaignId === prize.campaignId ? prize : undefined },
    publicKey: signing.publicKey,
    verifierKeyId: "testnet-run",
  });
  const attestation = attestResult(prize, {
    campaignId: prize.campaignId, arenaId: prize.arenaId, winnerAddress: winner.publicKey(),
    score: 4, submissionIds: ["submission-1"], resolvedAt: new Date().toISOString(),
  }, "testnet-run", signing.privateKey);
  if (!await sdk.verifyAttestation(attestation, signing.publicKey.export({ type: "spki", format: "pem" }))) {
    throw new Error("The SDK could not verify the verifier's Proof Mark.");
  }

  const before = await balance(winner.publicKey());
  const paid = await settlement.settle({ attestation });
  if (paid.status !== "settled" || !paid.transactionHash) throw new Error(`The payout ended as ${paid.status}.`);
  const received = (await balance(winner.publicKey())) - before;
  if (received !== 250_000_000n) throw new Error(`The winner received ${received} stroops instead of 250000000.`);
  say(`- [Verifier pays the winner 25 XLM](${link(paid.transactionHash)}), confirmed by the winner's balance`);

  const again = await settlement.settle({ attestation });
  if (again.status !== "settled" || again.transactionHash) throw new Error("A second payout request did something.");
  say("- A second payout request moved nothing: the vault pays once");

  say("");
  say("## A prize nobody won goes back to its sponsor");
  say("");
  const unwon = await lockPrize(manifestFor("refund", "10"), 14);
  say(`- [Sponsor locks 10 XLM with a deadline about a minute away](${link(unwon.hash)})`);
  const refundCall = () => new Contract(vault.vaultId).call("refund", bytes(unwon.key), address(sponsor.publicKey()));
  let refusedEarly = false;
  try { await send(sponsor, refundCall()); } catch (error) { refusedEarly = /Contract, #9\)/.test(String(error?.message ?? error)); }
  if (!refusedEarly) throw new Error("An early refund was not refused for being early.");
  say("- An early refund was refused");
  while ((await server.getLatestLedger()).sequence < unwon.deadline) await sleep(4000);
  const refunded = await send(sponsor, refundCall());
  if ((await gateway.read(unwon.key)).record?.status !== "refunded") throw new Error("The refund was not recorded.");
  say(`- [Sponsor takes the 10 XLM back after the deadline](${link(refunded.hash)})`);
}

async function setup(outputPath) {
  const output = resolve(outputPath ?? ".env.testnet-setup");
  const admin = await newFundedAccount("Admin");
  const verifier = await newFundedAccount("Verifier");
  const vault = await deployVault(admin, verifier.publicKey());
  const signing = generateKeyPairSync("ed25519");
  const pem = (key, type) => JSON.stringify(key.export({ type, format: "pem" }).toString().trim());
  const sharedSecret = randomBytes(32).toString("hex");
  const manifestSecret = randomBytes(32).toString("hex");
  // "wx" refuses to replace keys from an earlier setup.
  writeFileSync(output, `# PRIVATE. Never commit or share this file.
# Stellar Testnet keys and settings made on ${new Date().toISOString()}.

# ---- Put these in the app's settings (for example Vercel) ----
NEXT_PUBLIC_RUSH_VAULT_TESTNET_ID=${vault.vaultId}
RUSH_VERIFIER_SHARED_SECRET=${sharedSecret}
RUSH_VERIFIER_MANIFEST_SECRET=${manifestSecret}
RUSH_VERIFIER_PUBLIC_KEY_PEM=${pem(signing.publicKey, "spki")}
# RUSH_VERIFIER_URL= the web address of your deployed verifier

# ---- Put these in the verifier's settings ----
RUSH_VAULT_TESTNET_ID=${vault.vaultId}
RUSH_VERIFIER_SHARED_SECRET=${sharedSecret}
RUSH_MANIFEST_READER_SECRET=${manifestSecret}
RUSH_VERIFIER_KEY_ID=rush-testnet-1
RUSH_VERIFIER_PRIVATE_KEY_PEM=${pem(signing.privateKey, "pkcs8")}
RUSH_VERIFIER_STELLAR_SECRET=${verifier.secret()}
# RUSH_VERIFIER_DATABASE_URL= a Neon database address
# RUSH_MANIFEST_READER_URL= the web address of your deployed app

# ---- Keep this one offline. It can only change the verifier for future campaigns ----
RUSH_VAULT_ADMIN_SECRET=${admin.secret()}
`, { mode: 0o600, flag: "wx" });
  say("# Your Testnet vault is ready");
  say("");
  reportVault(vault, admin.publicKey(), verifier.publicKey());
  say("");
  say(`Private settings were written to ${output}.`);
}

const [mode, argument] = process.argv.slice(2);
if (mode !== "demo" && mode !== "setup") {
  console.error("Use: node scripts/testnet.mjs demo   or   node scripts/testnet.mjs setup [output-file]");
  process.exit(2);
}
try {
  await (mode === "demo" ? demo() : setup(argument));
} finally {
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${report.join("\n")}\n`);
}
