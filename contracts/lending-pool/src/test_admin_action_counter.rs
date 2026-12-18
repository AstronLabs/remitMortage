// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{setup, SupportEscrow};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String,
};

#[test]
fn admin_action_info_defaults_before_initialization() {
    let env = Env::default();
    let client = LendingPoolContractClient::new(&env, &env.register(LendingPoolContract, ()));

    assert_eq!(
        client.get_admin_action_info(),
        AdminActionInfo {
            action_count: 0,
            last_action_type: None,
            last_action_timestamp: 0,
        }
    );
}

#[test]
fn each_successful_admin_action_updates_count_type_and_timestamp_once() {
    let env = Env::default();
    env.ledger().set_timestamp(1_234);
    let pool = setup(&env);

    assert_eq!(
        pool.client.get_admin_action_info(),
        AdminActionInfo {
            action_count: 1,
            last_action_type: Some(String::from_str(&env, "initialize")),
            last_action_timestamp: 1_234,
        }
    );

    env.ledger().set_timestamp(5_678);
    pool.client.set_grace_period(&321);
    assert_eq!(
        pool.client.get_admin_action_info(),
        AdminActionInfo {
            action_count: 2,
            last_action_type: Some(String::from_str(&env, "set_grace_period")),
            last_action_timestamp: 5_678,
        }
    );

    env.ledger().set_timestamp(9_876);
    pool.client.set_daily_penalty_bps(&25);
    assert_eq!(
        pool.client.get_admin_action_info(),
        AdminActionInfo {
            action_count: 3,
            last_action_type: Some(String::from_str(&env, "set_daily_penalty_bps")),
            last_action_timestamp: 9_876,
        }
    );
}

#[test]
fn failed_admin_action_does_not_increment_the_counter() {
    let env = Env::default();
    let pool = setup(&env);
    let before = pool.client.get_admin_action_info();

    assert!(pool
        .client
        .try_set_application_fee_bps(&(BPS_SCALE + 1))
        .is_err());
    assert_eq!(pool.client.get_admin_action_info(), before);
}

#[test]
fn initialization_is_counted_as_an_admin_action() {
    let env = Env::default();
    env.mock_all_auths_allowing_non_root_auth();
    env.ledger().set_timestamp(42);

    let admin = Address::generate(&env);
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let escrow = env.register(SupportEscrow, ());
    let treasury = Address::generate(&env);
    let client = LendingPoolContractClient::new(&env, &env.register(LendingPoolContract, ()));

    client.initialize(&admin, &token, &escrow, &800, &400, &treasury, &0, &0);

    let info = client.get_admin_action_info();
    assert_eq!(info.action_count, 1);
    assert_eq!(
        info.last_action_type,
        Some(String::from_str(&env, "initialize"))
    );
    assert_eq!(info.last_action_timestamp, 42);
}
