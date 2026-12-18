// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env};

fn loan_id(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

#[test]
fn origination_keeping_reserve_is_allowed() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 100_000_0000000i128);
    pool.client.deposit(&inv, &100_000_0000000i128, &Tranche::Senior);
    pool.client.set_min_liquidity_reserve(&2_000u32);

    let borrower = Address::generate(&env);
    let l1 = loan_id(&env, 0x01);
    pool.client.request_loan(&borrower, &l1, &80_000_0000000i128);
    pool.client.approve_loan(&l1);
}

#[test]
fn origination_breaching_reserve_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 100_000_0000000i128);
    pool.client.deposit(&inv, &100_000_0000000i128, &Tranche::Senior);
    pool.client.set_min_liquidity_reserve(&2_000u32);

    let borrower = Address::generate(&env);
    let l1 = loan_id(&env, 0x01);
    pool.client.request_loan(&borrower, &l1, &80_000_0000001i128);
    assert_eq!(
        pool.client.try_approve_loan(&l1),
        Err(Ok(PoolError::InsufficientLiquidity))
    );
}

#[test]
fn reserve_change_affects_only_future_originations_and_never_withdrawals() {
    let env = Env::default();
    let pool = setup(&env);
    let inv = funded(&env, &pool, 100_000_0000000i128);
    pool.client.deposit(&inv, &100_000_0000000i128, &Tranche::Senior);

    let borrower = Address::generate(&env);
    let l1 = loan_id(&env, 0x01);
    pool.client.request_loan(&borrower, &l1, &50_000_0000000i128);
    pool.client.approve_loan(&l1);

    // Raising the reserve leaves the existing loan approved.
    pool.client.set_min_liquidity_reserve(&9_000u32);
    assert_eq!(pool.client.get_min_liquidity_reserve(), 9_000u32);

    let l2 = loan_id(&env, 0x02);
    pool.client.request_loan(&borrower, &l2, &1_000_0000000i128);
    assert_eq!(
        pool.client.try_approve_loan(&l2),
        Err(Ok(PoolError::InsufficientLiquidity))
    );

    // Withdrawals do not consult the reserve.
    assert!(pool.client.try_withdraw(&inv, &1_000_0000000i128).is_ok());
}
