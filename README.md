# OrbitAjo — borrow against your future ajo pot

**Ajo with built-in credit.** OrbitAjo is a rotating savings circle (ajo/esusu)
on Stellar where the contract — not a collector — holds the pot, members can
borrow against their upcoming payout from escrow, and every on-time
contribution builds a portable on-chain credit score other contracts can read.

Built for **Stellar Hacks: Full Orbit** (DoraHacks), solo, during the hackathon.
No code predates the hackathon; nothing was reused from a previous project.

## Proof first (Stellar testnet, live now)

| | |
|---|---|
| Contract | [`CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6`](https://stellar.expert/explorer/testnet/contract/CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6) |
| Network / token | Stellar testnet · native XLM asset contract `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` |
| Deploy tx | [`d985e11b3c85d9a7b71f1b735c0f79bd1bcda882f7b5e6d74efa381f37dc8e89`](https://stellar.expert/explorer/testnet/tx/d985e11b3c85d9a7b71f1b735c0f79bd1bcda882f7b5e6d74efa381f37dc8e89) |
| Wasm SHA-256 | `9ffbe18aa3edbc6ce17366df3a67006b1af4f16d1250c7a25afa444a537c8dd0` (byte-identical to `stellar contract fetch` of the deployed contract) |
| Contribute tx | [`d16c3e82c03a95854f2123a185be2e5e626ff41c8629731b4fbfb20db1988b28`](https://stellar.expert/explorer/testnet/tx/d16c3e82c03a95854f2123a185be2e5e626ff41c8629731b4fbfb20db1988b28) |
| Payout tx | [`3db22756d728b79185692a7dc21004ebc81c696651b88ca89dde0a365f60d785`](https://stellar.expert/explorer/testnet/tx/3db22756d728b79185692a7dc21004ebc81c696651b88ca89dde0a365f60d785) |
| Loan approved (escrow disbursal) tx | [`3febcfa2ba9ee4263c7e168ced65431413a874b324de7bfd7caeece711513053`](https://stellar.expert/explorer/testnet/tx/3febcfa2ba9ee4263c7e168ced65431413a874b324de7bfd7caeece711513053) |
| Loan repaid tx | [`b4304f0cbf39f4b577fd88ea8b3a07d1631631ed624489826eee3cd3bcb8c54c`](https://stellar.expert/explorer/testnet/tx/b4304f0cbf39f4b577fd88ea8b3a07d1631631ed624489826eee3cd3bcb8c54c) |
| Collateral slashed tx | [`521fd03d4766c2daa50d6108dbd7af877181f69268f8e4a98d7c496828809d3b`](https://stellar.expert/explorer/testnet/tx/521fd03d4766c2daa50d6108dbd7af877181f69268f8e4a98d7c496828809d3b) |
| Tests | **10 unit tests passing** (`cargo test`) |
| Live demo | [https://scovic-cyber.github.io/orbitajo/](https://scovic-cyber.github.io/orbitajo/) |
| Repo | [https://github.com/Scovic-cyber/orbitajo](https://github.com/Scovic-cyber/orbitajo) |
| Demo video | [OrbitAjo — Borrow against your future ajo pot](https://youtu.be/I6N-YoJE1xw) (74s, Nigerian voice) |

Full seed run with every transaction hash: [`docs/seed-run.log`](docs/seed-run.log).

## Try it in 60 seconds (judge quickstart)

Prerequisites: Rust (stable, ≥1.84) with the `wasm32v1-none` target, and
stellar-cli v30. Exact install commands are under [Reproducible toolchain](#reproducible-toolchain).

```bash
git clone <this repo> && cd orbitajo
make demo        # deploys to testnet, seeds 3 circles, prints every tx hash (~3 min)
make frontend    # http://localhost:8000 — seeded circles, scores, live contract read
cargo test       # 10 tests
```

`make demo` is the best-tested path: it generates disposable friendbot-funded
keys, deploys a fresh contract, runs the full hero loop including a default,
and reads the state back from the contract. Expected results are listed under
[Seeded demo](#seeded-demo-what-you-should-see). No wallet, account or secret
is needed to view the front end; it shows seeded demo data immediately and
additionally does a live `circle_count()` read against the deployed contract
via Soroban RPC simulation.

To read the already-deployed contract without seeding anything:

```bash
stellar contract invoke --id CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6 --source <any-funded-testnet-key> \
  --network testnet --send=no -- get_circle --circle-id 2
stellar contract invoke --id CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6 --source <any-funded-testnet-key> \
  --network testnet --send=no -- get_score --member <address>
```

## The problem, and who it's for

Ajo/esusu is how millions of Nigerians already save: a circle of people each
contribute a fixed amount every round, and one member takes the whole pot in
turn. Savings clubs and informal groups served **28.0% of Nigerian adults in
2024** (Global Findex 2025, via secondary reporting by SysIN Africa — cited
as a secondary source, not the primary dataset).

Meet **Fatima, a Lagos tailor** in a 4-woman weekly ajo. Two pains:

1. **Trust.** One organiser holds everyone's money. If she absconds, delays,
   or "borrows" from the pot, the circle collapses and members have no proof
   of what they paid.
2. **Timing + no credit history.** Fatima needs stock money three weeks
   before her turn, and years of disciplined ajo payments have built her
   exactly zero credit record a lender can check.

## How it works

1. **Create + join + lock collateral.** A creator opens a circle (fixed
   contribution, member cap, round length, collateral bond). Members join by
   locking the bond — in the demo, one full contribution.
2. **Contribute.** Each round, every member transfers the fixed amount into
   contract escrow. Real token transfers, not promises or IOUs.
3. **Auto-payout.** Once everyone has contributed, anyone can call
   `payout_next` and the contract pays the full pot to the next member in
   rotation. The organiser never holds the money.
4. **Borrow against your future pot.** A member requests a micro-loan; the
   circle creator approves and the contract disburses from escrow. The loan
   limit is a score-based share of the borrower's upcoming payout. Repayment
   is principal + 2% fee back into the pot.
5. **Score updates on-chain.** Deterministic formula below. `get_score(address)`
   is readable by any other contract — the score is portable, not locked in
   this app.

**What if a member defaults?** Answered inside the product:

- *Missed contribution:* after the round deadline anyone calls `slash_missed`;
  the member's locked bond covers the round so the payout still happens, and
  their score drops 30.
- *Unpaid loan:* `mark_default` after the deadline cuts the score 50 and
  shrinks the loan limit. And if the borrower is next in rotation, their
  payout settles the loan first — they only receive what is left. That
  escrow claim is what makes lending against a future pot safe for the circle.

### Credit score formula (deterministic, in-contract)

Start **500**. On-time contribution **+10** · late contribution **+2** ·
loan repaid on time **+25** · repaid late / settled from payout **+5** ·
missed contribution (slashed) **−30** · loan default **−50**.
Loan limit = score share of upcoming payout, capped by pot balance:
score ≥550 → 80% · ≥500 → 60% · below → 40%. Minimum score to borrow: 480.

## What's new vs existing ajo builds

Plain ajo-on-Stellar already exists — we are not claiming it. Prior art found
in 2026 includes CircleUp (collateral + reputation), Ajora (passkey + ZK
reputation), Ajosave and SusuChain (USDC savings circles). OrbitAjo's twist,
in one line: **your future pot is collateral** — escrowed micro-loans against
the upcoming payout, with automatic settlement from that payout, plus a
portable score designed to be read by other contracts. The default/slash path
is implemented and demonstrated on testnet, not described as future work.

## Why Stellar

Soroban escrow with `require_auth` on every mutating call, the native asset
contract for settlement (USDC SAC is a drop-in token address change),
sub-cent fees and ~5-second finality that make small weekly contributions
viable, and events on every state change for indexers/front ends. The front
end calls the actual deployed contract via Soroban RPC — there is no Horizon
payments shortcut behind a polished UI. Testnet is the edition's stated bar;
mainnet is roadmap, with a SEP-24 anchor cash-out path for naira on/off-ramp
(not built, not faked — see limitations).

## Seeded demo: what you should see

`make demo` seeds 3 circles with 5 named members (illustrative names/roles,
labelled seeded data — not real users, no traction claimed):

| Circle | State | Expected on-chain result |
|---|---|---|
| Lagos Market Women Ajo | Mid-rotation, round 2, Fatima mid-loan | Pot 25.1 XLM after 15 XLM loan out + 5 XLM loan repaid with fee; Fatima owes 15.3 XLM against her 40 XLM payout |
| Abuja Riders Esusu | Default handled | Ngozi missed, 5 XLM bond slashed, Chidi still paid 15 XLM, Ngozi score −30 |
| Onitsha Traders Circle | Forming | 2 members joined, pot 0, round 1 not started |

Expected final scores: Adaeze **520** · Fatima **530** · Chidi **555**
(includes +25 for on-time loan repayment) · Emeka **500** · Ngozi **490**.

## Honesty status

| Status | Item |
|---|---|
| ✅ Working, verified on testnet | Circle create/join/collateral, contribute, rotation payout, loan request/approve/disburse, repay with fee, payout-settles-loan, slash on missed contribution, default marking, credit score + loan limit, events, 10 unit tests, seeded demo script, static front end with live contract read |
| 🟡 Seeded / simulated | Demo members, names, roles and circle activity are seeded testnet data generated by `scripts/seed-demo.sh`. No real users, no real funds, no traction numbers |
| ❌ Not built (yet) | Mainnet deployment, USDC/naira on-off-ramp (SEP-24 anchor), passkey/smart-account login, sponsored fees, mobile app, KYC, notifications, multi-approver loan governance, yield on idle pot |

### Limitations (explicit)

- Loan approval is by the circle creator only — a governance simplification;
  the creator cannot move pot funds any other way, but a malicious creator
  could approve their own loan. Production needs member-majority approval.
- A loan to a member who is *not* next in rotation must be repaid before the
  next payout, or that payout is blocked until it is (the contract refuses to
  pay money it does not hold). Loans to the next recipient auto-settle.
- Collateral bond is fixed at circle creation; if a bond is smaller than one
  contribution, a slash may not fully cover a missed round.
- Score is a simple deterministic counter, not a risk model; it can be farmed
  by wash circles. It is evidence of behaviour, not a guarantee.
- Contract is unaudited hackathon code. Testnet only. Do not use with real funds.

## Architecture

```
contracts/orbitajo/src/lib.rs   Soroban contract (circles, escrow, loans, score)
contracts/orbitajo/src/test.rs  10 unit tests (rotation, escrow claim, slash, score, auth)
scripts/seed-demo.sh            One-command testnet deploy + seeded demo + tx hashes
frontend/index.html             Static UI: seeded circles + live circle_count() RPC read
frontend/demo-data.js           Seeded snapshot generated by the seed script
Makefile                        make test / build / demo / frontend
```

Mutating calls: `create_circle`, `join_circle`, `contribute`, `payout_next`,
`slash_missed`, `request_loan`, `approve_loan`, `repay_loan`, `mark_default`.
Views: `get_circle`, `get_loan`, `get_credit`, `get_score`, `loan_limit`,
`collateral_of`, `has_contributed`, `circle_count`, `loan_count`.
There is no admin function that can move circle funds; the deployer address
is stored at construction and has no privileged money path.

## Reproducible toolchain

Verified with rustc/cargo 1.100.1, stellar-cli 30.1.0, soroban-sdk 30.0.0
(Protocol 30). From a clean machine:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
rustup target add wasm32v1-none
# stellar-cli v30 binary (Linux x86_64; other platforms: github.com/stellar/stellar-cli/releases)
curl -sL -o stellar-cli.tar.gz https://github.com/stellar/stellar-cli/releases/download/v30.1.0/stellar-cli-30.1.0-x86_64-unknown-linux-gnu.tar.gz
tar --no-same-owner -xzf stellar-cli.tar.gz   # provides ./stellar
cargo test && stellar contract build          # wasm: target/wasm32v1-none/release/orbitajo.wasm
```

Build with `stellar contract build`, not plain `cargo build` — soroban-sdk 30
requires the CLI's spec processing. On restricted networks where the CLI
cannot reach the RPC directly, `RPC_URL=http://127.0.0.1:<port> make demo`
points it at a local relay; on a normal network this is unnecessary.

## Roadmap

1. Member-majority loan approval + passkey login with sponsored fees.
2. USDC settlement + SEP-24 anchor cash-out pilot with one real 10-woman
   market circle in Lagos (testnet first, then mainnet).
3. Score reader SDK so other Stellar lenders can price against `get_score`.
4. Audit before any real funds.

## Licence

MIT. Solo build by Michael Adeleke for Stellar Hacks: Full Orbit.
