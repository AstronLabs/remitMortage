// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for the first-loss reserve: it accumulates a share of every
//! origination fee and absorbs default loss before any tranche is touched.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, Pool, SupportEscrow};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token::TokenClient,
    Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;

/// A zero-interest pool (so a defaulted loan's debt equals its principal)
/// with a 10% origination fee, funded 60k junior / 200k senior.
fn pool_with_capital(env: &Env) -> (Pool<'_>, Address) {
    env.mock_all_auths_allowing_non_root_auth();
    env.ledger().with_mut(|li| {
        li.max_entry_ttl = 4_000_001;
        li.min_persistent_entry_ttl = 4_000_000;
    });
    let admin = Address::generate(env);
    let treasury = Address::generate(env);
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    let escrow = env.register(SupportEscrow, ());
    let client = LendingPoolContractClient::new(env, &env.register(LendingPoolContract, ()));
    client.initialize(&admin, &token, &escrow, &0u32, &0u32, &treasury, &0u32, &0u32);
    let pool = Pool {
        admin,
        token,
        client,
    };

    pool.client.set_origination_fee_bps(&1_000u32);
    let junior = funded(env, &pool, 60_000 * UNIT);
    let senior = funded(env, &pool, 200_000 * UNIT);
    pool.client
        .deposit(&junior, &(60_000 * UNIT), &Tranche::Junior);
    pool.client
        .deposit(&senior, &(200_000 * UNIT), &Tranche::Senior);
    (pool, treasury)
}

fn disburse(env: &Env, pool: &Pool<'_>, id: u8, principal: i128) -> BytesN<32> {
    let borrower = Address::generate(env);
    let loan_id = BytesN::from_array(env, &[id; 32]);
    pool.client.request_loan(&borrower, &loan_id, &principal);
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&borrower);
    pool.client.disburse(&loan_id, &borrower, &principal);
    loan_id
}

fn default_loan(env: &Env, pool: &Pool<'_>, loan_id: &BytesN<32>) {
    let schedule = pool.client.get_repayment_schedule(loan_id).unwrap();
    env.ledger()
        .set_sequence_number(schedule.next_due_ledger + DEFAULT_OVERDUE_LEDGERS + 1);
    pool.client.mark_default(loan_id);
}

#[test]
fn test_reserve_accumulates_its_share_of_each_origination_fee() {
    let env = Env::default();
    let (pool, treasury) = pool_with_capital(&env);
    let token = TokenClient::new(&env, &pool.token);
    assert_eq!(pool.client.get_first_loss_reserve(), 0);

    // 25% of each fee funds the reserve; the other 75% goes to the treasury.
    pool.client.set_first_loss_reserve_share(&2_500u32);
    assert_eq!(pool.client.get_first_loss_reserve_share(), 2_500);

    disburse(&env, &pool, 1, 10_000 * UNIT); // fee 1_000
    assert_eq!(pool.client.get_first_loss_reserve(), 250 * UNIT);
    assert_eq!(token.balance(&treasury), 750 * UNIT);

    disburse(&env, &pool, 2, 20_000 * UNIT); // fee 2_000
    assert_eq!(pool.client.get_first_loss_reserve(), 750 * UNIT);
    assert_eq!(token.balance(&treasury), 2_250 * UNIT);
}

#[test]
fn test_no_share_configured_sends_the_whole_fee_to_the_treasury() {
    let env = Env::default();
    let (pool, treasury) = pool_with_capital(&env);
    let token = TokenClient::new(&env, &pool.token);

    disburse(&env, &pool, 1, 10_000 * UNIT);

    assert_eq!(pool.client.get_first_loss_reserve(), 0);
    assert_eq!(token.balance(&treasury), 1_000 * UNIT);
}

#[test]
fn test_share_setter_is_bounded() {
    let env = Env::default();
    let (pool, _) = pool_with_capital(&env);

    pool.client.set_first_loss_reserve_share(&10_000u32);
    assert_eq!(
        pool.client.try_set_first_loss_reserve_share(&10_001u32),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(pool.client.get_first_loss_reserve_share(), 10_000);
}

#[test]
fn test_default_within_the_reserve_leaves_every_tranche_untouched() {
    let env = Env::default();
    let (pool, _) = pool_with_capital(&env);
    pool.client.set_first_loss_reserve_share(&10_000u32);

    // Fees fund the reserve with 10_000 + 500.
    disburse(&env, &pool, 1, 100_000 * UNIT);
    let small = disburse(&env, &pool, 2, 5_000 * UNIT);
    assert_eq!(pool.client.get_first_loss_reserve(), 10_500 * UNIT);

    default_loan(&env, &pool, &small);

    // The 5_000 loss is fully absorbed by the reserve.
    assert_eq!(pool.client.get_first_loss_reserve(), 5_500 * UNIT);
    let junior = pool.client.get_tranche_info(&Tranche::Junior);
    let senior = pool.client.get_tranche_info(&Tranche::Senior);
    assert_eq!(junior.total_loss_absorbed, 0);
    assert_eq!(senior.total_loss_absorbed, 0);
    assert_eq!(junior.total_deposited, 60_000 * UNIT);
    assert_eq!(senior.total_deposited, 200_000 * UNIT);
}

#[test]
fn test_default_exceeding_the_reserve_spills_the_remainder_to_tranches() {
    let env = Env::default();
    let (pool, _) = pool_with_capital(&env);
    pool.client.set_first_loss_reserve_share(&10_000u32);

    let big = disburse(&env, &pool, 1, 100_000 * UNIT);
    disburse(&env, &pool, 2, 5_000 * UNIT);
    assert_eq!(pool.client.get_first_loss_reserve(), 10_500 * UNIT);

    default_loan(&env, &pool, &big);

    // The reserve is exhausted first; the other 89_500 goes down the normal
    // waterfall: junior's 60_000 first, then 29_500 from senior.
    assert_eq!(pool.client.get_first_loss_reserve(), 0);
    let junior = pool.client.get_tranche_info(&Tranche::Junior);
    let senior = pool.client.get_tranche_info(&Tranche::Senior);
    assert_eq!(junior.total_loss_absorbed, 60_000 * UNIT);
    assert_eq!(senior.total_loss_absorbed, 29_500 * UNIT);
}

#[test]
fn test_default_with_an_empty_reserve_behaves_as_before() {
    let env = Env::default();
    let (pool, _) = pool_with_capital(&env);

    let loan = disburse(&env, &pool, 1, 40_000 * UNIT);
    default_loan(&env, &pool, &loan);

    assert_eq!(pool.client.get_first_loss_reserve(), 0);
    let junior = pool.client.get_tranche_info(&Tranche::Junior);
    assert_eq!(junior.total_loss_absorbed, 40_000 * UNIT);
    assert_eq!(
        pool.client.get_tranche_info(&Tranche::Senior).total_loss_absorbed,
        0
    );
}
