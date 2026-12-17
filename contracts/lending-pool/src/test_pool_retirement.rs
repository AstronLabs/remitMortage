// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for orderly pool retirement: new deposits and loan originations are
//! blocked once retired, but repayments, withdrawals and yield claims on
//! existing positions keep working, and the transition is one-way.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;

/// A pool with an investor deposit and a disbursed loan, both set up before
/// retirement, so repay/withdraw/claim_yield tests have something live.
fn fixture_with_open_positions(env: &Env) -> (Pool<'_>, Address, Address, BytesN<32>) {
    let pool = setup(env);
    let investor = funded(env, &pool, PRINCIPAL * 10);
    pool.client
        .deposit(&investor, &(PRINCIPAL * 10), &Tranche::Senior);

    let borrower = funded(env, &pool, PRINCIPAL);
    let contractor = Address::generate(env);
    pool.client.add_contractor(&contractor);
    let loan_id = BytesN::from_array(env, &[1; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.disburse(&loan_id, &contractor, &PRINCIPAL);

    (pool, investor, borrower, loan_id)
}

#[test]
fn test_is_pool_retired_defaults_to_false() {
    let env = Env::default();
    let pool = setup(&env);
    assert!(!pool.client.is_pool_retired());
}

#[test]
fn test_retire_pool_emits_an_event() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();
    assert!(pool.client.is_pool_retired());
    assert!(has_event(&env, "pool_retired"));
}

#[test]
fn test_new_deposits_are_rejected_once_retired() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();

    let investor = funded(&env, &pool, PRINCIPAL);
    let err = pool
        .client
        .try_deposit(&investor, &PRINCIPAL, &Tranche::Senior);
    assert_eq!(err.err().unwrap().unwrap(), PoolError::ContractPaused);
}

#[test]
fn test_deposit_with_cap_is_also_rejected_once_retired() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();

    let investor = funded(&env, &pool, PRINCIPAL);
    let err = pool.client.try_deposit_with_cap(
        &investor,
        &PRINCIPAL,
        &Tranche::Junior,
        &Some(5_000u32),
    );
    assert_eq!(err.err().unwrap().unwrap(), PoolError::ContractPaused);
}

#[test]
fn test_new_loan_originations_are_rejected_once_retired() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();

    let borrower = funded(&env, &pool, PRINCIPAL);
    let loan_id = BytesN::from_array(&env, &[2; 32]);
    let err = pool.client.try_request_loan(&borrower, &loan_id, &PRINCIPAL);
    assert_eq!(err.err().unwrap().unwrap(), PoolError::ContractPaused);
}

#[test]
fn test_request_loan_with_term_and_with_origin_cannot_bypass_retirement() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();

    let borrower = funded(&env, &pool, PRINCIPAL);
    let loan_id_a = BytesN::from_array(&env, &[3; 32]);
    let err_a = pool
        .client
        .try_request_loan_with_term(&borrower, &loan_id_a, &PRINCIPAL, &6u32);
    assert_eq!(err_a.err().unwrap().unwrap(), PoolError::ContractPaused);

    let loan_id_b = BytesN::from_array(&env, &[4; 32]);
    let escrow_origin = Address::generate(&env);
    let err_b = pool.client.try_request_loan_with_origin(
        &borrower,
        &loan_id_b,
        &PRINCIPAL,
        &escrow_origin,
    );
    assert_eq!(err_b.err().unwrap().unwrap(), PoolError::ContractPaused);
}

#[test]
fn test_repayments_continue_normally_once_retired() {
    let env = Env::default();
    let (pool, _investor, borrower, loan_id) = fixture_with_open_positions(&env);
    pool.client.retire_pool();

    let payment = 100 * UNIT;
    pool.client.repay(&borrower, &loan_id, &payment);
    assert_eq!(pool.client.get_loan_info(&loan_id).repaid, payment);
}

#[test]
fn test_withdrawals_continue_normally_once_retired() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, PRINCIPAL * 10);
    pool.client
        .deposit(&investor, &(PRINCIPAL * 10), &Tranche::Senior);
    // Keep the pool liquid: no loan disbursed against this deposit.
    pool.client.retire_pool();

    pool.client.withdraw(&investor, &(1_000 * UNIT));
    assert_eq!(
        pool.client.get_investor_info(&investor).deposited,
        PRINCIPAL * 10 - 1_000 * UNIT
    );
}

#[test]
fn test_yield_claims_continue_normally_once_retired() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, PRINCIPAL);
    pool.client.deposit(&investor, &PRINCIPAL, &Tranche::Senior);
    let payer = funded(&env, &pool, 100 * UNIT);
    pool.client.deposit_fees(&payer, &(100 * UNIT));

    pool.client.retire_pool();

    assert_eq!(pool.client.claim_yield(&investor), 100 * UNIT);
}

#[test]
fn test_retiring_an_already_retired_pool_is_a_no_op() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.retire_pool();
    let events_after_first_call = env.events().all().len();

    pool.client.retire_pool();
    assert!(pool.client.is_pool_retired());
    assert_eq!(
        env.events().all().len(),
        events_after_first_call,
        "a second retire_pool call does not re-emit pool_retired"
    );
}
