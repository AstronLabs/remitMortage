// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for bundling several loans into one transferable position.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    vec, Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;

fn fund_pool(env: &Env, pool: &Pool<'_>) {
    let investor = funded(env, pool, 1_000_000 * UNIT);
    pool.client
        .deposit(&investor, &(1_000_000 * UNIT), &Tranche::Senior);
}

/// An approved loan (with a repayment schedule) assigned to `assignee`.
fn assigned_loan(env: &Env, pool: &Pool<'_>, seed: u8, assignee: &Address) -> BytesN<32> {
    let borrower = Address::generate(env);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    pool.client
        .request_loan(&borrower, &loan_id, &(1_000 * UNIT));
    pool.client.approve_loan(&loan_id);
    pool.client.assign_loan(&loan_id, assignee);
    loan_id
}

#[test]
fn bundle_of_current_commonly_owned_loans_is_created() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let a = assigned_loan(&env, &pool, 1, &owner);
    let b = assigned_loan(&env, &pool, 2, &owner);
    let c = assigned_loan(&env, &pool, 3, &owner);

    let ids = vec![&env, a.clone(), b.clone(), c.clone()];
    let bundle_id = pool.client.create_loan_bundle(&owner, &ids);
    assert!(has_event(&env, "bundle_created"));

    let bundle = pool.client.get_loan_bundle(&bundle_id).unwrap();
    assert_eq!(bundle.owner, owner);
    assert_eq!(bundle.loan_ids, ids);
    for loan_id in [a, b, c] {
        assert_eq!(pool.client.get_loan_bundle_id(&loan_id), Some(bundle_id));
    }

    // Bundle ids are distinct.
    let d = assigned_loan(&env, &pool, 4, &owner);
    let second = pool.client.create_loan_bundle(&owner, &vec![&env, d]);
    assert_ne!(second, bundle_id);
}

#[test]
fn bundle_with_a_loan_that_is_not_current_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let stale = assigned_loan(&env, &pool, 1, &owner);

    // Move past the first loan's grace deadline, then originate a fresh one.
    let sched = pool.client.get_repayment_schedule(&stale).unwrap();
    env.ledger()
        .set_sequence_number(sched.next_due_ledger + pool.client.get_grace_period() + 1);
    let fresh = assigned_loan(&env, &pool, 2, &owner);

    assert_eq!(
        pool.client
            .try_create_loan_bundle(&owner, &vec![&env, fresh.clone(), stale.clone()]),
        Err(Ok(PoolError::LoanNotGoodStanding))
    );
    // Nothing was bundled.
    assert_eq!(pool.client.get_loan_bundle_id(&fresh), None);
    assert_eq!(pool.client.get_loan_bundle_id(&stale), None);

    // The current loan alone is fine.
    pool.client.create_loan_bundle(&owner, &vec![&env, fresh]);
}

#[test]
fn bundle_with_a_loan_that_is_not_active_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let active = assigned_loan(&env, &pool, 1, &owner);

    // A requested (never approved) loan is not current.
    let pending = BytesN::from_array(&env, &[9u8; 32]);
    pool.client
        .request_loan(&Address::generate(&env), &pending, &(1_000 * UNIT));
    pool.client.assign_loan(&pending, &owner);

    assert_eq!(
        pool.client
            .try_create_loan_bundle(&owner, &vec![&env, active, pending]),
        Err(Ok(PoolError::LoanNotGoodStanding))
    );
}

#[test]
fn bundle_spanning_more_than_one_owner_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let other = Address::generate(&env);
    let mine = assigned_loan(&env, &pool, 1, &owner);
    let theirs = assigned_loan(&env, &pool, 2, &other);

    assert_eq!(
        pool.client
            .try_create_loan_bundle(&owner, &vec![&env, mine.clone(), theirs]),
        Err(Ok(PoolError::Unauthorized))
    );
    assert_eq!(pool.client.get_loan_bundle_id(&mine), None);
}

#[test]
fn empty_duplicate_or_rebundled_lists_are_rejected() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let a = assigned_loan(&env, &pool, 1, &owner);

    assert_eq!(
        pool.client.try_create_loan_bundle(&owner, &Vec::new(&env)),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client
            .try_create_loan_bundle(&owner, &vec![&env, a.clone(), a.clone()]),
        Err(Ok(PoolError::InvalidAmount))
    );

    pool.client
        .create_loan_bundle(&owner, &vec![&env, a.clone()]);
    assert_eq!(
        pool.client.try_create_loan_bundle(&owner, &vec![&env, a]),
        Err(Ok(PoolError::InvalidLoanState))
    );
}

#[test]
fn transferring_a_bundle_moves_every_contained_loan() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let seller = Address::generate(&env);
    let buyer = Address::generate(&env);
    let loans = [
        assigned_loan(&env, &pool, 1, &seller),
        assigned_loan(&env, &pool, 2, &seller),
        assigned_loan(&env, &pool, 3, &seller),
    ];
    let ids = vec![&env, loans[0].clone(), loans[1].clone(), loans[2].clone()];
    let bundle_id = pool.client.create_loan_bundle(&seller, &ids);

    pool.client
        .transfer_loan_bundle(&bundle_id, &seller, &buyer);
    assert!(has_event(&env, "bundle_xfer"));

    for loan_id in loans.iter() {
        assert_eq!(pool.client.get_loan_assignee(loan_id), Some(buyer.clone()));
        assert_eq!(pool.client.get_loan_bundle_id(loan_id), Some(bundle_id));
    }
    assert_eq!(
        pool.client.get_loan_bundle(&bundle_id).unwrap().owner,
        buyer
    );

    // The seller no longer controls the bundle.
    assert_eq!(
        pool.client
            .try_transfer_loan_bundle(&bundle_id, &seller, &seller),
        Err(Ok(PoolError::Unauthorized))
    );
}

#[test]
fn a_bundled_loan_cannot_be_moved_on_its_own() {
    let env = Env::default();
    let pool = setup(&env);
    fund_pool(&env, &pool);
    let owner = Address::generate(&env);
    let other = Address::generate(&env);
    let a = assigned_loan(&env, &pool, 1, &owner);
    let b = assigned_loan(&env, &pool, 2, &owner);
    let bundle_id = pool
        .client
        .create_loan_bundle(&owner, &vec![&env, a.clone(), b.clone()]);

    assert_eq!(
        pool.client.try_transfer_loan_assignment(&a, &owner, &other),
        Err(Ok(PoolError::InvalidLoanState))
    );
    assert_eq!(
        pool.client.try_assign_loan(&a, &other),
        Err(Ok(PoolError::InvalidLoanState))
    );

    // Once dissolved, each loan is individually transferable again.
    pool.client.dissolve_loan_bundle(&bundle_id, &owner);
    assert_eq!(pool.client.get_loan_bundle(&bundle_id), None);
    pool.client.transfer_loan_assignment(&a, &owner, &other);
    assert_eq!(pool.client.get_loan_assignee(&a), Some(other));
    assert_eq!(pool.client.get_loan_assignee(&b), Some(owner));
}
