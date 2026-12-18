// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for a co-borrower with joint liability on a single loan (#1149).

#![cfg(test)]

use super::*;
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, Ledger as _},
    token::StellarAssetClient,
    vec, Address, BytesN, Env, Symbol, Vec,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;

/// Escrow stand-in that records every borrower whose collateral is seized.
#[contract]
struct RecordingEscrow;

#[contractimpl]
impl RecordingEscrow {
    pub fn seize_collateral(env: Env, borrower: Address, _lending_pool_address: Address) -> i128 {
        let key = Symbol::new(&env, "seized");
        let mut seized: Vec<Address> = env
            .storage()
            .instance()
            .get(&key)
            .unwrap_or_else(|| Vec::new(&env));
        seized.push_back(borrower);
        env.storage().instance().set(&key, &seized);
        0
    }

    pub fn seized(env: Env) -> Vec<Address> {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "seized"))
            .unwrap_or_else(|| Vec::new(&env))
    }
}

struct Fixture<'a> {
    env: &'a Env,
    token: Address,
    pool: LendingPoolContractClient<'a>,
    escrow: RecordingEscrowClient<'a>,
    borrower: Address,
    co_borrower: Address,
}

fn setup(env: &Env) -> Fixture<'_> {
    env.mock_all_auths_allowing_non_root_auth();
    env.ledger().with_mut(|li| {
        li.max_entry_ttl = 4_000_001;
        li.min_persistent_entry_ttl = 4_000_000;
    });
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    let escrow_addr = env.register(RecordingEscrow, ());
    let pool = LendingPoolContractClient::new(env, &env.register(LendingPoolContract, ()));
    pool.initialize(
        &Address::generate(env),
        &token,
        &escrow_addr,
        &800u32,
        &400u32,
        &Address::generate(env),
        &0u32,
        &0u32,
    );

    let investor = Address::generate(env);
    StellarAssetClient::new(env, &token).mint(&investor, &(PRINCIPAL * 10));
    pool.deposit(&investor, &(PRINCIPAL * 10), &Tranche::Senior);

    let borrower = Address::generate(env);
    let co_borrower = Address::generate(env);
    StellarAssetClient::new(env, &token).mint(&borrower, &PRINCIPAL);
    StellarAssetClient::new(env, &token).mint(&co_borrower, &PRINCIPAL);
    Fixture {
        env,
        token,
        pool,
        escrow: RecordingEscrowClient::new(env, &escrow_addr),
        borrower,
        co_borrower,
    }
}

impl Fixture<'_> {
    fn loan_id(&self, seed: u8) -> BytesN<32> {
        BytesN::from_array(self.env, &[seed; 32])
    }

    /// A requested co-borrower loan.
    fn request(&self, seed: u8) -> BytesN<32> {
        let loan_id = self.loan_id(seed);
        self.pool.request_loan_with_co_borrower(
            &self.borrower,
            &self.co_borrower,
            &loan_id,
            &PRINCIPAL,
        );
        loan_id
    }

    fn accept_both(&self, loan_id: &BytesN<32>) {
        self.pool.accept_loan_terms(&self.borrower, loan_id);
        self.pool.accept_loan_terms(&self.co_borrower, loan_id);
    }

    /// A funded co-borrower loan.
    fn fund(&self, seed: u8) -> BytesN<32> {
        let loan_id = self.request(seed);
        self.accept_both(&loan_id);
        self.pool.approve_loan(&loan_id);
        self.pool.add_contractor(&self.borrower);
        self.pool.disburse(&loan_id, &self.borrower, &PRINCIPAL);
        loan_id
    }
}

