// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env};

const UNIT: i128 = 1_0000000;

/// An approved loan whose original `interest_rate_bps` is read back from the
/// chain, rather than assumed — the pool resolves it itself at request time.
fn approved_loan(env: &Env, pool: &crate::test_support::Pool<'_>) -> (BytesN<32>, u32) {
    let investor = funded(env, pool, 100_000 * UNIT);
    pool.client.deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);
    let borrower = Address::generate(env);
    let loan_id = BytesN::from_array(env, &[5u8; 32]);
    pool.client.request_loan(&borrower, &loan_id, &(10_000 * UNIT));
    pool.client.approve_loan(&loan_id);
    let rate = pool.client.get_loan_info(&loan_id).interest_rate_bps;
    (loan_id, rate)
}

#[test]
fn fee_under_the_cap_is_accepted() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_max_servicing_fee_increase(&200u32); // +2%
    let (loan_id, rate) = approved_loan(&env, &pool);
    let servicer = Address::generate(&env);

    pool.client.transfer_servicing(&loan_id, &servicer, &(rate + 100));
    assert_eq!(pool.client.get_servicer(&loan_id), Some(servicer));
    assert_eq!(pool.client.get_servicer_fee_bps(&loan_id), Some(rate + 100));
}

#[test]
fn fee_exactly_at_the_cap_is_accepted() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_max_servicing_fee_increase(&200u32);
    let (loan_id, rate) = approved_loan(&env, &pool);
    let servicer = Address::generate(&env);

    pool.client.transfer_servicing(&loan_id, &servicer, &(rate + 200));
    assert_eq!(pool.client.get_servicer_fee_bps(&loan_id), Some(rate + 200));
}

#[test]
fn fee_over_the_cap_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_max_servicing_fee_increase(&200u32);
    let (loan_id, rate) = approved_loan(&env, &pool);
    let servicer = Address::generate(&env);

    assert_eq!(
        pool.client.try_transfer_servicing(&loan_id, &servicer, &(rate + 201)),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(pool.client.get_servicer(&loan_id), None);
}

#[test]
fn cap_is_evaluated_against_the_original_rate_not_a_prior_servicer() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_max_servicing_fee_increase(&200u32);
    let (loan_id, rate) = approved_loan(&env, &pool);
    let first = Address::generate(&env);
    let second = Address::generate(&env);

    // First transfer at the cap.
    pool.client.transfer_servicing(&loan_id, &first, &(rate + 200));

    // A second transfer re-measured from the prior servicer's fee would
    // allow another +200 on top; measured from the loan's original rate it
    // must still be rejected past the same cap.
    assert_eq!(
        pool.client.try_transfer_servicing(&loan_id, &second, &(rate + 300)),
        Err(Ok(PoolError::InvalidAmount))
    );
}
