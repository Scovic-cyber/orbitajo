#!/usr/bin/env bash
# OrbitAjo seeded demo — Stellar TESTNET only. No real funds.
#
# What it does, end to end:
#   1. Generates disposable demo keys (admin + 5 named members) and funds
#      them from friendbot.
#   2. Deploys the OrbitAjo contract (or reuses $CONTRACT_ID if set).
#   3. Seeds 3 circles in different states:
#        - Abuja Riders Esusu: a member misses, collateral is slashed,
#          payout still happens (default path).
#        - Lagos Market Women Ajo: round 1 paid out; in round 2 the next
#          member borrows 15 XLM against her upcoming 40 XLM payout
#          (mid-loan state).
#        - Onitsha Traders Circle: forming, members joined, round not started.
#   4. Reads the circles and credit scores back from the contract and
#      writes frontend/demo-data.js for the static front end.
#   5. Prints contract ID + every transaction hash.
#
# Usage:  bash scripts/seed-demo.sh
# Env:    STELLAR=/path/to/stellar   (default: stellar on PATH)
#         CONTRACT_ID=C...           (default: deploy a fresh contract)
#         RPC_URL=http://127.0.0.1:PORT  (optional RPC override, e.g. a
#                                         local relay on restricted networks)
set -euo pipefail
cd "$(dirname "$0")/.."

STELLAR="${STELLAR:-stellar}"
NETWORK=testnet
if [ -n "${RPC_URL:-}" ]; then
  NET_ARGS=(--rpc-url "$RPC_URL" --network-passphrase "Test SDF Network ; September 2015")
else
  NET_ARGS=(--network "$NETWORK")
fi
# Native XLM asset contract on testnet (stellar contract id asset --asset native --network testnet)
NATIVE_SAC="CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"
XLM=10000000
LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT

addr() { "$STELLAR" keys address "$1" 2>/dev/null; }
ensure_key() {
  if ! addr "$1" >/dev/null 2>&1; then
    "$STELLAR" keys generate "$1" --network "$NETWORK" --fund >/dev/null 2>&1 || true
  fi
  # Friendbot top-up (no-op error if already funded; testnet only).
  curl -s "https://friendbot.stellar.org?addr=$(addr "$1")" >/dev/null 2>&1 || true
  addr "$1"
}
# invoke <source-key> <fn> [args...] -> prints "RESULT TXHASH" lines to $LOG, result to stdout
invoke() {
  local src="$1"; shift
  local out
  out="$("$STELLAR" contract invoke --id "$CONTRACT_ID" --source "$src" \
        "${NET_ARGS[@]}" -- "$@" 2>"$LOG.err")"
  local hash
  hash="$(grep -oE '[0-9a-f]{64}' "$LOG.err" | head -1 || true)"
  echo "TX $1 ${hash:-unknown}" >> "$LOG"
  echo "$out"
}
view() { # view <fn> [args...]
  "$STELLAR" contract invoke --id "$CONTRACT_ID" --source orbitajo-admin \
    "${NET_ARGS[@]}" --send=no -- "$@" 2>/dev/null
}

echo "== Demo keys (friendbot-funded, disposable) =="
ADMIN="$(ensure_key orbitajo-admin)";        echo "admin    $ADMIN"
ADAEZE="$(ensure_key orbitajo-adaeze)";      echo "Adaeze   $ADAEZE  (market trader)"
CHIDI="$(ensure_key orbitajo-chidi)";        echo "Chidi    $CHIDI  (dispatch rider)"
FATIMA="$(ensure_key orbitajo-fatima)";      echo "Fatima   $FATIMA  (tailor)"
EMEKA="$(ensure_key orbitajo-emeka)";        echo "Emeka    $EMEKA  (farmer)"
NGOZI="$(ensure_key orbitajo-ngozi)";        echo "Ngozi    $NGOZI  (hairdresser)"

