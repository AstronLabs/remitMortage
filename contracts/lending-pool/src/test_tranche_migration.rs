// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for migrating an active loan from one tranche to another (#1070).

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;

/// A pool with ample Senior capital, a deliberately tiny Junior deposit (so
/// Junior is too small to absorb the fixture loan), and one disbursed loan.
fn fixture(env: &Env) -> (Pool<'_>, BytesN<32>) {
    let pool = setup(env);

    let senior_investor = funded(env, &pool, 100_000 * UNIT);
    pool.client
        .deposit(&senior_investor, &(50_000 * UNIT), &Tranche::Senior);

    let junior_investor = funded(env, &pool, 1_000 * UNIT);
    pool.client
        .deposit(&junior_investor, &(100 * UNIT), &Tranche::Junior);

    let borrower = funded(env, &pool, PRINCIPAL);
    let contractor = Address::generate(env);
    pool.client.add_contractor(&contractor);
    let loan_id = BytesN::from_array(env, &[1; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.disburse(&loan_id, &contractor, &PRINCIPAL);

    (pool, loan_id)
}

#[test]
fn test_defaults_to_junior_before_any_migration() {
    let env = Env::default();
    let (pool, loan_id) = fixture(&env);

    assert_eq!(pool.client.get_loan_tranche(&loan_id), Tranche::Junior);
}

#[test]
fn test_valid_migration_preserves_balance_accrued_interest_and_history() {
    let env = Env::default();
    let (pool, loan_id) = fixture(&env);

    // Let interest accrue for a while before migrating, so there is real
    // accrued interest and a real `last_interest_ledger` to prove survives.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 200);
    let before = pool.client.get_loan_info(&loan_id);
    assert!(before.outstanding_debt > 0);

    pool.client.migrate_loan_tranche(&loan_id, &Tranche::Senior);

    let after = pool.client.get_loan_info(&loan_id);
    assert_eq!(after.outstanding_debt, before.outstanding_debt);
    assert_eq!(after.last_interest_ledger, before.last_interest_ledger);
    assert_eq!(after.disbursed, before.disbursed);
    assert_eq!(after.repaid, before.repaid);
    assert_eq!(after.status, before.status);

    assert_eq!(pool.client.get_loan_tranche(&loan_id), Tranche::Senior);
    assert!(has_event(&env, "tranche_migrated"));
}

#[test]
fn test_migration_blocked_by_destination_cap() {
    let env = Env::default();
    let (pool, loan_id) = fixture(&env);

    // Junior only has 100 UNIT deposited — far short of the loan's
    // 10,000 UNIT principal — so migrating into it must be rejected.
    let err = pool.client.try_migrate_loan_tranche(&loan_id, &Tranche::Junior);
    assert_eq!(
        err.err().unwrap().unwrap(),
        PoolError::TrancheCapExceeded,
    );

    // Rejected, so the loan is still tagged under its original tranche.
    assert_eq!(pool.client.get_loan_tranche(&loan_id), Tranche::Junior);
}

#[test]
fn test_migrating_to_the_same_tranche_is_a_harmless_no_op() {
    let env = Env::default();
    let (pool, loan_id) = fixture(&env);

    pool.client.migrate_loan_tranche(&loan_id, &Tranche::Junior);

    assert_eq!(pool.client.get_loan_tranche(&loan_id), Tranche::Junior);
}

#[test]
fn test_migration_requires_an_active_loan() {
    let env = Env::default();
    let pool = setup(&env);

    let investor = funded(&env, &pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(50_000 * UNIT), &Tranche::Senior);

    let borrower = funded(&env, &pool, PRINCIPAL);
    let loan_id = BytesN::from_array(&env, &[2; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    // Requested, never approved or disbursed — not active.

    let err = pool.client.try_migrate_loan_tranche(&loan_id, &Tranche::Senior);
    assert_eq!(err.err().unwrap().unwrap(), PoolError::InvalidLoanState);
}
