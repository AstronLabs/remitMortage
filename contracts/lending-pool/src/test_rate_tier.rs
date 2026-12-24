// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for rate-tier promotion after a streak of on-time payments.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::{testutils::Ledger as _, vec, BytesN, Env};

const UNIT: i128 = 1_0000000;
const BASE_RATE: u32 = 800;
const TIER_1: u32 = 600;
const TIER_2: u32 = 400;
const THRESHOLD: u32 = 3;

struct Loan {
    borrower: Address,
    loan_id: BytesN<32>,
    installment: i128,
}

/// An approved, disbursed 10,000 loan at the pool's 8% rate, with the tier
/// ladder configured.
fn scheduled_loan(env: &Env, pool: &Pool<'_>) -> Loan {
    pool.client
        .set_rate_tier_ladder(&vec![env, TIER_1, TIER_2], &THRESHOLD);

    let investor = funded(env, pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);
    let borrower = funded(env, pool, 200_000 * UNIT);
    let loan_id = BytesN::from_array(env, &[7u8; 32]);
    pool.client
        .request_loan(&borrower, &loan_id, &(10_000 * UNIT));
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&borrower);
    pool.client.disburse(&loan_id, &borrower, &(10_000 * UNIT));

    let installment = pool
        .client
        .get_repayment_schedule(&loan_id)
        .unwrap()
        .monthly_amount;
    assert_eq!(
        pool.client.get_loan_info(&loan_id).interest_rate_bps,
        BASE_RATE
    );
    Loan {
        borrower,
        loan_id,
        installment,
    }
}

/// Pay one installment one compounding period from now, well ahead of its
/// due date. (Test builds compound every 100 ledgers but schedule a month
/// apart, so waiting for the due date would compound the debt to saturation.)
fn pay_on_time(env: &Env, pool: &Pool<'_>, loan: &Loan) {
    let sched = pool.client.get_repayment_schedule(&loan.loan_id).unwrap();
    let next = env.ledger().sequence() + LendingPoolContract::COMPOUND_PERIOD;
    assert!(next <= sched.next_due_ledger);
    env.ledger().set_sequence_number(next);
    // Each payment is its own transaction with its own budget.
    env.cost_estimate().budget().reset_default();
    pool.client
        .repay(&loan.borrower, &loan.loan_id, &loan.installment);
}

/// Pay one installment after its grace deadline, generously covering the
/// late fee.
fn pay_late(env: &Env, pool: &Pool<'_>, loan: &Loan) {
    let sched = pool.client.get_repayment_schedule(&loan.loan_id).unwrap();
    env.ledger()
        .set_sequence_number(sched.next_due_ledger + pool.client.get_grace_period() + 1);
    env.cost_estimate().budget().reset_default();
    pool.client
        .repay(&loan.borrower, &loan.loan_id, &(loan.installment * 2));
}

/// `debt` compounded for `periods` at `rate_bps`, the way the pool does it.
fn compounded(debt: i128, rate_bps: u32, periods: u32) -> i128 {
    let factor = LendingPoolContract::INTEREST_SCALE
        + (rate_bps as i128 * LendingPoolContract::INTEREST_SCALE)
            / (10_000 * LendingPoolContract::PERIODS_PER_YEAR);
    debt.saturating_mul(LendingPoolContract::compound_pow(factor, periods))
        / LendingPoolContract::INTEREST_SCALE
}

#[test]
fn reaching_the_streak_threshold_promotes_the_tier() {
    let env = Env::default();
    let pool = setup(&env);
    let loan = scheduled_loan(&env, &pool);

    for paid in 1..THRESHOLD {
        pay_on_time(&env, &pool, &loan);
        assert_eq!(pool.client.get_on_time_streak(&loan.borrower), paid);
        assert_eq!(pool.client.get_rate_tier_level(&loan.borrower), 0);
        assert_eq!(
            pool.client.get_loan_info(&loan.loan_id).interest_rate_bps,
            BASE_RATE
        );
    }

    pay_on_time(&env, &pool, &loan);
    assert!(has_event(&env, "rate_tier_up"));
    assert_eq!(pool.client.get_rate_tier_level(&loan.borrower), 1);
    assert_eq!(pool.client.get_on_time_streak(&loan.borrower), 0);
    assert_eq!(
        pool.client.get_loan_info(&loan.loan_id).interest_rate_bps,
        TIER_1
    );

    // Another full streak earns the next tier.
    for _ in 0..THRESHOLD {
        pay_on_time(&env, &pool, &loan);
    }
    assert_eq!(pool.client.get_rate_tier_level(&loan.borrower), 2);
    assert_eq!(
        pool.client.get_loan_info(&loan.loan_id).interest_rate_bps,
        TIER_2
    );
}

