// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for per-deposit cost basis lots (#1151).

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Ledger as _, Env};

const UNIT: i128 = 1_0000000;

fn at(env: &Env, timestamp: u64) {
    env.ledger().with_mut(|li| li.timestamp = timestamp);
}

#[test]
fn each_deposit_is_recorded_as_its_own_lot() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 10_000 * UNIT);

    assert_eq!(pool.client.get_cost_basis_lots(&inv).len(), 0);

    at(&env, 1_000);
    pool.client.deposit(&inv, &(1_000 * UNIT), &Tranche::Senior);
    at(&env, 2_000);
    pool.client.deposit(&inv, &(2_500 * UNIT), &Tranche::Senior);
    at(&env, 3_000);
    pool.client.deposit(&inv, &(500 * UNIT), &Tranche::Senior);

    let lots = pool.client.get_cost_basis_lots(&inv);
    assert_eq!(lots.len(), 3);
    for (i, (amount, ts)) in [(1_000, 1_000u64), (2_500, 2_000), (500, 3_000)]
        .iter()
        .enumerate()
    {
        let lot = lots.get(i as u32).unwrap();
        assert_eq!(lot.index, i as u32);
        assert_eq!(lot.amount, amount * UNIT);
        assert_eq!(lot.remaining, amount * UNIT);
        assert_eq!(lot.deposited_at, *ts);
    }
}

#[test]
fn partial_withdrawal_consumes_the_oldest_lot_first() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 10_000 * UNIT);

    at(&env, 1_000);
    pool.client.deposit(&inv, &(1_000 * UNIT), &Tranche::Senior);
    at(&env, 2_000);
    pool.client.deposit(&inv, &(2_000 * UNIT), &Tranche::Senior);
    at(&env, 3_000);
    pool.client.deposit(&inv, &(3_000 * UNIT), &Tranche::Senior);

    // 1,500 takes the whole oldest lot and half of the next one.
    pool.client.withdraw(&inv, &(1_500 * UNIT));

    let lots = pool.client.get_cost_basis_lots(&inv);
    assert_eq!(lots.len(), 3, "consumed lots stay in the history");
    assert_eq!(lots.get(0).unwrap().remaining, 0);
    assert_eq!(lots.get(0).unwrap().amount, 1_000 * UNIT);
    assert_eq!(lots.get(1).unwrap().remaining, 1_500 * UNIT);
    assert_eq!(lots.get(2).unwrap().remaining, 3_000 * UNIT);

    // A later withdrawal carries on from the partly consumed lot.
    pool.client.withdraw(&inv, &(2_000 * UNIT));
    let lots = pool.client.get_cost_basis_lots(&inv);
    assert_eq!(lots.get(1).unwrap().remaining, 0);
    assert_eq!(lots.get(2).unwrap().remaining, 2_500 * UNIT);
}

#[test]
fn lot_history_matches_the_recorded_position_exactly() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 10_000 * UNIT);

    let deposits = [700 * UNIT, 1_300 * UNIT, 2_000 * UNIT];
    for (i, amount) in deposits.iter().enumerate() {
        at(&env, 10_000 + i as u64 * 100);
        pool.client.deposit(&inv, amount, &Tranche::Junior);
    }
    pool.client.withdraw(&inv, &(1_000 * UNIT));

    let lots = pool.client.get_cost_basis_lots(&inv);
    let mut remaining_total = 0;
    for (i, lot) in lots.iter().enumerate() {
        assert_eq!(lot.amount, deposits[i], "lot amount is the deposit made");
        assert_eq!(lot.deposited_at, 10_000 + i as u64 * 100);
        remaining_total += lot.remaining;
    }
    assert_eq!(
        remaining_total,
        pool.client.get_investor_info(&inv).deposited
    );
}

#[test]
fn lots_are_kept_per_investor() {
    let env = Env::default();
    let pool = setup(&env);
    let a = funded(&env, &pool, 1_000 * UNIT);
    let b = funded(&env, &pool, 1_000 * UNIT);

    pool.client.deposit(&a, &(400 * UNIT), &Tranche::Senior);
    pool.client.deposit(&b, &(600 * UNIT), &Tranche::Senior);
    pool.client.withdraw(&a, &(100 * UNIT));

    assert_eq!(pool.client.get_cost_basis_lots(&a).len(), 1);
    assert_eq!(pool.client.get_cost_basis_lots(&a).get(0).unwrap().remaining, 300 * UNIT);
    assert_eq!(pool.client.get_cost_basis_lots(&b).get(0).unwrap().remaining, 600 * UNIT);
}
