// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for redrawing a repaid credit line without re-underwriting.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;
const LIMIT: i128 = 10_000 * UNIT;
const TERM: u32 = 1_000_000;

/// A borrower whose credit line was drawn to its limit and fully repaid.
fn repaid_line(env: &Env, pool: &Pool<'_>) -> Address {
    let investor = funded(env, pool, 1_000_000 * UNIT);
    pool.client
        .deposit(&investor, &(1_000_000 * UNIT), &Tranche::Senior);

    let borrower = funded(env, pool, LIMIT);
    pool.client.open_credit_line(&borrower, &LIMIT, &800u32);
    pool.client.set_credit_line_term(&borrower, &TERM);
    pool.client.draw_credit(&borrower, &LIMIT);
    pool.client.repay_credit(&borrower, &LIMIT);
    assert_eq!(
        pool.client
            .get_credit_line(&borrower)
            .unwrap()
            .drawn_balance,
        0
    );
    borrower
}

#[test]
fn redraw_within_limit_and_term_succeeds() {
    let env = Env::default();
    let pool = setup(&env);
    let borrower = repaid_line(&env, &pool);

    // Well into the term, the line can be drawn again up to its limit with
    // no new application or approval.
    env.ledger()
        .set_sequence_number(env.ledger().sequence() + TERM / 2);
    pool.client.redraw_credit(&borrower, &LIMIT);
    assert!(has_event(&env, "credit_redrawn"));

    let line = pool.client.get_credit_line(&borrower).unwrap();
    assert_eq!(line.drawn_balance, LIMIT);
    assert_eq!(line.approved_limit, LIMIT);
}

#[test]
fn redraw_on_the_last_ledger_of_the_term_succeeds() {
    let env = Env::default();
    let pool = setup(&env);
    let borrower = repaid_line(&env, &pool);
    let maturity = pool.client.get_credit_line_maturity(&borrower).unwrap();

    env.ledger().set_sequence_number(maturity);
    pool.client.redraw_credit(&borrower, &UNIT);
}

#[test]
fn redraw_over_the_approved_limit_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let borrower = repaid_line(&env, &pool);

    assert_eq!(
        pool.client.try_redraw_credit(&borrower, &(LIMIT + 1)),
        Err(Ok(PoolError::CreditLimitExceeded))
    );

    // Partially redrawn: only the remaining headroom is available.
    pool.client.redraw_credit(&borrower, &(LIMIT / 2));
    assert_eq!(
        pool.client.try_redraw_credit(&borrower, &(LIMIT / 2 + 1)),
        Err(Ok(PoolError::CreditLimitExceeded))
    );
    assert_eq!(
        pool.client
            .get_credit_line(&borrower)
            .unwrap()
            .drawn_balance,
        LIMIT / 2
    );
}

#[test]
fn redraw_after_the_term_has_ended_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let borrower = repaid_line(&env, &pool);
    let maturity = pool.client.get_credit_line_maturity(&borrower).unwrap();

    env.ledger().set_sequence_number(maturity + 1);
    assert_eq!(
        pool.client.try_redraw_credit(&borrower, &UNIT),
        Err(Ok(PoolError::LoanNotActive))
    );
    assert_eq!(
        pool.client
            .get_credit_line(&borrower)
            .unwrap()
            .drawn_balance,
        0
    );
}

#[test]
fn redraw_is_rejected_while_delinquent_on_another_loan() {
    let env = Env::default();
    let pool = setup(&env);
    let borrower = repaid_line(&env, &pool);

    // The same borrower takes out a loan and falls behind on it.
    let loan_id = BytesN::from_array(&env, &[4u8; 32]);
    pool.client
        .request_loan(&borrower, &loan_id, &(1_000 * UNIT));
    pool.client.approve_loan(&loan_id);
    pool.client.redraw_credit(&borrower, &UNIT); // still current: allowed
    pool.client.repay_credit(&borrower, &UNIT);

    let sched = pool.client.get_repayment_schedule(&loan_id).unwrap();
    env.ledger()
        .set_sequence_number(sched.next_due_ledger + pool.client.get_grace_period() + 1);
    assert_eq!(
        pool.client.try_redraw_credit(&borrower, &UNIT),
        Err(Ok(PoolError::LoanNotGoodStanding))
    );
}

#[test]
fn term_requires_an_existing_line_and_a_positive_length() {
    let env = Env::default();
    let pool = setup(&env);
    let stranger = Address::generate(&env);
    assert_eq!(
        pool.client.try_set_credit_line_term(&stranger, &TERM),
        Err(Ok(PoolError::CreditLineNotFound))
    );
    assert_eq!(
        pool.client.try_redraw_credit(&stranger, &UNIT),
        Err(Ok(PoolError::CreditLineNotFound))
    );

    pool.client.open_credit_line(&stranger, &LIMIT, &800u32);
    assert_eq!(
        pool.client.try_set_credit_line_term(&stranger, &0u32),
        Err(Ok(PoolError::InvalidAmount))
    );
}