#[test]
fn loan_does_not_fund_until_both_addresses_accept() {
    let env = Env::default();
    let f = setup(&env);
    let loan_id = f.request(1);

    assert_eq!(f.pool.get_co_borrower(&loan_id), Some(f.co_borrower.clone()));
    assert_eq!(
        f.pool.try_approve_loan(&loan_id),
        Err(Ok(PoolError::InvalidLoanState))
    );

    f.pool.accept_loan_terms(&f.borrower, &loan_id);
    assert!(f.pool.has_accepted_loan_terms(&loan_id, &f.borrower));
    assert!(!f.pool.has_accepted_loan_terms(&loan_id, &f.co_borrower));
    assert_eq!(
        f.pool.try_approve_loan(&loan_id),
        Err(Ok(PoolError::InvalidLoanState)),
        "one acceptance is not enough"
    );
    assert_eq!(f.pool.get_loan_info(&loan_id).status, LoanStatus::Requested);

    f.pool.accept_loan_terms(&f.co_borrower, &loan_id);
    f.pool.approve_loan(&loan_id);
    assert_eq!(f.pool.get_loan_info(&loan_id).status, LoanStatus::Approved);
}

#[test]
fn only_the_two_parties_can_accept() {
    let env = Env::default();
    let f = setup(&env);
    let loan_id = f.request(1);

    assert_eq!(
        f.pool
            .try_accept_loan_terms(&Address::generate(&env), &loan_id),
        Err(Ok(PoolError::Unauthorized))
    );

    // A loan without a co-borrower has nothing to accept.
    let solo = f.loan_id(2);
    f.pool.request_loan(&f.borrower, &solo, &PRINCIPAL);
    assert_eq!(
        f.pool.try_accept_loan_terms(&f.borrower, &solo),
        Err(Ok(PoolError::InvalidLoanState))
    );
    f.pool.approve_loan(&solo);
}

#[test]
fn co_borrower_must_differ_from_the_borrower() {
    let env = Env::default();
    let f = setup(&env);
    assert_eq!(
        f.pool.try_request_loan_with_co_borrower(
            &f.borrower,
            &f.borrower,
            &f.loan_id(1),
            &PRINCIPAL
        ),
        Err(Ok(PoolError::InvalidAmount))
    );
}

#[test]
fn repayment_from_either_borrower_is_applied_identically() {
    let env = Env::default();
    let f = setup(&env);
    let by_borrower = f.fund(1);
    let by_co_borrower = f.fund(2);
    let payment = 100 * UNIT;

    f.pool.repay(&f.borrower, &by_borrower, &payment);
    f.pool.repay(&f.co_borrower, &by_co_borrower, &payment);

    let a = f.pool.get_loan_info(&by_borrower);
    let b = f.pool.get_loan_info(&by_co_borrower);
    assert_eq!(a.repaid, payment);
    assert_eq!(a.repaid, b.repaid);
    assert_eq!(a.outstanding_debt, b.outstanding_debt);
    assert_eq!(
        f.pool.get_repayment_schedule(&by_borrower).unwrap().payments_made,
        f.pool.get_repayment_schedule(&by_co_borrower).unwrap().payments_made,
    );
}

#[test]
fn default_applies_to_both_borrowers() {
    let env = Env::default();
    let f = setup(&env);
    let loan_id = f.fund(1);

    let schedule = f.pool.get_repayment_schedule(&loan_id).unwrap();
    env.ledger()
        .set_sequence_number(schedule.next_due_ledger + DEFAULT_OVERDUE_LEDGERS + 1);
    f.pool.mark_default(&loan_id);

    assert_eq!(f.pool.get_loan_info(&loan_id).status, LoanStatus::Defaulted);
    assert_eq!(
        f.escrow.seized(),
        vec![&env, f.borrower.clone(), f.co_borrower.clone()],
        "collateral of both addresses is seized"
    );
}

#[test]
fn single_borrower_default_seizes_only_the_borrower() {
    let env = Env::default();
    let f = setup(&env);
    let loan_id = f.loan_id(1);
    f.pool.request_loan(&f.borrower, &loan_id, &PRINCIPAL);
    f.pool.approve_loan(&loan_id);
    f.pool.add_contractor(&f.borrower);
    f.pool.disburse(&loan_id, &f.borrower, &PRINCIPAL);

    let schedule = f.pool.get_repayment_schedule(&loan_id).unwrap();
    env.ledger()
        .set_sequence_number(schedule.next_due_ledger + DEFAULT_OVERDUE_LEDGERS + 1);
    f.pool.mark_default(&loan_id);

    assert_eq!(f.escrow.seized(), vec![&env, f.borrower.clone()]);
    let _ = &f.token;
}
