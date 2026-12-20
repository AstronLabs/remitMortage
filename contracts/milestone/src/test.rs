// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::errors::MilestoneError;
use crate::types::{MilestoneRecord, MilestoneStatus};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::testutils::Ledger;
use soroban_sdk::token::StellarAssetClient;
use soroban_sdk::{token, Address, Bytes, BytesN, Env, Vec};

/// Minimal mock of the lending pool exposing the same `disburse` ABI the
/// milestone contract calls cross-contract. It actually moves tokens (so the
/// token transfer is exercised) and enforces a cap to mimic the real pool's
/// principal limit.
mod mockpool {
    use soroban_sdk::{
        contract, contracterror, contractimpl, contracttype, token, Address, BytesN, Env,
    };

    #[contracterror]
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(u32)]
    pub enum MockPoolError {
        ExceedsCap = 1,
    }

    #[contracttype]
    pub enum MKey {
        Admin,
        Token,
        Cap,
        Disbursed,
        Refunded,
        LoanBorrower(BytesN<32>),
    }

    #[contract]
    pub struct MockLendingPool;

    #[contractimpl]
    impl MockLendingPool {
        pub fn initialize(env: Env, admin: Address, token: Address, cap: i128) {
            env.storage().instance().set(&MKey::Admin, &admin);
            env.storage().instance().set(&MKey::Token, &token);
            env.storage().instance().set(&MKey::Cap, &cap);
            env.storage().instance().set(&MKey::Disbursed, &0i128);
            env.storage().instance().set(&MKey::Refunded, &0i128);
        }

        pub fn disburse(
            env: Env,
            _loan_id: BytesN<32>,
            recipient: Address,
            amount: i128,
        ) -> Result<(), MockPoolError> {
            // Only the configured admin (the milestone contract) may disburse.
            let admin: Address = env.storage().instance().get(&MKey::Admin).unwrap();
            admin.require_auth();

            let cap: i128 = env.storage().instance().get(&MKey::Cap).unwrap();
            if amount > cap {
                return Err(MockPoolError::ExceedsCap);
            }

            let token_addr: Address = env.storage().instance().get(&MKey::Token).unwrap();
            token::Client::new(&env, &token_addr).transfer(
                &env.current_contract_address(),
                &recipient,
                &amount,
            );

            let disbursed: i128 = env.storage().instance().get(&MKey::Disbursed).unwrap_or(0);
            env.storage()
                .instance()
                .set(&MKey::Disbursed, &(disbursed + amount));
            Ok(())
        }

        pub fn refnd_ms(env: Env, _loan_id: BytesN<32>, amount: i128) -> Result<(), MockPoolError> {
            // Only the configured admin (the milestone contract) may refund.
            let admin: Address = env.storage().instance().get(&MKey::Admin).unwrap();
            admin.require_auth();

            let refunded: i128 = env.storage().instance().get(&MKey::Refunded).unwrap_or(0);
            env.storage()
                .instance()
                .set(&MKey::Refunded, &(refunded + amount));
            Ok(())
        }

        pub fn total_disbursed(env: Env) -> i128 {
            env.storage().instance().get(&MKey::Disbursed).unwrap_or(0)
        }

        pub fn total_refunded(env: Env) -> i128 {
            env.storage().instance().get(&MKey::Refunded).unwrap_or(0)
        }

        pub fn set_loan_borrower(env: Env, loan_id: BytesN<32>, borrower: Address) {
            env.storage()
                .instance()
                .set(&MKey::LoanBorrower(loan_id), &borrower);
        }

        pub fn get_loan_borrower(env: Env, loan_id: BytesN<32>) -> Option<Address> {
            env.storage().instance().get(&MKey::LoanBorrower(loan_id))
        }

        /// Optional check called by the milestone contract at budget-change
        /// proposal time. Traps if the new budget exceeds the total pool cap
        /// (i.e. the loan principal). The milestone contract uses
        /// `try_invoke_contract` and ignores the outcome — the hard check is
        /// at disbursal time — so a trap here merely provides early feedback.
        pub fn chk_bgt(env: Env, _loan_id: BytesN<32>, new_budget: i128) {
            let cap: i128 = env.storage().instance().get(&MKey::Cap).unwrap();
            let disbursed: i128 = env.storage().instance().get(&MKey::Disbursed).unwrap_or(0);
            if new_budget > cap.saturating_sub(disbursed) {
                panic!("budget exceeds remaining allotment");
            }
        }

        pub fn remaining_cap(env: Env) -> i128 {
            let cap: i128 = env.storage().instance().get(&MKey::Cap).unwrap();
            let disbursed: i128 = env.storage().instance().get(&MKey::Disbursed).unwrap_or(0);
            cap.saturating_sub(disbursed)
        }

        /// What `complete_project` calls to learn a loan's remaining
        /// (undisbursed) allotment. This mock has only one loan, so it
        /// ignores `_loan_id` and returns the same figure as `remaining_cap`.
        pub fn remaining_allotment(env: Env, _loan_id: BytesN<32>) -> i128 {
            let cap: i128 = env.storage().instance().get(&MKey::Cap).unwrap();
            let disbursed: i128 = env.storage().instance().get(&MKey::Disbursed).unwrap_or(0);
            cap.saturating_sub(disbursed)
        }
    }
}

struct Harness<'a> {
    env: Env,
    admin: Address,
    contractor: Address,
    approvers: Vec<Address>,
    token: Address,
    pool_id: Address,
    milestone: MilestoneContractClient<'a>,
    pool: mockpool::MockLendingPoolClient<'a>,
}

