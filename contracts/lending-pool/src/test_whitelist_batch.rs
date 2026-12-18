// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for `batch_add_to_whitelist` and `batch_remove_from_whitelist`:
//! atomic bulk whitelist changes with one event per address.

#![cfg(test)]

use super::*;
use crate::test_support::setup;
use soroban_sdk::{
    testutils::{Address as _, Events as _},
    Address, Env, Symbol, TryFromVal, Vec,
};

fn addresses(env: &Env, n: u32) -> Vec<Address> {
    let mut v = Vec::new(env);
    for _ in 0..n {
        v.push_back(Address::generate(env));
    }
    v
}

/// Number of versioned `name` events emitted by the latest invocation. Every
/// event is also published once in its legacy (unversioned) shape, which this
/// does not count.
fn count_events(env: &Env, name: &str) -> usize {
    let wanted = Symbol::new(env, name);
    env.events()
        .all()
        .iter()
        .filter(|(_, topics, _)| {
            topics.len() == 2
                && topics
                    .get(0)
                    .and_then(|t| Symbol::try_from_val(env, &t).ok())
                    .map_or(false, |s| s == wanted)
        })
        .count()
}

#[test]
fn test_batch_add_whitelists_every_address_and_emits_one_event_each() {
    let env = Env::default();
    let pool = setup(&env);
    let batch = addresses(&env, 5);

    assert_eq!(pool.client.batch_add_to_whitelist(&batch), 5);
    // Events are only visible for the most recent invocation, so count first.
    assert_eq!(count_events(&env, "wl_add"), 5);

    for a in batch.iter() {
        assert!(pool.client.is_address_whitelisted(&a));
    }
}

#[test]
fn test_batch_remove_removes_every_address_and_emits_one_event_each() {
    let env = Env::default();
    let pool = setup(&env);
    let batch = addresses(&env, 4);
    pool.client.batch_add_to_whitelist(&batch);

    assert_eq!(pool.client.batch_remove_from_whitelist(&batch), 4);
    assert_eq!(count_events(&env, "wl_rm"), 4);

    for a in batch.iter() {
        assert!(!pool.client.is_address_whitelisted(&a));
    }
}

#[test]
fn test_oversized_batch_is_rejected_and_nothing_is_written() {
    let env = Env::default();
    let pool = setup(&env);
    let max = pool.client.get_max_whitelist_batch_size();
    let batch = addresses(&env, max + 1);

    assert_eq!(
        pool.client.try_batch_add_to_whitelist(&batch),
        Err(Ok(BatchWhitelistError::BatchTooLarge))
    );
    assert_eq!(
        pool.client.try_batch_remove_from_whitelist(&batch),
        Err(Ok(BatchWhitelistError::BatchTooLarge))
    );
    assert!(!pool.client.is_address_whitelisted(&batch.get_unchecked(0)));

    // A batch of exactly the cap is accepted.
    let at_cap = addresses(&env, max);
    assert_eq!(pool.client.batch_add_to_whitelist(&at_cap), max);
}

#[test]
fn test_empty_batch_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    let empty: Vec<Address> = Vec::new(&env);

    assert_eq!(
        pool.client.try_batch_add_to_whitelist(&empty),
        Err(Ok(BatchWhitelistError::EmptyBatch))
    );
    assert_eq!(
        pool.client.try_batch_remove_from_whitelist(&empty),
        Err(Ok(BatchWhitelistError::EmptyBatch))
    );
}

#[test]
fn test_duplicate_address_rejects_the_whole_batch() {
    let env = Env::default();
    let pool = setup(&env);
    let mut batch = addresses(&env, 3);
    batch.push_back(batch.get_unchecked(0));

    assert_eq!(
        pool.client.try_batch_add_to_whitelist(&batch),
        Err(Ok(BatchWhitelistError::DuplicateAddress))
    );
    assert_eq!(count_events(&env, "wl_add"), 0);
    // None of the valid leading entries were applied.
    assert!(!pool.client.is_address_whitelisted(&batch.get_unchecked(1)));

    // The same holds for removal.
    pool.client.batch_add_to_whitelist(&addresses(&env, 1));
    assert_eq!(
        pool.client.try_batch_remove_from_whitelist(&batch),
        Err(Ok(BatchWhitelistError::DuplicateAddress))
    );
}

#[test]
fn test_remove_batch_with_unlisted_address_applies_nothing() {
    let env = Env::default();
    let pool = setup(&env);
    let listed = addresses(&env, 3);
    pool.client.batch_add_to_whitelist(&listed);

    let mut batch = listed.clone();
    batch.push_back(Address::generate(&env));

    assert_eq!(
        pool.client.try_batch_remove_from_whitelist(&batch),
        Err(Ok(BatchWhitelistError::NotWhitelisted))
    );
    for a in listed.iter() {
        assert!(pool.client.is_address_whitelisted(&a));
    }
}

#[test]
fn test_batch_add_applies_default_validity() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_default_whitelist_validity(&1_000u64);
    let batch = addresses(&env, 2);

    pool.client.batch_add_to_whitelist(&batch);

    for a in batch.iter() {
        assert_eq!(
            pool.client.get_whitelist_expiry(&a),
            Some(env.ledger().timestamp() + 1_000)
        );
    }
}
