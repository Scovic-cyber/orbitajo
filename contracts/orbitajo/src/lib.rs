#![no_std]
//! OrbitAjo — ajo/esusu rotating savings circles on Stellar Soroban,
//! with micro-loan escrow from the circle pot and an on-chain credit score.
//!
//! How a circle works (the same social contract as a street ajo, enforced
//! by code instead of trust in one collector):
//!   1. A creator opens a circle: fixed contribution, member cap, round length.
//!   2. Members join. Every round, each member contributes the fixed amount
//!      into the contract-held pot (a real token transfer, not a promise).
//!   3. When everyone has contributed, anyone can trigger the payout: the
//!      full round pot goes to the next member in rotation.
//!   4. Between payouts, a member can request a micro-loan from the pot.
//!      The circle creator approves; the contract disburses from escrow.
//!      Repayment returns principal + a 2% circle fee to the pot.
//!   5. Every on-time contribution and repayment raises the member's
//!      on-chain credit score; a missed loan deadline lowers it. The score
//!      is portable evidence of reliability for the next circle or lender.
//!
//! Amounts are in the token's smallest unit (for native XLM: stroops,
//! 1 XLM = 10_000_000 stroops).

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, Env, String, Vec,
};

/// Credit score every member starts with.
pub const STARTING_SCORE: i32 = 500;
/// Score change for contributing before the round deadline.
pub const SCORE_ON_TIME_CONTRIBUTION: i32 = 10;
/// Score change for contributing after the round deadline.
pub const SCORE_LATE_CONTRIBUTION: i32 = 2;
/// Score change for repaying a loan on or before its deadline.
pub const SCORE_LOAN_REPAID_ON_TIME: i32 = 25;
/// Score change for repaying a loan after its deadline.
pub const SCORE_LOAN_REPAID_LATE: i32 = 5;
/// Score change when a loan passes its deadline unpaid (marked once).
pub const SCORE_LOAN_DEFAULT: i32 = -50;
/// Score change when collateral is slashed for a missed contribution.
pub const SCORE_MISSED_CONTRIBUTION: i32 = -30;
/// Minimum score to request a micro-loan.
pub const MIN_SCORE_FOR_LOAN: i32 = 480;
/// Circle fee on loans, in basis points (200 = 2%), paid back into the pot.
pub const LOAN_FEE_BPS: i128 = 200;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    CircleNotFound = 1,
    LoanNotFound = 2,
    InvalidAmount = 3,
    InvalidMemberCap = 4,
    CircleFull = 5,
    AlreadyMember = 6,
    NotMember = 7,
    AlreadyContributed = 8,
    RoundIncomplete = 9,
    InsufficientPot = 10,
    NotCreator = 11,
    LoanNotPending = 12,
    LoanAlreadyRepaid = 13,
    NotBorrower = 14,
    ScoreTooLow = 15,
    LoanNotDue = 16,
    DefaultAlreadyMarked = 17,
    TooFewMembers = 18,
    RoundNotDue = 19,
    LoanExceedsLimit = 20,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Circle {
    pub id: u64,
    pub creator: Address,
    pub name: String,
    /// Fixed contribution per member per round (smallest token unit).
    pub contribution: i128,
    pub member_cap: u32,
    pub round_length_secs: u64,
    pub members: Vec<Address>,
    /// Current round, starting at 1.
    pub round: u32,
    /// Tokens currently held in escrow for this circle.
    pub pot: i128,
    /// Index into `members` of who receives the next payout.
    pub payout_index: u32,
    pub round_started_at: u64,
    pub total_paid_out: i128,
    /// Bond each member locks on joining; slashed if they miss a round.
    pub collateral: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Credit {
    pub score: i32,
    pub contributions: u32,
    pub on_time_contributions: u32,
    pub loans_taken: u32,
    pub loans_repaid: u32,
    pub defaults: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Loan {
    pub id: u64,
    pub circle_id: u64,
    pub borrower: Address,
    pub amount: i128,
    /// Principal + circle fee that must be repaid.
    pub repay_amount: i128,
    pub requested_at: u64,
    pub due_at: u64,
    pub approved: bool,
    pub repaid: bool,
    pub default_marked: bool,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    CircleCount,
    LoanCount,
    Circle(u64),
    Loan(u64),
    Credit(Address),
    /// (circle_id, round, member) -> contributed
    Contributed(u64, u32, Address),
    /// (circle_id, member) -> collateral still locked
    Collateral(u64, Address),
}

#[contract]
pub struct OrbitAjo;

#[contractimpl]
impl OrbitAjo {
    /// Deploy once with the token every circle settles in
    /// (on Stellar testnet/mainnet this is the native XLM asset contract).
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::CircleCount, &0u64);
        env.storage().instance().set(&DataKey::LoanCount, &0u64);
    }

    // ---------- circles ----------

    /// Open a new ajo circle. The creator is automatically member #1
    /// and first in the payout rotation.
    pub fn create_circle(
        env: Env,
        creator: Address,
        name: String,
        contribution: i128,
        member_cap: u32,
        round_length_secs: u64,
        collateral: i128,
    ) -> Result<u64, Error> {
        creator.require_auth();
        if contribution <= 0 || collateral < 0 {
            return Err(Error::InvalidAmount);
        }
        if !(2..=100).contains(&member_cap) {
            return Err(Error::InvalidMemberCap);
        }
        let id = Self::circle_count(env.clone()) + 1;
        let mut members = Vec::new(&env);
        members.push_back(creator.clone());
        let circle = Circle {
            id,
            creator: creator.clone(),
            name,
            contribution,
            member_cap,
            round_length_secs,
            members,
            round: 1,
            pot: 0,
            payout_index: 0,
            round_started_at: env.ledger().timestamp(),
            total_paid_out: 0,
            collateral,
        };
        if collateral > 0 {
            Self::token_client(&env).transfer(
                &creator,
                &env.current_contract_address(),
                &collateral,
            );
        }
        env.storage()
            .persistent()
            .set(&DataKey::Collateral(id, creator.clone()), &collateral);
        env.storage().persistent().set(&DataKey::Circle(id), &circle);
        env.storage().instance().set(&DataKey::CircleCount, &id);
        Self::ensure_credit(&env, &creator);
        env.events().publish(("circle_created", id), creator);
        Ok(id)
    }

    /// Join an existing circle (before it fills up).
    pub fn join_circle(env: Env, circle_id: u64, member: Address) -> Result<(), Error> {
        member.require_auth();
        let mut circle = Self::load_circle(&env, circle_id)?;
        if circle.members.contains(&member) {
            return Err(Error::AlreadyMember);
        }
        if circle.members.len() >= circle.member_cap {
            return Err(Error::CircleFull);
        }
        if circle.collateral > 0 {
            Self::token_client(&env).transfer(
                &member,
                &env.current_contract_address(),
                &circle.collateral,
            );
        }
        env.storage()
            .persistent()
            .set(&DataKey::Collateral(circle_id, member.clone()), &circle.collateral);
        circle.members.push_back(member.clone());
        Self::save_circle(&env, &circle);
        Self::ensure_credit(&env, &member);
        env.events().publish(("member_joined", circle_id), member);
        Ok(())
    }

    /// Contribute this round's fixed amount into the pot.
    /// Real token transfer from the member to this contract.
    pub fn contribute(env: Env, circle_id: u64, member: Address) -> Result<(), Error> {
        member.require_auth();
        let mut circle = Self::load_circle(&env, circle_id)?;
        if !circle.members.contains(&member) {
            return Err(Error::NotMember);
        }
        let key = DataKey::Contributed(circle_id, circle.round, member.clone());
        if env.storage().persistent().has(&key) {
            return Err(Error::AlreadyContributed);
        }
        Self::token_client(&env).transfer(
            &member,
            &env.current_contract_address(),
            &circle.contribution,
        );
        env.storage().persistent().set(&key, &true);
        circle.pot += circle.contribution;
        Self::save_circle(&env, &circle);

        let deadline = circle.round_started_at + circle.round_length_secs;
        let on_time = env.ledger().timestamp() <= deadline;
        let mut credit = Self::load_credit(&env, &member);
        credit.contributions += 1;
        if on_time {
            credit.on_time_contributions += 1;
            credit.score += SCORE_ON_TIME_CONTRIBUTION;
        } else {
            credit.score += SCORE_LATE_CONTRIBUTION;
        }
        Self::save_credit(&env, &member, &credit);
        env.events()
            .publish(("contributed", circle_id, circle.round), member);
        Ok(())
    }

    /// Pay the full round pot to the next member in rotation.
    /// Callable by anyone once every member has contributed this round.
    /// Returns the member who was paid.
    pub fn payout_next(env: Env, circle_id: u64) -> Result<Address, Error> {
        let mut circle = Self::load_circle(&env, circle_id)?;
        if circle.members.len() < 2 {
            return Err(Error::TooFewMembers);
        }
        for member in circle.members.iter() {
            let key = DataKey::Contributed(circle_id, circle.round, member);
            if !env.storage().persistent().has(&key) {
                return Err(Error::RoundIncomplete);
            }
        }
        let payout = circle.contribution * circle.members.len() as i128;
        let recipient = circle
            .members
            .get(circle.payout_index % circle.members.len())
            .unwrap();
        // Escrow claim: if the recipient borrowed against this upcoming
        // payout and has not repaid, the loan is settled from the payout
        // before they receive anything. This is what makes borrowing
        // against your future pot safe for the rest of the circle.
        let mut settling: Option<Loan> = None;
        for loan_id in 1..=Self::loan_count(env.clone()) {
            if let Ok(loan) = Self::load_loan(&env, loan_id) {
                if loan.circle_id == circle_id
                    && loan.borrower == recipient
                    && loan.approved
                    && !loan.repaid
                {
                    settling = Some(loan);
                    break;
                }
            }
        }
        let withheld = settling
            .as_ref()
            .map(|loan| core::cmp::min(loan.repay_amount, payout))
            .unwrap_or(0);
        let net_payout = payout - withheld;
        // Cash check is on the net amount: the withheld part is already
        // out of the pot as the loan disbursement.
        if circle.pot < net_payout {
            return Err(Error::InsufficientPot);
        }
        if let Some(mut loan) = settling {
            if withheld >= loan.repay_amount {
                loan.repaid = true;
                let mut credit = Self::load_credit(&env, &recipient);
                credit.loans_repaid += 1;
                credit.score += SCORE_LOAN_REPAID_LATE;
                Self::save_credit(&env, &recipient, &credit);
            } else {
                loan.repay_amount -= withheld;
            }
            env.storage()
                .persistent()
                .set(&DataKey::Loan(loan.id), &loan);
            env.events()
                .publish(("loan_settled_from_payout", loan.id), recipient.clone());
        }
        if net_payout > 0 {
            Self::token_client(&env).transfer(
                &env.current_contract_address(),
                &recipient,
                &net_payout,
            );
        }
        circle.pot -= net_payout;
        circle.total_paid_out += payout;
        circle.payout_index = (circle.payout_index + 1) % circle.members.len();
        circle.round += 1;
        circle.round_started_at = env.ledger().timestamp();
        Self::save_circle(&env, &circle);
        env.events()
            .publish(("payout", circle_id, circle.round - 1), recipient.clone());
        Ok(recipient)
    }

    /// Slash a member who missed this round's deadline: their locked
    /// collateral covers the contribution so the payout still happens,
    /// and their score drops. Callable by anyone after the deadline.
    pub fn slash_missed(env: Env, circle_id: u64, member: Address) -> Result<i128, Error> {
        let mut circle = Self::load_circle(&env, circle_id)?;
        if !circle.members.contains(&member) {
            return Err(Error::NotMember);
        }
        let key = DataKey::Contributed(circle_id, circle.round, member.clone());
        if env.storage().persistent().has(&key) {
            return Err(Error::AlreadyContributed);
        }
        if env.ledger().timestamp() <= circle.round_started_at + circle.round_length_secs {
            return Err(Error::RoundNotDue);
        }
        let ckey = DataKey::Collateral(circle_id, member.clone());
        let locked: i128 = env.storage().persistent().get(&ckey).unwrap_or(0);
        let slashed = core::cmp::min(locked, circle.contribution);
        env.storage().persistent().set(&ckey, &(locked - slashed));
        env.storage().persistent().set(&key, &true);
        circle.pot += slashed;
        Self::save_circle(&env, &circle);
        let mut credit = Self::load_credit(&env, &member);
        credit.score += SCORE_MISSED_CONTRIBUTION;
        Self::save_credit(&env, &member, &credit);
        env.events()
            .publish(("collateral_slashed", circle_id, circle.round), member);
        Ok(slashed)
    }

    // ---------- micro-loans from the pot ----------

    /// Request a micro-loan from the circle pot. Needs a minimum score.
    pub fn request_loan(
        env: Env,
        circle_id: u64,
        borrower: Address,
        amount: i128,
        duration_secs: u64,
    ) -> Result<u64, Error> {
        borrower.require_auth();
        let circle = Self::load_circle(&env, circle_id)?;
        if !circle.members.contains(&borrower) {
            return Err(Error::NotMember);
        }
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if Self::load_credit(&env, &borrower).score < MIN_SCORE_FOR_LOAN {
            return Err(Error::ScoreTooLow);
        }
        if amount > Self::loan_limit_for(&env, &circle, &borrower) {
            return Err(Error::LoanExceedsLimit);
        }
        let id = Self::loan_count(env.clone()) + 1;
        let fee = amount * LOAN_FEE_BPS / 10_000;
        let now = env.ledger().timestamp();
        let loan = Loan {
            id,
            circle_id,
            borrower: borrower.clone(),
            amount,
            repay_amount: amount + fee,
            requested_at: now,
            due_at: now + duration_secs,
            approved: false,
            repaid: false,
            default_marked: false,
        };
        env.storage().persistent().set(&DataKey::Loan(id), &loan);
        env.storage().instance().set(&DataKey::LoanCount, &id);
        env.events().publish(("loan_requested", id), borrower);
        Ok(id)
    }

    /// Circle creator approves a pending loan; the contract disburses
    /// it from the pot escrow in the same call.
    pub fn approve_loan(env: Env, loan_id: u64, approver: Address) -> Result<(), Error> {
        approver.require_auth();
        let mut loan = Self::load_loan(&env, loan_id)?;
        if loan.approved || loan.repaid {
            return Err(Error::LoanNotPending);
        }
        let mut circle = Self::load_circle(&env, loan.circle_id)?;
        if approver != circle.creator {
            return Err(Error::NotCreator);
        }
        if circle.pot < loan.amount {
            return Err(Error::InsufficientPot);
        }
        Self::token_client(&env).transfer(
            &env.current_contract_address(),
            &loan.borrower,
            &loan.amount,
        );
        circle.pot -= loan.amount;
        Self::save_circle(&env, &circle);
        loan.approved = true;
        env.storage().persistent().set(&DataKey::Loan(loan_id), &loan);
        let mut credit = Self::load_credit(&env, &loan.borrower);
        credit.loans_taken += 1;
        Self::save_credit(&env, &loan.borrower, &credit);
        env.events().publish(("loan_approved", loan_id), loan.borrower);
        Ok(())
    }

    /// Repay principal + 2% circle fee back into the pot.
    pub fn repay_loan(env: Env, loan_id: u64, borrower: Address) -> Result<(), Error> {
        borrower.require_auth();
        let mut loan = Self::load_loan(&env, loan_id)?;
        if borrower != loan.borrower {
            return Err(Error::NotBorrower);
        }
        if !loan.approved {
            return Err(Error::LoanNotPending);
        }
        if loan.repaid {
            return Err(Error::LoanAlreadyRepaid);
        }
        Self::token_client(&env).transfer(
            &borrower,
            &env.current_contract_address(),
            &loan.repay_amount,
        );
        let mut circle = Self::load_circle(&env, loan.circle_id)?;
        circle.pot += loan.repay_amount;
        Self::save_circle(&env, &circle);
        loan.repaid = true;
        env.storage().persistent().set(&DataKey::Loan(loan_id), &loan);
        let mut credit = Self::load_credit(&env, &borrower);
        credit.loans_repaid += 1;
        credit.score += if env.ledger().timestamp() <= loan.due_at {
            SCORE_LOAN_REPAID_ON_TIME
        } else {
            SCORE_LOAN_REPAID_LATE
        };
        Self::save_credit(&env, &borrower, &credit);
        env.events().publish(("loan_repaid", loan_id), borrower);
        Ok(())
    }

    /// Mark an approved, unpaid loan past its deadline as defaulted.
    /// Callable by anyone; applies the score penalty exactly once.
    pub fn mark_default(env: Env, loan_id: u64) -> Result<(), Error> {
        let mut loan = Self::load_loan(&env, loan_id)?;
        if !loan.approved || loan.repaid {
            return Err(Error::LoanNotPending);
        }
        if env.ledger().timestamp() <= loan.due_at {
            return Err(Error::LoanNotDue);
        }
        if loan.default_marked {
            return Err(Error::DefaultAlreadyMarked);
        }
        loan.default_marked = true;
        env.storage().persistent().set(&DataKey::Loan(loan_id), &loan);
        let mut credit = Self::load_credit(&env, &loan.borrower);
        credit.defaults += 1;
        credit.score += SCORE_LOAN_DEFAULT;
        Self::save_credit(&env, &loan.borrower, &credit);
        env.events().publish(("loan_default", loan_id), loan.borrower);
        Ok(())
    }

    // ---------- views ----------

    pub fn circle_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::CircleCount)
            .unwrap_or(0)
    }

    pub fn loan_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::LoanCount).unwrap_or(0)
    }

    pub fn get_circle(env: Env, circle_id: u64) -> Result<Circle, Error> {
        Self::load_circle(&env, circle_id)
    }

    pub fn get_loan(env: Env, loan_id: u64) -> Result<Loan, Error> {
        Self::load_loan(&env, loan_id)
    }

    pub fn get_credit(env: Env, member: Address) -> Credit {
        Self::load_credit(&env, &member)
    }

    pub fn has_contributed(env: Env, circle_id: u64, round: u32, member: Address) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::Contributed(circle_id, round, member))
    }

    /// Portable credit score, readable by any other contract.
    pub fn get_score(env: Env, member: Address) -> i32 {
        Self::load_credit(&env, &member).score
    }

    /// Max micro-loan this member can take from this circle right now:
    /// a score-based share of their upcoming payout (contribution x
    /// members), capped by what the pot actually holds.
    /// score >= 550 -> 80% of future pot; >= 500 -> 60%; else 40%.
    pub fn loan_limit(env: Env, circle_id: u64, member: Address) -> Result<i128, Error> {
        let circle = Self::load_circle(&env, circle_id)?;
        Ok(Self::loan_limit_for(&env, &circle, &member))
    }

    pub fn collateral_of(env: Env, circle_id: u64, member: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Collateral(circle_id, member))
            .unwrap_or(0)
    }

    pub fn token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Token).unwrap()
    }

    // ---------- internals ----------

    fn load_circle(env: &Env, id: u64) -> Result<Circle, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Circle(id))
            .ok_or(Error::CircleNotFound)
    }

    fn save_circle(env: &Env, circle: &Circle) {
        env.storage()
            .persistent()
            .set(&DataKey::Circle(circle.id), circle);
    }

    fn load_loan(env: &Env, id: u64) -> Result<Loan, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Loan(id))
            .ok_or(Error::LoanNotFound)
    }

    fn load_credit(env: &Env, member: &Address) -> Credit {
        env.storage()
            .persistent()
            .get(&DataKey::Credit(member.clone()))
            .unwrap_or(Credit {
                score: STARTING_SCORE,
                contributions: 0,
                on_time_contributions: 0,
                loans_taken: 0,
                loans_repaid: 0,
                defaults: 0,
            })
    }

    fn save_credit(env: &Env, member: &Address, credit: &Credit) {
        env.storage()
            .persistent()
            .set(&DataKey::Credit(member.clone()), credit);
    }

    fn ensure_credit(env: &Env, member: &Address) {
        if !env.storage().persistent().has(&DataKey::Credit(member.clone())) {
            Self::save_credit(env, member, &Self::load_credit(env, member));
        }
    }

    fn loan_limit_for(env: &Env, circle: &Circle, member: &Address) -> i128 {
        let score = Self::load_credit(env, member).score;
        let pct: i128 = if score >= 550 {
            80
        } else if score >= 500 {
            60
        } else {
            40
        };
        let future_pot = circle.contribution * circle.members.len() as i128;
        core::cmp::min(future_pot * pct / 100, circle.pot)
    }

    fn token_client(env: &Env) -> token::Client<'_> {
        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(env, &token)
    }
}

#[cfg(test)]
mod test;
