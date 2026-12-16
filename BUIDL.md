# BUIDL submission text — OrbitAjo (paste-ready for DoraHacks)

> Formula from winning Stellar Hacks BUIDLs: one-sentence promise → how it
> works → architecture/technical proof → vision/developer reuse.
> Fill the two named blanks (live demo URL, YouTube embed) at submit time.
> Submit target 28 Dec 2026; deadline 29 Dec 2026 21:00 WAT.

---

## OrbitAjo — borrow against your future ajo pot

Ajo with built-in credit: a rotating savings circle on Stellar where the
contract holds the pot, members borrow against their upcoming payout, and
every on-time contribution builds a portable on-chain credit score.

**Live demo:** https://scovic-cyber.github.io/orbitajo/
**Demo video:** _[BLANK: YouTube embed]_
**Contract (testnet):** `CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6`
https://stellar.expert/explorer/testnet/contract/CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6
**Repo:** https://github.com/Scovic-cyber/orbitajo

### The problem

Ajo/esusu is how millions of Nigerians already save — savings clubs served
28.0% of Nigerian adults in 2024 (Global Findex 2025 via secondary
reporting). But one organiser holds everyone's money, and years of
disciplined payments build zero credit history. Fatima, a Lagos tailor in a
weekly ajo, needs stock money three weeks before her turn and has no record
a lender can check.

### How it works

1. Create a circle; members join and lock a collateral bond.
2. Each round, members contribute the fixed amount into contract escrow.
3. When the round completes, the contract auto-pays the pot to the next
   member in rotation. The organiser never holds the money.
4. A member borrows against their upcoming payout (limit = score-based
   share of the future pot); repayment is principal + 2% fee to the pot.
5. If the borrower doesn't repay, their payout settles the loan first.
   Miss a contribution and your bond is slashed to cover the round.
6. On-time behaviour raises a deterministic on-chain credit score
   (`get_score(address)`, readable by any other contract); defaults cut it.

### Technical proof

- Soroban contract (Rust, soroban-sdk 30), real native-XLM transfers via the
  asset contract, `require_auth` on every mutating call, events on every
  state change, no admin path that can move circle funds.
- **10 unit tests passing**, covering rotation, escrow settlement, slash,
  score formula, loan limits and auth failures.
- Deployed and seeded on Stellar testnet: 3 circles (mid-rotation with a
  member mid-loan; a default handled by collateral slash; one forming),
  with contract ID and transaction hashes for deploy, contribute, payout,
  loan approval, repayment and slash in the README.
- One-command judge demo: `make demo` deploys fresh, seeds everything and
  prints every tx hash. Front end reads the actual contract via Soroban RPC.
- Honest status: seeded demo data (labelled), no real users or funds yet,
  unaudited, testnet only. Limitations are listed explicitly in the README.
- Prior art disclosed: plain ajo-on-Stellar exists (CircleUp, Ajora,
  Ajosave, SusuChain). Our twist is borrow-against-future-pot escrow with
  automatic payout settlement + portable score.

### Vision / developer reuse

OrbitAjo turns informal savings discipline into portable credit evidence.
Next: member-majority loan approval, passkey login with sponsored fees,
USDC + SEP-24 anchor cash-out, and a score-reader SDK so other Stellar
lenders can price against `get_score`. Any developer can clone, run
`make demo`, and build on the score today.

Solo build by Michael Adeleke, built during Stellar Hacks: Full Orbit.
No code predates the hackathon.