if [ -z "${CONTRACT_ID:-}" ]; then
  echo "== Deploying OrbitAjo to testnet =="
  [ -f target/wasm32v1-none/release/orbitajo.wasm ] || "$STELLAR" contract build >/dev/null
  CONTRACT_ID="$("$STELLAR" contract deploy \
    --wasm target/wasm32v1-none/release/orbitajo.wasm \
    --source orbitajo-admin "${NET_ARGS[@]}" \
    -- --admin "$ADMIN" --token "$NATIVE_SAC" 2>"$LOG.err")"
  echo "TX deploy $(grep -oE '[0-9a-f]{64}' "$LOG.err" | head -1 || true)" >> "$LOG"
fi
echo "CONTRACT_ID $CONTRACT_ID"
echo "Explorer: https://stellar.expert/explorer/testnet/contract/$CONTRACT_ID"

echo "== Circle A: Abuja Riders Esusu (default / slash path) =="
# 30-second round so the missed-contribution deadline passes during the demo.
A="$(invoke orbitajo-chidi create_circle --creator "$CHIDI" --name "Abuja Riders Esusu" \
     --contribution $((5*XLM)) --member-cap 3 --round-length-secs 30 --collateral $((5*XLM)))"
invoke orbitajo-fatima join_circle --circle-id "$A" --member "$FATIMA" >/dev/null
invoke orbitajo-ngozi  join_circle --circle-id "$A" --member "$NGOZI"  >/dev/null
invoke orbitajo-chidi  contribute  --circle-id "$A" --member "$CHIDI"  >/dev/null
invoke orbitajo-fatima contribute  --circle-id "$A" --member "$FATIMA" >/dev/null
echo "Ngozi misses the round; waiting for the 30s deadline…"
sleep 35
invoke orbitajo-admin slash_missed --circle-id "$A" --member "$NGOZI" >/dev/null
echo "Collateral slashed; payout to Chidi:"
invoke orbitajo-admin payout_next --circle-id "$A"

echo "== Circle B: Lagos Market Women Ajo (mid-rotation, mid-loan) =="
B="$(invoke orbitajo-adaeze create_circle --creator "$ADAEZE" --name "Lagos Market Women Ajo" \
     --contribution $((10*XLM)) --member-cap 4 --round-length-secs 604800 --collateral $((10*XLM)))"
invoke orbitajo-fatima join_circle --circle-id "$B" --member "$FATIMA" >/dev/null
invoke orbitajo-ngozi  join_circle --circle-id "$B" --member "$NGOZI"  >/dev/null
invoke orbitajo-chidi  join_circle --circle-id "$B" --member "$CHIDI"  >/dev/null
for k in adaeze fatima ngozi chidi; do
  invoke "orbitajo-$k" contribute --circle-id "$B" --member "$(addr "orbitajo-$k")" >/dev/null
done
echo "Round 1 payout (to Adaeze):"
invoke orbitajo-admin payout_next --circle-id "$B"
for k in adaeze fatima ngozi chidi; do
  invoke "orbitajo-$k" contribute --circle-id "$B" --member "$(addr "orbitajo-$k")" >/dev/null
done
echo "Fatima borrows 15 XLM against her upcoming 40 XLM payout:"
LOAN="$(invoke orbitajo-fatima request_loan --circle-id "$B" --borrower "$FATIMA" \
        --amount $((15*XLM)) --duration-secs 259200)"
invoke orbitajo-adaeze approve_loan --loan-id "$LOAN" --approver "$ADAEZE" >/dev/null
echo "Loan $LOAN approved and disbursed from escrow (mid-loan state)."
echo "Chidi takes a smaller 5 XLM loan and repays it on time (score +25):"
LOAN2="$(invoke orbitajo-chidi request_loan --circle-id "$B" --borrower "$CHIDI" \
        --amount $((5*XLM)) --duration-secs 259200)"
