// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

//! Per-call cap on the admin emergency withdrawal (#1158).

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::testutils::Address as _;

const UNIT: i128 = 1_0000000;

/// A pool holding 1_000 units of investor liquidity.
fn seeded(env: &Env) -> Pool<'_> {
    let pool = setup(env);
    let investor = funded(env, &pool, 1_000 * UNIT);
    pool.client
        .deposit(&investor, &(1_000 * UNIT), &Tranche::Senior);
    pool
}

#[test]
fn withdrawal_under_the_cap_moves_funds_and_emits_event() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(300 * UNIT));
    let to = Address::generate(&env);

    pool.client.emergency_withdraw(&to, &(100 * UNIT));
    // `events().all()` only reflects the most recent invocation.
    assert!(has_event(&env, "emerg_wd"));

    let token = token::Client::new(&env, &pool.token);
    assert_eq!(token.balance(&to), 100 * UNIT);
    assert_eq!(pool.client.get_liquidity(), 900 * UNIT);
    assert_eq!(pool.client.get_total_emergency_withdrawn(), 100 * UNIT);
}

#[test]
fn withdrawal_exactly_at_the_cap_succeeds() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(300 * UNIT));
    let to = Address::generate(&env);

    pool.client.emergency_withdraw(&to, &(300 * UNIT));
    assert!(has_event(&env, "emerg_wd"));

    let token = token::Client::new(&env, &pool.token);
    assert_eq!(token.balance(&to), 300 * UNIT);
}

#[test]
fn withdrawal_above_the_cap_is_rejected_and_moves_nothing() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(300 * UNIT));
    let to = Address::generate(&env);

    assert_eq!(
        pool.client.try_emergency_withdraw(&to, &(300 * UNIT + 1)),
        Err(Ok(EmergencyWithdrawError::ExceedsCap))
    );
    assert!(!has_event(&env, "emerg_wd"));

    let token = token::Client::new(&env, &pool.token);
    assert_eq!(token.balance(&to), 0);
    assert_eq!(pool.client.get_liquidity(), 1_000 * UNIT);
    assert_eq!(pool.client.get_total_emergency_withdrawn(), 0);
}

#[test]
fn a_larger_amount_takes_multiple_individually_capped_calls() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(300 * UNIT));
    let to = Address::generate(&env);

    assert!(pool
        .client
        .try_emergency_withdraw(&to, &(600 * UNIT))
        .is_err());
    pool.client.emergency_withdraw(&to, &(300 * UNIT));
    pool.client.emergency_withdraw(&to, &(300 * UNIT));

    let token = token::Client::new(&env, &pool.token);
    assert_eq!(token.balance(&to), 600 * UNIT);
    assert_eq!(pool.client.get_total_emergency_withdrawn(), 600 * UNIT);
}

#[test]
fn disabled_until_a_cap_is_configured() {
    let env = Env::default();
    let pool = seeded(&env);
    let to = Address::generate(&env);

    assert_eq!(pool.client.get_emergency_withdraw_cap(), 0);
    assert_eq!(
        pool.client.try_emergency_withdraw(&to, &UNIT),
        Err(Ok(EmergencyWithdrawError::CapNotSet))
    );
}

#[test]
fn rejects_non_positive_amounts_and_negative_cap() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(300 * UNIT));
    let to = Address::generate(&env);

    assert_eq!(
        pool.client.try_emergency_withdraw(&to, &0),
        Err(Ok(EmergencyWithdrawError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_set_emergency_withdraw_cap(&-1),
        Err(Ok(EmergencyWithdrawError::InvalidAmount))
    );
}

#[test]
fn cannot_withdraw_more_than_pool_liquidity() {
    let env = Env::default();
    let pool = seeded(&env);
    pool.client.set_emergency_withdraw_cap(&(5_000 * UNIT));
    let to = Address::generate(&env);

    assert_eq!(
        pool.client.try_emergency_withdraw(&to, &(1_001 * UNIT)),
        Err(Ok(EmergencyWithdrawError::InsufficientLiquidity))
    );
}
