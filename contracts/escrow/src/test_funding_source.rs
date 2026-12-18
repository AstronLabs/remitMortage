// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

//! Funding-source tag on escrow deposits (#1088).

use crate::types::EscrowConfig;
use crate::funding_source::FundingSource;
use crate::{EscrowContract, EscrowContractClient, EscrowError};
use soroban_sdk::{
    testutils::Address as _,
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, Symbol,
};

fn setup(env: &Env) -> (EscrowContractClient<'_>, Address, TokenClient<'_>) {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let borrower = Address::generate(env);
    let token_address = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    StellarAssetClient::new(env, &token_address).mint(&borrower, &1_000);
    let client = EscrowContractClient::new(env, &env.register(EscrowContract, ()));
    client.initialize(&EscrowConfig {
        admin,
        token: token_address.clone(),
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
    let token = TokenClient::new(env, &token_address);
    (client, borrower, token)
}

#[test]
fn unrecognized_funding_source_is_rejected_before_funds_move() {
    let env = Env::default();
    let (client, borrower, token) = setup(&env);
    let goal = Symbol::new(&env, "home");
    let before = token.balance(&borrower);

    assert_eq!(
        client.try_deposit_with_source(&borrower, &goal, &100, &99u32),
        Err(Ok(EscrowError::InvalidAttestation))
    );
    assert_eq!(token.balance(&borrower), before);
}

#[test]
fn stored_funding_source_never_changes_after_deposit() {
    let env = Env::default();
    let (client, borrower, _token) = setup(&env);
    let goal = Symbol::new(&env, "home");

    let first = client.deposit_with_source(&borrower, &goal, &100, &1u32);
    let second = client.deposit_with_source(&borrower, &goal, &100, &4u32);

    assert_eq!(client.get_deposit_source(&borrower, &goal, &first), Some(FundingSource::Remittance));
    assert_eq!(client.get_deposit_source(&borrower, &goal, &second), Some(FundingSource::Business));
}

#[test]
fn funding_source_does_not_change_escrow_balance() {
    let env = Env::default();
    let (client, borrower, _token) = setup(&env);
    let tagged = Symbol::new(&env, "tagged");
    let plain = Symbol::new(&env, "plain");

    client.deposit_with_source(&borrower, &tagged, &100, &2u32);
    client.deposit(&borrower, &plain, &100);

    assert_eq!(client.get_balance(&borrower, &tagged), client.get_balance(&borrower, &plain));
}
