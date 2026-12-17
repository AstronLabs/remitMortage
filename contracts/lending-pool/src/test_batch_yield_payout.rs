// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for `batch_pay_yield`: paying many investors' accrued yield in one
//! admin-triggered transaction.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{token::TokenClient, Address, Env, Vec};

const UNIT: i128 = 1_0000000;

fn pay_yield(env: &Env, pool: &Pool<'_>, amount: i128) {
    let payer = funded(env, pool, amount);
    pool.client.deposit_fees(&payer, &amount);
}

fn balance(env: &Env, pool: &Pool<'_>, who: &Address) -> i128 {
    TokenClient::new(env, &pool.token).balance(who)
}

fn addresses(env: &Env, items: &[&Address]) -> Vec<Address> {
    let mut v = Vec::new(env);
    for a in items {
        v.push_back((*a).clone());
    }
    v
}

#[test]
fn test_batch_pays_every_investor_with_non_zero_pending_yield() {
    let env = Env::default();
    let pool = setup(&env);
    let a = funded(&env, &pool, 1_000 * UNIT);
    let b = funded(&env, &pool, 1_000 * UNIT);
    let c = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&a, &(1_000 * UNIT), &Tranche::Senior);
    pool.client.deposit(&b, &(3_000 * UNIT), &Tranche::Senior);
    // c never deposits, so it has zero pending yield throughout.
    pay_yield(&env, &pool, 400 * UNIT);

    let before_a = balance(&env, &pool, &a);
    let before_b = balance(&env, &pool, &b);

    let results = pool
        .client
        .batch_pay_yield(&addresses(&env, &[&a, &b, &c]));
    assert_eq!(results.len(), 3);

    let paid_a = results.get_unchecked(0).amount;
    let paid_b = results.get_unchecked(1).amount;
    let paid_c = results.get_unchecked(2).amount;

    // a deposited 1/4 of the pool's senior principal, b deposited 3/4.
    assert_eq!(paid_a, 100 * UNIT);
    assert_eq!(paid_b, 300 * UNIT);
    assert_eq!(paid_c, 0);

    assert_eq!(balance(&env, &pool, &a) - before_a, paid_a);
    assert_eq!(balance(&env, &pool, &b) - before_b, paid_b);

    // Settled: a second claim finds nothing left.
    assert_eq!(pool.client.claim_yield(&a), 0);
    assert_eq!(pool.client.claim_yield(&b), 0);
}

#[test]
fn test_duplicate_address_in_batch_does_not_double_pay() {
    let env = Env::default();
    let pool = setup(&env);
    let a = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&a, &(1_000 * UNIT), &Tranche::Senior);
    pay_yield(&env, &pool, 100 * UNIT);

    let before = balance(&env, &pool, &a);
    let results = pool.client.batch_pay_yield(&addresses(&env, &[&a, &a]));

    assert_eq!(results.len(), 2);
    let paid_first = results.get_unchecked(0).amount;
    let paid_second = results.get_unchecked(1).amount;
    assert_eq!(paid_first, 100 * UNIT);
    assert_eq!(paid_second, 0, "the duplicate occurrence pays nothing");
    assert_eq!(balance(&env, &pool, &a) - before, 100 * UNIT);
}

#[test]
fn test_oversized_batch_is_rejected_with_a_clear_error() {
    let env = Env::default();
    let pool = setup(&env);
    let max = pool.client.get_max_yield_payout_batch_size();

    let mut over = Vec::new(&env);
    for _ in 0..=max {
        over.push_back(funded(&env, &pool, UNIT));
    }
    assert_eq!(over.len(), max + 1);
    assert_eq!(
        pool.client
            .try_batch_pay_yield(&over)
            .err()
            .unwrap()
            .unwrap(),
        BatchYieldPayoutError::BatchTooLarge
    );
}

#[test]
fn test_empty_batch_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(
        pool.client
            .try_batch_pay_yield(&Vec::new(&env))
            .err()
            .unwrap()
            .unwrap(),
        BatchYieldPayoutError::EmptyBatch
    );
}
