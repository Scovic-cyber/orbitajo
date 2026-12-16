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
| Judge run instructions from fresh clone | README quickstart + `make demo` (one command) | ✅ script verified end-to-end; fresh-clone timing ⏳ to re-verify after GitHub push |
| Seeded demo data with expected results | 3 circles, 5 members, README expected scores/pots | ✅ verified against on-chain readback |
| Demo video (optional, include anyway) | Script in `docs/demo-video-script.md` | ⏳ **BLANK: record + YouTube embed** |
| Live demo link | `frontend/` static site | ⏳ **BLANK: host it (GitHub Pages/Vercel) and paste URL** |
| BUIDL text | `BUIDL.md` paste-ready | ✅ (fill 3 blanks at submit) |
| Submit BUIDL before deadline | DoraHacks Submit Build | ⏳ Michael submits, target 28 Dec |
| KYC + Stellar wallet if wins | Didit ID + wallet address | ⏳ only if placed |

## Unverified / honest gaps

- Front-end live `circle_count()` RPC read: code follows the standard
  stellar-sdk simulation path and the same call is verified via CLI, but it
  has not been visually verified in a browser in this build pass.
- Fresh-clone timing (<10 min target) not yet timed from a clean clone with
  a cold cargo cache; first `cargo test` compile took ~7 min on this VM.
- No real users, traction or mainnet deployment — none claimed anywhere.
- Contract unaudited; creator-only loan approval is a disclosed limitation.

## Cut list (deliberately not built)

Own token, yield/APY, ZK, AI agent, chat, mobile app, KYC, multi-currency,
fake naira ramp, governance. Hero loop only.
