// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{testutils::Address as _, token::TokenClient, Address, Env};

const UNIT: i128 = 1_0000000;

/// Routes `amount` of fee revenue into the pool as yield for depositors,
/// same as the yield-mode tests do.
fn pay_yield(env: &Env, pool: &Pool<'_>, amount: i128) {
    let payer = funded(env, pool, amount);
    pool.client.deposit_fees(&payer, &amount);
}

fn balance(env: &Env, pool: &Pool<'_>, who: &Address) -> i128 {
    TokenClient::new(env, &pool.token).balance(who)
}

#[test]
fn referred_deposit_credits_the_referrer_on_claim() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_referral_bps(&1_000u32); // 10%

    let referrer = Address::generate(&env);
    let inv = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&inv, &(1_000 * UNIT), &Tranche::Senior);
    pool.client.set_referrer(&inv, &referrer);
    pay_yield(&env, &pool, 100 * UNIT);

    let before = balance(&env, &pool, &referrer);
    let claimed = pool.client.claim_yield_with_referral(&inv);
    assert_eq!(claimed, 100 * UNIT);
    assert_eq!(balance(&env, &pool, &referrer) - before, 10 * UNIT);
}

#[test]
fn no_referrer_means_no_credit() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_referral_bps(&1_000u32);

    let inv = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&inv, &(1_000 * UNIT), &Tranche::Senior);
    pay_yield(&env, &pool, 100 * UNIT);

    let claimed = pool.client.claim_yield_with_referral(&inv);
    assert_eq!(claimed, 100 * UNIT);
    assert_eq!(pool.client.get_referrer(&inv), None);
}

#[test]
fn self_referral_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&inv, &(1_000 * UNIT), &Tranche::Senior);

    assert_eq!(
        pool.client.try_set_referrer(&inv, &inv),
        Err(Ok(PoolError::InvalidAmount))
    );
}