/// Wire up token + mock pool + milestone contract. The mock pool is funded
/// with `pool_funding` and its admin is the milestone contract so the
/// cross-contract `disburse` call is authorized.
fn setup(
    env: &Env,
    approver_count: u32,
    threshold: u32,
    pool_cap: i128,
    pool_funding: i128,
) -> Harness<'_> {
    let milestone_id = env.register(MilestoneContract, ());
    let milestone = MilestoneContractClient::new(env, &milestone_id);

    let pool_id = env.register(mockpool::MockLendingPool, ());
    let pool = mockpool::MockLendingPoolClient::new(env, &pool_id);

    let token_admin = Address::generate(env);
    let token_id = env.register_stellar_asset_contract_v2(token_admin);
    let token = token_id.address();
    StellarAssetClient::new(env, &token).mint(&pool_id, &pool_funding);

    pool.initialize(&milestone_id, &token, &pool_cap);

    let admin = Address::generate(env);
    let contractor = Address::generate(env);
    let mut approvers = Vec::new(env);
    for _ in 0..approver_count {
        approvers.push_back(Address::generate(env));
    }

    milestone.initialize(&admin, &token, &pool_id, &approvers, &threshold);

    Harness {
        env: env.clone(),
        admin,
        contractor,
        approvers,
        token,
        pool_id,
        milestone,
        pool,
    }
}

fn proposal_id(env: &Env) -> BytesN<32> {
    BytesN::from_array(env, &[1u8; 32])
}

fn loan_id(env: &Env) -> BytesN<32> {
    BytesN::from_array(env, &[2u8; 32])
}

fn evidence(env: &Env) -> BytesN<32> {
    BytesN::from_array(env, &[9u8; 32])
}

pub fn cidv0(env: &Env) -> Bytes {
    let mut raw = [b'x'; 46];
    raw[0] = b'Q';
    raw[1] = b'm';
    Bytes::from_slice(env, &raw)
}

// ── Initialization ──────────────────────────────────────────────────────

#[test]
fn test_initialize() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 1_000, 10_000);
    assert_eq!(h.milestone.version(), 1);
}

#[test]
fn test_double_initialize_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 1_000, 10_000);

    let res = h
        .milestone
        .try_initialize(&h.admin, &h.token, &h.pool_id, &h.approvers, &2u32);
    assert_eq!(res, Err(Ok(MilestoneError::AlreadyInitialized)));
}

#[test]
fn test_initialize_invalid_threshold_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let milestone_id = env.register(MilestoneContract, ());
    let milestone = MilestoneContractClient::new(&env, &milestone_id);

    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let pool = Address::generate(&env);
    let mut approvers = Vec::new(&env);
    approvers.push_back(Address::generate(&env));

    // threshold (2) exceeds the number of approvers (1)
    let res = milestone.try_initialize(&admin, &token, &pool, &approvers, &2u32);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidThreshold)));

    // threshold of zero is also invalid
    let res = milestone.try_initialize(&admin, &token, &pool, &approvers, &0u32);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidThreshold)));
}

// ── Proposal ────────────────────────────────────────────────────────────

#[test]
fn test_propose_milestone_creates_record() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let record: MilestoneRecord = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Proposed);
    assert_eq!(record.contractor, h.contractor);
    assert_eq!(record.amount, 1_000i128);
    assert_eq!(record.votes, 0);
    assert_eq!(record.evidence_hash, evidence(&env));
}

#[test]
fn test_propose_self_dealing_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let borrower = Address::generate(&env);
    h.pool.set_loan_borrower(&loan_id(&env), &borrower);

    let res = h.milestone.try_propose_milestone(
        &borrower,
        &proposal_id(&env),
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    assert_eq!(res, Err(Ok(MilestoneError::SelfDealingNotAllowed)));
}

#[test]
fn test_propose_non_self_dealing_succeeds() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let borrower = Address::generate(&env);
    let contractor = Address::generate(&env);
    h.pool.set_loan_borrower(&loan_id(&env), &borrower);

    h.milestone.propose_milestone(
        &contractor,
        &proposal_id(&env),
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let record = h.milestone.get_milestone(&proposal_id(&env));
    assert_eq!(record.contractor, contractor);
    assert_eq!(record.status, MilestoneStatus::Proposed);
}

#[test]
fn test_propose_zero_amount_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let res = h.milestone.try_propose_milestone(
        &h.contractor,
        &proposal_id(&env),
        &loan_id(&env),
        &0i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    assert_eq!(res, Err(Ok(MilestoneError::InvalidAmount)));
}

#[test]
fn test_propose_zero_evidence_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let zero = BytesN::from_array(&env, &[0u8; 32]);
    let res = h.milestone.try_propose_milestone(
        &h.contractor,
        &proposal_id(&env),
        &loan_id(&env),
        &1_000i128,
        &zero,
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    assert_eq!(res, Err(Ok(MilestoneError::EvidenceRequired)));
}

#[test]
fn test_propose_duplicate_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let res = h.milestone.try_propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    assert_eq!(res, Err(Ok(MilestoneError::MilestoneExists)));
}

// ── Approval / multisig governance ────────────────────────────────────────

#[test]
fn test_approve_reaches_threshold() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // First vote: still Proposed, votes == 1.
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.votes, 1);
    assert_eq!(record.status, MilestoneStatus::Proposed);

    // Second vote reaches threshold (2): Approved.
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.votes, 2);
    assert_eq!(record.status, MilestoneStatus::Approved);
}

#[test]
fn test_approve_by_non_approver_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // A random address that is not in the approver set cannot approve, even
    // with auth mocked — enforced by the multisig membership check.
    let outsider = Address::generate(&env);
    let res = h.milestone.try_approve_milestone(&outsider, &pid);
    assert_eq!(res, Err(Ok(MilestoneError::Unauthorized)));
}

#[test]
fn test_approve_twice_by_same_approver_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 3, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let approver = h.approvers.get(0).unwrap();
    h.milestone.approve_milestone(&approver, &pid);

    let res = h.milestone.try_approve_milestone(&approver, &pid);
    assert_eq!(res, Err(Ok(MilestoneError::AlreadyVoted)));
}

#[test]
fn test_approve_unknown_milestone_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let res = h
        .milestone
        .try_approve_milestone(&h.approvers.get(0).unwrap(), &proposal_id(&env));
    assert_eq!(res, Err(Ok(MilestoneError::MilestoneNotFound)));
}

