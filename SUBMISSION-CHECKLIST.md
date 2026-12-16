# OrbitAjo — Full Orbit submission checklist

Official requirements (DoraHacks Stellar Hacks: Full Orbit, checked
16 Dec 2026) mapped to where each item lives. Deadline **29 Dec 2026
21:00 WAT**; internal submit target **28 Dec 2026**.
Judging: Working product 30 · Innovation 25 · Market fit 25 · Code quality 20.

| Requirement | Where it lives | Status |
|---|---|---|
| Registered on DoraHacks | Michael, 16 Dec 2026, Scovicboiy@gmail.com | ✅ done |
| One project per person | OrbitAjo only (ajo + loan escrow + score merged) | ✅ |
| Public open-source repo, full source | This directory; push under GitHub Scovic-cyber | ⏳ **BLANK: repo URL — needs Michael's GitHub push** |
| Clear README | `README.md` (proof table first, quickstart, formula, honesty table, limitations) | ✅ |
| Runs on Stellar testnet/mainnet | Testnet contract `CATXPOIPVUDR3OGQMGPQMYQGHB5356GE32D45T3IQWIPAMAZGVY5AHF6` | ✅ deployed |
| Contract IDs / tx hashes | README proof table + `docs/seed-run.log` | ✅ |
| Judge run instructions from fresh clone | README quickstart + `make demo` (one command) | ✅ fresh-clone audit 16 Dec 2026: clone 0.1s + `cargo test` 3m26s (10/10) + `make demo` 4m58s = ~8m24s total on this VM (warm cargo registry; cold cache adds download time) |
| Seeded demo data with expected results | 3 circles, 5 members, README expected scores/pots | ✅ verified against on-chain readback |
| Demo video (optional, include anyway) | Script in `docs/demo-video-script.md` | ⏳ **BLANK: record + YouTube embed** |
| Live demo link | `frontend/` static site | ⏳ **BLANK: host it (GitHub Pages/Vercel) and paste URL** |
| BUIDL text | `BUIDL.md` paste-ready | ✅ (fill 3 blanks at submit) |
| Submit BUIDL before deadline | DoraHacks Submit Build | ⏳ Michael submits, target 28 Dec |
| KYC + Stellar wallet if wins | Didit ID + wallet address | ⏳ only if placed |

## Unverified / honest gaps

- Front-end live `circle_count()` RPC read: code follows the standard
  stellar-sdk simulation path and the same call is verified via CLI; page
  served + DOM-id/syntax checked in the 16 Dec audit, but not visually
  verified in a browser (no browser binary in the build environment).
- Fresh-clone timing verified 16 Dec 2026 (~8m24s clone+test+demo, warm
  cargo registry). A fully cold cargo cache will add dependency download
  time on top; not timed.
- Pre-push audit 16 Dec 2026 found and fixed one red flag: the README
  "Deploy tx" hash was the wasm SHA-256, not a transaction. Corrected to
  the real deploy tx; wasm hash now labelled as such; seed script fixed to
  capture the tx hash. All 28 seed-log tx hashes verified on Horizon.
- No real users, traction or mainnet deployment — none claimed anywhere.
- Contract unaudited; creator-only loan approval is a disclosed limitation.

## Cut list (deliberately not built)

Own token, yield/APY, ZK, AI agent, chat, mobile app, KYC, multi-currency,
fake naira ramp, governance. Hero loop only.
