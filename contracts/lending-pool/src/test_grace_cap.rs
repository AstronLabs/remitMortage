// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Combined lifetime cap on grace-type accommodations per loan (#1173).

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{BytesN, Env};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;

/// An approved, disbursed loan with a repayment schedule and a funded borrower.
fn scheduled_loan(env: &Env, pool: &Pool<'_>, seed: u8) -> BytesN<32> {
    let investor = funded(env, pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);

    let borrower = funded(env, pool, 200_000 * UNIT);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&borrower);
    pool.client.disburse(&loan_id, &borrower, &PRINCIPAL);
    loan_id
}

#[test]
fn the_cap_is_off_by_default_and_admin_configurable() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(pool.client.get_grace_lifetime_cap(), 0);

    pool.client.set_grace_lifetime_cap(&3u32);
    assert_eq!(pool.client.get_grace_lifetime_cap(), 3);
}

#[test]
fn requests_under_the_combined_cap_are_approved_and_counted() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = scheduled_loan(&env, &pool, 1);
    pool.client.set_grace_lifetime_cap(&2u32);

    pool.client.request_extension(&loan_id, &3u32);
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 1);

    pool.client.apply_hardship_term_extension(&loan_id, &3u32);
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 2);
}

#[test]
fn a_mix_of_both_mechanisms_cannot_exceed_the_combined_cap() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = scheduled_loan(&env, &pool, 2);
    pool.client.set_grace_lifetime_cap(&2u32);

    // Two ordinary extensions use the whole combined allowance...
    pool.client.request_extension(&loan_id, &1u32);
    pool.client.request_extension(&loan_id, &1u32);

    // ...so the hardship extension is refused although its own once-per-loan
    // limit has never been touched.
    assert!(!pool.client.hardship_extension_used(&loan_id));
    assert_eq!(
        pool.client.try_apply_hardship_term_extension(&loan_id, &3u32),
        Err(Ok(PoolError::ExtensionCapExceeded))
    );
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 2);
    assert!(!pool.client.hardship_extension_used(&loan_id));
}

#[test]
fn the_cap_also_blocks_an_extension_after_a_hardship_extension() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = scheduled_loan(&env, &pool, 3);
    pool.client.set_grace_lifetime_cap(&2u32);

    pool.client.apply_hardship_term_extension(&loan_id, &3u32);
    pool.client.request_extension(&loan_id, &1u32);

    // The extension's own limit (default 2) still has room: only the
    // combined cap rejects this one.
    assert!(pool.client.get_loan_extension_count(&loan_id) < 2);
    assert_eq!(
        pool.client.try_request_extension(&loan_id, &1u32),
        Err(Ok(PoolError::ExtensionCapExceeded))
    );
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 2);
}

#[test]
fn a_mechanisms_own_limit_still_applies_first_when_the_combined_cap_is_roomy() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = scheduled_loan(&env, &pool, 4);
    pool.client.set_grace_lifetime_cap(&10u32);

    pool.client.apply_hardship_term_extension(&loan_id, &3u32);
    assert_eq!(
        pool.client.try_apply_hardship_term_extension(&loan_id, &3u32),
        Err(Ok(PoolError::ExtensionCapExceeded))
    );
    // The rejected attempt is not counted against the combined allowance.
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 1);
}

#[test]
fn the_count_is_tracked_per_loan() {
    let env = Env::default();
    let pool = setup(&env);
    let first = scheduled_loan(&env, &pool, 5);
    let second = scheduled_loan(&env, &pool, 6);
    pool.client.set_grace_lifetime_cap(&1u32);

    pool.client.request_extension(&first, &1u32);
    assert_eq!(
        pool.client.try_request_extension(&first, &1u32),
        Err(Ok(PoolError::ExtensionCapExceeded))
    );

    // Another loan has its own, untouched allowance.
    pool.client.request_extension(&second, &1u32);
    assert_eq!(pool.client.get_loan_grace_count(&second), 1);
}

#[test]
fn without_a_cap_behaviour_is_unchanged() {
    let env = Env::default();
    let pool = setup(&env);
    let loan_id = scheduled_loan(&env, &pool, 7);

    pool.client.request_extension(&loan_id, &1u32);
    pool.client.request_extension(&loan_id, &1u32);
    pool.client.apply_hardship_term_extension(&loan_id, &1u32);
    assert_eq!(pool.client.get_loan_grace_count(&loan_id), 3);
}