// ── Release / cross-contract disbursement ─────────────────────────────────

#[test]
fn test_release_disburses_via_cross_contract() {
    let env = Env::default();
    env.mock_all_auths();
    let amount = 1_000i128;
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &amount,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    // Cross-contract call moved exactly `amount` from the pool to the contractor.
    let token = token::Client::new(&env, &h.token);
    assert_eq!(token.balance(&h.contractor), amount);
    assert_eq!(h.pool.total_disbursed(), amount);

    // Milestone is now Disbursed.
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Disbursed);
}

#[test]
fn split_release_pays_recipients_and_rejects_invalid_shares() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let pid = proposal_id(&env);
    h.milestone.propose_milestone(&h.contractor, &pid, &loan_id(&env), &1_000i128, &evidence(&env), &cidv0(&env), &DefaultResolution::Refund);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    let mut split = Vec::new(&env);
    split.push_back(RecipientShare { recipient: first.clone(), share_bps: 3_333 });
    split.push_back(RecipientShare { recipient: second.clone(), share_bps: 6_667 });
    h.milestone.set_milestone_split(&pid, &split);
    h.milestone.approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone.approve_milestone(&h.approvers.get(1).unwrap(), &pid);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);
    let token = token::Client::new(&env, &h.token);
    assert_eq!(token.balance(&first), 334);
    assert_eq!(token.balance(&second), 666);

    let invalid_pid = BytesN::from_array(&env, &[3u8; 32]);
    h.milestone.propose_milestone(&h.contractor, &invalid_pid, &loan_id(&env), &100i128, &evidence(&env), &cidv0(&env), &DefaultResolution::Refund);
    let mut invalid = Vec::new(&env);
    invalid.push_back(RecipientShare { recipient: first, share_bps: 4_000 });
    invalid.push_back(RecipientShare { recipient: second, share_bps: 5_000 });
    assert_eq!(h.milestone.try_set_milestone_split(&invalid_pid, &invalid), Err(Ok(MilestoneError::InvalidAmount)));
}

#[test]
fn test_release_before_approved_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Only one of two required votes cast: still Proposed.
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);

    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
}

#[test]
fn test_release_is_blocked_until_configured_timelock_elapses() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    h.milestone.set_min_delay_ledgers(&h.admin, &5u32);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.approved_ledger, 0);

    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::TimelockNotElapsed)));

    env.ledger().set_sequence_number(5);
    h.milestone.release_milestone(&pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Disbursed);
}

#[test]
fn test_cannot_release_twice() {
    let env = Env::default();
    env.mock_all_auths();
    let amount = 1_000i128;
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &amount,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    // Second release is blocked because the milestone is already Disbursed —
    // the allocation can never be released more than once.
    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));

    // And no extra funds left the pool.
    assert_eq!(h.pool.total_disbursed(), amount);
}

#[test]
#[should_panic]
fn test_release_exceeding_pool_cap_fails() {
    let env = Env::default();
    env.mock_all_auths();

    // Milestone amount exceeds the pool's per-disbursement cap, so the
    // cross-contract disburse traps and the release reverts.
    let h = setup(&env, 2, 2, 500, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);
}

// ── Authorization ─────────────────────────────────────────────────────────

#[test]
#[should_panic(expected = "HostError: Error(Auth, InvalidAction)")]
fn test_approve_requires_caller_auth() {
    let env = Env::default();
    let h = {
        // Initialize everything with auth mocked...
        env.mock_all_auths();
        let h = setup(&env, 2, 2, 5_000, 10_000);
        let pid = proposal_id(&env);
        h.milestone.propose_milestone(
            &h.contractor,
            &pid,
            &loan_id(&env),
            &1_000i128,
            &evidence(&env),
            &cidv0(&env),
            &DefaultResolution::Refund,
        );
        h
    };

    // ...then revoke all authorizations: the approver has not signed.
    h.env.set_auths(&[]);
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &proposal_id(&env));
}

// ── Dispute Resolution ────────────────────────────────────────────────

#[test]
fn test_dispute_approved_milestone() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Reach approval threshold
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Approved);

    // First approver disputes the milestone
    h.milestone
        .dispute_milestone(&h.approvers.get(0).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Refunded);
    assert!(record.disputed_ledger > 0);
}

#[test]
fn test_dispute_disbursed_milestone() {
    let env = Env::default();
    env.mock_all_auths();
    let amount = 1_000i128;
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &amount,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Reach approval and then release
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Disbursed);
    assert_eq!(h.pool.total_disbursed(), amount);

    // Governance disputes the disbursed milestone
    h.milestone
        .dispute_milestone(&h.approvers.get(0).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Refunded);
    assert_eq!(h.pool.total_refunded(), amount);
}

#[test]
fn test_cannot_dispute_proposed_milestone() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Cannot dispute a milestone that is still Proposed
    let res = h
        .milestone
        .try_dispute_milestone(&h.approvers.get(0).unwrap(), &pid);
    assert_eq!(res, Err(Ok(MilestoneError::CannotDispute)));
}

#[test]
fn test_cannot_dispute_already_refunded_milestone() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Approve milestone
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // First dispute succeeds
    h.milestone
        .dispute_milestone(&h.approvers.get(0).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Refunded);

    // Second dispute fails
    let res = h
        .milestone
        .try_dispute_milestone(&h.approvers.get(1).unwrap(), &pid);
    assert_eq!(res, Err(Ok(MilestoneError::AlreadyDisputed)));
}

#[test]
fn test_dispute_requires_governance_approval() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Approve milestone
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // Non-approver cannot dispute
    let unauthorized = Address::generate(&env);
    let res = h.milestone.try_dispute_milestone(&unauthorized, &pid);
    assert_eq!(res, Err(Ok(MilestoneError::Unauthorized)));
}

#[test]
fn test_disputed_milestone_prevents_release() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Approve milestone
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // Dispute before release
    h.milestone
        .dispute_milestone(&h.approvers.get(0).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Refunded);

    // Attempt to release should fail because it's no longer Approved
    env.ledger().set_sequence_number(100);
    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
}

