// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Cross-contract dependency version compatibility check (issue #1074).
//! Covers a compatible version, an incompatible version, and a dependency
//! address repointed at a contract that doesn't speak the version protocol
//! at all, for both the price oracle and the verification registry.

#![cfg(test)]

use super::*;
use crate::test_support::{setup, SupportEscrow};
use oracle_price::{OraclePriceContract, OraclePriceContractClient};
use soroban_sdk::{testutils::Address as _, Address, Env};

fn fresh_oracle(env: &Env) -> OraclePriceContractClient<'_> {
    let oracle = OraclePriceContractClient::new(env, &env.register(OraclePriceContract, ()));
    oracle.initialize(&Address::generate(env));
    oracle
}

fn fresh_registry(env: &Env) -> verification_registry::VerificationRegistryContractClient<'_> {
    let registry_id = env.register(verification_registry::VerificationRegistryContract, ());
    let registry = verification_registry::VerificationRegistryContractClient::new(env, &registry_id);
    registry.initialize(&Address::generate(env));
    registry
}

#[test]
fn set_price_oracle_succeeds_with_a_compatible_version() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = fresh_oracle(&env);

    assert_eq!(oracle.version(), 1);
    pool.client.set_oracle_version_range(&1, &1);
    pool.client.set_price_oracle(&oracle.address);
    assert_eq!(pool.client.get_price_oracle(), Some(oracle.address));
}

#[test]
fn set_price_oracle_fails_clearly_with_an_incompatible_version() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = fresh_oracle(&env);

    // The oracle reports version 1; the pool is configured to only accept 2..=5.
    pool.client.set_oracle_version_range(&2, &5);
    let res = pool.client.try_set_price_oracle(&oracle.address);
    assert_eq!(
        res.err().unwrap().unwrap(),
        PoolError::DependencyVersionIncompatible
    );
    // The previously-configured oracle (none) is unchanged.
    assert_eq!(pool.client.get_price_oracle(), None);
}

#[test]
fn set_price_oracle_fails_when_repointed_at_a_contract_with_no_version_function() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = fresh_oracle(&env);
    pool.client.set_oracle_version_range(&1, &1);
    pool.client.set_price_oracle(&oracle.address);

    // Repoint at a contract that doesn't implement `version()` at all.
    let other = env.register(SupportEscrow, ());
    let res = pool.client.try_set_price_oracle(&other);
    assert_eq!(
        res.err().unwrap().unwrap(),
        PoolError::DependencyVersionIncompatible
    );
    // The earlier, compatible oracle is still the configured one.
    assert_eq!(pool.client.get_price_oracle(), Some(oracle.address));
}

#[test]
fn oracle_version_range_can_be_updated_without_a_redeploy() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = fresh_oracle(&env);

    pool.client.set_oracle_version_range(&2, &5);
    assert!(pool.client.try_set_price_oracle(&oracle.address).is_err());

    // Admin widens the range to cover the oracle's actual version, with no
    // redeploy of the lending pool.
    pool.client.set_oracle_version_range(&1, &5);
    pool.client.set_price_oracle(&oracle.address);
    assert_eq!(pool.client.get_price_oracle(), Some(oracle.address));
}

#[test]
fn set_verification_registry_succeeds_with_a_compatible_version() {
    let env = Env::default();
    let pool = setup(&env);
    let registry = fresh_registry(&env);

    assert_eq!(registry.version(), 1);
    pool.client.set_verification_registry_version_range(&1, &1);
    pool.client.set_verification_registry(&registry.address);
    assert_eq!(pool.client.get_verification_registry(), Some(registry.address));
}

#[test]
fn set_verification_registry_fails_clearly_with_an_incompatible_version() {
    let env = Env::default();
    let pool = setup(&env);
    let registry = fresh_registry(&env);

    pool.client.set_verification_registry_version_range(&2, &5);
    let res = pool.client.try_set_verification_registry(&registry.address);
    assert_eq!(
        res.err().unwrap().unwrap(),
        PoolError::DependencyVersionIncompatible
    );
    assert_eq!(pool.client.get_verification_registry(), None);
}
