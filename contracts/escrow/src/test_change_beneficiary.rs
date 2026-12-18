// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Unit tests for changing an escrow's beneficiary before any funds are
//! released (#1154).

#![cfg(test)]

use crate::types::EscrowConfig;
use crate::{EscrowContract, EscrowContractClient, EscrowError};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events as _},
    token::StellarAssetClient,
    xdr::ScVal,
    Address, Env, IntoVal, Symbol, TryFromVal, Val,
};

const TARGET: i128 = 1_000;

struct Fixture<'a> {
    client: EscrowContractClient<'a>,
    owner: Address,
    first: Address,
    goal: Symbol,
}

fn setup(env: &Env, auto_rollover: bool) -> Fixture<'_> {
    env.mock_all_auths();
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(env))
        .address();
    let owner = Address::generate(env);
    StellarAssetClient::new(env, &token).mint(&owner, &TARGET);

    let client = EscrowContractClient::new(env, &env.register(EscrowContract, ()));
    client.initialize(&EscrowConfig {
        admin: Address::generate(env),
        token,
        lending_pool: Address::generate(env),
        savings_target: TARGET,
        max_duration_ledgers: 1_000,
        early_withdrawal_penalty_bps: 0,
        min_duration_ledgers: 0,
        penalty_bps_tier1: 0,
        penalty_bps_tier2: 0,
        penalty_bps_tier3: 0,
        penalty_bps_tier4: 0,
        grace_period_ledgers: 1,
        default_penalty_bps: 0,
        instance_bump_amount: 1_000,
        instance_lifetime_threshold: 100,
        persistent_bump_amount: 1_000,
        persistent_lifetime_threshold: 100,
        yield_vault: None,
        match_bps: 0,
        match_cap: 0,
        permissioned_mode: false,
    });
    let goal = Symbol::new(env, "home");
    client.deposit(&owner, &goal, &TARGET);
    if auto_rollover {
        client.set_auto_rollover(&owner, &goal, &true);
    }
    let first = Address::generate(env);
    client.set_beneficiary(&owner, &goal, &Some(first.clone()));
    Fixture {
        client,
        owner,
        first,
        goal,
    }
}

#[test]
fn beneficiary_can_be_changed_before_any_release() {
    let env = Env::default();
    let f = setup(&env, false);
    let second = Address::generate(&env);

    f.client.change_beneficiary(&f.owner, &f.goal, &second);

    assert_eq!(f.client.get_beneficiary(&f.owner, &f.goal), Some(second.clone()));
    assert!(!f.client.is_beneficiary_locked(&f.owner, &f.goal));

    // It can be changed again while nothing has been released.
    f.client.change_beneficiary(&f.owner, &f.goal, &f.first);
    assert_eq!(f.client.get_beneficiary(&f.owner, &f.goal), Some(f.first.clone()));
}

#[test]
fn change_is_rejected_after_a_release() {
    let env = Env::default();
    let f = setup(&env, false);
    let second = Address::generate(&env);

    f.client.release(&f.owner, &f.goal, &Address::generate(&env));

    assert!(f.client.is_beneficiary_locked(&f.owner, &f.goal));
    assert_eq!(
        f.client.try_change_beneficiary(&f.owner, &f.goal, &second),
        Err(Ok(EscrowError::AlreadyReleased))
    );
    assert_eq!(f.client.get_beneficiary(&f.owner, &f.goal), Some(f.first));
}

#[test]
fn rollover_release_locks_the_beneficiary_for_good() {
    let env = Env::default();
    let f = setup(&env, true);

    // The rollover resets the goal's `released` flag, but funds did move.
    f.client.release(&f.owner, &f.goal, &Address::generate(&env));

    assert_eq!(
        f.client
            .try_change_beneficiary(&f.owner, &f.goal, &Address::generate(&env)),
        Err(Ok(EscrowError::AlreadyReleased))
    );
}

#[test]
fn change_requires_an_existing_beneficiary_other_than_the_owner() {
    let env = Env::default();
    let f = setup(&env, false);

    assert_eq!(
        f.client.try_change_beneficiary(&f.owner, &f.goal, &f.owner),
        Err(Ok(EscrowError::UnauthorizedBeneficiary))
    );

    f.client.remove_beneficiary(&f.owner, &f.goal);
    assert_eq!(
        f.client
            .try_change_beneficiary(&f.owner, &f.goal, &Address::generate(&env)),
        Err(Ok(EscrowError::BeneficiaryNotConfigured))
    );
}

#[test]
fn change_emits_event_with_old_and_new_beneficiary() {
    let env = Env::default();
    let f = setup(&env, false);
    let second = Address::generate(&env);

    f.client.change_beneficiary(&f.owner, &f.goal, &second);

    let to_scval = |v: Val| ScVal::try_from_val(&env, &v).unwrap();
    let expected = to_scval((f.owner.clone(), f.first.clone(), second.clone()).into_val(&env));
    let wanted_topic = to_scval(symbol_short!("ben_chg").into_val(&env));
    let goal_topic = to_scval(f.goal.clone().into_val(&env));

    let mut found = false;
    for (_, topics, data) in env.events().all().iter() {
        found |= topics
            .get(0)
            .map_or(false, |t| to_scval(t) == wanted_topic)
            && topics
                .get(1)
                .map_or(false, |t| to_scval(t) == goal_topic)
            && to_scval(data) == expected;
    }
    assert!(found, "ben_chg event with old and new beneficiary not found");
}