// ── Budget Change ─────────────────────────────────────────────────────

fn milestone_symbol(env: &Env) -> Symbol {
    Symbol::new(env, "ms1")
}

#[test]
fn test_propose_budget_change_creates_proposal() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &2_000i128);

    let record = h.milestone.get_milestone(&pid);
    // Amount unchanged until threshold voted.
    assert_eq!(record.amount, 1_000i128);
}

#[test]
fn test_vote_budget_change_reaches_threshold_updates_amount() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &3_000i128);

    // First vote: still not executed, amount unchanged.
    h.milestone
        .vote_budget_change(&h.approvers.get(0).unwrap(), &ms_id);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.amount, 1_000i128);

    // Second vote reaches threshold (2): amount updated.
    h.milestone
        .vote_budget_change(&h.approvers.get(1).unwrap(), &ms_id);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.amount, 3_000i128);
}

#[test]
fn test_vote_budget_change_by_non_approver_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &2_000i128);

    let outsider = Address::generate(&env);
    let res = h.milestone.try_vote_budget_change(&outsider, &ms_id);
    assert_eq!(res, Err(Ok(MilestoneError::Unauthorized)));
}

#[test]
fn test_vote_budget_change_twice_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 3, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &2_000i128);

    let approver = h.approvers.get(0).unwrap();
    h.milestone.vote_budget_change(&approver, &ms_id);

    let res = h.milestone.try_vote_budget_change(&approver, &ms_id);
    assert_eq!(res, Err(Ok(MilestoneError::AlreadyVoted)));
}

#[test]
fn test_propose_budget_change_unknown_milestone_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let unknown_id = BytesN::from_array(&env, &[0x99u8; 32]);
    let ms_id = milestone_symbol(&env);
    let res = h
        .milestone
        .try_propose_milestone_budget_change(&ms_id, &unknown_id, &2_000i128);
    assert_eq!(res, Err(Ok(MilestoneError::MilestoneNotFound)));
}

#[test]
fn test_propose_budget_change_zero_amount_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    let res = h
        .milestone
        .try_propose_milestone_budget_change(&ms_id, &pid, &0i128);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidAmount)));
}

#[test]
fn test_propose_budget_change_duplicate_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &2_000i128);

    let res = h
        .milestone
        .try_propose_milestone_budget_change(&ms_id, &pid, &3_000i128);
    assert_eq!(res, Err(Ok(MilestoneError::MilestoneExists)));
}

#[test]
fn test_propose_budget_change_on_approved_milestone_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Approve the milestone first
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    let ms_id = milestone_symbol(&env);
    let res = h
        .milestone
        .try_propose_milestone_budget_change(&ms_id, &pid, &2_000i128);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
}

#[test]
fn test_vote_budget_change_on_executed_proposal_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &3_000i128);

    // Both votes — threshold reached, proposal executed.
    h.milestone
        .vote_budget_change(&h.approvers.get(0).unwrap(), &ms_id);
    h.milestone
        .vote_budget_change(&h.approvers.get(1).unwrap(), &ms_id);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.amount, 3_000i128);

    // Voting again on the same proposal should fail.
    let third_approver = h.approvers.get(0).unwrap();
    let res = h.milestone.try_vote_budget_change(&third_approver, &ms_id);
    assert_eq!(res, Err(Ok(MilestoneError::BudgetChangeAlreadyExecuted)));
}

#[test]
fn test_budget_change_then_approve_and_release_uses_new_amount() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Change budget from 1_000 to 4_500.
    let ms_id = milestone_symbol(&env);
    h.milestone
        .propose_milestone_budget_change(&ms_id, &pid, &4_500i128);
    h.milestone
        .vote_budget_change(&h.approvers.get(0).unwrap(), &ms_id);
    h.milestone
        .vote_budget_change(&h.approvers.get(1).unwrap(), &ms_id);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.amount, 4_500i128);

    // Now approve and release using the updated budget.
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(2).unwrap(), &pid);

    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    let token = soroban_sdk::token::Client::new(&env, &h.token);
    assert_eq!(token.balance(&h.contractor), 4_500i128);
    assert_eq!(h.pool.total_disbursed(), 4_500i128);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Disbursed);
}

#[test]
fn test_vote_budget_change_unknown_proposal_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let unknown_ms = Symbol::new(&env, "nonexistent");
    let res = h
        .milestone
        .try_vote_budget_change(&h.approvers.get(0).unwrap(), &unknown_ms);
    assert_eq!(res, Err(Ok(MilestoneError::BudgetChangeNotFound)));
}

// ── Reentrancy guard ──────────────────────────────────────────────────

#[test]
fn test_release_milestone_blocked_when_reentrant_flag_set() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &500i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // Manually set the reentrancy guard flag.
    env.as_contract(&h.milestone.address, || {
        env.storage().instance().set(&DataKey::Reentrant, &true);
    });

    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::ReentrancyGuard)));
}

// ── Concurrency / race-condition regression tests ───────────────────────
//
// Soroban executes transactions serially per contract, but these tests
// simulate overlapping approval submissions by exercising every quorum-
// reaching permutation and asserting vote-count / disbursement invariants
// that must hold regardless of submission order.

/// Submit approvals with rotated starting signers and assert the milestone
/// always ends Approved with exactly `threshold` votes and a single disbursement.
fn assert_all_approval_permutations_reach_consistent_quorum(approver_count: u32, threshold: u32) {
    for start in 0..approver_count {
        let env = Env::default();
        env.mock_all_auths();
        let h = setup(&env, approver_count, threshold, 5_000, 10_000);
        let pid = proposal_id(&env);

        h.milestone.propose_milestone(
            &h.contractor,
            &pid,
            &loan_id(&env),
            &1_000i128,
            &evidence(&env),
            &cidv0(&env),
            &DefaultResolution::Refund,
        );

        for offset in 0..threshold {
            let idx = (start + offset) % approver_count;
            h.milestone
                .approve_milestone(&h.approvers.get(idx).unwrap(), &pid);
        }

        let record = h.milestone.get_milestone(&pid);
        assert_eq!(record.status, MilestoneStatus::Approved);
        assert_eq!(record.votes, threshold);

        env.ledger().set_sequence_number(200);
        h.milestone.release_milestone(&pid);
        assert_eq!(h.pool.total_disbursed(), 1_000i128);
        let after = h.milestone.get_milestone(&pid);
        assert_eq!(after.status, MilestoneStatus::Disbursed);
    }
}

