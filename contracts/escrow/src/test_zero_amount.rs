// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use crate::types::EscrowConfig;
use crate::{EscrowContract, EscrowContractClient, EscrowError};
use soroban_sdk::{
    testutils::{Address as _, Events as _},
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
fn zero_escrow_amounts_are_rejected_without_state_funds_or_success_events() {
    let env = Env::default();
    let (client, borrower, token) = setup(&env);
    let source = Symbol::new(&env, "source");
    let destination = Symbol::new(&env, "destination");
    client.deposit(&borrower, &source, &100);
    client.deposit(&borrower, &destination, &50);
    let borrower_balance = token.balance(&borrower);
    let escrow_balance = token.balance(&client.address);
    let pooled = client.get_total_pooled();
    let source_balance = client.get_borrower_balance(&borrower, &source);
    let destination_balance = client.get_borrower_balance(&borrower, &destination);
    let events = env.events().all().len();

    assert_eq!(
        client.try_deposit(&borrower, &source, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
    assert_eq!(
        client.try_top_up(&borrower, &source, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
    assert_eq!(
        client.try_transfer_between_goals(&borrower, &source, &destination, &0),
        Err(Ok(EscrowError::InvalidAmount))
    );
    assert_eq!(
        client.try_configure_auto_deposit(&borrower, &source, &0, &100),
        Err(Ok(EscrowError::InvalidAmount))
    );

    assert_eq!(env.events().all().len(), events);
    assert_eq!(token.balance(&borrower), borrower_balance);
    assert_eq!(token.balance(&client.address), escrow_balance);
    assert_eq!(client.get_total_pooled(), pooled);
    assert_eq!(
        client.get_borrower_balance(&borrower, &source),
        source_balance
    );
    assert_eq!(
        client.get_borrower_balance(&borrower, &destination),
        destination_balance
    );
    assert_eq!(client.get_auto_deposit(&borrower, &source), None);
}
