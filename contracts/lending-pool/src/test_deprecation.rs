// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for the formal deprecation path for public functions (#1150).

#![cfg(test)]

use super::*;
use crate::deprecation::MIN_NOTICE_LEDGERS;
use crate::test_support::{funded, setup};
use soroban_sdk::{
    testutils::Events as _, BytesN, Env, Symbol, TryFromVal, Val,
};

const UNIT: i128 = 1_0000000;

/// How many versioned `fn_deprecated` events were emitted so far, and the
/// function name and data of the latest one.
fn deprecation_events(env: &Env) -> (u32, Option<(Symbol, Val)>) {
    let wanted = Symbol::new(env, "fn_deprecated");
    let mut count = 0;
    let mut last = None;
    for (_, topics, data) in env.events().all().iter() {
        // The versioned copy is `[name, function, version]`; the legacy copy
        // has no version, so this counts each event once.
        let is_ours = topics.len() == 3
            && topics
                .get(0)
                .and_then(|t| Symbol::try_from_val(env, &t).ok())
                .map_or(false, |s| s == wanted);
        if is_ours {
            count += 1;
            last = Some((
                Symbol::try_from_val(env, &topics.get(1).unwrap()).unwrap(),
                data,
            ));
        }
    }
    (count, last)
}

fn removal(env: &Env) -> u32 {
    env.ledger().sequence() + MIN_NOTICE_LEDGERS
}

#[test]
fn deprecation_records_replacement_and_removal_target() {
    let env = Env::default();
    let pool = setup(&env);
    let name = Symbol::new(&env, "request_loan");
    let replacement = Symbol::new(&env, "request_loan_with_term");

    assert_eq!(pool.client.get_deprecation(&name), None);
    let target = removal(&env);
    pool.client.deprecate_function(&name, &replacement, &target);

    let notice = pool.client.get_deprecation(&name).unwrap();
    assert_eq!(notice.replacement, replacement);
    assert_eq!(notice.removal_ledger, target);
    assert_eq!(notice.deprecated_ledger, env.ledger().sequence());
}

#[test]
fn deprecated_function_still_works_and_emits_an_event_on_every_call() {
    let env = Env::default();
    let pool = setup(&env);
    let replacement = Symbol::new(&env, "request_loan_with_term");
    let target = removal(&env);
    pool.client
        .deprecate_function(&Symbol::new(&env, "request_loan"), &replacement, &target);

    let borrower = funded(&env, &pool, 0);
    for seed in 1u8..=3 {
        let loan_id = BytesN::from_array(&env, &[seed; 32]);
        pool.client.request_loan(&borrower, &loan_id, &(1_000 * UNIT));
        // Read the events first: they belong to the last call only.
        let (count, last) = deprecation_events(&env);

        // Behaves exactly as before: the loan exists, requested, as asked.
        let loan = pool.client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Requested);
        assert_eq!(loan.principal, 1_000 * UNIT);
        assert_eq!(loan.borrower, borrower);

        // One event for this call, naming the replacement and removal target.
        assert_eq!(count, 1, "one deprecation event per call");
        let (function, data) = last.unwrap();
        assert_eq!(function, Symbol::new(&env, "request_loan"));
        assert_eq!(
            <(Symbol, u32)>::try_from_val(&env, &data).unwrap(),
            (replacement.clone(), target)
        );
    }
}

#[test]
fn deprecated_deposit_keeps_working() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.deprecate_function(
        &Symbol::new(&env, "deposit"),
        &Symbol::new(&env, "deposit_with_cap"),
        &removal(&env),
    );

    let inv = funded(&env, &pool, 500 * UNIT);
    pool.client.deposit(&inv, &(500 * UNIT), &Tranche::Senior);
    assert_eq!(deprecation_events(&env).0, 1);

    assert_eq!(pool.client.get_investor_info(&inv).deposited, 500 * UNIT);
}

#[test]
fn functions_that_are_not_deprecated_emit_no_event() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.deprecate_function(
        &Symbol::new(&env, "request_loan"),
        &Symbol::new(&env, "request_loan_with_term"),
        &removal(&env),
    );

    let inv = funded(&env, &pool, 500 * UNIT);
    pool.client.deposit(&inv, &(500 * UNIT), &Tranche::Senior);

    assert_eq!(deprecation_events(&env).0, 0);
}

#[test]
fn removal_must_respect_the_minimum_notice_period() {
    let env = Env::default();
    let pool = setup(&env);
    let name = Symbol::new(&env, "request_loan");
    let replacement = Symbol::new(&env, "request_loan_with_term");

    let too_soon = removal(&env) - 1;
    assert_eq!(
        pool.client.try_deprecate_function(&name, &replacement, &too_soon),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(pool.client.get_deprecation(&name), None);

    // A function cannot be its own replacement.
    assert_eq!(
        pool.client.try_deprecate_function(&name, &name, &removal(&env)),
        Err(Ok(PoolError::InvalidAmount))
    );
}

#[test]
fn a_notice_can_only_be_extended_not_shortened() {
    let env = Env::default();
    let pool = setup(&env);
    let name = Symbol::new(&env, "request_loan");
    let replacement = Symbol::new(&env, "request_loan_with_term");
    let target = removal(&env) + 1_000;
    pool.client.deprecate_function(&name, &replacement, &target);

    assert_eq!(
        pool.client
            .try_deprecate_function(&name, &replacement, &(target - 1)),
        Err(Ok(PoolError::InvalidAmount))
    );
    pool.client.deprecate_function(&name, &replacement, &(target + 5));
    assert_eq!(pool.client.get_deprecation(&name).unwrap().removal_ledger, target + 5);
}