#[test]
fn test_concurrent_quorum_approvals_disburse_exactly_once() {
    assert_all_approval_permutations_reach_consistent_quorum(5, 3);
}

#[test]
fn test_simultaneous_threshold_vote_does_not_overcount() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 4, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &750i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Two votes submitted back-to-back to simulate simultaneous quorum.
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.votes, 2);
    assert_eq!(record.status, MilestoneStatus::Approved);

    // A third overlapping approval must not inflate the tally.
    let res = h
        .milestone
        .try_approve_milestone(&h.approvers.get(2).unwrap(), &pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));

    let unchanged = h.milestone.get_milestone(&pid);
    assert_eq!(unchanged.votes, 2);
    assert_eq!(unchanged.status, MilestoneStatus::Approved);
}

#[test]
fn test_interleaved_approve_sequences_from_different_signers() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &500i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    // Signer 2 votes first, then signer 0 — order should not matter.
    h.milestone
        .approve_milestone(&h.approvers.get(2).unwrap(), &pid);
    let mid = h.milestone.get_milestone(&pid);
    assert_eq!(mid.votes, 1);
    assert_eq!(mid.status, MilestoneStatus::Proposed);

    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.votes, 2);
    assert_eq!(record.status, MilestoneStatus::Approved);

    // Signer 1's late vote is rejected — no double-count.
    let res = h
        .milestone
        .try_approve_milestone(&h.approvers.get(1).unwrap(), &pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
}

#[test]
fn test_interleaved_approve_then_dispute_blocks_release() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // Governance "reject" path: dispute after quorum blocks disbursement.
    h.milestone
        .dispute_milestone(&h.approvers.get(0).unwrap(), &pid);

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Refunded);

    env.ledger().set_sequence_number(500);
    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.pool.total_disbursed(), 0);
}

#[test]
fn test_double_release_after_concurrent_quorum_is_idempotent() {
    let env = Env::default();
    env.mock_all_auths();
    let amount = 2_000i128;
    let h = setup(&env, 3, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &amount,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );

    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    env.ledger().set_sequence_number(300);
    h.milestone.release_milestone(&pid);

    let res = h.milestone.try_release_milestone(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.pool.total_disbursed(), amount);
}

#[test]
fn test_release_milestone_succeeds_when_flag_is_clear() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &500i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone
        .approve_milestone(&h.approvers.get(1).unwrap(), &pid);

    // Flag is false by default — release should not be blocked by the guard.
    // (It may fail for other reasons like the timelock, so we check
    // the error is NOT ReentrancyGuard.)
    let res = h.milestone.try_release_milestone(&pid);
    if let Err(e) = res {
        assert_ne!(e, Ok(MilestoneError::ReentrancyGuard));
    }
}

// ── Dispute Arbitration Timeout ──────────────────────────────────────────

use crate::types::DisputeOutcome;
use soroban_sdk::testutils::Events;
use soroban_sdk::TryFromVal;

const ARBITRATION_WINDOW: u32 = 1_000;

/// Approved milestone with a configured arbitration panel and a borrower on
/// the loan. Returns the harness, arbitrators, and borrower.
fn setup_arbitration(
    env: &Env,
    arbitrator_count: u32,
    threshold: u32,
) -> (Harness<'_>, Vec<Address>, Address) {
    let h = setup(env, 1, 1, 5_000, 10_000);
    let pid = proposal_id(env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(env),
        &1_000i128,
        &evidence(env),
        &cidv0(env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);

    let borrower = Address::generate(env);
    h.pool.set_loan_borrower(&loan_id(env), &borrower);

    let mut arbitrators = Vec::new(env);
    for _ in 0..arbitrator_count {
        arbitrators.push_back(Address::generate(env));
    }
    h.milestone
        .set_arbitration_config(&h.admin, &arbitrators, &threshold, &ARBITRATION_WINDOW);

    (h, arbitrators, borrower)
}

fn advance_ledger(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|li| li.sequence_number += ledgers);
}

/// Second topic of the most recent event published by the milestone contract.
fn last_dispute_event(env: &Env) -> Symbol {
    let (_, topics, _) = env.events().all().last().unwrap();
    Symbol::try_from_val(env, &topics.get(1).unwrap()).unwrap()
}

#[test]
fn test_arbitration_config_validation() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let arbitrators = Vec::from_array(&env, [Address::generate(&env)]);

    assert_eq!(
        h.milestone
            .try_set_arbitration_config(&h.admin, &arbitrators, &2, &100),
        Err(Ok(MilestoneError::InvalidThreshold))
    );
    assert_eq!(
        h.milestone
            .try_set_arbitration_config(&h.admin, &arbitrators, &1, &0),
        Err(Ok(MilestoneError::InvalidArbitrationWindow))
    );
    assert_eq!(
        h.milestone
            .try_set_arbitration_config(&h.contractor, &arbitrators, &1, &100),
        Err(Ok(MilestoneError::Unauthorized))
    );

    h.milestone
        .set_arbitration_config(&h.admin, &arbitrators, &1, &100);
    assert_eq!(h.milestone.get_arbitration_config().window_ledgers, 100);
}