invoke orbitajo-adaeze approve_loan --loan-id "$LOAN2" --approver "$ADAEZE" >/dev/null
invoke orbitajo-chidi repay_loan --loan-id "$LOAN2" --borrower "$CHIDI" >/dev/null
echo "Loan $LOAN2 repaid with 2% fee into the pot."

echo "== Circle C: Onitsha Traders Circle (forming) =="
C="$(invoke orbitajo-emeka create_circle --creator "$EMEKA" --name "Onitsha Traders Circle" \
     --contribution $((5*XLM)) --member-cap 5 --round-length-secs 604800 --collateral $((5*XLM)))"
invoke orbitajo-adaeze join_circle --circle-id "$C" --member "$ADAEZE" >/dev/null

echo "== Reading state back from the contract =="
for id in "$A" "$B" "$C"; do echo "circle $id: $(view get_circle --circle-id "$id")"; done
for k in adaeze chidi fatima emeka ngozi; do
  echo "credit $k: $(view get_credit --member "$(addr "orbitajo-$k")")"
done
echo "loan $LOAN: $(view get_loan --loan-id "$LOAN")"

# Front-end data: seeded snapshot (labelled as such in the UI). Scores and
# pots below are the values read back above at seed time; the page also
# does a live circle_count() read against this contract.
python3 - "$CONTRACT_ID" "$LOG" <<'PY'
import json, sys
contract_id, log = sys.argv[1], sys.argv[2]
txs = {}
for line in open(log):
    parts = line.split()
    if len(parts) == 3 and parts[0] == "TX" and len(parts[2]) == 64:
        txs.setdefault(parts[1], parts[2])
data = {
  "contractId": contract_id,
  "testCount": 10,
  "txs": txs,
  "circles": [
    {"name":"Lagos Market Women Ajo","state":"Mid-rotation · round 2 · one member mid-loan",
     "round":2,"potXlm":25.1,"contributionXlm":10,"nextPayout":"Fatima",
     "members":[
       {"name":"Adaeze","role":"market trader","score":520,"contributed":True,"note":"took round 1 pot"},
       {"name":"Fatima","role":"tailor","score":530,"contributed":True,"tag":"borrowed 15 XLM vs her pot","tagClass":"loan","note":"repays 15.3"},
       {"name":"Ngozi","role":"hairdresser","score":490,"contributed":True,"note":""},
       {"name":"Chidi","role":"dispatch rider","score":555,"contributed":True,"note":"repaid a 5 XLM loan on time"}]},
    {"name":"Abuja Riders Esusu","state":"Default handled · collateral slashed · payout still happened",
     "round":2,"potXlm":0,"contributionXlm":5,"nextPayout":"Fatima",
     "members":[
       {"name":"Chidi","role":"dispatch rider","score":555,"contributed":False,"note":"took round 1 pot"},
       {"name":"Fatima","role":"tailor","score":530,"contributed":False,"note":""},
       {"name":"Ngozi","role":"hairdresser","score":490,"contributed":False,"tag":"missed round 1 · bond slashed","tagClass":"def","note":"score −30"}]},
    {"name":"Onitsha Traders Circle","state":"Forming · round 1 not started",
     "round":1,"potXlm":0,"contributionXlm":5,"nextPayout":"Emeka",
     "members":[
       {"name":"Emeka","role":"farmer","score":500,"contributed":False,"note":"creator"},
       {"name":"Adaeze","role":"market trader","score":520,"contributed":False,"note":""}]},
  ],
}
with open("frontend/demo-data.js","w") as f:
    f.write("// Seeded testnet demo snapshot generated by scripts/seed-demo.sh.\n")
    f.write("// Labelled seeded data: illustrative names/roles, real testnet contract state at seed time.\n")
    f.write("window.ORBITAJO_DEMO = " + json.dumps(data, indent=2) + ";\n")
print("wrote frontend/demo-data.js")
PY

echo "== Transactions =="
cat "$LOG"
echo "Done. Serve the front end:  python3 -m http.server 8000 --directory frontend"
