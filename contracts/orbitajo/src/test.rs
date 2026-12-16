use super::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{token, Address, Env, String};

const XLM: i128 = 10_000_000; // stroops per XLM

struct Setup {
    env: Env,
    client: OrbitAjoClient<'static>,
    token: token::Client<'static>,
    members: [Address; 4],
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let token_admin = Address::generate(&env);
    let token_contract = env.register_stellar_asset_contract_v2(token_admin.clone());
    let token_client = token::Client::new(&env, &token_contract.address());
    let token_admin_client = token::StellarAssetClient::new(&env, &token_contract.address());

    let admin = Address::generate(&env);
    let contract_id = env.register(OrbitAjo, (admin, token_contract.address()));
    let client = OrbitAjoClient::new(&env, &contract_id);

    let members: [Address; 4] = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    for m in &members {
        token_admin_client.mint(m, &(1_000 * XLM));
    }
    let _ = token_admin;
    Setup {
        env,
        client,
        token: token_client,
        members,
    }
}

/// Create a 4-member circle contributing 10 XLM each round; all join.
fn circle_of_four(s: &Setup) -> u64 {
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Lagos Market Women Ajo"),
        &(10 * XLM),
        &4,
        &604_800, // 7 days
        &(10 * XLM), // collateral bond = one contribution
    );
    for m in &s.members[1..] {
        s.client.join_circle(&id, m);
    }
    id
}

#[test]
fn full_round_pays_first_member_and_raises_scores() {
    let s = setup();
    let id = circle_of_four(&s);
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    let circle = s.client.get_circle(&id);
    assert_eq!(circle.pot, 40 * XLM);
    assert_eq!(circle.members.len(), 4);

    let before = s.token.balance(&s.members[0]);
    let paid = s.client.payout_next(&id);
    assert_eq!(paid, s.members[0]);
    assert_eq!(s.token.balance(&s.members[0]), before + 40 * XLM);

    let circle = s.client.get_circle(&id);
    assert_eq!(circle.round, 2);
    assert_eq!(circle.pot, 0);
    assert_eq!(circle.payout_index, 1);
    assert_eq!(circle.total_paid_out, 40 * XLM);

    for m in &s.members {
        let credit = s.client.get_credit(m);
        assert_eq!(credit.score, STARTING_SCORE + SCORE_ON_TIME_CONTRIBUTION);
        assert_eq!(credit.contributions, 1);
        assert_eq!(credit.on_time_contributions, 1);
    }
}

#[test]
fn payout_rotation_moves_to_next_member() {
    let s = setup();
    let id = circle_of_four(&s);
    for _round in 0..2 {
        for m in &s.members {
            s.client.contribute(&id, m);
        }
        s.client.payout_next(&id);
    }
    let circle = s.client.get_circle(&id);
    assert_eq!(circle.round, 3);
    assert_eq!(circle.payout_index, 2);
    assert_eq!(circle.total_paid_out, 80 * XLM);
}

#[test]
fn double_contribution_and_incomplete_round_are_rejected() {
    let s = setup();
    let id = circle_of_four(&s);
    s.client.contribute(&id, &s.members[0]);
    assert_eq!(
        s.client.try_contribute(&id, &s.members[0]),
        Err(Ok(Error::AlreadyContributed))
    );
    assert_eq!(
        s.client.try_payout_next(&id),
        Err(Ok(Error::RoundIncomplete))
    );
    let outsider = Address::generate(&s.env);
    assert_eq!(
        s.client.try_contribute(&id, &outsider),
        Err(Ok(Error::NotMember))
    );
}

#[test]
fn micro_loan_from_pot_repaid_with_fee() {
    let s = setup();
    let id = circle_of_four(&s);
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    // Member 3 borrows 15 XLM for 3 days; creator approves from the pot.
    let loan_id = s.client.request_loan(&id, &s.members[2], &(15 * XLM), &259_200);
    let loan = s.client.get_loan(&loan_id);
    assert_eq!(loan.repay_amount, 15 * XLM + 15 * XLM * 200 / 10_000);

    let before = s.token.balance(&s.members[2]);
    s.client.approve_loan(&loan_id, &s.members[0]);
    assert_eq!(s.token.balance(&s.members[2]), before + 15 * XLM);
    assert_eq!(s.client.get_circle(&id).pot, 25 * XLM);

    s.client.repay_loan(&loan_id, &s.members[2]);
    // Pot is whole again plus the 2% fee (0.3 XLM) as circle reserve.
    assert_eq!(s.client.get_circle(&id).pot, 40 * XLM + 3 * XLM / 10);
    let credit = s.client.get_credit(&s.members[2]);
    assert_eq!(credit.loans_taken, 1);
    assert_eq!(credit.loans_repaid, 1);
    assert_eq!(
        credit.score,
        STARTING_SCORE + SCORE_ON_TIME_CONTRIBUTION + SCORE_LOAN_REPAID_ON_TIME
    );

    // Rotation payout still works after the loan cycle.
    let paid = s.client.payout_next(&id);
    assert_eq!(paid, s.members[0]);
    assert_eq!(s.client.get_circle(&id).pot, 3 * XLM / 10);
}