#[test]
fn test_raise_dispute_requires_config_and_borrower_or_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, _, borrower) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    assert_eq!(
        h.milestone.try_raise_dispute(&h.contractor, &pid),
        Err(Ok(MilestoneError::Unauthorized))
    );

    h.milestone.raise_dispute(&borrower, &pid);
    assert_eq!(last_dispute_event(&env), symbol_short!("raised"));
    assert_eq!(
        h.milestone.get_milestone(&pid).status,
        MilestoneStatus::Disputed
    );

    let dispute = h.milestone.get_dispute(&pid);
    assert_eq!(
        dispute.deadline_ledger,
        dispute.raised_ledger + ARBITRATION_WINDOW
    );
    assert_eq!(dispute.outcome, DisputeOutcome::Pending);

    assert_eq!(
        h.milestone.try_raise_dispute(&h.admin, &pid),
        Err(Ok(MilestoneError::AlreadyDisputed))
    );

    let fresh = setup(&env, 1, 1, 5_000, 10_000);
    assert_eq!(
        fresh.milestone.try_raise_dispute(&fresh.admin, &pid),
        Err(Ok(MilestoneError::ArbitrationNotConfigured))
    );
}

#[test]
fn test_disputed_milestone_cannot_be_released() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, _, _) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&h.admin, &pid);
    advance_ledger(&env, 200);

    assert_eq!(
        h.milestone.try_release_milestone(&pid),
        Err(Ok(MilestoneError::InvalidStatus))
    );
}

#[test]
fn test_arbitrator_rejects_dispute_within_window() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, arbitrators, borrower) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&borrower, &pid);
    advance_ledger(&env, ARBITRATION_WINDOW);
    h.milestone
        .vote_dispute(&arbitrators.get(0).unwrap(), &pid, &false);
    assert_eq!(last_dispute_event(&env), symbol_short!("resolved"));

    assert_eq!(
        h.milestone.get_dispute(&pid).outcome,
        DisputeOutcome::Rejected
    );
    assert_eq!(
        h.milestone.get_milestone(&pid).status,
        MilestoneStatus::Approved
    );

    h.milestone.release_milestone(&pid);
    assert_eq!(h.pool.total_disbursed(), 1_000);
    assert_eq!(
        h.milestone.try_resolve_expired_dispute(&pid),
        Err(Ok(MilestoneError::DisputeAlreadyResolved))
    );
}

#[test]
fn test_arbitrator_upholds_dispute_within_window() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, arbitrators, _) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&h.admin, &pid);
    h.milestone
        .vote_dispute(&arbitrators.get(0).unwrap(), &pid, &true);

    assert_eq!(
        h.milestone.get_dispute(&pid).outcome,
        DisputeOutcome::Upheld
    );
    assert_eq!(
        h.milestone.get_milestone(&pid).status,
        MilestoneStatus::Refunded
    );

    advance_ledger(&env, 200);
    assert_eq!(
        h.milestone.try_release_milestone(&pid),
        Err(Ok(MilestoneError::InvalidStatus))
    );
}

#[test]
fn test_vote_by_non_arbitrator_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, _, _) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&h.admin, &pid);
    assert_eq!(
        h.milestone.try_vote_dispute(&h.admin, &pid, &true),
        Err(Ok(MilestoneError::Unauthorized))
    );
}

#[test]
fn test_window_elapses_with_no_decision_auto_resolves() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, arbitrators, borrower) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);
    let approved_ledger = h.milestone.get_milestone(&pid).approved_ledger;

    h.milestone.raise_dispute(&borrower, &pid);

    // Still inside the window: nothing to auto-resolve yet.
    advance_ledger(&env, ARBITRATION_WINDOW);
    assert_eq!(
        h.milestone.try_resolve_expired_dispute(&pid),
        Err(Ok(MilestoneError::ArbitrationWindowOpen))
    );

    advance_ledger(&env, 1);
    assert_eq!(
        h.milestone
            .try_vote_dispute(&arbitrators.get(0).unwrap(), &pid, &true),
        Err(Ok(MilestoneError::ArbitrationWindowElapsed))
    );

    h.milestone.resolve_expired_dispute(&pid);
    assert_eq!(last_dispute_event(&env), symbol_short!("timeout"));

    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Approved);
    assert_eq!(record.approved_ledger, approved_ledger);
    assert_eq!(
        h.milestone.get_dispute(&pid).outcome,
        DisputeOutcome::TimedOut
    );

    h.milestone.release_milestone(&pid);
    assert_eq!(h.pool.total_disbursed(), 1_000);
}

#[test]
fn test_window_elapses_mid_partial_resolution() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, arbitrators, _) = setup_arbitration(&env, 3, 2);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&h.admin, &pid);
    h.milestone
        .vote_dispute(&arbitrators.get(0).unwrap(), &pid, &true);
    assert_eq!(
        h.milestone.get_milestone(&pid).status,
        MilestoneStatus::Disputed
    );

    advance_ledger(&env, ARBITRATION_WINDOW + 1);
    assert_eq!(
        h.milestone
            .try_vote_dispute(&arbitrators.get(1).unwrap(), &pid, &true),
        Err(Ok(MilestoneError::ArbitrationWindowElapsed))
    );

    h.milestone.resolve_expired_dispute(&pid);

    let (_, topics, data) = env.events().all().last().unwrap();
    assert_eq!(
        Symbol::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
        symbol_short!("timeout")
    );
    let (_, uphold, reject): (BytesN<32>, u32, u32) =
        TryFromVal::try_from_val(&env, &data).unwrap();
    assert_eq!((uphold, reject), (1, 0));

    // The lone uphold vote is discarded; the release schedule is restored.
    let dispute = h.milestone.get_dispute(&pid);
    assert_eq!(dispute.outcome, DisputeOutcome::TimedOut);
    assert_eq!(dispute.uphold_votes, 1);
    assert_eq!(
        h.milestone.get_milestone(&pid).status,
        MilestoneStatus::Approved
    );
}

#[test]
fn test_config_change_does_not_move_open_dispute_deadline() {
    let env = Env::default();
    env.mock_all_auths();
    let (h, arbitrators, _) = setup_arbitration(&env, 1, 1);
    let pid = proposal_id(&env);

    h.milestone.raise_dispute(&h.admin, &pid);
    let deadline = h.milestone.get_dispute(&pid).deadline_ledger;

    h.milestone
        .set_arbitration_config(&h.admin, &arbitrators, &1, &(ARBITRATION_WINDOW * 10));
    assert_eq!(h.milestone.get_dispute(&pid).deadline_ledger, deadline);
}

