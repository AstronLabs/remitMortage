// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Ledger as _, token, Env};

#[test]
fn first_deposit_cancelled_within_window_is_refunded_in_full() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_cooling_off_ledgers(&100u32);
    let inv = funded(&env, &pool, 1_000_0000000i128);
    pool.client.deposit(&inv, &1_000_0000000i128, &Tranche::Senior);

    pool.client.cancel_first_deposit(&inv);

    let balance = token::Client::new(&env, &pool.token).balance(&inv);
    assert_eq!(balance, 1_000_0000000i128);
}

#[test]
fn cancel_after_window_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_cooling_off_ledgers(&100u32);
    let inv = funded(&env, &pool, 1_000_0000000i128);
    pool.client.deposit(&inv, &1_000_0000000i128, &Tranche::Senior);

    env.ledger().with_mut(|li| li.sequence_number += 101);
    assert_eq!(
        pool.client.try_cancel_first_deposit(&inv),
        Err(Ok(PoolError::LockupPeriodActive))
    );
}

#[test]
fn second_deposit_has_no_cooling_off() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_cooling_off_ledgers(&100u32);
    let inv = funded(&env, &pool, 2_000_0000000i128);
    pool.client.deposit(&inv, &1_000_0000000i128, &Tranche::Senior);
    pool.client.deposit(&inv, &1_000_0000000i128, &Tranche::Senior);

    // Only the first deposit's amount is on record for cancellation.
    let first = pool.client.get_first_deposit(&inv).unwrap();
    assert_eq!(first.amount, 1_000_0000000i128);

    pool.client.cancel_first_deposit(&inv);
    let balance = token::Client::new(&env, &pool.token).balance(&inv);
    assert_eq!(balance, 1_000_0000000i128);
    assert_eq!(
        pool.client.try_cancel_first_deposit(&inv),
        Err(Ok(PoolError::LockupPeriodActive))
    );
}
