// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Versioned fee schedule (issue #1170): a loan's fee reads and fee
//! calculations resolve against the schedule version recorded when it was
//! originated, and every superseded version stays retrievable.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, token, BytesN, Env};

const AMOUNT: i128 = 10_000_0000000;

#[test]
fn a_loans_fee_reads_ignore_schedule_changes_made_after_it_originated() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_a = BytesN::from_array(&env, &[81u8; 32]);
    let loan_b = BytesN::from_array(&env, &[82u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

    pool.client.set_origination_fee_bps(&100u32); // 1%
    pool.client.request_loan(&borrower, &loan_a, &AMOUNT);

    // The admin raises the fee after loan A originated.
    pool.client.set_origination_fee_bps(&500u32); // 5%
    pool.client.request_loan(&borrower, &loan_b, &AMOUNT);

    // Loan A still reads, and is charged, the 1% it originated under.
    assert_eq!(pool.client.get_loan_fee_schedule(&loan_a).origination_fee_bps, 100);
    assert_eq!(pool.client.preview_loan_origination_fee(&loan_a, &AMOUNT), AMOUNT / 100);
    // Loan B originated under the new schedule.
    assert_eq!(pool.client.get_loan_fee_schedule(&loan_b).origination_fee_bps, 500);
    assert_eq!(pool.client.preview_loan_origination_fee(&loan_b, &AMOUNT), AMOUNT / 20);

    // And the fee actually taken at disbursement follows the loan's schedule.
    pool.client.add_contractor(&borrower);
    pool.client.approve_loan(&loan_a);
    pool.client.disburse(&loan_a, &borrower, &AMOUNT);
    let received = token::Client::new(&env, &pool.token).balance(&borrower);
    assert_eq!(received, AMOUNT - AMOUNT / 100);

    // A later change still does not reach loan A.
    pool.client.set_origination_fee_bps(&0u32);
    assert_eq!(pool.client.preview_loan_origination_fee(&loan_a, &AMOUNT), AMOUNT / 100);
}

#[test]
fn every_superseded_schedule_version_stays_retrievable() {
    let env = Env::default();
    let pool = setup(&env);

    // Before any change, version 0 is the initial (all-zero) schedule.
    assert_eq!(pool.client.get_current_fee_schedule_version(), 0);
    let v0 = pool.client.get_fee_schedule_version(&0u32).unwrap();
    assert_eq!((v0.origination_fee_bps, v0.application_fee_bps, v0.fee_switch_bps), (0, 0, 0));

    env.ledger().with_mut(|li| li.sequence_number = 50);
    pool.client.set_origination_fee_bps(&100u32);
    env.ledger().with_mut(|li| li.sequence_number = 90);
    pool.client.set_application_fee_bps(&250u32);
    pool.client.set_origination_fee_bps(&300u32);

    assert_eq!(pool.client.get_current_fee_schedule_version(), 3);

    let v0 = pool.client.get_fee_schedule_version(&0u32).unwrap();
    assert_eq!((v0.origination_fee_bps, v0.application_fee_bps), (0, 0));
    let v1 = pool.client.get_fee_schedule_version(&1u32).unwrap();
    assert_eq!((v1.origination_fee_bps, v1.application_fee_bps), (100, 0));
    assert_eq!(v1.effective_ledger, 50);
    let v2 = pool.client.get_fee_schedule_version(&2u32).unwrap();
    assert_eq!((v2.origination_fee_bps, v2.application_fee_bps), (100, 250));
    let v3 = pool.client.get_fee_schedule_version(&3u32).unwrap();
    assert_eq!((v3.origination_fee_bps, v3.application_fee_bps), (300, 250));
    assert_eq!(v3.effective_ledger, 90);

    // A version that never existed is not invented.
    assert_eq!(pool.client.get_fee_schedule_version(&4u32), None);
}

#[test]
fn a_change_that_alters_no_rate_does_not_create_a_version() {
    let env = Env::default();
    let pool = setup(&env);

    pool.client.set_origination_fee_bps(&100u32);
    pool.client.set_origination_fee_bps(&100u32);
    assert_eq!(pool.client.get_current_fee_schedule_version(), 1);
}

#[test]
fn a_loan_records_the_version_in_force_when_it_was_requested() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_a = BytesN::from_array(&env, &[83u8; 32]);
    let loan_b = BytesN::from_array(&env, &[84u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_a, &AMOUNT);
    pool.client.set_origination_fee_bps(&100u32);
    pool.client.request_loan(&borrower, &loan_b, &AMOUNT);

    assert_eq!(pool.client.get_loan_fee_schedule_version(&loan_a), 0);
    assert_eq!(pool.client.get_loan_fee_schedule_version(&loan_b), 1);
    // Loan A's schedule is the retrievable pre-change version 0, not the current one.
    assert_eq!(
        pool.client.get_loan_fee_schedule(&loan_a),
        pool.client.get_fee_schedule_version(&0u32).unwrap()
    );
}
