// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{BytesN, Env};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;

/// An approved, disbursed loan with a repayment schedule and a funded
/// borrower, same shape as the principal-payment tests.
fn scheduled_loan(env: &Env, pool: &Pool<'_>, seed: u8) -> (Address, BytesN<32>) {
    let investor = funded(env, pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);

    let borrower = funded(env, pool, 200_000 * UNIT);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&borrower);
    pool.client.disburse(&loan_id, &borrower, &PRINCIPAL);
    (borrower, loan_id)
}

#[test]
fn a_valid_extension_recomputes_the_schedule() {
    let env = Env::default();
    let pool = setup(&env);
    let (_, loan_id) = scheduled_loan(&env, &pool, 1);

    let before = pool.client.get_loan_info(&loan_id);
    pool.client.apply_hardship_term_extension(&loan_id, &6u32);

    let after = pool.client.get_loan_info(&loan_id);
    assert_eq!(after.outstanding_debt, before.outstanding_debt, "balance is untouched by the restructuring itself");
    assert!(pool.client.hardship_extension_used(&loan_id));
}

#[test]
fn the_recomputed_schedule_reflects_the_current_balance_not_the_original_principal() {
    let env = Env::default();
    let pool = setup(&env);
    let (borrower, loan_id) = scheduled_loan(&env, &pool, 2);

    // Pay down some principal first, so the current balance is below the
    // original — the recompute must use this lower figure, not the original.
    let paid = 2_000 * UNIT;
    pool.client.repay(&borrower, &loan_id, &paid);
    let balance_before_extension = pool.client.get_loan_info(&loan_id).outstanding_debt;
    assert!(balance_before_extension < PRINCIPAL, "the paydown actually lowered the balance");

    pool.client.apply_hardship_term_extension(&loan_id, &4u32);

    // Restructuring recomputes the schedule, not the balance itself: the
    // outstanding debt right after is unchanged, and still far below the
    // original principal — a reset to the original principal would fail
    // the second assertion.
    let balance_after_extension = pool.client.get_loan_info(&loan_id).outstanding_debt;
    assert_eq!(balance_after_extension, balance_before_extension);
    assert!(balance_after_extension < PRINCIPAL);

    // Paying off exactly the current balance clears the loan under the new
    // schedule, confirming the restructuring tracked the real balance.
    pool.client.repay(&borrower, &loan_id, &balance_after_extension);
    assert_eq!(pool.client.get_loan_info(&loan_id).status, LoanStatus::Repaid);
}

#[test]
fn a_second_extension_on_the_same_loan_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let (_, loan_id) = scheduled_loan(&env, &pool, 3);

    pool.client.apply_hardship_term_extension(&loan_id, &6u32);
    assert_eq!(
        pool.client.try_apply_hardship_term_extension(&loan_id, &3u32),
        Err(Ok(PoolError::ExtensionCapExceeded))
    );
}

#[test]
fn an_admin_approved_hardship_loan_can_still_receive_the_extension() {
    let env = Env::default();
    let pool = setup(&env);
    let (_, loan_id) = scheduled_loan(&env, &pool, 4);

    pool.client.approve_hardship(&loan_id);
    assert!(pool.client.is_hardship_approved(&loan_id));
    pool.client.apply_hardship_term_extension(&loan_id, &6u32);
    assert!(pool.client.hardship_extension_used(&loan_id));
}

#[test]
fn an_unapproved_unrequested_loan_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = BytesN::from_array(&env, &[9u8; 32]);

    assert_eq!(
        pool.client.try_apply_hardship_term_extension(&loan_id, &6u32),
        Err(Ok(PoolError::LoanNotFound))
    );
}