#[test]
fn only_creator_approves_and_pot_limits_loans() {
    let s = setup();
    let id = circle_of_four(&s);
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    // Loan limit: score 510 after one on-time contribution -> 60% of the
    // 40 XLM future pot = 24 XLM. Asking for more is rejected outright.
    assert_eq!(s.client.loan_limit(&id, &s.members[1]), 24 * XLM);
    assert_eq!(
        s.client.try_request_loan(&id, &s.members[1], &(25 * XLM), &86_400),
        Err(Ok(Error::LoanExceedsLimit))
    );
    let loan_id = s.client.request_loan(&id, &s.members[1], &(20 * XLM), &86_400);
    assert_eq!(
        s.client.try_approve_loan(&loan_id, &s.members[1]),
        Err(Ok(Error::NotCreator))
    );
}

#[test]
fn default_penalty_applies_once_after_deadline() {
    let s = setup();
    let id = circle_of_four(&s);
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    let loan_id = s.client.request_loan(&id, &s.members[3], &(10 * XLM), &86_400);
    s.client.approve_loan(&loan_id, &s.members[0]);

    // Too early to mark a default.
    assert_eq!(
        s.client.try_mark_default(&loan_id),
        Err(Ok(Error::LoanNotDue))
    );
    // Jump past the deadline.
    s.env.ledger().set_timestamp(1_700_000_000 + 86_401);
    s.client.mark_default(&loan_id);
    let credit = s.client.get_credit(&s.members[3]);
    assert_eq!(credit.defaults, 1);
    assert_eq!(
        credit.score,
        STARTING_SCORE + SCORE_ON_TIME_CONTRIBUTION + SCORE_LOAN_DEFAULT
    );
    assert_eq!(
        s.client.try_mark_default(&loan_id),
        Err(Ok(Error::DefaultAlreadyMarked))
    );
}

#[test]
fn late_contribution_earns_less_score() {
    let s = setup();
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Short Round Ajo"),
        &(5 * XLM),
        &2,
        &3_600,
        &0,
    );
    s.client.join_circle(&id, &s.members[1]);
    s.env.ledger().set_timestamp(1_700_000_000 + 7_200);
    s.client.contribute(&id, &s.members[0]);
    assert_eq!(
        s.client.get_credit(&s.members[0]).score,
        STARTING_SCORE + SCORE_LATE_CONTRIBUTION
    );
}

#[test]
fn missed_contribution_slashes_collateral_and_payout_still_happens() {
    let s = setup();
    let id = circle_of_four(&s);
    // Three members pay; member 4 goes silent past the 7-day deadline.
    for m in &s.members[..3] {
        s.client.contribute(&id, m);
    }
    assert_eq!(
        s.client.try_slash_missed(&id, &s.members[3]),
        Err(Ok(Error::RoundNotDue))
    );
    s.env.ledger().set_timestamp(1_700_000_000 + 604_801);
    let slashed = s.client.slash_missed(&id, &s.members[3]);
    assert_eq!(slashed, 10 * XLM); // bond covers the missed contribution
    assert_eq!(s.client.collateral_of(&id, &s.members[3]), 0);
    assert_eq!(
        s.client.get_credit(&s.members[3]).score,
        STARTING_SCORE + SCORE_MISSED_CONTRIBUTION
    );
    // Pot is whole again (30 contributed + 10 slashed): payout runs.
    assert_eq!(s.client.get_circle(&id).pot, 40 * XLM);
    assert_eq!(s.client.payout_next(&id), s.members[0]);
}

#[test]
fn payout_settles_unpaid_loan_before_recipient_sees_money() {
    let s = setup();
    let id = circle_of_four(&s);
    // Round 1: everyone contributes, member 0 takes the pot.
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    assert_eq!(s.client.payout_next(&id), s.members[0]);
    // Round 2: everyone contributes; member 1 (next in rotation)
    // borrows 15 XLM against her upcoming 40 XLM payout.
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    let loan_id = s.client.request_loan(&id, &s.members[1], &(15 * XLM), &86_400);
    s.client.approve_loan(&loan_id, &s.members[0]);
    assert_eq!(s.client.get_circle(&id).pot, 25 * XLM);
    // She does not repay. Payout settles 15.3 XLM of loan first:
    // she receives 24.7 XLM net, loan marked repaid, 0.3 XLM fee
    // stays in the pot as circle reserve.
    let before = s.token.balance(&s.members[1]);
    assert_eq!(s.client.payout_next(&id), s.members[1]);
    assert_eq!(
        s.token.balance(&s.members[1]),
        before + 40 * XLM - 153 * XLM / 10
    );
    assert!(s.client.get_loan(&loan_id).repaid);
    assert_eq!(s.client.get_circle(&id).pot, 3 * XLM / 10);
}

#[test]
fn score_is_portable_and_limit_grows_with_score() {
    let s = setup();
    let id = circle_of_four(&s);
    assert_eq!(s.client.get_score(&s.members[1]), STARTING_SCORE);
    for _ in 0..5 {
        for m in &s.members {
            s.client.contribute(&id, m);
        }
        s.client.payout_next(&id);
    }
    // 5 on-time contributions: 500 + 5*10 = 550 -> 80% band.
    assert_eq!(s.client.get_score(&s.members[1]), 550);
    for m in &s.members {
        s.client.contribute(&id, m);
    }
    assert_eq!(s.client.loan_limit(&id, &s.members[1]), 32 * XLM);
}
