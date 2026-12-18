// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Ledger as _, token, Env};

const UNIT: i128 = 1_0000000;
const COMMITMENT: u32 = 1_000;
const FEE_BPS: u32 = 500; // 5%

/// The utilization withdrawal fee at 0% utilization (10 bps), rounded up.
fn base_fee(amount: i128) -> i128 {
    (amount * 10 + 9_999) / 10_000
}

#[test]
fn withdrawal_after_commitment_period_pays_no_early_exit_fee() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_early_exit_fee(&COMMITMENT, &FEE_BPS);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&investor, &(1_000 * UNIT), &Tranche::Senior);

    env.ledger().with_mut(|li| li.sequence_number += COMMITMENT);
    let amount = 400 * UNIT;
    assert_eq!(pool.client.quote_early_exit_fee(&investor, &amount), 0);
    pool.client.withdraw(&investor, &amount);

    let balance = token::Client::new(&env, &pool.token).balance(&investor);
    assert_eq!(balance, amount - base_fee(amount));
    assert_eq!(pool.client.get_total_early_exit_fees(), 0);
}

#[test]
fn early_withdrawal_is_charged_on_the_withdrawn_amount_only() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_early_exit_fee(&COMMITMENT, &FEE_BPS);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client.deposit(&investor, &(1_000 * UNIT), &Tranche::Senior);
    let liquidity_before = pool.client.get_liquidity();

    let amount = 200 * UNIT;
    let early_fee = amount * FEE_BPS as i128 / 10_000; // 10 UNIT, not 50
    assert_eq!(pool.client.quote_early_exit_fee(&investor, &amount), early_fee);
    pool.client.withdraw(&investor, &amount);

    let balance = token::Client::new(&env, &pool.token).balance(&investor);
    assert_eq!(balance, amount - base_fee(amount) - early_fee);
    assert_eq!(pool.client.get_total_early_exit_fees(), early_fee);
    // The early-exit fee stays in the pool.
    assert_eq!(
        pool.client.get_liquidity(),
        liquidity_before - (amount - base_fee(amount) - early_fee)
    );
}

#[test]
fn partial_withdrawal_charges_only_the_immature_portion() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_early_exit_fee(&COMMITMENT, &FEE_BPS);
    let investor = funded(&env, &pool, 1_000 * UNIT);

    // 600 matures, then 400 more is deposited and is still committed.
    pool.client.deposit(&investor, &(600 * UNIT), &Tranche::Senior);
    env.ledger().with_mut(|li| li.sequence_number += COMMITMENT);
    pool.client.deposit(&investor, &(400 * UNIT), &Tranche::Senior);

    // Withdrawing 800: 600 is matured, only 200 is early.
    let amount = 800 * UNIT;
    let early_fee = 200 * UNIT * FEE_BPS as i128 / 10_000;
    assert_eq!(pool.client.quote_early_exit_fee(&investor, &amount), early_fee);
    pool.client.withdraw(&investor, &amount);
    assert_eq!(pool.client.get_total_early_exit_fees(), early_fee);

    // The remaining 200 is all immature.
    assert_eq!(
        pool.client.quote_early_exit_fee(&investor, &(200 * UNIT)),
        200 * UNIT * FEE_BPS as i128 / 10_000
    );
}

#[test]
fn fee_above_the_ceiling_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(
        pool.client.try_set_early_exit_fee(&COMMITMENT, &1_001),
        Err(Ok(PoolError::FeeTooHigh))
    );
}