// ── Milestone reordering (#1085) ────────────────────────────────────────

fn propose_n(h: &Harness, n: u8) -> Vec<BytesN<32>> {
    let mut ids = Vec::new(&h.env);
    for i in 0..n {
        let pid = BytesN::from_array(&h.env, &[10 + i; 32]);
        h.milestone.propose_milestone(
            &h.contractor,
            &pid,
            &loan_id(&h.env),
            &1_000i128,
            &evidence(&h.env),
            &cidv0(&h.env),
            &DefaultResolution::Refund,
        );
        ids.push_back(pid);
    }
    ids
}

#[test]
fn test_reorder_only_unreached_milestones() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let ids = propose_n(&h, 3);
    let (a, b, c) = (ids.get(0).unwrap(), ids.get(1).unwrap(), ids.get(2).unwrap());
    h.milestone.set_milestone_order(&loan_id(&env), &ids);

    // Reach the first milestone.
    h.milestone.approve_milestone(&h.approvers.get(0).unwrap(), &a);

    let swapped = soroban_sdk::vec![&env, a.clone(), c.clone(), b.clone()];
    h.milestone.set_milestone_order(&loan_id(&env), &swapped);
    assert_eq!(h.milestone.get_milestone_order(&loan_id(&env)), swapped);
}

#[test]
fn test_reorder_reached_milestone_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let ids = propose_n(&h, 3);
    let (a, b, c) = (ids.get(0).unwrap(), ids.get(1).unwrap(), ids.get(2).unwrap());
    h.milestone.set_milestone_order(&loan_id(&env), &ids);
    h.milestone.approve_milestone(&h.approvers.get(0).unwrap(), &a);

    let moved = soroban_sdk::vec![&env, b.clone(), a.clone(), c.clone()];
    let result = h.milestone.try_set_milestone_order(&loan_id(&env), &moved);
    assert_eq!(result, Err(Ok(MilestoneError::MilestoneOrderLocked)));
    assert_eq!(h.milestone.get_milestone_order(&loan_id(&env)), ids);
}

#[test]
fn test_reorder_keeps_records_and_balances() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let ids = propose_n(&h, 2);
    let (a, b) = (ids.get(0).unwrap(), ids.get(1).unwrap());
    h.milestone.set_milestone_order(&loan_id(&env), &ids);

    let token = token::Client::new(&env, &h.token);
    let pool_before = token.balance(&h.pool_id);
    let record_before = h.milestone.get_milestone(&b);

    h.milestone
        .set_milestone_order(&loan_id(&env), &soroban_sdk::vec![&env, b.clone(), a.clone()]);

    assert_eq!(token.balance(&h.pool_id), pool_before);
    assert_eq!(h.milestone.get_milestone(&b), record_before);
}

// ── Project completion and refund (#1072) ──────────────────────────────────

#[test]
fn test_refund_after_full_completion() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let borrower = Address::generate(&env);
    h.pool.set_loan_borrower(&loan_id(&env), &borrower);

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    h.milestone
        .set_milestone_order(&loan_id(&env), &soroban_sdk::vec![&env, pid.clone()]);

    // Pool cap 5,000, only 1,000 disbursed: 4,000 is the unused allotment.
    let refunded = h.milestone.complete_project(&loan_id(&env));
    assert_eq!(refunded, 4_000);
    assert_eq!(h.pool.total_refunded(), 4_000);

    let (_, topics, data) = env.events().all().last().unwrap();
    assert_eq!(
        Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
        symbol_short!("ms_done")
    );
    let (refunded_amount, depositor): (i128, Address) =
        TryFromVal::try_from_val(&env, &data).unwrap();
    assert_eq!(refunded_amount, 4_000);
    assert_eq!(depositor, borrower);
}

#[test]
fn test_refund_rejected_while_a_milestone_is_still_pending() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    h.pool
        .set_loan_borrower(&loan_id(&env), &Address::generate(&env));

    let ids = propose_n(&h, 2);
    let (first, second) = (ids.get(0).unwrap(), ids.get(1).unwrap());
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &first);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&first);
    // `second` is left Proposed — never approved, disbursed, or waived.

    h.milestone.set_milestone_order(&loan_id(&env), &ids);

    let err = h.milestone.try_complete_project(&loan_id(&env));
    assert_eq!(err, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.pool.total_refunded(), 0);
}

#[test]
fn test_a_waived_milestone_does_not_block_completion() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let borrower = Address::generate(&env);
    h.pool.set_loan_borrower(&loan_id(&env), &borrower);

    let ids = propose_n(&h, 2);
    let (disbursed_id, waived_id) = (ids.get(0).unwrap(), ids.get(1).unwrap());
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &disbursed_id);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&disbursed_id);
    h.milestone.waive_milestone(&waived_id);
    assert_eq!(
        h.milestone.get_milestone(&waived_id).status,
        MilestoneStatus::Waived
    );

    h.milestone.set_milestone_order(&loan_id(&env), &ids);

    let refunded = h.milestone.complete_project(&loan_id(&env));
    assert_eq!(refunded, 4_000);
}

#[test]
fn test_zero_balance_refund_is_a_no_op_not_an_error() {
    let env = Env::default();
    env.mock_all_auths();
    // Pool cap exactly matches the one milestone's amount: nothing is left.
    let h = setup(&env, 1, 1, 1_000, 10_000);
    h.pool
        .set_loan_borrower(&loan_id(&env), &Address::generate(&env));

    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    h.milestone
        .set_milestone_order(&loan_id(&env), &soroban_sdk::vec![&env, pid.clone()]);

    let refunded = h.milestone.complete_project(&loan_id(&env));
    assert_eq!(refunded, 0);
    // No refund call was made at all — the counter never moved.
    assert_eq!(h.pool.total_refunded(), 0);
}

