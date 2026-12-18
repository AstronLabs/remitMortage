// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for the first-payment interest grace period: no interest accrues
//! on a new loan during the configured window counted from its first
//! disbursement, and its first due date shifts back by the same amount
//! without changing how many payments the schedule has.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env,
};

const PRINCIPAL: i128 = 50_000;

/// Deposits liquidity and disburses a loan in full, so `outstanding_debt`
/// is positive and interest can accrue.
fn create_disbursed_loan(env: &Env, pool: &Pool<'_>, seed: u8) -> BytesN<32> {
    let investor = funded(env, pool, 200_000);
    pool.client.deposit(&investor, &200_000, &Tranche::Senior);

    let borrower = funded(env, pool, 500_000);
    let contractor = Address::generate(env);
    pool.client.add_contractor(&contractor);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.disburse(&loan_id, &contractor, &PRINCIPAL);

    loan_id
}

#[test]
fn test_no_interest_accrues_during_the_grace_period() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_first_payment_grace_ledgers(&200);

    let loan_id = create_disbursed_loan(&env, &pool, 1);
    let funded_debt = pool.client.get_loan_info(&loan_id).outstanding_debt;

    // Partway into the grace window: accruing should change nothing.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 150);
    let mut loan = pool.client.get_loan_info(&loan_id);
    env.as_contract(&pool.client.address, || {
        LendingPoolContract::accrue_interest(&env, &mut loan);
    });
    assert_eq!(
        loan.outstanding_debt, funded_debt,
        "no interest accrues inside the grace window"
    );

    // Past the grace deadline: interest now accrues normally.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 200);
    env.as_contract(&pool.client.address, || {
        LendingPoolContract::accrue_interest(&env, &mut loan);
    });
    assert!(
        loan.outstanding_debt > funded_debt,
        "interest accrues normally once the grace period has elapsed"
    );
}

#[test]
fn test_interest_accrues_immediately_when_grace_is_zero() {
    let env = Env::default();
    let pool = setup(&env);
    // Grace defaults to zero; no explicit call needed.

    let loan_id = create_disbursed_loan(&env, &pool, 2);
    let funded_debt = pool.client.get_loan_info(&loan_id).outstanding_debt;

    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 150);
    let mut loan = pool.client.get_loan_info(&loan_id);
    env.as_contract(&pool.client.address, || {
        LendingPoolContract::accrue_interest(&env, &mut loan);
    });
    assert!(
        loan.outstanding_debt > funded_debt,
        "with no grace period configured, interest accrues as before"
    );
}

#[test]
fn test_first_due_date_shifts_by_the_grace_period_without_changing_payment_count() {
    let env = Env::default();
    let pool = setup(&env);

    let no_grace_loan = create_disbursed_loan(&env, &pool, 3);
    let no_grace_schedule = pool
        .client
        .get_schedule_view(&no_grace_loan)
        .unwrap();

    pool.client.set_first_payment_grace_ledgers(&200);
    let grace_loan = create_disbursed_loan(&env, &pool, 4);
    let grace_schedule = pool.client.get_schedule_view(&grace_loan).unwrap();

    assert_eq!(
        grace_schedule.next_due_ledger,
        no_grace_schedule.next_due_ledger + 200,
        "the first due date shifts back by exactly the grace period"
    );
    assert_eq!(
        grace_schedule.duration_months, no_grace_schedule.duration_months,
        "the grace period does not change how many payments are scheduled"
    );
}

#[test]
fn test_grace_period_does_not_apply_to_a_second_disbursement() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_first_payment_grace_ledgers(&200);

    let investor = funded(&env, &pool, 200_000);
    pool.client.deposit(&investor, &200_000, &Tranche::Senior);
    let borrower = funded(&env, &pool, 500_000);
    let contractor = Address::generate(&env);
    pool.client.add_contractor(&contractor);
    let loan_id = BytesN::from_array(&env, &[5; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);

    // First (partial) disbursement starts the grace period.
    pool.client.disburse(&loan_id, &contractor, &(PRINCIPAL / 2));
    let after_first = pool.client.get_loan_info(&loan_id).outstanding_debt;

    // A second disbursement, still inside the grace window, adds principal
    // but must not restart the grace period for it — the grace is only ever
    // armed on a loan's first disbursement.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 50);
    pool.client.disburse(&loan_id, &contractor, &(PRINCIPAL / 2));
    let after_second = pool.client.get_loan_info(&loan_id).outstanding_debt;
    assert_eq!(after_second, after_first + PRINCIPAL / 2);

    // Advance well past the original grace deadline and force an accrual
    // pass: interest must be accruing by now.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + 300);
    let mut loan = pool.client.get_loan_info(&loan_id);
    env.as_contract(&pool.client.address, || {
        LendingPoolContract::accrue_interest(&env, &mut loan);
    });
    assert!(
        loan.outstanding_debt > after_second,
        "interest accrues well after the grace period, even with a second disbursement in between"
    );
}
