// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for the batched storage migration helper: progress resumes from a
//! stored cursor across calls, and functions that depend on the migrated data
//! are blocked until it reports complete.

#![cfg(test)]

use super::*;
use crate::batched_migration::MigrationStatus;
use crate::errors::MigrationError;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env, Vec};

const UNIT: i128 = 1_0000000;

/// A funded pool holding `count` approved (undisbursed) loans.
fn pool_with_loans<'a>(env: &'a Env, count: u8) -> (Pool<'a>, Vec<BytesN<32>>) {
    let pool = setup(env);
    let investor = funded(env, &pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);

    let mut ids = Vec::new(env);
    for i in 0..count {
        let borrower = Address::generate(env);
        let loan_id = BytesN::from_array(env, &[i + 1; 32]);
        pool.client.request_loan(&borrower, &loan_id, &(1_000 * UNIT));
        pool.client.approve_loan(&loan_id);
        ids.push_back(loan_id);
    }
    (pool, ids)
}

#[test]
fn test_migration_completes_across_several_batched_calls() {
    let env = Env::default();
    let (pool, ids) = pool_with_loans(&env, 5);
    let before: Vec<LoanRecord> = {
        let mut v = Vec::new(&env);
        for id in ids.iter() {
            v.push_back(pool.client.get_loan_info(&id));
        }
        v
    };

    let started = pool.client.start_batched_migration(&2u32);
    assert_eq!(
        started,
        MigrationStatus {
            in_progress: true,
            cursor: 0,
            total: 5,
            batch_size: 2,
        }
    );
    assert!(!pool.client.is_migration_complete());

    // Each call resumes from the cursor the previous one stored.
    assert_eq!(pool.client.migration_step().cursor, 2);
    assert_eq!(pool.client.get_migration_status().cursor, 2);
    assert_eq!(pool.client.migration_step().cursor, 4);
    assert!(!pool.client.is_migration_complete());

    let last = pool.client.migration_step();
    assert_eq!(last.cursor, 5);
    assert!(!last.in_progress);
    assert!(pool.client.is_migration_complete());

    // The transform left every loan intact.
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(pool.client.get_loan_info(&id), before.get_unchecked(i as u32));
    }

    // Nothing left to step.
    assert_eq!(
        pool.client.try_migration_step(),
        Err(Ok(MigrationError::NotInProgress))
    );
}

#[test]
fn test_dependent_functions_are_blocked_until_the_migration_completes() {
    let env = Env::default();
    let (pool, ids) = pool_with_loans(&env, 3);
    let contractor = Address::generate(&env);
    pool.client.add_contractor(&contractor);

    pool.client.start_batched_migration(&1u32);
    pool.client.migration_step();
    assert!(!pool.client.is_migration_complete());

    // Mid-migration: disbursement is rejected and nothing moves.
    let blocked = pool
        .client
        .try_disburse(&ids.get_unchecked(0), &contractor, &(1_000 * UNIT));
    assert_eq!(blocked, Err(Ok(PoolError::ContractPaused)));
    assert_eq!(
        pool.client.get_loan_info(&ids.get_unchecked(0)).disbursed,
        0
    );

    pool.client.migration_step();
    assert_eq!(
        pool.client
            .try_disburse(&ids.get_unchecked(0), &contractor, &(1_000 * UNIT)),
        Err(Ok(PoolError::ContractPaused))
    );

    // Once the last batch lands the same call goes through.
    assert!(!pool.client.migration_step().in_progress);
    pool.client
        .disburse(&ids.get_unchecked(0), &contractor, &(1_000 * UNIT));
    assert_eq!(
        pool.client.get_loan_info(&ids.get_unchecked(0)).disbursed,
        1_000 * UNIT
    );
}

#[test]
fn test_defaults_are_blocked_mid_migration() {
    let env = Env::default();
    let (pool, ids) = pool_with_loans(&env, 2);

    pool.client.start_batched_migration(&1u32);

    assert_eq!(
        pool.client.try_mark_default(&ids.get_unchecked(0)),
        Err(Ok(PoolError::ContractPaused))
    );
}

#[test]
fn test_start_rejects_bad_batch_sizes_and_overlapping_runs() {
    let env = Env::default();
    let (pool, _ids) = pool_with_loans(&env, 3);

    assert_eq!(
        pool.client.try_start_batched_migration(&0u32),
        Err(Ok(MigrationError::InvalidBatchSize))
    );
    assert_eq!(
        pool.client.try_start_batched_migration(&101u32),
        Err(Ok(MigrationError::InvalidBatchSize))
    );

    pool.client.start_batched_migration(&2u32);
    assert_eq!(
        pool.client.try_start_batched_migration(&2u32),
        Err(Ok(MigrationError::AlreadyInProgress))
    );

    // A finished migration can be followed by a new one.
    pool.client.migration_step();
    pool.client.migration_step();
    assert!(pool.client.is_migration_complete());
    pool.client.start_batched_migration(&3u32);
    assert!(!pool.client.is_migration_complete());
}

#[test]
fn test_a_batch_larger_than_the_remaining_entries_finishes_in_one_call() {
    let env = Env::default();
    let (pool, _ids) = pool_with_loans(&env, 3);

    pool.client.start_batched_migration(&100u32);
    let status = pool.client.migration_step();

    assert_eq!(status.cursor, 3);
    assert!(!status.in_progress);
}

#[test]
fn test_a_pool_with_no_loans_completes_immediately() {
    let env = Env::default();
    let pool = setup(&env);

    let status = pool.client.start_batched_migration(&10u32);

    assert!(!status.in_progress);
    assert!(pool.client.is_migration_complete());
}

#[test]
fn test_nothing_is_blocked_when_no_migration_was_started() {
    let env = Env::default();
    let (pool, ids) = pool_with_loans(&env, 1);

    assert!(pool.client.is_migration_complete());
    let contractor = Address::generate(&env);
    pool.client.add_contractor(&contractor);
    pool.client
        .disburse(&ids.get_unchecked(0), &contractor, &(1_000 * UNIT));
}