#[test]
fn test_completion_requires_a_milestone_order_to_have_been_set() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);

    // No set_milestone_order call was ever made for this loan.
    let err = h.milestone.try_complete_project(&loan_id(&env));
    assert_eq!(err, Err(Ok(MilestoneError::InvalidMilestoneOrder)));
}

#[test]
fn test_waiving_a_disbursed_milestone_is_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 1, 1, 5_000, 10_000);
    let pid = proposal_id(&env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&env),
        &1_000i128,
        &evidence(&env),
        &cidv0(&env),
        &DefaultResolution::Refund,
    );
    h.milestone
        .approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    env.ledger().set_sequence_number(100);
    h.milestone.release_milestone(&pid);

    let err = h.milestone.try_waive_milestone(&pid);
    assert_eq!(err, Err(Ok(MilestoneError::InvalidStatus)));
}

// ── Default resolution when a deadline passes with no action ────────────

/// Proposes milestone `proposal_id(env)` for 1_000 with the given default and
/// a deadline at ledger 500.
fn propose_with_default(h: &Harness<'_>, default: DefaultResolution) -> BytesN<32> {
    let pid = proposal_id(&h.env);
    h.milestone.propose_milestone(
        &h.contractor,
        &pid,
        &loan_id(&h.env),
        &1_000i128,
        &evidence(&h.env),
        &cidv0(&h.env),
        &default,
    );
    h.env.ledger().set_sequence_number(10);
    h.milestone.set_milestone_deadline(&h.contractor, &pid, &500u32);
    pid
}

#[test]
fn test_default_release_pays_recipient_after_deadline() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let recipient = Address::generate(&env);
    let pid = propose_with_default(&h, DefaultResolution::Release(recipient.clone()));

    env.ledger().set_sequence_number(501);
    h.milestone.apply_default_resolution(&pid);

    assert_eq!(token::Client::new(&env, &h.token).balance(&recipient), 1_000);
    assert_eq!(token::Client::new(&env, &h.token).balance(&h.contractor), 0);
    let record = h.milestone.get_milestone(&pid);
    assert_eq!(record.status, MilestoneStatus::Disbursed);
    assert_eq!(record.released_amount, 1_000);
    assert!(!record.bonus_awarded);

    // Resolved: it cannot be resolved (or paid) a second time.
    let again = h.milestone.try_apply_default_resolution(&pid);
    assert_eq!(again, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.pool.total_disbursed(), 1_000);
}

#[test]
fn test_default_refund_closes_milestone_after_deadline() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let pid = propose_with_default(&h, DefaultResolution::Refund);

    env.ledger().set_sequence_number(501);
    h.milestone.apply_default_resolution(&pid);

    assert_eq!(h.milestone.get_milestone(&pid).status, MilestoneStatus::Refunded);
    assert_eq!(h.pool.total_disbursed(), 0);
}

#[test]
fn test_default_cannot_apply_before_deadline() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let pid = propose_with_default(&h, DefaultResolution::Refund);

    env.ledger().set_sequence_number(500);
    let res = h.milestone.try_apply_default_resolution(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::DeadlineNotPassed)));
    assert_eq!(h.milestone.get_milestone(&pid).status, MilestoneStatus::Proposed);
}

#[test]
fn test_default_does_not_affect_milestone_released_normally_before_deadline() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let recipient = Address::generate(&env);
    let pid = propose_with_default(&h, DefaultResolution::Release(recipient.clone()));

    h.milestone.approve_milestone(&h.approvers.get(0).unwrap(), &pid);
    h.milestone.approve_milestone(&h.approvers.get(1).unwrap(), &pid);
    env.ledger().set_sequence_number(200);
    h.milestone.release_milestone(&pid);

    // Paid to the contractor as normal; the default recipient got nothing.
    let token = token::Client::new(&env, &h.token);
    assert_eq!(token.balance(&h.contractor), 1_000);
    assert_eq!(token.balance(&recipient), 0);

    // Even after the deadline passes, the default has nothing left to do.
    env.ledger().set_sequence_number(501);
    let res = h.milestone.try_apply_default_resolution(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.milestone.get_milestone(&pid).status, MilestoneStatus::Disbursed);
    assert_eq!(h.pool.total_disbursed(), 1_000);
    assert_eq!(token.balance(&recipient), 0);
}

#[test]
fn test_default_does_not_override_a_recorded_rejection() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let recipient = Address::generate(&env);
    let pid = propose_with_default(&h, DefaultResolution::Release(recipient.clone()));

    h.milestone.reject_milestone(&h.approvers.get(0).unwrap(), &pid);

    env.ledger().set_sequence_number(501);
    let res = h.milestone.try_apply_default_resolution(&pid);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
    assert_eq!(h.milestone.get_milestone(&pid).status, MilestoneStatus::Rejected);
    assert_eq!(token::Client::new(&env, &h.token).balance(&recipient), 0);
}

#[test]
fn test_default_is_required_and_admin_controlled() {
    let env = Env::default();
    env.mock_all_auths();
    let h = setup(&env, 2, 2, 5_000, 10_000);
    let pid = propose_with_default(&h, DefaultResolution::Refund);

    // The stored default is exactly what was chosen at proposal time.
    assert_eq!(h.milestone.get_milestone(&pid).default_resolution, DefaultResolution::Refund);

    // The admin may change it while the milestone is still pending...
    let recipient = Address::generate(&env);
    h.milestone
        .set_default_resolution(&pid, &DefaultResolution::Release(recipient.clone()));
    assert_eq!(
        h.milestone.get_milestone(&pid).default_resolution,
        DefaultResolution::Release(recipient)
    );

    // ...but not once the milestone has been acted on.
    h.milestone.reject_milestone(&h.approvers.get(0).unwrap(), &pid);
    let res = h
        .milestone
        .try_set_default_resolution(&pid, &DefaultResolution::Refund);
    assert_eq!(res, Err(Ok(MilestoneError::InvalidStatus)));
}