#[test]
fn a_late_payment_resets_the_streak_without_demoting_the_tier() {
    let env = Env::default();
    let pool = setup(&env);
    let loan = scheduled_loan(&env, &pool);

    for _ in 0..THRESHOLD {
        pay_on_time(&env, &pool, &loan);
    }
    pay_on_time(&env, &pool, &loan);
    pay_on_time(&env, &pool, &loan);
    assert_eq!(pool.client.get_on_time_streak(&loan.borrower), 2);

    pay_late(&env, &pool, &loan);
    // Reading the event log back is billed to the same budget; it is test
    // inspection, not part of the payment.
    env.cost_estimate().budget().reset_unlimited();
    assert!(has_event(&env, "streak_reset"));
    assert_eq!(pool.client.get_on_time_streak(&loan.borrower), 0);
    assert_eq!(pool.client.get_rate_tier_level(&loan.borrower), 1);
    assert_eq!(
        pool.client.get_loan_info(&loan.loan_id).interest_rate_bps,
        TIER_1
    );

    // Only an explicit admin action takes a tier away.
    pool.client.demote_rate_tier(&loan.borrower);
    assert_eq!(pool.client.get_rate_tier_level(&loan.borrower), 0);
    assert_eq!(
        pool.client.try_demote_rate_tier(&loan.borrower),
        Err(Ok(PoolError::InvalidAmount))
    );
}

#[test]
fn the_promoted_rate_applies_only_to_future_accrual() {
    let env = Env::default();
    let pool = setup(&env);
    let loan = scheduled_loan(&env, &pool);
    for _ in 1..THRESHOLD {
        pay_on_time(&env, &pool, &loan);
    }

    // The promoting payment: interest up to it accrues at the old rate.
    let before = pool.client.get_loan_info(&loan.loan_id);
    pay_on_time(&env, &pool, &loan);
    let periods = (env.ledger().sequence() - before.last_interest_ledger)
        / LendingPoolContract::COMPOUND_PERIOD;
    assert_eq!(periods, 1);

    let after = pool.client.get_loan_info(&loan.loan_id);
    assert_eq!(after.interest_rate_bps, TIER_1);
    assert_eq!(
        after.outstanding_debt,
        compounded(before.outstanding_debt, BASE_RATE, periods) - loan.installment
    );

    // From there on the debt grows at the promoted rate.
    let later = 5u32;
    env.ledger().set_sequence_number(
        after.last_interest_ledger + later * LendingPoolContract::COMPOUND_PERIOD,
    );
    pool.client.repay(&loan.borrower, &loan.loan_id, &UNIT);
    let debt = pool.client.get_loan_info(&loan.loan_id).outstanding_debt;
    assert_eq!(
        debt,
        compounded(after.outstanding_debt, TIER_1, later) - UNIT
    );
    assert!(debt < compounded(after.outstanding_debt, BASE_RATE, later) - UNIT);
}

#[test]
fn an_earned_tier_caps_the_rate_of_new_loans() {
    let env = Env::default();
    let pool = setup(&env);
    let loan = scheduled_loan(&env, &pool);
    for _ in 0..THRESHOLD {
        pay_on_time(&env, &pool, &loan);
    }

    let next = BytesN::from_array(&env, &[8u8; 32]);
    pool.client
        .request_loan(&loan.borrower, &next, &(1_000 * UNIT));
    assert_eq!(pool.client.get_loan_info(&next).interest_rate_bps, TIER_1);
}

#[test]
fn ladder_must_strictly_improve_and_have_a_threshold() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(
        pool.client
            .try_set_rate_tier_ladder(&vec![&env, TIER_1, TIER_1], &THRESHOLD),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client
            .try_set_rate_tier_ladder(&vec![&env, TIER_2, TIER_1], &THRESHOLD),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client
            .try_set_rate_tier_ladder(&vec![&env, TIER_1], &0u32),
        Err(Ok(PoolError::InvalidAmount))
    );
    pool.client
        .set_rate_tier_ladder(&vec![&env, TIER_1, TIER_2], &THRESHOLD);
    assert_eq!(
        pool.client.get_rate_tier_ladder(),
        (vec![&env, TIER_1, TIER_2], THRESHOLD)
    );
}
