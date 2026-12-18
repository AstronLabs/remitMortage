// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

//! Funding a goal in an accepted alternate asset (#1161).

use crate::asset_deposit::{from_base_units, to_base_units};
use crate::types::EscrowConfig;
use crate::{EscrowContract, EscrowContractClient, EscrowError};
use soroban_sdk::{
    testutils::Address as _,
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, Symbol,
};

struct Fixture<'a> {
    client: EscrowContractClient<'a>,
    borrower: Address,
    base: TokenClient<'a>,
    alt: TokenClient<'a>,
}

fn setup(env: &Env) -> Fixture<'_> {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let borrower = Address::generate(env);
    let base_address = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    let alt_address = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    StellarAssetClient::new(env, &base_address).mint(&borrower, &1_000);
    StellarAssetClient::new(env, &alt_address).mint(&borrower, &1_000);
    let client = EscrowContractClient::new(env, &env.register(EscrowContract, ()));
    client.initialize(&EscrowConfig {
        admin,
        token: base_address.clone(),
        lending_pool: Address::generate(env),
        savings_target: 10_000,
        max_duration_ledgers: 100_000,
        early_withdrawal_penalty_bps: 500,
        min_duration_ledgers: 0,
        penalty_bps_tier1: 500,
        penalty_bps_tier2: 300,
        penalty_bps_tier3: 150,
        penalty_bps_tier4: 50,
        grace_period_ledgers: 10,
        default_penalty_bps: 1000,
        instance_bump_amount: 518_400,
        instance_lifetime_threshold: 129_600,
        persistent_bump_amount: 518_400,
        persistent_lifetime_threshold: 129_600,
        yield_vault: None,
        match_bps: 0,
        match_cap: 0,
        permissioned_mode: false,
    });
    Fixture {
        client,
        borrower,
        base: TokenClient::new(env, &base_address),
        alt: TokenClient::new(env, &alt_address),
    }
}

#[test]
fn base_asset_deposit_needs_no_listing() {
    let env = Env::default();
    let f = setup(&env);
    let goal = Symbol::new(&env, "home");

    f.client
        .deposit_with_asset(&f.borrower, &goal, &f.base.address, &100);

    assert_eq!(f.client.get_balance(&f.borrower, &goal), 100);
    assert_eq!(f.base.balance(&f.borrower), 900);
}

#[test]
fn accepted_alternate_asset_is_credited_in_base_units() {
    let env = Env::default();
    let f = setup(&env);
    let goal = Symbol::new(&env, "home");
    f.client.add_deposit_asset(&f.alt.address, &true);

    f.client
        .deposit_with_asset(&f.borrower, &goal, &f.alt.address, &250);

    assert_eq!(f.client.get_balance(&f.borrower, &goal), 250);
    assert_eq!(f.client.get_total_pooled(), 250);
    // The alternate asset moved; the base token did not.
    assert_eq!(f.alt.balance(&f.borrower), 750);
    assert_eq!(f.alt.balance(&f.client.address), 250);
    assert_eq!(f.base.balance(&f.borrower), 1_000);
}

#[test]
fn unlisted_asset_is_rejected_before_any_transfer() {
    let env = Env::default();
    let f = setup(&env);
    let goal = Symbol::new(&env, "home");

    assert_eq!(
        f.client
            .try_deposit_with_asset(&f.borrower, &goal, &f.alt.address, &100),
        Err(Ok(EscrowError::Unauthorized))
    );
    assert_eq!(f.alt.balance(&f.borrower), 1_000);
    assert_eq!(f.alt.balance(&f.client.address), 0);
    assert_eq!(f.client.get_balance(&f.borrower, &goal), 0);
}

#[test]
fn removed_and_non_pegged_assets_are_rejected() {
    let env = Env::default();
    let f = setup(&env);
    let goal = Symbol::new(&env, "home");

    f.client.add_deposit_asset(&f.alt.address, &false);
    assert_eq!(
        f.client
            .try_deposit_with_asset(&f.borrower, &goal, &f.alt.address, &100),
        Err(Ok(EscrowError::Unauthorized))
    );

    f.client.add_deposit_asset(&f.alt.address, &true);
    f.client.remove_deposit_asset(&f.alt.address);
    assert_eq!(f.client.get_deposit_asset(&f.alt.address), None);
    assert_eq!(
        f.client
            .try_deposit_with_asset(&f.borrower, &goal, &f.alt.address, &100),
        Err(Ok(EscrowError::Unauthorized))
    );
    assert_eq!(f.alt.balance(&f.borrower), 1_000);
}

#[test]
fn zero_amount_is_rejected() {
    let env = Env::default();
    let f = setup(&env);
    let goal = Symbol::new(&env, "home");
    f.client.add_deposit_asset(&f.alt.address, &true);

    assert_eq!(
        f.client
            .try_deposit_with_asset(&f.borrower, &goal, &f.alt.address, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
}

#[test]
fn conversion_rescales_decimals_and_rounds_down() {
    // 6-decimal asset into a 7-decimal base: scale up.
    assert_eq!(to_base_units(5, 6, 7), Ok(50));
    assert_eq!(from_base_units(50, 6, 7), Ok(5));
    // 8-decimal asset into a 7-decimal base: scale down, rounding down.
    assert_eq!(to_base_units(19, 8, 7), Ok(1));
    assert_eq!(from_base_units(1, 8, 7), Ok(10));
    // Dust that converts to nothing yields zero (rejected by the caller).
    assert_eq!(to_base_units(9, 8, 7), Ok(0));
    // Same precision is the identity.
    assert_eq!(to_base_units(123, 7, 7), Ok(123));
}
